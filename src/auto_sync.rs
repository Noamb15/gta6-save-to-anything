//! Auto Sync: keeps the PC emulators on the same saves while the app is open. Off until it is turned on.
//!
//! It never guesses. Per slot it remembers the save all of them agreed on last. When one emulator has moved on from
//! that save, the others get the new one. When two have moved on, or were different from the start, nothing is
//! written for that slot and the person chooses. It only runs once every synced emulator is closed, a Time Machine
//! copy is made before each change, and a save deleted in one emulator is neither deleted elsewhere nor put back.
//!
//! A PS5 and an Xbox can take part too (consoles.rs). A console that is off, busy or being played on is left out of
//! a round and catches up later, and only save slots that exist on it are replaced.
//!
//! That is while the app is open. "When I close an emulator" (`OnClose`) is a choice of its own, off until it is
//! turned on: then it also goes on after the app's window is closed (this program again, started with `--watch`; it
//! stops when a window opens, and doesn't start after "Close app completely"), and it can ask first, in a small window of its own (this program again, started with
//! `--ask`: src/gui/ask.rs).

use crate::consoles::{Fix, GarlicSaves, Job, Kind, Link, Ps5, Saves, Snap, State};
use crate::garlic::Player;
use crate::ps5_to_victory as put;
use crate::time_machine::{self as time, Place};
use crate::victory::{self};
use crate::victory_to_ps5::AUTOSAVE;
use crate::{asav, inspect, normal_ps5, params, places, Error, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// How often the save folders are looked at.
const EVERY: Duration = Duration::from_secs(4);
/// How often new emulators are looked for.
const LOOK_FOR_NEW: Duration = Duration::from_secs(60);
/// How many of its own copies are kept for each emulator.
const COPIES: usize = 10;
/// How many lines of what it did are shown.
const LINES: usize = 20;
/// How often the program without a window looks whether the app's window was opened.
const WINDOW_OPENED: Duration = Duration::from_millis(400);
/// The question window, and the program without a window (the first argument).
pub const ASK_ARG: &str = "--ask";
pub const WATCH_ARG: &str = "--watch";
/// Opens the app on the Auto Sync page.
pub const PAGE_ARG: &str = "--auto-sync";

type Hash = String;

// ---------------------------------------------------------------------------------------------
// What it remembers
// ---------------------------------------------------------------------------------------------
#[derive(Clone, Debug, PartialEq)]
pub struct Memory {
    pub on: bool,
    /// true: every emulator on this PC; false: only `picked`
    pub all: bool,
    /// save folders
    pub picked: BTreeSet<String>,
    /// ask before a save goes to the others
    pub ask: bool,
    /// go on when the app's window is closed
    pub background: bool,
    /// the PS5 takes part (its address stays when it's turned off)
    pub ps5_on: bool,
    pub ps5: Ps5,
    pub normal_on: bool,
    pub normal: normal_ps5::Set,
    pub xbox_on: bool,
    /// slot -> the save that may go on, and to whom: a console that couldn't take it yet isn't asked about again
    allowed: BTreeMap<String, (Hash, BTreeSet<String>)>,
    /// slot -> the save (or, for different saves, all of them) that got "Not now"
    later: BTreeMap<String, Hash>,
    /// slot -> the saves the person was asked about, on the page or in the question window
    shown: BTreeMap<String, BTreeSet<Hash>>,
    /// slot -> the save everyone should have
    agreed: BTreeMap<String, Hash>,
    /// save folder -> slot -> the save it had after the last sync
    seen: BTreeMap<String, BTreeMap<String, Hash>>,
}

impl Default for Memory {
    fn default() -> Self {
        Memory::from_json(&Value::Null)
    }
}

impl Memory {
    fn from_json(v: &Value) -> Self {
        let slots = |v: &Value| -> BTreeMap<String, Hash> {
            v.as_object().into_iter().flatten().filter_map(|(k, h)| Some((k.clone(), h.as_str()?.to_string()))).collect()
        };
        Memory {
            on: v["on"].as_bool().unwrap_or(false),
            all: v["all"].as_bool().unwrap_or(true),
            picked: v["picked"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(),
            ask: v["ask"].as_bool().unwrap_or(false),
            background: v["background"].as_bool().unwrap_or(false),
            ps5_on: v["ps5"]["on"].as_bool().unwrap_or(false),
            ps5: Ps5 {
                address: v["ps5"]["address"].as_str().unwrap_or("").into(),
                player: v["ps5"]["player"][0].as_str().zip(v["ps5"]["player"][1].as_str()).map(|(u, t)| (u.into(), t.into())),
            },
            normal_on: v["normal_ps5"]["on"].as_bool().unwrap_or(false),
            normal: normal_ps5::Set {
                address: v["normal_ps5"]["address"].as_str().unwrap_or("").into(),
                account: v["normal_ps5"]["account"].as_str().unwrap_or("").into(),
                player: v["normal_ps5"]["player"][0].as_str().zip(v["normal_ps5"]["player"][1].as_str()).map(|(u, t)| (u.into(), t.into())),
            },
            xbox_on: v["xbox"]["on"].as_bool().unwrap_or(false),
            allowed: v["allowed"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, a)| Some((k.clone(), (a[0].as_str()?.to_string(), a[1].as_array()?.iter().filter_map(|x| x.as_str().map(String::from)).collect()))))
                .collect(),
            later: slots(&v["later"]),
            shown: v["shown"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, a)| (k.clone(), a.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()))
                .collect(),
            agreed: slots(&v["agreed"]),
            seen: v["seen"].as_object().into_iter().flatten().map(|(k, s)| (k.clone(), slots(s))).collect(),
        }
    }
    fn to_json(&self) -> Value {
        json!({ "on": self.on, "all": self.all, "picked": self.picked, "ask": self.ask, "background": self.background,
            "ps5": { "on": self.ps5_on, "address": self.ps5.address, "player": self.ps5.player },
            "normal_ps5": { "on": self.normal_on, "address": self.normal.address, "account": self.normal.account, "player": self.normal.player }, "xbox": { "on": self.xbox_on },
            "allowed": self.allowed, "later": self.later, "shown": self.shown, "agreed": self.agreed, "seen": self.seen })
    }
    fn load(file: &Path) -> Self {
        let v = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        Memory::from_json(&v)
    }
    /// Written next to the old file first, so a crash never leaves half a file.
    fn save(&self, file: &Path) -> Result<()> {
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d)?;
        }
        let new = file.with_extension("new");
        std::fs::write(&new, self.to_json().to_string())?;
        Ok(std::fs::rename(&new, file)?)
    }
    fn wants(&self, key: &str) -> bool {
        self.all || self.picked.contains(key)
    }
    fn may(&self, slot: &str, hash: &str, key: &str) -> bool {
        self.allowed.get(slot).is_some_and(|(h, to)| h == hash && to.contains(key))
    }
    /// A console that isn't there yet makes it fewer saves, and that is nothing new.
    fn was_shown(&self, slot: &str, saves: &BTreeSet<Hash>) -> bool {
        self.shown.get(slot).is_some_and(|s| saves.is_subset(s))
    }
    fn show(&mut self, slot: &str, saves: BTreeSet<Hash>) {
        if !self.was_shown(slot, &saves) {
            self.shown.insert(slot.to_string(), saves);
        }
    }
    /// A save folder has a new name: what is known about it goes along.
    fn renamed(&mut self, old: &str, new: &str) {
        for keys in std::iter::once(&mut self.picked).chain(self.allowed.values_mut().map(|(_, to)| to)) {
            if keys.remove(old) {
                keys.insert(new.to_string());
            }
        }
        if let Some(s) = self.seen.remove(old) {
            self.seen.entry(new.to_string()).or_insert(s);
        }
    }
    fn saw(&mut self, key: &str, slot: &str, hash: &str) {
        self.seen.entry(key.to_string()).or_default().insert(slot.to_string(), hash.to_string());
    }
}

/// What happens when an emulator with a new save is closed, also while the app is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OnClose {
    /// nothing of its own: the emulators are synced while the app is open
    #[default]
    Off,
    Ask,
    ByItself,
}

impl Memory {
    fn on_close(&self) -> OnClose {
        match (self.background, self.ask) {
            (false, _) => OnClose::Off,
            (true, true) => OnClose::Ask,
            (true, false) => OnClose::ByItself,
        }
    }
    fn set_on_close(&mut self, c: OnClose) {
        self.background = c != OnClose::Off;
        self.ask = c == OnClose::Ask;
    }
}

/// The name a save folder has in `Memory`.
pub fn key(p: &Place) -> String {
    let real = std::fs::canonicalize(&p.folder).unwrap_or_else(|_| p.folder.clone());
    let s = real.to_string_lossy().to_string();
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// The name Suspect's save folder had in `Memory` before Suspect 3.0.0 renamed its folder.
fn before_suspect_3(key: &str) -> Option<String> {
    let sep = std::path::MAIN_SEPARATOR;
    let (new, old) = if cfg!(windows) { ("suspect", "victorysuspect") } else { ("Suspect", "VIctorySuspect") };
    let (new, old) = (format!("{sep}{new}{sep}data{sep}"), format!("{sep}{old}{sep}data{sep}"));
    let at = key.rfind(&new)?;
    Some(format!("{}{old}{}", &key[..at], &key[at + new.len()..]))
}

// ---------------------------------------------------------------------------------------------
// What to do: decided from the hashes alone
// ---------------------------------------------------------------------------------------------
/// The saves of one emulator or console now.
#[derive(Clone, Debug, Default)]
struct Now {
    key: String,
    /// a console: a save only goes into a slot that is there
    fixed: bool,
    /// one that only gives: what it has may be old, and nothing goes to it
    gives: bool,
    slots: BTreeMap<String, Hash>,
    /// slots with files in them that can't be read
    broken: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// everyone has it already
    Same { slot: String, hash: Hash },
    /// the save `hash` goes from one emulator to the others (their numbers)
    Copy { slot: String, hash: Hash, from: usize, to: Vec<usize> },
    /// different saves, so the person has to choose
    Ask { slot: String, choices: Vec<(Hash, Vec<usize>)> },
}

fn plan(now: &[Now], m: &Memory) -> Vec<Step> {
    let names: BTreeSet<&String> = now.iter().flat_map(|n| n.slots.keys()).collect();
    let mut out = Vec::new();
    for slot in names {
        // a console that can't be read there is only left out itself
        if now.iter().any(|n| !n.fixed && n.broken.contains(slot)) {
            continue;
        }
        let have = |h: &Hash| -> Vec<usize> { (0..now.len()).filter(|&i| now[i].slots.get(slot) == Some(h)).collect() };
        let seen = |i: usize| m.seen.get(&now[i].key).and_then(|s| s.get(slot));
        // an agreed save that nobody has any more can't be copied from anywhere
        let agreed = m.agreed.get(slot).filter(|h| !have(h).is_empty());
        let mut moved: BTreeMap<&Hash, bool> = BTreeMap::new(); // save -> it was played on from the agreed one
        for (i, n) in now.iter().enumerate() {
            let Some(h) = n.slots.get(slot) else { continue };
            if seen(i) != Some(h) && Some(h) != agreed {
                *moved.entry(h).or_default() |= seen(i).is_some() && seen(i) == m.agreed.get(slot);
            }
        }
        let mut choices: Vec<&Hash> = moved.keys().copied().collect();
        if let [only] = choices[..] {
            if !moved[only] {
                // it doesn't come from the agreed save, so every other save there counts too
                let others: BTreeSet<&Hash> = now.iter().enumerate().filter_map(|(i, n)| n.slots.get(slot).filter(|h| !n.gives || seen(i) != Some(*h))).filter(|h| *h != only).collect();
                choices.extend(others);
            }
        }
        let hash = match (choices.as_slice(), agreed) {
            ([], Some(a)) => a,
            ([one], _) => *one,
            // nothing new, and the agreed save is gone: leave the slot alone
            ([], None) => continue,
            _ => {
                out.push(Step::Ask { slot: slot.clone(), choices: choices.into_iter().map(|h| (h.clone(), have(h))).collect() });
                continue;
            }
        };
        let to: Vec<usize> = (0..now.len())
            .filter(|&i| !now[i].gives)
            .filter(|&i| match now[i].slots.get(slot) {
                Some(h) => h != hash,
                None => !now[i].fixed && seen(i) != Some(hash), // it was there and was deleted: it stays deleted
            })
            .collect();
        let (slot, hash) = (slot.clone(), hash.clone());
        out.push(match have(&hash).first() {
            Some(&from) if !to.is_empty() => Step::Copy { slot, hash, from, to },
            _ => Step::Same { slot, hash },
        });
    }
    out
}

/// The person chose `hash` for `slot`: every other save there now may be replaced by it.
fn chosen(m: &mut Memory, now: &[Now], slot: &str, hash: &str) {
    for n in now {
        if let Some(h) = n.slots.get(slot) {
            m.saw(&n.key, slot, h);
        }
    }
    m.agreed.insert(slot.to_string(), hash.to_string());
}

// ---------------------------------------------------------------------------------------------
// Reading and writing
// ---------------------------------------------------------------------------------------------
/// What the screen shows about a save.
#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub title: String,
    pub percent: Option<f32>,
    pub timestamp: u64,
}

fn hash_of(b: &[u8]) -> Hash {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// The story saves' folders in a save folder, by slot.
fn slot_dirs(folder: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let name = n.split('~').next()?.to_string();
            (n.contains('~') && name.starts_with("SARC") && e.path().is_dir()).then(|| (name, e.path()))
        })
        .collect();
    v.sort();
    v
}

/// Changes whenever a save is written: the versions of every slot and when they were made.
fn signature(folder: &Path) -> Vec<(String, String, Option<std::time::SystemTime>)> {
    let mut v = Vec::new();
    for (slot, dir) in slot_dirs(folder) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            v.push((slot.clone(), e.file_name().to_string_lossy().to_string(), e.metadata().ok().and_then(|m| m.modified().ok())));
        }
    }
    v.sort();
    v
}

fn read_save(folder: &Path, slot: &str) -> Option<Vec<u8>> {
    victory::read_container(folder, &victory::slot_folder(slot)).and_then(|(_, mut f)| f.remove("0"))
}

fn about_of(raw: &[u8]) -> About {
    match asav::parse_header(raw) {
        Ok(hd) => About { title: hd.title.trim().to_string(), percent: inspect::progress_of(raw), timestamp: hd.timestamp },
        Err(_) => About { title: String::new(), percent: None, timestamp: 0 },
    }
}

/// An emulator, or a console with the saves it had when it was last read.
#[derive(Clone)]
enum Spot {
    Pc(Place),
    Console(Kind, Arc<Snap>),
}

impl Spot {
    fn name(&self) -> String {
        match self {
            Spot::Pc(p) => short(p),
            Spot::Console(k, _) => k.yours().into(),
        }
    }
    fn exes(&self) -> BTreeSet<&'static str> {
        match self {
            Spot::Pc(p) => exes(std::slice::from_ref(p)),
            Spot::Console(..) => BTreeSet::new(),
        }
    }
    fn save(&self, slot: &str) -> Option<Vec<u8>> {
        match self {
            Spot::Pc(p) => read_save(&p.folder, slot),
            Spot::Console(_, s) => s.saves.get(slot).cloned(),
        }
    }
    fn now(&self, about: &mut HashMap<Hash, About>) -> Now {
        match self {
            Spot::Pc(p) => read_now(p, about),
            Spot::Console(k, s) => {
                let mut n = Now { key: s.key.clone(), fixed: true, gives: k.only_gives(), broken: s.broken.clone(), ..Default::default() };
                for (slot, raw) in &s.saves {
                    let h = hash_of(raw);
                    about.entry(h.clone()).or_insert_with(|| about_of(raw));
                    n.slots.insert(slot.clone(), h);
                }
                n
            }
        }
    }
}

fn read_now(place: &Place, about: &mut HashMap<Hash, About>) -> Now {
    let mut n = Now { key: key(place), ..Default::default() };
    for (slot, dir) in slot_dirs(&place.folder) {
        let empty = std::fs::read_dir(&dir).map(|mut d| d.next().is_none()).unwrap_or(false);
        match read_save(&place.folder, &slot) {
            Some(raw) => {
                let h = hash_of(&raw);
                about.entry(h.clone()).or_insert_with(|| about_of(&raw));
                n.slots.insert(slot, h);
            }
            None if empty => {}
            None => drop(n.broken.insert(slot)),
        }
    }
    n
}

/// The first of these programs that is running. An error when Windows won't say: then nothing may be written.
fn running(exes: &BTreeSet<&str>) -> Result<Option<String>> {
    #[cfg(windows)]
    {
        let all = put::running_programs().ok_or_else(|| Error::user("Windows didn't say which programs are running, so nothing was written."))?;
        Ok(exes.iter().find(|x| all.iter().any(|n| n.eq_ignore_ascii_case(x))).map(|x| x.to_string()))
    }
    #[cfg(not(windows))]
    Ok(exes.iter().find(|e| put::is_running(e)).map(|e| e.to_string()))
}

/// "VODKA", "VODKA / vodka-continued", or "Victory +3" for a folder that more emulators share.
fn short(p: &Place) -> String {
    match p.emus.as_slice() {
        [first, rest @ ..] if rest.len() > 1 => format!("{} +{}", first.display(), rest.len()),
        _ => p.label(),
    }
}

fn exes(places: &[Place]) -> BTreeSet<&'static str> {
    places.iter().flat_map(|p| p.emus.iter()).flat_map(|e| e.exes().iter().copied()).collect()
}

/// Puts checked saves into one emulator, after a copy of what is there. `expect`: the saves it had when that was
/// decided; if it has others by now, nothing is written.
fn write_into(place: &Place, saves: &[(String, Vec<u8>)], expect: &Now) -> Result<()> {
    let _writing = put::writing();
    if let Some(exe) = running(&exes(std::slice::from_ref(place)))? {
        return Err(Error::user(format!("{exe} was started, so nothing was put into {}.", short(place))));
    }
    put::check_layout(&place.folder, place.emu())?;
    for (slot, _) in saves {
        if read_save(&place.folder, slot).map(|b| hash_of(&b)).as_ref() != expect.slots.get(slot) {
            return Err(Error::user(format!("{} just changed {slot}, so nothing was put into it.", short(place))));
        }
    }
    put::backup_direct(&place.folder, place.emu(), time::SYNC)?;
    put::install_direct(&place.folder, saves, place.emu(), &mut |_: &str| {})?;
    for (slot, raw) in saves {
        if read_save(&place.folder, slot).as_ref() != Some(raw) {
            return Err(Error::user(format!("{slot} was written into {} but doesn't read back the same. Its saves from before are on the Time Machine page.", short(place))));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// One round
// ---------------------------------------------------------------------------------------------
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub hash: Hash,
    /// the emulators that have it
    pub who: String,
    pub about: About,
}

/// Two or more different saves in one slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Clash {
    pub slot: String,
    pub choices: Vec<Choice>,
}

impl Clash {
    /// Changes when there is something new to choose from.
    fn id(&self) -> Hash {
        self.choices.iter().map(|c| c.hash.as_str()).collect::<Vec<_>>().join("+")
    }
    fn saves(&self) -> BTreeSet<Hash> {
        self.choices.iter().map(|c| c.hash.clone()).collect()
    }
}

/// A new save that can go to the others, once the person says so.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub slot: String,
    pub hash: Hash,
    pub from: String,
    pub to: Vec<String>,
    pub about: About,
    /// the person said "Not now"
    pub later: bool,
    /// the programs of the emulator it comes from
    exes: BTreeSet<&'static str>,
}

/// "Slot 3", or "Autosave": the game's own slot for it, or a name with "(Autosave)", in its own language, before it.
pub fn slot_name(slot: &str, title: &str) -> String {
    if slot == AUTOSAVE || title.starts_with('(') {
        return "Autosave".into();
    }
    match slot.strip_prefix("SARC").and_then(|n| n.parse::<u32>().ok()) {
        Some(n) => format!("Slot {}", n + 1),
        None => slot.to_string(),
    }
}

#[derive(Default, Debug)]
struct Round {
    clashes: Vec<Clash>,
    offers: Vec<Offer>,
    /// what was copied, a line for each save
    done: Vec<String>,
    problems: Vec<String>,
    /// what goes to a console now, on its own thread
    sends: Vec<Outgoing>,
    /// the slots a console doesn't have, so they stay out of it
    missing: BTreeMap<Kind, Vec<String>>,
}

/// Saves that are on their way to a console.
#[derive(Debug)]
struct Outgoing {
    kind: Kind,
    saves: Saves,
    expect: Arc<Snap>,
    /// what is said when they are there
    done: Vec<String>,
}

/// Looks at the emulators and does what `plan` says. `picks`: what the person chose for a slot. `yes`: the saves
/// that may go to the others now, when it asks first.
fn round(spots: &[Spot], m: &mut Memory, picks: &[(String, Hash)], yes: &[(String, Hash)], file: &Path) -> Result<Round> {
    let mut about = HashMap::new();
    let now: Vec<Now> = spots.iter().map(|p| p.now(&mut about)).collect();
    let mut r = Round::default();
    for (slot, hash) in picks {
        // only a save that is still there
        if now.iter().any(|n| n.slots.get(slot) == Some(hash)) {
            chosen(m, &now, slot, hash);
        }
    }
    for (n, p) in now.iter().zip(spots) {
        for s in &n.broken {
            let at = if n.fixed { "on" } else { "in" };
            r.problems.push(match s == AUTOSAVE {
                true => format!("The autosave {at} {} can't be read, so it isn't synced. The other saves still are. Play there until the game autosaves, then close the game.", p.name()),
                false => format!("{} {at} {} can't be read, so it isn't synced. Save in that slot again there, or delete it.", slot_name(s, ""), p.name()),
            });
        }
    }
    let mut into: BTreeMap<usize, Vec<(String, Vec<u8>)>> = BTreeMap::new();
    let mut from: HashMap<String, usize> = HashMap::new();
    for step in plan(&now, m) {
        match step {
            Step::Ask { slot, choices } => {
                let choices = choices
                    .into_iter()
                    .map(|(hash, who)| Choice { who: who.iter().map(|&i| spots[i].name()).collect::<Vec<_>>().join(", "), about: about[&hash].clone(), hash })
                    .collect();
                r.clashes.push(Clash { slot, choices });
            }
            Step::Same { slot, hash } => {
                // a console that is away for now may still have another one: "Not now" stays said
                if !m.ps5_on && !m.normal_on && !m.xbox_on {
                    m.later.remove(&slot);
                }
                settle(m, &now, &slot, &hash)
            }
            Step::Copy { slot, hash, from: f, to } => {
                let said = [picks, yes].iter().any(|v| v.iter().any(|(s, h)| *s == slot && *h == hash));
                if said {
                    m.allowed.insert(slot.clone(), (hash.clone(), to.iter().map(|&i| now[i].key.clone()).collect()));
                }
                let (to, ask): (Vec<usize>, Vec<usize>) = to.into_iter().partition(|&i| !m.ask || m.may(&slot, &hash, &now[i].key));
                if !ask.is_empty() {
                    r.offers.push(Offer {
                        from: spots[f].name(),
                        to: ask.iter().map(|&i| spots[i].name()).collect(),
                        about: about[&hash].clone(),
                        later: m.later.get(&slot) == Some(&hash),
                        exes: spots[f].exes(),
                        slot: slot.clone(),
                        hash: hash.clone(),
                    });
                }
                if to.is_empty() {
                    continue;
                }
                let Some(raw) = spots[f].save(&slot).filter(|b| hash_of(b) == hash) else {
                    r.problems.push(format!("{} changed in {} just now. It's synced next time.", slot_name(&slot, &about[&hash].title), spots[f].name()));
                    continue;
                };
                // decrypted, unpacked and checked in full before anyone gets it
                if let Err(e) = asav::convert(&params::SAVE, &raw, 2, 2) {
                    r.problems.push(format!("{} in {} didn't pass the check, so it wasn't copied. {e}", slot_name(&slot, &about[&hash].title), spots[f].name()));
                    continue;
                }
                if ask.is_empty() {
                    m.later.remove(&slot);
                }
                settle(m, &now, &slot, &hash);
                from.insert(slot.clone(), f);
                for t in to {
                    into.entry(t).or_default().push((slot.clone(), raw.clone()));
                }
            }
        }
    }
    m.save(file)?;
    let line = |slot: &str, to: &str| {
        let f = from[slot];
        let title = now[f].slots.get(slot).and_then(|h| about.get(h)).map(|a| a.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| slot_name(slot, ""));
        format!("\"{title}\" went from {} to {to}", spots[f].name())
    };
    let mut copied: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (t, saves) in into {
        let place = match &spots[t] {
            Spot::Pc(p) => p,
            Spot::Console(kind, snap) => {
                let done = saves.iter().map(|(s, _)| line(s, kind.yours())).collect();
                r.sends.push(Outgoing { kind: *kind, saves: saves.into_iter().collect(), expect: snap.clone(), done });
                continue;
            }
        };
        match write_into(place, &saves, &now[t]) {
            Ok(()) => {
                for (slot, raw) in &saves {
                    m.saw(&now[t].key, slot, &hash_of(raw));
                    copied.entry(slot.clone()).or_default().push(short(place));
                }
                m.save(file)?;
                let names = names_of_copies(file);
                time::tidy_sync_copies(place, COPIES, &|z| names.contains(&*z.to_string_lossy()));
            }
            Err(e) => r.problems.push(e.to_string()),
        }
    }
    r.done = copied.into_iter().map(|(slot, to)| line(&slot, &to.join(", "))).collect();
    // what a console can't get, because it has no save in that slot
    for (n, spot) in now.iter().zip(spots) {
        let Spot::Console(kind, _) = spot else { continue };
        if kind.only_gives() {
            continue;
        }
        let all: BTreeMap<&String, &Hash> = now.iter().flat_map(|n| &n.slots).collect();
        let v = all.iter().filter(|(s, _)| !n.slots.contains_key(**s) && !n.broken.contains(**s)).map(|(s, h)| slot_name(s, &about[*h].title)).collect();
        r.missing.insert(*kind, v);
    }
    Ok(r)
}

fn settle(m: &mut Memory, now: &[Now], slot: &str, hash: &str) {
    m.agreed.insert(slot.to_string(), hash.to_string());
    for n in now {
        if n.slots.get(slot).is_some_and(|h| h == hash) {
            m.saw(&n.key, slot, hash);
        }
    }
}

/// The copies that got a name on the Time Machine page (its settings file is next to Auto Sync's).
fn names_of_copies(file: &Path) -> BTreeSet<String> {
    std::fs::read(file.with_file_name("time-machine.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.as_object().map(|o| o.iter().filter(|(_, v)| v.as_str().is_some_and(|s| !s.is_empty())).map(|(k, _)| k.clone()).collect()))
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// The question window
// ---------------------------------------------------------------------------------------------
/// What the question window shows, sent to it as one line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    pub title: String,
    /// (the save's name, "Slot 3 · 41%")
    pub saves: Vec<(String, String)>,
    pub text: String,
    /// different saves in a slot: they are chosen in the app
    pub choose: bool,
}

impl Question {
    pub fn to_line(&self) -> String {
        json!({ "title": self.title, "saves": self.saves, "text": self.text, "choose": self.choose }).to_string()
    }
    pub fn from_line(s: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(s).ok()?;
        Some(Question {
            title: v["title"].as_str()?.into(),
            saves: v["saves"].as_array()?.iter().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].as_str()?.to_string()))).collect(),
            text: v["text"].as_str()?.into(),
            choose: v["choose"].as_bool()?,
        })
    }
}

fn save_line(slot: &str, a: &About) -> (String, String) {
    let name = if a.title.is_empty() { "Save without a name".to_string() } else { a.title.clone() };
    let slot = slot_name(slot, &a.title);
    (name, a.percent.map(|p| format!("{slot}  ·  {p:.0}%")).unwrap_or(slot))
}

fn names(v: impl IntoIterator<Item = String>) -> String {
    let mut out: Vec<String> = Vec::new();
    for n in v {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    match out.as_slice() {
        [all @ .., last] if !all.is_empty() => format!("{} and {last}", all.join(", ")),
        _ => out.join(""),
    }
}

/// What to ask after a round, if anything. `played`: the program that was running and is closed now.
fn question(offers: &[&Offer], clashes: &[&Clash], played: Option<&str>) -> Option<Question> {
    if !offers.is_empty() {
        let from = names(offers.iter().map(|o| o.from.clone()));
        let closed = played.is_some_and(|p| offers.iter().any(|o| o.exes.iter().any(|e| e.eq_ignore_ascii_case(p))));
        let to = names(offers.iter().flat_map(|o| o.to.iter().cloned()));
        return Some(Question {
            title: match (closed, from.starts_with("your ")) {
                (true, _) => format!("You closed {from}"),
                (false, true) => format!("New save on {from}"),
                (false, false) => format!("New save in {from}"),
            },
            saves: offers.iter().map(|o| save_line(&o.slot, &o.about)).collect(),
            text: format!("Put {} into {to} too?", if offers.len() == 1 { "this save" } else { "these saves" }),
            choose: false,
        });
    }
    if clashes.is_empty() {
        return None;
    }
    Some(Question {
        title: if clashes.iter().flat_map(|c| &c.choices).any(|x| x.who.contains("your ")) { "You have different saves" } else { "Your emulators have different saves" }.into(),
        saves: clashes.iter().map(|c| (slot_name(&c.slot, &c.choices[0].about.title), c.choices.iter().map(|x| x.who.clone()).collect::<Vec<_>>().join("  /  "))).collect(),
        text: "Open the app to choose which ones to keep. Nothing is replaced until you do.".into(),
        choose: true,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Answer {
    Sync,
    Later,
    Open,
    /// it closed without an answer
    Gone,
}

/// The open question window. It is closed when this is dropped, unless it was told how it went.
struct Popup {
    child: Option<Child>,
    say: Option<ChildStdin>,
    rx: mpsc::Receiver<Answer>,
    offers: Vec<(String, Hash)>,
    clashes: Vec<(String, Hash)>,
    answered: bool,
}

impl Popup {
    fn open(q: &Question) -> Option<Self> {
        let mut c = std::process::Command::new(std::env::current_exe().ok()?);
        let mut child = c.arg(ASK_ARG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let mut say = child.stdin.take()?;
        let out = child.stdout.take()?;
        let _ = writeln!(say, "{}", q.to_line());
        let _ = say.flush();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = std::io::BufReader::new(out).read_line(&mut line);
            let _ = tx.send(match line.trim() {
                "sync" => Answer::Sync,
                "later" => Answer::Later,
                "open" => Answer::Open,
                _ => Answer::Gone,
            });
        });
        Some(Popup { child: Some(child), say: Some(say), rx, offers: Vec::new(), clashes: Vec::new(), answered: false })
    }
    /// Tells the window how the sync went. It shows that for a moment and closes by itself.
    fn tell(mut self, ok: bool, text: &str) {
        if let Some(mut s) = self.say.take() {
            let _ = writeln!(s, "{}", json!({ "ok": ok, "text": text }));
        }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        let Some(mut c) = self.child.take() else { return };
        if self.say.is_some() {
            let _ = c.kill();
        }
        // one that was told how it went closes by itself; waited for, so Linux forgets it
        std::thread::spawn(move || drop(c.wait()));
    }
}

// ---------------------------------------------------------------------------------------------
// The part that keeps running
// ---------------------------------------------------------------------------------------------
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Off,
    /// fewer than two emulators and consoles to sync
    NeedTwo,
    /// one emulator, and the console it syncs with isn't there yet: what is going on is said there
    NeedConsole,
    /// a synced emulator runs (its program)
    Waiting(String),
    /// something changed, and it is about to be looked at
    Looking,
    InSync,
    /// there is a new save, and the person is asked whether the others get it
    Offering,
    /// the person said "Not now"
    Later,
    /// the person has to choose
    Asking,
    Problem,
    /// another window of this app does it
    OtherWindow,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub key: String,
    pub label: String,
    pub folder: PathBuf,
    pub synced: bool,
}

/// A console on the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Console {
    pub on: bool,
    pub address: String,
    pub state: State,
    /// whose saves they are, and how many
    pub who: String,
    pub saves: usize,
    /// "21:40": when its saves were read
    pub read: String,
    /// slots that others have and it doesn't
    pub missing: Vec<String>,
    /// the normal PS5 only
    pub account: String,
    pub garlic: GarlicSaves,
}

/// What the page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub on: bool,
    pub all: bool,
    pub on_close: OnClose,
    /// None until they were looked up
    pub places: Option<Vec<Shown>>,
    pub ps5: Console,
    pub normal: Console,
    pub xbox: Console,
    pub phase: Phase,
    pub offers: Vec<Offer>,
    pub clashes: Vec<Clash>,
    /// goes up when the question window asks for the app's page
    pub bring: u32,
    pub problems: Vec<String>,
    /// (when, what), the newest first
    pub done: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub enum Command {
    On(bool),
    All(bool),
    Pick(String, bool),
    OnClose(OnClose),
    /// these new saves may go to the others: (slot, save)
    Sync(Vec<(String, Hash)>),
    /// not now: (slot, save)
    Later(Vec<(String, Hash)>),
    /// what the person chose: (slot, save)
    Choose(Vec<(String, Hash)>),
    /// a console takes part, or not any more
    Console(Kind, bool),
    /// a PS5's address
    Address(Kind, String),
    /// the PSN account ID, for the normal PS5
    Account(String),
    /// whose saves on that PS5
    Player(Kind, Player),
    /// end what the console does now
    Stop(Kind),
    /// the button at a console's problem
    Fix(Kind, Fix),
    /// look again now
    Now,
    /// look for emulators again (the page was opened)
    Look,
}

pub struct AutoSync {
    tx: Option<mpsc::Sender<Command>>,
    view: Arc<Mutex<View>>,
    /// says at the end whether it should go on without a window
    thread: Option<std::thread::JoinHandle<bool>>,
    on_page: Arc<AtomicBool>,
    /// the app was closed completely: nothing goes on without its window
    quit: Arc<AtomicBool>,
}

fn memory_file() -> PathBuf {
    places::settings_base().join("gta6-ps5-to-victory").join("auto-sync.json")
}

/// Every open window of the app holds this file (shared); the watcher tries to have it alone.
fn window_file(file: &Path) -> Option<std::fs::File> {
    let path = file.with_extension("window");
    std::fs::create_dir_all(path.parent()?).ok()?;
    std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path).ok()
}

fn window_open(file: &Path) -> bool {
    window_file(file).is_some_and(|f| f.try_lock().is_err())
}

/// This program again, on its own.
fn start_self(arg: &str) {
    let Ok(me) = std::env::current_exe() else { return };
    let mut c = std::process::Command::new(me);
    c.arg(arg).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(d) = memory_file().parent() {
        c.current_dir(d); // so it doesn't hold on to the folder the app was started in
    }
    let _ = c.spawn();
}

/// Auto Sync without the app's window, until that is opened or it is turned off.
pub fn watch() {
    let file = memory_file();
    let mut w = Worker::new(file.clone(), time::places);
    (w.popups, w.just_closed) = (true, true);
    let (mut next, mut no_lock) = (Instant::now(), 0);
    while w.m.on && w.m.background && !window_open(&file) {
        if Instant::now() >= next || w.answered() {
            w.tick();
            next = Instant::now() + EVERY;
            no_lock = if w.view.phase == Phase::OtherWindow { no_lock + 1 } else { 0 };
            if no_lock > 2 {
                return; // another one does it
            }
            if w.view.bring > 0 {
                drop(w);
                return start_self(PAGE_ARG);
            }
        }
        std::thread::sleep(WINDOW_OPENED);
    }
}

impl AutoSync {
    /// `changed` is called when there is something new to show.
    pub fn start(changed: impl Fn() + Send + 'static) -> Self {
        let file = memory_file();
        let (tx, rx) = mpsc::channel();
        let view = Arc::new(Mutex::new(View { all: true, ..Default::default() }));
        let on_page = Arc::new(AtomicBool::new(false));
        let quit = Arc::new(AtomicBool::new(false));
        let (v, page, all_of_it) = (view.clone(), on_page.clone(), quit.clone());
        let thread = std::thread::spawn(move || {
            let window = window_file(&file);
            if let Some(w) = &window {
                let _ = w.lock_shared();
            }
            let mut w = Worker::new(file, time::places);
            w.popups = true;
            w.on_page = page;
            w.show(&v, &changed);
            let mut next = Instant::now();
            loop {
                let c = if w.m.on {
                    match rx.recv_timeout(if w.popup.is_some() || !w.links.is_empty() { WINDOW_OPENED } else { EVERY }) {
                        Ok(c) => Some(c),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                } else {
                    match rx.recv() {
                        Ok(c) => Some(c),
                        Err(_) => break,
                    }
                };
                let had = c.is_some();
                if let Some(c) = c {
                    w.command(c);
                    w.show(&v, &changed);
                }
                if had || w.answered() || Instant::now() >= next {
                    w.tick();
                    next = Instant::now() + EVERY - WINDOW_OPENED;
                    w.show(&v, &changed);
                } else if !w.links.is_empty() {
                    w.look_at_consoles();
                    w.show(&v, &changed);
                }
            }
            if all_of_it.load(Ordering::Relaxed) {
                // one without a window may still be on its way out, or busy with a save: it only stops while this
                // window counts as open
                let until = Instant::now() + Duration::from_secs(60);
                while w.m.on && !w.have_lock() && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(100));
                }
                return false;
            }
            w.m.on && w.m.background
        });
        AutoSync { tx: Some(tx), view, thread: Some(thread), on_page, quit }
    }
    pub fn view(&self) -> View {
        self.view.lock().map(|v| v.clone()).unwrap_or_default()
    }
    pub fn send(&self, c: Command) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(c);
        }
    }
    /// When the app closes now, nothing of it goes on. The settings stay: it goes on again after the next time.
    pub fn close_completely(&self) {
        self.quit.store(true, Ordering::Relaxed);
    }
    /// The person is looking at the Auto Sync page: the question is there, so it needs no window of its own.
    pub fn on_page(&self, yes: bool) {
        self.on_page.store(yes, Ordering::Relaxed);
    }
}

impl Drop for AutoSync {
    /// The app closes: a save that is being written is finished first.
    fn drop(&mut self) {
        self.tx = None;
        let go_on = self.thread.take().is_some_and(|t| t.join().unwrap_or(false));
        // the scripted test windows leave nothing running
        if go_on && (std::env::var_os("GTA6SAVE_TEST").is_none() || std::env::var_os("GTA6SAVE_TEST_WATCH").is_some()) {
            start_self(WATCH_ARG);
        }
    }
}

type Signature = Vec<(String, Vec<(String, String, Option<std::time::SystemTime>)>)>;

struct OnTheWay {
    key: String,
    saves: Vec<(String, Hash)>,
    /// what is said once they are there
    done: Vec<String>,
}

struct Worker {
    file: PathBuf,
    find: fn() -> Vec<Place>,
    m: Memory,
    /// held while Auto Sync is on, so only one window of the app does it
    lock: Option<std::fs::File>,
    places: Option<Vec<Place>>,
    looked: Option<Instant>,
    last: Signature,
    /// something is different from the last round
    dirty: bool,
    picks: Vec<(String, Hash)>,
    yes: Vec<(String, Hash)>,
    view: View,
    /// whether the question window may be used
    popups: bool,
    popup: Option<Popup>,
    answer: Option<Answer>,
    /// what the last question window was about, so the same isn't asked twice
    asked: Vec<(String, Hash)>,
    /// the app's window was just closed: what is different already doesn't open a question
    just_closed: bool,
    on_page: Arc<AtomicBool>,
    /// the program that was running, until its saves were looked at
    played: Option<String>,
    /// the consoles that take part
    links: Vec<Link>,
    /// the saves that are on their way to a console
    sending: BTreeMap<Kind, OnTheWay>,
    missing: BTreeMap<Kind, Vec<String>>,
}

impl Worker {
    fn new(file: PathBuf, find: fn() -> Vec<Place>) -> Self {
        let m = Memory::load(&file);
        let view = View { on: m.on, all: m.all, on_close: m.on_close(), ..Default::default() };
        Worker {
            file,
            find,
            m,
            lock: None,
            places: None,
            looked: None,
            last: Vec::new(),
            dirty: true,
            picks: Vec::new(),
            yes: Vec::new(),
            view,
            popups: false,
            popup: None,
            answer: None,
            asked: Vec::new(),
            just_closed: false,
            on_page: Arc::default(),
            played: None,
            links: Vec::new(),
            sending: BTreeMap::new(),
            missing: BTreeMap::new(),
        }
    }

    /// The question window has an answer.
    fn answered(&mut self) -> bool {
        if let Some(p) = self.popup.as_mut().filter(|p| !p.answered) {
            if let Ok(a) = p.rx.try_recv() {
                p.answered = true;
                self.answer = Some(a);
            }
        }
        self.answer.is_some()
    }

    fn take_answer(&mut self) {
        self.answered();
        let Some(a) = self.answer.take() else { return };
        let Some(p) = &self.popup else { return };
        match a {
            Answer::Sync => {
                self.yes.extend(p.offers.iter().cloned());
                self.dirty = true;
                return; // it stays open until it's told how it went
            }
            Answer::Later => self.not_now(p.offers.iter().chain(&p.clashes).cloned().collect()),
            Answer::Open => self.view.bring += 1,
            Answer::Gone => {}
        }
        self.popup = None;
    }

    fn not_now(&mut self, v: Vec<(String, Hash)>) {
        self.m.later.extend(v);
        if let Err(e) = self.m.save(&self.file) {
            self.view.problems = vec![format!("The settings couldn't be saved. {e}")];
        }
        for o in &mut self.view.offers {
            o.later = self.m.later.get(&o.slot) == Some(&o.hash);
        }
        if self.view.phase == Phase::Offering && self.view.offers.iter().all(|o| o.later) {
            self.view.phase = Phase::Later;
        }
    }

    /// Tells an answered question window how it went. False: a console still gets its saves.
    fn tell(&mut self) -> bool {
        let answered = self.popup.as_ref().is_some_and(|p| p.answered);
        if answered && !self.sending.is_empty() {
            return false;
        }
        if let Some(p) = self.popup.take_if(|p| p.answered) {
            let consoles = self.links.iter().filter_map(|l| if let State::Trouble(t) = l.state() { Some(t.short()) } else { None });
            let bad: Vec<String> = consoles.chain(self.view.problems.iter().cloned()).collect();
            if bad.is_empty() {
                p.tell(true, if self.links.is_empty() { "Done. Your emulators have the same saves." } else { "Done. The new save is in." });
            } else {
                p.tell(false, &bad.join("\n"));
            }
        }
        true
    }

    /// After a round: tells an answered question window how it went, or asks about what is new.
    fn ask_or_tell(&mut self) {
        if !self.tell() {
            return; // it stays open meanwhile
        }
        let (played, just_closed) = (self.played.take(), std::mem::take(&mut self.just_closed));
        let offers: Vec<&Offer> = self.view.offers.iter().filter(|o| !o.later).collect();
        let clashes: Vec<&Clash> = self.view.clashes.iter().filter(|c| self.m.later.get(&c.slot) != Some(&c.id())).collect();
        let Some(q) = question(&offers, &clashes, played.as_deref()) else {
            self.popup = None;
            return;
        };
        let o: Vec<_> = offers.iter().map(|o| (o.slot.clone(), o.hash.clone())).collect();
        let c: Vec<_> = if q.choose { clashes.iter().map(|c| (c.slot.clone(), c.id())).collect() } else { Vec::new() };
        let about: Vec<_> = o.iter().chain(&c).cloned().collect();
        let on_page = self.on_page.load(Ordering::Relaxed);
        if !self.popups || !self.m.background || (self.asked == about && !on_page) {
            return;
        }
        // seen before, and no game was closed since: closing the app's window is no reason to ask again
        let clashing: Vec<_> = clashes.iter().map(|c| (c.slot.clone(), c.saves())).collect();
        let offered: Vec<_> = offers.iter().map(|o| (o.slot.clone(), BTreeSet::from([o.hash.clone()]))).collect();
        let new = |v: &[(String, BTreeSet<Hash>)]| v.iter().any(|(slot, saves)| !self.m.was_shown(slot, saves));
        let ask = !on_page && (played.is_some() || self.popup.is_some() || new(&offered) || (!just_closed && new(&clashing)));
        let before = self.m.shown.clone();
        // a window about new saves says nothing about the different ones
        let seen = if on_page || just_closed || q.choose { clashing } else { Vec::new() };
        for (slot, saves) in seen.into_iter().chain(offered) {
            self.m.show(&slot, saves);
        }
        if self.m.shown != before {
            if let Err(e) = self.m.save(&self.file) {
                self.view.problems = vec![format!("The settings couldn't be saved. {e}")];
            }
        }
        if !ask {
            return;
        }
        self.popup = None; // an older question is over
        self.asked = about;
        self.popup = Popup::open(&q).map(|mut p| {
            (p.offers, p.clashes) = (o, c);
            p
        });
    }

    fn show(&self, v: &Arc<Mutex<View>>, changed: &impl Fn()) {
        if let Ok(mut v) = v.lock() {
            if *v != self.view {
                *v = self.view.clone();
                drop(v);
                changed();
            }
        }
    }

    /// True when this window may do it. The memory is read again when the lock was just taken: another window may
    /// have changed it.
    fn have_lock(&mut self) -> bool {
        if self.lock.is_some() {
            return true;
        }
        let path = self.file.with_extension("lock");
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path);
        match f.map(|f| (f.try_lock().is_ok(), f)) {
            Ok((true, f)) => {
                self.lock = Some(f);
                self.m = Memory::load(&self.file);
                self.keep_suspect();
                true
            }
            _ => false,
        }
    }

    /// Starts and stops the consoles' threads, as the memory says.
    fn keep_consoles(&mut self) {
        let mine = self.m.on && self.lock.is_some();
        let (ps5, normal, xbox) = (mine && self.m.ps5_on, mine && self.m.normal_on, mine && self.m.xbox_on);
        self.links.retain(|l| match l.kind {
            Kind::Ps5 => ps5,
            Kind::NormalPs5 => normal,
            Kind::Xbox => xbox,
        });
        let has = |v: &[Link], k: Kind| v.iter().any(|l| l.kind == k);
        if ps5 && !has(&self.links, Kind::Ps5) {
            self.links.push(Link::ps5(self.m.ps5.clone()));
        }
        if normal && !has(&self.links, Kind::NormalPs5) {
            self.links.push(Link::normal_ps5(self.m.normal.clone()));
        }
        if xbox && !has(&self.links, Kind::Xbox) {
            self.links.push(Link::xbox());
        }
        let on: BTreeSet<Kind> = self.links.iter().map(|l| l.kind).collect();
        self.sending.retain(|k, _| on.contains(k));
        self.missing.retain(|k, _| on.contains(k));
    }

    /// What the consoles are doing, for the page. Notes the saves that arrived.
    fn look_at_consoles(&mut self) {
        for l in &self.links {
            let Some(r) = l.take_sent() else { continue };
            self.dirty = true;
            let (Some(sent), true) = (self.sending.remove(&l.kind), r.is_ok()) else { continue };
            for (slot, hash) in &sent.saves {
                self.m.saw(&sent.key, slot, hash);
            }
            if let Err(e) = self.m.save(&self.file) {
                self.view.problems = vec![format!("The settings couldn't be saved. {e}")];
            }
            let at = chrono::Local::now().format("%H:%M").to_string();
            self.view.done.splice(0..0, sent.done.into_iter().map(|d| (at.clone(), d)));
            self.view.done.truncate(LINES);
        }
        for l in &self.links {
            // they pressed the button for it: that is the yes
            if let Some(s) = l.take_pressed() {
                self.yes.extend(s.saves.iter().map(|(slot, b)| (slot.clone(), hash_of(b))));
                self.dirty = true;
            }
        }
        let today = chrono::Local::now().date_naive();
        let show = |k: Kind, on: bool| {
            let mut c = Console { on, missing: self.missing.get(&k).cloned().unwrap_or_default(), ..Default::default() };
            if let Some(l) = self.links.iter().find(|l| l.kind == k) {
                c.state = l.state();
                c.garlic = l.garlic();
                if let Some((s, at)) = l.last() {
                    (c.who, c.saves, c.read) = (s.who.clone(), s.saves.len(), at.format(if at.date_naive() == today { "%H:%M" } else { "%H:%M on %-d %b" }).to_string());
                }
            }
            c
        };
        self.view.ps5 = Console { address: self.m.ps5.address.clone(), ..show(Kind::Ps5, self.m.ps5_on) };
        self.view.normal = Console { address: self.m.normal.address.clone(), account: self.m.normal.account.clone(), ..show(Kind::NormalPs5, self.m.normal_on) };
        self.view.xbox = show(Kind::Xbox, self.m.xbox_on);
    }

    fn look_for_places(&mut self) {
        self.places = Some((self.find)());
        self.looked = Some(Instant::now());
        self.keep_suspect();
    }

    /// Suspect 3.0.0 renames its folder: what is known about the old one goes along.
    fn keep_suspect(&mut self) {
        for k in self.places.iter().flatten().filter(|p| p.emus.contains(&victory::Emu::Suspect)).map(key) {
            if let Some(old) = before_suspect_3(&k).filter(|old| !Path::new(old).exists()) {
                self.m.renamed(&old, &k);
            }
        }
    }

    fn command(&mut self, c: Command) {
        if let Command::Look = c {
            self.look_for_places();
            return self.fill();
        }
        // the program without a window stops a moment after this window opened
        let until = Instant::now() + Duration::from_secs(3);
        while !self.have_lock() {
            if Instant::now() > until {
                self.view.phase = Phase::OtherWindow;
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // a question that is open stays there until the next look, so the page doesn't jump under the pressed switch
        let stays = matches!(c, Command::Console(..) | Command::Address(..) | Command::Account(_) | Command::Player(..) | Command::Stop(_) | Command::Fix(..) | Command::OnClose(_))
            && matches!(self.view.phase, Phase::Asking | Phase::Offering);
        match c {
            Command::Later(v) => {
                self.popup = None;
                self.not_now(v);
                return self.fill();
            }
            Command::OnClose(c) => self.m.set_on_close(c),
            Command::Sync(v) => self.yes.extend(v),
            Command::On(on) => {
                self.m.on = on;
                self.view.problems.clear();
            }
            Command::All(all) => self.m.all = all,
            Command::Pick(k, true) => drop(self.m.picked.insert(k)),
            Command::Pick(k, false) => drop(self.m.picked.remove(&k)),
            Command::Choose(p) => self.picks.extend(p),
            Command::Now => {
                self.looked = None;
                self.links.iter().for_each(|l| l.tell(Job::Look));
            }
            Command::Console(Kind::Ps5, on) => self.m.ps5_on = on,
            Command::Console(Kind::NormalPs5, on) => self.m.normal_on = on,
            Command::Console(Kind::Xbox, on) => self.m.xbox_on = on,
            Command::Address(k, a) => {
                let mine = if k == Kind::NormalPs5 { &mut self.m.normal.address } else { &mut self.m.ps5.address };
                if a.trim() != *mine {
                    *mine = a.trim().to_string();
                    self.links.retain(|l| l.kind != k); // a new one with the new address
                    self.sending.remove(&k);
                }
            }
            Command::Account(a) => {
                if a.trim() != self.m.normal.account {
                    self.m.normal.account = a.trim().to_string();
                    self.m.normal.player = None;
                    self.links.retain(|l| l.kind != Kind::NormalPs5);
                }
            }
            Command::Stop(k) => self.links.iter().filter(|l| l.kind == k).for_each(Link::cancel),
            Command::Player(k, p) => {
                let who = Some((p.uid.clone(), p.title.clone()));
                if k == Kind::NormalPs5 {
                    self.m.normal.player = who;
                } else {
                    self.m.ps5.player = who;
                }
                self.links.iter().filter(|l| l.kind == k).for_each(|l| l.tell(Job::Player(p.clone())));
            }
            Command::Fix(k, f) => {
                self.links.iter().filter(|l| l.kind == k).for_each(|l| l.tell(Job::Fix(f)));
            }
            Command::Look => {}
        }
        self.dirty = true;
        self.popup = None;
        self.asked.clear();
        self.played = None;
        if !stays {
            self.view.clashes.clear();
            self.view.offers.clear();
            self.view.phase = Phase::Looking;
        }
        if let Err(e) = self.m.save(&self.file) {
            self.view.problems = vec![format!("The settings couldn't be saved. {e}")];
        }
        if !self.m.on {
            self.lock = None;
            self.picks.clear();
            self.yes.clear();
        }
        self.fill();
    }

    fn fill(&mut self) {
        self.view.on = self.m.on;
        self.view.all = self.m.all;
        self.view.on_close = self.m.on_close();
        if !self.m.on && self.view.phase != Phase::OtherWindow {
            self.view.phase = Phase::Off;
        }
        self.view.places = self.places.as_ref().map(|v| {
            v.iter()
                .map(|p| {
                    let k = key(p);
                    Shown { synced: self.m.wants(&k), label: p.label(), folder: p.folder.clone(), key: k }
                })
                .collect()
        });
        self.keep_consoles();
        self.look_at_consoles();
    }

    fn tick(&mut self) {
        if !self.m.on {
            return self.fill();
        }
        if !self.have_lock() {
            self.view.phase = Phase::OtherWindow;
            return;
        }
        if self.looked.is_none_or(|t| t.elapsed() > LOOK_FOR_NEW) {
            self.look_for_places();
        }
        self.fill();
        self.take_answer();
        let places: Vec<Place> = self.places.iter().flatten().filter(|p| self.m.wants(&key(p))).cloned().collect();
        let mut spots: Vec<Spot> = places.iter().cloned().map(Spot::Pc).collect();
        let mut sig: Signature = places.iter().map(|p| (key(p), signature(&p.folder))).collect();
        for l in &self.links {
            if let Some((snap, round)) = l.ready() {
                sig.push((snap.key.clone(), vec![(round.to_string(), String::new(), None)]));
                spots.push(Spot::Console(l.kind, snap));
            }
        }
        // a question that waits for a console to get its save stays on screen
        if spots.len() < 2 && self.sending.is_empty() {
            let some = places.len() + self.links.len() >= 2;
            self.view.phase = if some { Phase::NeedConsole } else { Phase::NeedTwo };
            self.tell();
            self.popup = None;
            self.view.offers.clear();
            self.view.clashes.clear();
            self.last.clear();
            self.dirty = true;
            return;
        }
        if sig != self.last {
            // looked at again next time, so an emulator that is still writing can finish
            self.last = sig;
            self.dirty = true;
            // what is on screen stays meanwhile: its own copying comes by here too, and a question must not blink
            if !matches!(self.view.phase, Phase::Asking | Phase::Offering | Phase::Later | Phase::InSync) {
                self.view.phase = Phase::Looking;
            }
            return;
        }
        if !self.dirty {
            return;
        }
        match running(&exes(&places)) {
            Ok(None) => {}
            Ok(Some(exe)) => {
                // playing again: what was asked is asked once more after this
                if let Some(p) = self.popup.take_if(|p| p.answered) {
                    p.tell(false, &format!("{exe} was started. I'll ask again when it's closed."));
                    self.yes.clear();
                }
                self.popup = None;
                self.asked.clear();
                self.played = Some(exe.clone());
                return self.view.phase = Phase::Waiting(exe);
            }
            Err(e) => {
                self.view.problems = vec![e.to_string()];
                return self.view.phase = Phase::Problem;
            }
        }
        self.dirty = false;
        let (picks, yes) = (std::mem::take(&mut self.picks), std::mem::take(&mut self.yes));
        match round(&spots, &mut self.m, &picks, &yes, &self.file) {
            Ok(r) => {
                for s in r.sends {
                    if let Some(l) = self.links.iter().find(|l| l.kind == s.kind) {
                        let saves = s.saves.iter().map(|(slot, b)| (slot.clone(), hash_of(b))).collect();
                        self.sending.insert(s.kind, OnTheWay { key: s.expect.key.clone(), saves, done: s.done });
                        l.send(s.saves, s.expect);
                    }
                }
                self.missing.extend(r.missing);
                let at = chrono::Local::now().format("%H:%M").to_string();
                self.view.done.splice(0..0, r.done.into_iter().map(|d| (at.clone(), d)));
                self.view.done.truncate(LINES);
                self.view.phase = match (r.clashes.is_empty(), r.problems.is_empty()) {
                    (false, _) => Phase::Asking,
                    _ if r.offers.iter().any(|o| !o.later) => Phase::Offering,
                    (_, false) => Phase::Problem,
                    _ if !r.offers.is_empty() => Phase::Later,
                    _ => Phase::InSync,
                };
                self.view.offers = r.offers;
                self.view.clashes = r.clashes;
                self.view.problems = r.problems;
            }
            Err(e) => {
                self.view.problems = vec![e.to_string()];
                self.view.phase = Phase::Problem;
            }
        }
        self.ask_or_tell();
        self.look_at_consoles();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(key: &str, slots: &[(&str, &str)]) -> Now {
        Now { key: key.into(), fixed: false, gives: false, slots: slots.iter().map(|(s, h)| (s.to_string(), h.to_string())).collect(), broken: BTreeSet::new() }
    }

    /// Does what `plan` says, on the hashes. Returns the slots that have to be asked about.
    fn go(n: &mut [Now], m: &mut Memory) -> Vec<String> {
        let mut asked = Vec::new();
        for s in plan(n, m) {
            match s {
                Step::Ask { slot, .. } => asked.push(slot),
                Step::Same { slot, hash } => settle(m, n, &slot, &hash),
                Step::Copy { slot, hash, to, .. } => {
                    settle(m, n, &slot, &hash);
                    for t in to {
                        n[t].slots.insert(slot.clone(), hash.clone());
                        m.saw(&n[t].key, &slot, &hash);
                    }
                }
            }
        }
        asked
    }
    fn set(n: &mut Now, slot: &str, h: &str) {
        n.slots.insert(slot.into(), h.into());
    }

    #[test]
    fn the_one_that_was_played_wins() {
        let (mut m, mut n) = (Memory::default(), [now("a", &[("0", "x"), ("1", "p")]), now("b", &[("0", "x")]), now("c", &[])]);
        assert!(go(&mut n, &mut m).is_empty());
        assert!(n.iter().all(|n| n.slots["0"] == "x" && n.slots["1"] == "p"));
        set(&mut n[1], "0", "y");
        assert!(go(&mut n, &mut m).is_empty());
        assert!(n.iter().all(|n| n.slots["0"] == "y"));
        // and back to an older save (the Time Machine) counts as a change too
        set(&mut n[2], "0", "x");
        assert!(go(&mut n, &mut m).is_empty());
        assert!(n.iter().all(|n| n.slots["0"] == "x"));
        assert!(plan(&n, &m).iter().all(|s| matches!(s, Step::Same { .. })));
    }

    #[test]
    fn a_console_gets_saves_only_where_it_has_one() {
        let mut ps5 = now("ps5", &[("0", "x")]);
        ps5.fixed = true;
        let (mut m, mut n) = (Memory::default(), [now("a", &[("0", "x"), ("4", "p")]), ps5]);
        assert!(go(&mut n, &mut m).is_empty());
        assert!(!n[1].slots.contains_key("4"));
        set(&mut n[0], "0", "y");
        set(&mut n[0], "4", "q");
        assert!(go(&mut n, &mut m).is_empty());
        assert_eq!((n[1].slots["0"].as_str(), n[1].slots.len()), ("y", 1));
        // the person makes a save in that slot on the console: it has to be asked which one stays
        set(&mut n[1], "4", "fresh");
        assert_eq!(go(&mut n, &mut m), ["4"]);
        assert!(n[0].slots["4"] == "q" && n[1].slots["4"] == "fresh");
        chosen(&mut m, &n, "4", "q");
        assert!(go(&mut n, &mut m).is_empty());
        assert_eq!(n[1].slots["4"], "q");
        // played on the console while the PC was off
        set(&mut n[1], "4", "r");
        assert!(go(&mut n, &mut m).is_empty());
        assert_eq!(n[0].slots["4"], "r");
    }

    #[test]
    fn a_ps5_that_only_gives() {
        let mut ps5 = now("ps5n", &[("0", "x")]);
        (ps5.fixed, ps5.gives) = (true, true);
        let (mut m, mut n) = (Memory::default(), [now("a", &[]), ps5]);
        // its save goes to the PC
        assert!(go(&mut n, &mut m).is_empty());
        assert_eq!(n[0].slots["0"], "x");
        // played on the PC: nothing goes to the PS5, and its old save never comes back
        set(&mut n[0], "0", "y");
        assert!(go(&mut n, &mut m).is_empty());
        assert_eq!((n[0].slots["0"].as_str(), n[1].slots["0"].as_str()), ("y", "x"));
        assert!(go(&mut n, &mut m).is_empty() && n[0].slots["0"] == "y");
        // now the PS5 has a new one too: nobody can say which one counts
        set(&mut n[1], "0", "z");
        assert_eq!(go(&mut n, &mut m), ["0"]);
        chosen(&mut m, &n, "0", "z");
        assert!(go(&mut n, &mut m).is_empty());
        assert_eq!(n[0].slots["0"], "z");
        // played on the PS5 only
        set(&mut n[1], "0", "w");
        assert!(go(&mut n, &mut m).is_empty());
        assert_eq!(n[0].slots["0"], "w");
    }

    #[test]
    fn different_saves_are_never_replaced_unasked() {
        // different from the start
        let (mut m, mut n) = (Memory::default(), [now("a", &[("0", "x"), ("1", "p")]), now("b", &[("0", "y")])]);
        assert_eq!(go(&mut n, &mut m), ["0"]);
        assert!(n[0].slots["0"] == "x" && n[1].slots["0"] == "y" && n[1].slots["1"] == "p");
        assert_eq!(go(&mut n, &mut m), ["0"], "it keeps asking");
        chosen(&mut m, &n, "0", "y");
        assert!(go(&mut n, &mut m).is_empty());
        assert!(n[0].slots["0"] == "y" && n[1].slots["0"] == "y");
        // both played on
        set(&mut n[0], "0", "a1");
        set(&mut n[1], "0", "b1");
        assert_eq!(go(&mut n, &mut m), ["0"]);
        // both have the same new save: fine
        set(&mut n[1], "0", "a1");
        assert!(go(&mut n, &mut m).is_empty());
    }

    #[test]
    fn a_new_emulator_with_its_own_save_is_asked_about() {
        let (mut m, mut n) = (Memory::default(), vec![now("a", &[("0", "x")]), now("b", &[("0", "x")])]);
        go(&mut n, &mut m);
        n.push(now("c", &[("0", "z"), ("7", "q")]));
        assert_eq!(go(&mut n, &mut m), ["0"]);
        assert!(n[2].slots["0"] == "z" && n[0].slots["0"] == "x" && n[0].slots["7"] == "q");
        // while that is open, the others stay in sync with nobody overwritten
        chosen(&mut m, &n, "0", "x");
        assert!(go(&mut n, &mut m).is_empty());
        assert_eq!(n[2].slots["0"], "x");
    }

    #[test]
    fn one_that_missed_a_sync_and_was_played_on_is_asked_about() {
        let (mut m, mut n) = (Memory::default(), [now("a", &[("0", "x")]), now("b", &[("0", "x")])]);
        go(&mut n, &mut m);
        // a moved on to y; b couldn't be written, and was played on from x
        set(&mut n[0], "0", "y");
        settle(&mut m, &n, "0", "y");
        assert_eq!(plan(&n, &m), [Step::Copy { slot: "0".into(), hash: "y".into(), from: 0, to: vec![1] }], "still to do");
        set(&mut n[1], "0", "w");
        assert_eq!(go(&mut n, &mut m), ["0"]);
        assert!(n[0].slots["0"] == "y" && n[1].slots["0"] == "w");
    }

    #[test]
    fn a_new_emulator_never_wins_over_one_that_missed_a_sync() {
        let (mut m, mut n) = (Memory::default(), vec![now("a", &[("0", "x")]), now("b", &[("0", "x")])]);
        go(&mut n, &mut m);
        set(&mut n[0], "0", "y");
        settle(&mut m, &n, "0", "y");
        n.remove(0); // a is left out before b got y
        assert!(plan(&n, &m).is_empty());
        n.push(now("c", &[("0", "z")]));
        assert_eq!(go(&mut n, &mut m), ["0"]);
        assert!(n[0].slots["0"] == "x" && n[1].slots["0"] == "z");
    }

    /// The whole thing on COPIES of real saves: LOCALAPPDATA and APPDATA are folders made for this test, with saves
    /// in at least two emulators. Prints what it did.
    #[test]
    #[ignore = "needs GTA6SAVE_SYNC_TEST=1 and an AppData made for this test"]
    fn real_saves_are_synced() {
        assert_eq!(std::env::var("GTA6SAVE_SYNC_TEST").as_deref(), Ok("1"));
        let file = places::settings_base().join("gta6-ps5-to-victory").join("auto-sync.json");
        let rounds = |w: &mut Worker| {
            for _ in 0..4 {
                w.tick();
            }
        };
        let first = !file.exists();
        let mut w = Worker::new(file.clone(), time::places);
        rounds(&mut w);
        assert!(!first || w.view.phase == Phase::Off && w.view.done.is_empty(), "off until it is turned on");
        w.command(Command::On(true));
        rounds(&mut w);
        println!("PHASE {:?}", w.view.phase);
        if w.view.phase == Phase::Asking {
            w.last.clear(); // as if a folder just changed
            w.tick();
            assert!(w.view.phase == Phase::Asking && !w.view.clashes.is_empty(), "the question stays on screen");
            w.tick();
        }
        println!("CLASHES {}", w.view.clashes.iter().map(|c| format!("{}:{}", c.slot, c.choices.len())).collect::<Vec<_>>().join(" "));
        // a second window may not do it too
        let mut second = Worker::new(file, time::places);
        rounds(&mut second);
        assert_eq!(second.view.phase, Phase::OtherWindow);
        if let Ok(who) = std::env::var("GTA6SAVE_SYNC_CHOOSE") {
            let picks = w.view.clashes.iter().filter_map(|c| Some((c.slot.clone(), c.choices.iter().find(|x| x.who.contains(&who))?.hash.clone()))).collect();
            w.command(Command::Choose(picks));
            rounds(&mut w);
            println!("PHASE {:?}", w.view.phase);
        }
        for (_, d) in &w.view.done {
            println!("DONE {d}");
        }
        for p in &w.view.problems {
            println!("PROBLEM {p}");
        }
    }

    /// Runs until "quit", with stand-ins for the consoles: prints what the page would show whenever that changes, and
    /// takes the page's buttons as lines from the file GTA6SAVE_SYNC_COMMANDS. The script that uses it checks the rest.
    #[test]
    #[ignore = "needs GTA6SAVE_SYNC_TEST=3, an AppData made for this test, and a script"]
    fn consoles_by_script() {
        assert_eq!(std::env::var("GTA6SAVE_SYNC_TEST").as_deref(), Ok("3"));
        let commands = PathBuf::from(std::env::var_os("GTA6SAVE_SYNC_COMMANDS").unwrap());
        let mut w = Worker::new(memory_file(), time::places);
        let (mut last, mut read, mut next) = (String::new(), 0, Instant::now());
        loop {
            let text = std::fs::read_to_string(&commands).unwrap_or_default();
            for l in text.lines().skip(read) {
                read += 1;
                let (a, b) = l.split_once(' ').unwrap_or((l, ""));
                let kind = if b == "xbox" { Kind::Xbox } else if b == "normal" { Kind::NormalPs5 } else { Kind::Ps5 };
                let button = |c: &Console| if let State::Trouble(t) = &c.state { t.fix } else { Fix::TryAgain };
                w.command(match a {
                    "quit" => return,
                    "address" => Command::Address(Kind::Ps5, b.into()),
                    "address-normal" => Command::Address(Kind::NormalPs5, b.into()),
                    "account" => Command::Account(b.into()),
                    "connect" => Command::Fix(Kind::NormalPs5, Fix::Connect),
                    "press" => Command::Fix(Kind::NormalPs5, Fix::Sync),
                    "stop" => Command::Stop(Kind::NormalPs5),
                    "player-normal" => match &w.view.normal.state {
                        State::Pick(v) => Command::Player(Kind::NormalPs5, v[b.parse::<usize>().unwrap()].clone()),
                        s => panic!("nobody to pick: {s:?}"),
                    },
                    "fix" => Command::Fix(kind, button(if kind == Kind::Xbox { &w.view.xbox } else if kind == Kind::NormalPs5 { &w.view.normal } else { &w.view.ps5 })),
                    "player" => match &w.view.ps5.state {
                        State::Pick(v) => Command::Player(Kind::Ps5, v[b.parse::<usize>().unwrap()].clone()),
                        s => panic!("nobody to pick: {s:?}"),
                    },
                    // for every slot the save that `b` has
                    "choose" => Command::Choose(w.view.clashes.iter().filter_map(|c| Some((c.slot.clone(), c.choices.iter().find(|x| x.who.contains(b))?.hash.clone()))).collect()),
                    "sync" => Command::Sync(w.view.offers.iter().map(|o| (o.slot.clone(), o.hash.clone())).collect()),
                    "later" => Command::Later(w.view.offers.iter().map(|o| (o.slot.clone(), o.hash.clone())).collect()),
                    "off" => Command::Console(kind, false),
                    "on" => Command::Console(kind, true),
                    _ => panic!("{l}"),
                });
                next = Instant::now();
            }
            if Instant::now() >= next {
                w.tick();
                next = Instant::now() + Duration::from_millis(1500);
            }
            w.look_at_consoles();
            let side = |c: &Console| match &c.state {
                State::Trouble(t) => format!("TROUBLE [{}] {:?} {:?} {}", t.title, t.fix, t.steps, t.detail),
                s => format!("{s:?} {} {} missing {:?}", c.who, c.saves, c.missing),
            };
            let v = &w.view;
            let now = format!(
                "{:?} clashes {} offers {:?} problems {:?} done {:?}{}{}{}",
                v.phase,
                v.clashes.len(),
                v.offers.iter().map(|o| format!("{} {}>{} later {}", o.slot, o.from, o.to.join("+"), o.later)).collect::<Vec<_>>(),
                v.problems,
                v.done.iter().map(|d| &d.1).collect::<Vec<_>>(),
                if v.ps5.on { format!("\n    PS5 {}", side(&v.ps5)) } else { String::new() },
                if v.normal.on { format!("\n    NORMAL {} {:?}", side(&v.normal), v.normal.garlic) } else { String::new() },
                if v.xbox.on { format!("\n    XBOX {}", side(&v.xbox)) } else { String::new() },
            );
            if now != last {
                println!("VIEW {now}");
                last = now;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// One emulator was played and closed, on COPIES of real saves like the test above: nothing is written before the
    /// answer, "Not now" is remembered, and "Sync" writes.
    #[test]
    #[ignore = "needs GTA6SAVE_SYNC_TEST=2 and an AppData made for this test"]
    fn it_asks_before_it_writes() {
        assert_eq!(std::env::var("GTA6SAVE_SYNC_TEST").as_deref(), Ok("2"));
        let file = memory_file();
        let ticks = |w: &mut Worker| (0..4).for_each(|_| w.tick());
        let mut w = Worker::new(file.clone(), time::places);
        w.command(Command::OnClose(OnClose::Ask));
        w.command(Command::On(true));
        ticks(&mut w);
        assert_eq!(w.view.phase, Phase::Offering);
        assert!(w.view.done.is_empty());
        let o: Vec<_> = w.view.offers.iter().map(|o| (o.slot.clone(), o.hash.clone())).collect();
        println!("OFFERS {}", w.view.offers.iter().map(|o| format!("{} {}>{}", o.slot, o.from, o.to.join("+"))).collect::<Vec<_>>().join(" | "));
        w.command(Command::Later(o.clone()));
        ticks(&mut w);
        assert_eq!(w.view.phase, Phase::Later);
        drop(w);
        let mut w = Worker::new(file, time::places);
        ticks(&mut w);
        assert!(w.view.phase == Phase::Later && w.view.done.is_empty(), "remembered after a restart");
        w.command(Command::Sync(o));
        ticks(&mut w);
        assert_eq!((w.view.phase.clone(), w.view.offers.len()), (Phase::InSync, 0));
        w.view.done.iter().for_each(|(_, d)| println!("DONE {d}"));
    }

    #[test]
    fn the_autosave_is_never_called_slot_16() {
        assert_eq!((slot_name("SARC0015", ""), slot_name("SARC0000", ""), slot_name("SARC0002", "(Autosave) x")), ("Autosave".into(), "Slot 1".into(), "Autosave".into()));
    }

    #[test]
    fn the_question_names_what_was_closed() {
        let o = |slot: &str, from: &str, exe: &'static str, title: &str| Offer {
            slot: slot.into(),
            hash: "h".into(),
            from: from.into(),
            to: vec!["Victory".into(), "Mandy".into()],
            about: About { title: title.into(), percent: Some(34.4), timestamp: 0 },
            later: false,
            exes: BTreeSet::from([exe]),
        };
        let (a, b) = (o("SARC0002", "VODKA", "vodka.exe", "Island Dreams"), o("SARC0015", "VODKA", "vodka.exe", "(Autosave) Island Dreams"));
        let q = question(&[&a, &b], &[], Some("VODKA.exe")).unwrap();
        assert_eq!((q.title.as_str(), q.text.as_str()), ("You closed VODKA", "Put these saves into Victory and Mandy too?"));
        assert_eq!(q.saves, [("Island Dreams".to_string(), "Slot 3  ·  34%".to_string()), ("(Autosave) Island Dreams".into(), "Autosave  ·  34%".into())]);
        assert_eq!(Question::from_line(&q.to_line()), Some(q));
        assert_eq!(question(&[&a], &[], Some("other.exe")).unwrap().title, "New save in VODKA");
        assert_eq!(question(&[&a], &[], None).unwrap().title, "New save in VODKA");
        assert_eq!(question(&[], &[], Some("vodka.exe")), None);
    }

    #[test]
    fn deleted_and_unreadable_saves_are_left_alone() {
        let (mut m, mut n) = (Memory::default(), [now("a", &[("0", "x")]), now("b", &[("0", "x")])]);
        go(&mut n, &mut m);
        n[1].slots.remove("0");
        assert!(go(&mut n, &mut m).is_empty());
        assert!(n[0].slots["0"] == "x" && !n[1].slots.contains_key("0"));
        // a newer save goes everywhere again
        set(&mut n[0], "0", "y");
        go(&mut n, &mut m);
        assert_eq!(n[1].slots["0"], "y");
        set(&mut n[0], "0", "z");
        n[1].slots.remove("0");
        n[1].broken.insert("0".into());
        assert!(plan(&n, &m).is_empty());
    }

    #[test]
    fn the_memory_survives_a_restart_and_a_broken_file() {
        let mut m = Memory { on: true, all: false, ps5_on: true, xbox_on: true, ..Default::default() };
        m.ps5 = Ps5 { address: "192.168.1.20".into(), player: Some(("1a".into(), "PPSA01547".into())) };
        m.normal_on = true;
        m.normal = normal_ps5::Set { address: String::new(), account: "0123456789abcdef".into(), player: Some(("1a".into(), "PPSA38500".into())) };
        m.allowed.insert("0".into(), ("x".into(), BTreeSet::from(["b".to_string()])));
        m.picked.insert("a".into());
        settle(&mut m, &[now("a", &[("0", "x")])], "0", "x");
        assert_eq!(Memory::from_json(&serde_json::from_str(&m.to_json().to_string()).unwrap()), m);
        let empty = Memory::from_json(&Value::Null);
        assert!(!empty.on && empty.all && empty.on_close() == OnClose::Off && empty.agreed.is_empty());
    }

    #[test]
    fn suspects_renamed_folder_keeps_its_place() {
        let path = |name: &str| ["", "local", name, "data", "7952987a", "saves", "u", "s"].join(std::path::MAIN_SEPARATOR_STR);
        let (new, old) = if cfg!(windows) { (path("suspect"), path("victorysuspect")) } else { (path("Suspect"), path("VIctorySuspect")) };
        assert_eq!(before_suspect_3(&new), Some(old.clone()));
        assert_eq!(before_suspect_3(&old), None);
        assert_eq!(before_suspect_3(&path("coroq")), None);
        let mut m = Memory { all: false, ..Default::default() };
        m.picked.insert(old.clone());
        m.allowed.insert("0".into(), ("x".into(), BTreeSet::from([old.clone()])));
        settle(&mut m, &[now(&old, &[("0", "x")]), now("b", &[("0", "x")])], "0", "x");
        m.renamed(&old, &new);
        assert!(m.wants(&new) && !m.wants(&old) && !m.seen.contains_key(&old));
        // played on in Suspect after the rename: it goes to the other one without a question
        let n = [now(&new, &[("0", "y")]), now("b", &[("0", "x")])];
        assert_eq!(plan(&n, &m), [Step::Copy { slot: "0".into(), hash: "y".into(), from: 0, to: vec![1] }]);
        let same = m.clone();
        m.renamed(&old, &new);
        assert_eq!(m, same);
    }

    #[test]
    fn a_question_that_was_seen_is_nothing_new() {
        let set = |v: &[&str]| -> BTreeSet<Hash> { v.iter().map(|h| h.to_string()).collect() };
        let mut m = Memory::default();
        assert!(!m.was_shown("a", &set(&["1", "2"])));
        m.show("a", set(&["1", "2", "3"]));
        m = Memory::from_json(&m.to_json()); // the part without a window reads it from the file
        assert!(m.was_shown("a", &set(&["1", "2", "3"])));
        assert!(m.was_shown("a", &set(&["1", "2"]))); // the console isn't there yet
        assert!(!m.was_shown("a", &set(&["1", "4"])) && !m.was_shown("b", &set(&["1"])));
        m.show("a", set(&["1", "2"])); // keeps what the console had
        assert!(m.was_shown("a", &set(&["1", "2", "3"])));
        m.show("a", set(&["1", "4"]));
        assert!(m.was_shown("a", &set(&["4", "1"])) && !m.was_shown("a", &set(&["2"])));
    }

    #[test]
    fn running_programs_are_found() {
        let me = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_string();
        assert!(running(&BTreeSet::from([me.as_str()])).unwrap().is_some());
        assert!(running(&BTreeSet::from(["not-a-real-program-gta6.exe"])).unwrap().is_none());
    }
}
