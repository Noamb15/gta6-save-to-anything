//! The consoles in Auto Sync: a jailbroken PS5 (through Garlic SaveMgr, garlic.rs), a normal PS5 that only gives its
//! saves (normal_ps5.rs), and an Xbox (through its cloud saves, xbox.rs). Each one that is turned on has a thread of its own, so a console that is off or slow never holds
//! up the PC emulators.
//!
//! A thread reads the console's saves when they changed and hands them over as one `Snap`, in the form the PC
//! emulators use. auto_sync.rs decides from those what goes where. A send reads the console once more first and stops
//! when its saves are not the ones that decision was made from; it keeps a backup, and reads everything back.

use crate::garlic::{self, Folder, Garlic, Player};
use crate::victory_to_ps5::{self as to_ps5, AUTOSAVE};
use crate::{files, garlic_saves, normal_ps5, places, ps5_to_victory, xbox, Error};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

// (the tests don't wait as long)

/// How often the PS5 is asked which game runs.
const LOOK_PS5: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 8 });
/// How often the Xbox cloud's list of saves is looked at.
const LOOK_XBOX: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 60 });
/// After something went wrong.
const AGAIN: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 20 });
const SIGN_IN_AGAIN: Duration = Duration::from_secs(300);
/// The Xbox still plays: its new saves come once the game was quit.
const IN_USE_AGAIN: Duration = Duration::from_secs(if cfg!(test) { 4 } else { 120 });
/// A game that was just closed still writes its save.
const SETTLE: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 15 });
/// How many backups of Auto Sync's own are kept for each console.
const BACKUPS: usize = 10;
/// After this many failed sends in a row, only "Try again" sends once more.
const GIVE_UP: u32 = 2;

pub type Saves = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Ps5,
    /// not jailbroken: its saves come here, and nothing goes to it
    NormalPs5,
    Xbox,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Ps5 | Kind::NormalPs5 => "PS5",
            Kind::Xbox => "Xbox",
        }
    }
    /// In a sentence, where an emulator has its name.
    pub fn yours(self) -> &'static str {
        match self {
            Kind::Ps5 | Kind::NormalPs5 => "your PS5",
            Kind::Xbox => "your Xbox",
        }
    }
    /// It gives its saves and never gets any.
    pub fn only_gives(self) -> bool {
        self == Kind::NormalPs5
    }
}

/// The button that helps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    TryAgain,
    /// the address field is what has to change
    Address,
    TurnOnWatcher,
    SignIn,
    /// approve the app on garlicsaves.com
    Connect,
    Disconnect,
    /// copy the normal PS5's saves now
    Sync,
}

/// What went wrong, in plain words, and what to do about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub title: String,
    pub steps: Vec<String>,
    /// what Garlic, Microsoft or the PC said, for a report
    pub detail: String,
    pub fix: Fix,
}

impl Trouble {
    fn new(title: impl Into<String>, steps: &[&str], fix: Fix) -> Self {
        Trouble { title: title.into(), steps: steps.iter().map(|s| s.to_string()).collect(), detail: String::new(), fix }
    }
    /// Something on this PC.
    pub fn pc(e: Error) -> Self {
        let mut t = Self::new("This PC couldn't save a file it needs", &["Check that this PC has free space.", "Check that your antivirus doesn't block this app from the Documents folder."], Fix::TryAgain);
        t.detail = e.to_string();
        t
    }
    /// One line, for the small window.
    pub fn short(&self) -> String {
        match self.steps.first() {
            Some(s) => format!("{}. {}", self.title, s.replace("press Try again", "open the app and press Try again")),
            None => self.title.clone(),
        }
    }
    fn changed(k: Kind) -> Self {
        Self::new(format!("The saves on {} changed just now", k.yours()), &["Nothing was replaced. The app looks at them again by itself."], Fix::TryAgain)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    /// connecting, or reading its saves
    #[default]
    Looking,
    /// GTA VI runs on it
    Playing,
    Ready,
    Sending,
    /// the normal PS5: nothing goes on until the person starts it
    Idle,
    /// (what goes on, more about it)
    Busy(String, String),
    /// the person has to press the PS5's power button now
    Press,
    /// garlicsaves.com waits for the person's OK
    Code(garlic_saves::Code),
    /// more than one player or edition has saves
    Pick(Vec<Player>),
    Trouble(Trouble),
}

/// The console's saves, in the PC emulators' form.
#[derive(Debug, Default, PartialEq)]
pub struct Snap {
    /// its name in Auto Sync's memory: the player's, so a new address doesn't make it a new console
    pub key: String,
    /// whose saves they are
    pub who: String,
    pub saves: Saves,
    /// slots that are there but can't be read
    pub broken: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ps5 {
    pub address: String,
    /// the chosen player, when there was something to choose
    pub player: Option<(String, String)>,
}

pub enum Job {
    /// look now, also after it gave up
    Look,
    Fix(Fix),
    Player(Player),
    /// put these saves in, if the console still has `expect` in those slots
    Send { saves: Saves, expect: Arc<Snap> },
}

#[derive(Default)]
struct Shared {
    state: State,
    snap: Option<Arc<Snap>>,
    /// goes up when the saves were read again
    round: u64,
    /// when they were read
    read: Option<chrono::DateTime<chrono::Local>>,
    /// how the last send went, until it was taken
    sent: Option<Result<(), Trouble>>,
    /// the person asked for these saves just now, so they needn't be asked again
    pressed: bool,
    garlic: GarlicSaves,
}

/// The normal PS5's helper website.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GarlicSaves {
    /// the name of the account that approved this app
    pub name: Option<String>,
    /// saves came from the PS5 and aren't unlocked yet
    pub waiting: bool,
}

/// One console that is turned on.
pub struct Link {
    pub kind: Kind,
    tx: mpsc::Sender<Job>,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    /// what goes on now has to end, but not the thread
    cancel: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Link {
    pub fn ps5(set: Ps5) -> Link {
        Link::start(Kind::Ps5, move |me| Ps5Side::new(me, set).run())
    }
    pub fn xbox() -> Link {
        Link::start(Kind::Xbox, |me| XboxSide::new(me).run())
    }
    pub fn normal_ps5(set: normal_ps5::Set) -> Link {
        Link::start(Kind::NormalPs5, |me| normal_ps5::run(me, set))
    }
    fn start(kind: Kind, run: impl FnOnce(Me) + Send + 'static) -> Link {
        let (tx, rx) = mpsc::channel();
        let (shared, stop) = (Arc::<Mutex<Shared>>::default(), Arc::<AtomicBool>::default());
        let cancel = Arc::<AtomicBool>::default();
        let me = Me { rx, shared: shared.clone(), stop: stop.clone(), cancel: cancel.clone() };
        Link { kind, tx, shared, stop, cancel, thread: Some(std::thread::spawn(move || run(me))) }
    }
    fn with<R: Default>(&self, f: impl FnOnce(&mut Shared) -> R) -> R {
        self.shared.lock().map(|mut s| f(&mut s)).unwrap_or_default()
    }
    pub fn state(&self) -> State {
        self.with(|s| s.state.clone())
    }
    /// Its saves, while they may be used, and the number of the reading. One that only gives can always use the last ones.
    pub fn ready(&self) -> Option<(Arc<Snap>, u64)> {
        self.with(|s| (s.state == State::Ready || self.kind.only_gives()).then(|| s.snap.clone().map(|v| (v, s.round))).flatten())
    }
    /// The last saves that were read, and when.
    pub fn last(&self) -> Option<(Arc<Snap>, chrono::DateTime<chrono::Local>)> {
        self.with(|s| s.snap.clone().zip(s.read))
    }
    pub fn send(&self, saves: Saves, expect: Arc<Snap>) {
        self.with(|s| {
            s.state = State::Sending;
            s.sent = None;
        });
        let _ = self.tx.send(Job::Send { saves, expect });
    }
    pub fn take_sent(&self) -> Option<Result<(), Trouble>> {
        self.with(|s| s.sent.take())
    }
    /// The saves the person asked for, once.
    pub fn take_pressed(&self) -> Option<Arc<Snap>> {
        self.with(|s| if std::mem::take(&mut s.pressed) { s.snap.clone() } else { None })
    }
    pub fn garlic(&self) -> GarlicSaves {
        self.with(|s| s.garlic.clone())
    }
    /// Ends what goes on now.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
    pub fn tell(&self, j: Job) {
        let _ = self.tx.send(j);
    }
}

impl Drop for Link {
    /// A save that is being sent is finished first. Reading isn't waited for.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let sending = self.state() == State::Sending;
        drop(std::mem::replace(&mut self.tx, mpsc::channel().0));
        if sending {
            let _ = self.thread.take().map(|t| t.join());
        } else if let (Some(t), true) = (&self.thread, self.kind == Kind::NormalPs5) {
            // so the PS5 is told that it's over
            let until = Instant::now() + Duration::from_secs(5);
            while !t.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        // it may wait for a code to be typed in
        if self.kind == Kind::Xbox && self.state() == State::Looking {
            crate::xbox_code::cancel();
        }
    }
}

/// The thread's side of a `Link`.
pub(crate) struct Me {
    rx: mpsc::Receiver<Job>,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

/// The part of `Me` that other threads and long requests can use.
#[derive(Clone)]
pub(crate) struct Voice {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

impl Voice {
    pub fn say(&self, state: State) {
        if let Ok(mut s) = self.shared.lock() {
            s.state = state;
        }
    }
    pub fn garlic(&self, name: Option<String>, waiting: bool) {
        if let Ok(mut s) = self.shared.lock() {
            s.garlic = GarlicSaves { name, waiting };
        }
    }
    /// Something new begins: an earlier "Stop" was about something else.
    pub fn fresh(&self) {
        self.cancel.store(false, Ordering::SeqCst);
    }
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst) || self.cancel.load(Ordering::SeqCst)
    }
}

pub(crate) enum Next {
    Stop,
    Job(Job),
    Time,
}

impl Me {
    pub fn voice(&self) -> Voice {
        Voice { shared: self.shared.clone(), stop: self.stop.clone(), cancel: self.cancel.clone() }
    }
    pub fn forget_jobs(&self) {
        while self.rx.try_recv().is_ok() {}
    }
    pub fn wait(&self, d: Duration) -> Next {
        match self.rx.recv_timeout(d) {
            _ if self.stopped() => Next::Stop,
            Ok(j) => Next::Job(j),
            Err(mpsc::RecvTimeoutError::Timeout) => Next::Time,
            Err(mpsc::RecvTimeoutError::Disconnected) => Next::Stop,
        }
    }
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
    fn say(&self, state: State) {
        if let Ok(mut s) = self.shared.lock() {
            s.state = state;
        }
    }
    fn read(&self, snap: Snap) {
        self.read_at(snap, chrono::Local::now());
    }
    pub fn read_pressed(&self, snap: Snap) {
        self.read(snap);
        if let Ok(mut s) = self.shared.lock() {
            s.pressed = true;
        }
    }
    pub fn read_at(&self, snap: Snap, time: chrono::DateTime<chrono::Local>) {
        if let Ok(mut s) = self.shared.lock() {
            s.snap = Some(Arc::new(snap));
            s.round += 1;
            s.read = Some(time);
            // while something is being sent, that goes on
            if s.state != State::Sending {
                s.state = State::Ready;
            }
        }
    }
    fn sent(&self, r: Result<(), Trouble>, state: State) {
        if let Ok(mut s) = self.shared.lock() {
            s.sent = Some(r);
            s.state = state;
        }
    }
}

fn work_folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("gta6save-{name}-{}-{}", std::process::id(), xbox::random_bytes(4).iter().map(|b| format!("{b:02x}")).collect::<String>()))
}

/// A folder that is gone again when this is dropped.
pub(crate) struct Work(pub PathBuf);

impl Work {
    pub fn new(name: &str) -> Result<Work, Trouble> {
        let d = work_folder(name);
        std::fs::create_dir_all(&d).map_err(|e| Trouble::pc(e.into()))?;
        Ok(Work(d))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn ps5_backups() -> PathBuf {
    places::user_folder("Documents").unwrap_or_else(|| PathBuf::from(".")).join("GTA6 Save to Anything").join("PS5 backups")
}

/// Only the newest backups Auto Sync made (their names start with `start`) are kept.
pub(crate) fn tidy(dir: &Path, start: &str) {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(start) && n.to_string_lossy().ends_with(".zip")))
        .collect();
    v.sort(); // the time is in the name
    for old in v.iter().rev().skip(BACKUPS) {
        let _ = std::fs::remove_file(old);
    }
}

// ---------------------------------------------------------------------------------------------
// The PS5
// ---------------------------------------------------------------------------------------------
struct Ps5Side {
    me: Me,
    set: Ps5,
    who: Option<Player>,
    /// Garlic's count of games started and closed, at the last reading
    event: Option<i64>,
    /// GTA VI was running, or something else says the saves may be new
    stale: bool,
    closed: Option<Instant>,
    fails: u32,
}

/// The slot of a PS5 save folder.
pub(crate) fn slot_of(folder: &str) -> Option<String> {
    match folder.strip_prefix("sdimg_")? {
        "sce_sdmemory" => Some(AUTOSAVE.into()),
        f => f.strip_prefix("SAVEDATA").filter(|s| s.len() == 8 && s.starts_with("SARC")).map(String::from),
    }
}

/// The story saves in a zip of unlocked PS5 saves, in the PC form and checked in full, and the slots that can't be read.
pub(crate) fn read_ps5_saves(zip: &Path) -> Result<(Saves, BTreeSet<String>), Trouble> {
    match ps5_to_victory::convert_ps5(zip, to_ps5::Options::default(), &mut |_| {}) {
        Ok((v, bad)) => Ok((v.into_iter().collect(), bad.into_iter().collect())),
        // settings and player files only, or none that can be read
        Err(e) => {
            let mut t = Trouble::new("No story save on your PS5 that this app can read", &["Start GTA VI on the PS5, make a save in the game, and quit it.", "If you did, press Try again. If it stays like this, tell me on GitHub, with the line below."], Fix::TryAgain);
            t.detail = e.to_string().lines().next().unwrap_or("").to_string();
            Err(t)
        }
    }
}

impl Ps5Side {
    fn new(me: Me, set: Ps5) -> Self {
        Ps5Side { me, set, who: None, event: None, stale: true, closed: None, fails: 0 }
    }

    fn run(mut self) {
        let g = match Garlic::new(&self.set.address) {
            Ok(g) => g,
            // a new address makes a new `Link`
            Err(t) => return self.me.say(State::Trouble(t)),
        };
        let mut wait = Duration::ZERO;
        loop {
            match self.me.wait(wait) {
                Next::Stop => return,
                Next::Job(Job::Send { saves, expect }) => {
                    let r = self.send(&g, &saves, &expect);
                    let state = match &r {
                        Ok(()) => {
                            self.fails = 0;
                            State::Ready
                        }
                        Err(t) if *t == Trouble::changed(Kind::Ps5) => State::Ready,
                        Err(t) if *t == playing() => {
                            self.stale = true;
                            State::Playing
                        }
                        Err(t) => {
                            self.fails += 1;
                            State::Trouble(t.clone())
                        }
                    };
                    self.me.sent(r, state);
                    wait = LOOK_PS5;
                    continue;
                }
                Next::Job(j) => {
                    self.fails = 0;
                    match j {
                        Job::Player(p) => {
                            self.set.player = Some((p.uid, p.title));
                            self.who = None;
                        }
                        Job::Fix(Fix::TurnOnWatcher) => {
                            self.me.say(State::Looking);
                            if let Err(t) = g.watch_games() {
                                self.me.say(State::Trouble(t));
                                wait = AGAIN;
                                continue;
                            }
                        }
                        _ => {}
                    }
                    self.stale = true;
                    if !matches!(self.me.shared.lock().map(|s| s.state.clone()), Ok(State::Ready)) {
                        self.me.say(State::Looking);
                    }
                }
                // it said what is wrong, and waits for the person
                Next::Time if self.fails >= GIVE_UP => {
                    wait = LOOK_PS5;
                    continue;
                }
                Next::Time => {}
            }
            wait = match self.look(&g) {
                Ok(d) => d,
                Err(t) => {
                    // its saves are read again when it's back
                    self.stale = true;
                    self.me.say(State::Trouble(t));
                    AGAIN
                }
            };
        }
    }

    /// One look. Says how long to wait until the next.
    fn look(&mut self, g: &Garlic) -> Result<Duration, Trouble> {
        let s = g.status()?.sure()?;
        if s.plays_gta() {
            self.closed = None;
            self.stale = true;
            self.event = Some(s.event);
            self.me.say(State::Playing);
            return Ok(LOOK_PS5);
        }
        if self.event.is_some_and(|e| e != s.event) {
            self.stale = true;
            self.closed.get_or_insert_with(Instant::now);
        }
        self.event = Some(s.event);
        if !self.stale {
            self.me.say(State::Ready);
            return Ok(LOOK_PS5);
        }
        self.me.say(State::Looking);
        if s.settling || self.closed.is_some_and(|c| c.elapsed() < SETTLE) {
            return Ok(Duration::from_secs(3));
        }
        let Some(who) = self.player(g)? else { return Ok(LOOK_PS5) };
        let work = Work::new("ps5")?;
        let snap = self.fetch(g, &who, &work.0.join("now.zip"))?;
        // started meanwhile? then the saves may be half old, half new
        if g.status()?.sure()?.plays_gta() {
            self.me.say(State::Playing);
            return Ok(LOOK_PS5);
        }
        (self.stale, self.closed) = (false, None);
        self.me.read(snap);
        Ok(LOOK_PS5)
    }

    /// The player whose saves are synced. None: the person has to pick.
    fn player(&mut self, g: &Garlic) -> Result<Option<Player>, Trouble> {
        if self.who.is_none() {
            let all = g.players()?;
            let picked = self.set.player.as_ref().and_then(|(uid, title)| all.iter().find(|p| p.uid == *uid && p.title == *title));
            self.who = match (&all[..], picked) {
                (_, Some(p)) => Some(p.clone()),
                ([one], _) => Some(one.clone()),
                _ => {
                    self.me.say(State::Pick(all));
                    None
                }
            };
        }
        Ok(self.who.clone())
    }

    /// Reads the player's saves into a zip, and from there.
    fn fetch(&self, g: &Garlic, who: &Player, zip: &Path) -> Result<Snap, Trouble> {
        let missing = g.export(who, zip)?;
        let mut broken: BTreeSet<String> = missing.iter().filter_map(|f| slot_of(f)).collect();
        // Only the saves the game loads. The PS5 also keeps an older copy of each ("sdimg_sce_bu_..."), which must never
        // stand in for a damaged one: it would look like a new save and go everywhere.
        let main = zip.with_extension("main.zip");
        let all = std::fs::read(zip).map_err(Error::from).and_then(|b| files::read_zip(&b)).map_err(Trouble::pc)?;
        let kept: Vec<_> = all.iter().filter(|e| !e.name.contains("/sdimg_sce_bu_")).map(|e| (e.name.clone(), e.is_dir, zip::CompressionMethod::Stored, files::zip_now(), e.data.as_slice())).collect();
        let had: BTreeSet<String> = kept.iter().filter_map(|e| e.0.split('/').find_map(slot_of)).collect();
        files::write_zip(&main, &kept).map_err(Trouble::pc)?;
        let (saves, bad) = read_ps5_saves(&main)?;
        broken.extend(bad);
        broken.extend(had);
        broken.retain(|s| !saves.contains_key(s));
        Ok(Snap { key: format!("ps5:{}:{}", who.title, who.uid).to_lowercase(), who: who.name.clone(), saves, broken })
    }

    fn send(&mut self, g: &Garlic, saves: &Saves, expect: &Snap) -> Result<(), Trouble> {
        let free = || if g.status()?.sure()?.plays_gta() { Err(playing()) } else { Ok(()) };
        free()?;
        let Some(who) = self.player(g)? else { return Err(Trouble::changed(Kind::Ps5)) };
        let work = Work::new("ps5")?;
        let old_zip = work.0.join("old.zip");
        let now = self.fetch(g, &who, &old_zip)?;
        let same = now.key == expect.key && saves.keys().all(|s| now.saves.get(s) == expect.saves.get(s) && now.saves.contains_key(s));
        if !same {
            self.me.read(now);
            return Err(Trouble::changed(Kind::Ps5));
        }
        // the backup, before anything is written
        let dir = ps5_backups();
        const START: &str = "PS5 saves before Auto Sync ";
        std::fs::create_dir_all(&dir).map_err(|e| Trouble::pc(e.into()))?;
        let backup = files::free_name(&dir.join(format!("{START}{}.zip", chrono::Local::now().format("%Y-%m-%d %H-%M-%S"))));
        std::fs::copy(&old_zip, &backup).map_err(|e| Trouble::pc(e.into()))?;
        tidy(&dir, START);

        // the same zip the app makes for Garlic's IMPORT page
        let (pc, new_zip) = (work.0.join("pc.zip"), work.0.join("new.zip"));
        let all: Vec<(String, Vec<u8>)> = saves.iter().map(|(s, d)| (s.clone(), d.clone())).collect();
        ps5_to_victory::write_import_zip(&pc, &all, &[], crate::victory::Emu::Victory).map_err(Trouble::pc)?;
        let made = to_ps5::run(&old_zip, Some(&pc), &new_zip, to_ps5::Options::default(), &mut |_| {}).map_err(|e| unfit(&e))?;
        if made.converted != saves.len() || !made.skipped.is_empty() {
            return Err(unfit(&Error::user(format!("left out: {}", made.skipped.join(", ")))));
        }
        let read = |p: &Path| -> Result<Vec<Folder>, Trouble> { Ok(garlic::folders(std::fs::read(p).map_err(Error::from).and_then(|b| files::read_zip(&b)).map_err(Trouble::pc)?)) };
        let (new, old) = (read(&new_zip)?, read(&old_zip)?);

        let mut wrong: Option<Trouble> = None;
        let mut touched: Vec<&Folder> = Vec::new();
        for f in &new {
            // a stop waits for the save that is being put in, not for all of them
            if self.me.stopped() {
                wrong = Some(playing());
                break;
            }
            if let Err(t) = free() {
                wrong = Some(t);
                break;
            }
            let installing = std::cell::Cell::new(false);
            let r = g.import(&who, f, &|| free().map(|_| installing.set(true)));
            if installing.get() {
                touched.push(f);
            }
            if let Err(t) = r {
                wrong = Some(t);
                break;
            }
        }
        if touched.is_empty() {
            return wrong.map_or(Ok(()), Err);
        }
        // read back: a save has arrived when exactly the new one is there
        let holds = |snap: &Snap, f: &Folder, want: &Saves| slot_of(&f.name).is_some_and(|s| snap.saves.contains_key(&s) && snap.saves.get(&s) == want.get(&s));
        let back = self.fetch(g, &who, &work.0.join("back.zip"));
        // one whose import was stopped may still be the old one
        let stopped = if wrong.is_some() { touched.last().copied() } else { None };
        let bad: Vec<&Folder> = match &back {
            Ok(b) => touched.iter().copied().filter(|f| !holds(b, f, saves) && !(stopped == Some(*f) && holds(b, f, &expect.saves))).collect(),
            Err(_) => Vec::new(),
        };
        let after = match back {
            Err(mut t) => {
                // it went in, but nobody can say how
                t.title = format!("The save was sent, but then: {}", lower_first(&t.title));
                t.steps.push(format!("If a save doesn't load on the PS5, the ones from before are in Documents, GTA6 Save to Anything, PS5 backups: \"{}\". Put it back with Garlic's IMPORT.", file_name(&backup)));
                return Err(t);
            }
            Ok(b) if bad.is_empty() => b,
            // one that isn't: the old one is put back
            Ok(_) => {
                for f in &bad {
                    if let Some(o) = old.iter().find(|o| o.name == f.name) {
                        let _ = g.import(&who, o, &free);
                    }
                }
                let b = self.fetch(g, &who, &work.0.join("again.zip"))?;
                let safe = bad.iter().all(|f| holds(&b, f, &expect.saves));
                let mut t = wrong.take().unwrap_or_else(|| Trouble::new("The save didn't arrive on your PS5 the way it was sent", &["Restart the PS5 and open Garlic SaveMgr again, then press Try again."], Fix::TryAgain));
                t.steps.push(if safe {
                    "Your PS5 has its old save back.".into()
                } else {
                    format!("Put your old saves back with Garlic's IMPORT. They are in Documents, GTA6 Save to Anything, PS5 backups: \"{}\".", file_name(&backup))
                });
                self.me.read(b);
                return Err(t);
            }
        };
        self.me.read(after);
        match wrong {
            Some(t) => Err(t),
            None => Ok(()),
        }
    }
}

fn playing() -> Trouble {
    Trouble::new("GTA VI is open on your PS5", &["Quit the game on the PS5. The save goes in after that, by itself."], Fix::TryAgain)
}

fn file_name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().to_string()
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn unfit(e: &Error) -> Trouble {
    let mut t = Trouble::new("This save couldn't be made ready for the PS5", &["Nothing on the PS5 was changed.", "Tell me on GitHub, with the line below."], Fix::TryAgain);
    t.detail = e.to_string().lines().filter(|l| !l.trim().is_empty()).take(2).collect::<Vec<_>>().join(" ");
    t
}

// ---------------------------------------------------------------------------------------------
// The Xbox
// ---------------------------------------------------------------------------------------------
struct XboxSide {
    me: Me,
    how: xbox::SignIn,
    cloud: Option<xbox::Cloud>,
    /// the story saves' versions at the last reading
    seen: Option<Vec<String>>,
    fails: u32,
    /// looks in a row that got no answer
    lost: u32,
}

/// What the app's messages say, as a `Trouble`: the first line is what is wrong, the others what helps.
fn from_xbox(e: &Error) -> Trouble {
    let text = e.to_string().replace("then press Convert again", "then press Try again").replace("press Convert again", "press Try again").replace("convert again", "try again");
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or("The Xbox cloud didn't answer").to_string();
    let mut steps: Vec<String> = Vec::new();
    for l in lines {
        match steps.last_mut() {
            Some(last) if last.ends_with(':') => *last = format!("{last} {l}"),
            _ => steps.push(l.to_string()),
        }
    }
    // "What is wrong. What to do." in one line
    let mut title = match first.split_once(". ") {
        Some((a, b)) if !a.contains('(') => {
            steps.insert(0, b.to_string());
            a.to_string()
        }
        _ => first.trim_end_matches(['.', ':']).to_string(),
    };
    let mut detail = String::new();
    if let Some((slot, why)) = title.split_once(": ").filter(|(s, _)| s.len() == 8 && s.starts_with("SARC")) {
        // a send that stopped at one save
        detail = why.to_string();
        steps.insert(0, "Wait a few minutes, then press Try again.".into());
        title = format!("{} couldn't be put on your Xbox", crate::auto_sync::slot_name(slot, if slot == AUTOSAVE { "(" } else { "" }));
    } else if let Some((a, b)) = title.split_once(" (").filter(|(_, b)| b.ends_with(')')) {
        detail = b.trim_end_matches(')').to_string();
        title = a.to_string();
    }
    let dir = xbox::default_backup_dir().to_string_lossy().to_string();
    let dir = [format!("{dir}\\"), format!("{dir}/")];
    for s in &mut steps {
        *s = dir.iter().fold(s.clone(), |s, d| s.replace(d.as_str(), "Documents, GTA6 Save to Anything, Xbox backups, "));
        for n in 0..16 {
            let slot = format!("SARC{n:04}");
            if s.contains(&slot) {
                *s = s.replace(&slot, &crate::auto_sync::slot_name(&slot, if slot == AUTOSAVE { "(" } else { "" }));
            }
        }
    }
    if steps.is_empty() {
        steps.push("Check your internet connection and that you're signed in to the Xbox app, then press Try again.".into());
    }
    Trouble { title, steps, detail, fix: Fix::TryAgain }
}

fn sign_in() -> Trouble {
    Trouble::new("Sign in to your Xbox account", &["Press the button to get a code. You type it on Microsoft's page, on this PC or your phone.", "You sign in once each time you open this app, because it never keeps your sign-in."], Fix::SignIn)
}

fn nothing_there() -> Trouble {
    Trouble::new(
        "Your Xbox has no GTA VI save in the cloud yet",
        &["Start GTA VI on the Xbox and make a save in the game.", "Quit the game: press the Xbox button, highlight GTA VI, press the Menu button and choose Quit.", "Wait a minute with the Xbox on and online. The app finds the save by itself.", "Is it the right account? It has to be the one you play GTA VI on."],
        Fix::TryAgain,
    )
}

pub fn still_playing() -> Trouble {
    Trouble::new(
        "Your Xbox is still using its saves",
        &["Quit GTA VI on the Xbox: press the Xbox button, highlight GTA VI, press the Menu button and choose Quit.", "Keep the Xbox on and online for a minute. The save goes in after that, by itself.", "If the game isn't open anywhere: start it on the Xbox while it's online, load your story, and quit it again."],
        Fix::TryAgain,
    )
}

impl XboxSide {
    fn new(me: Me) -> Self {
        // without the Xbox app there is the code, which needs the person
        let how = if xbox::app_installed() { xbox::SignIn::App } else { xbox::SignIn::Code };
        XboxSide { me, how, cloud: None, seen: None, fails: 0, lost: 0 }
    }

    fn run(mut self) {
        let mut wait = Duration::ZERO;
        loop {
            match self.me.wait(wait) {
                Next::Stop => return,
                Next::Job(Job::Send { saves, expect }) => {
                    let r = self.send(&saves, &expect);
                    wait = LOOK_XBOX;
                    let state = match &r {
                        Ok(()) => {
                            self.fails = 0;
                            State::Ready
                        }
                        Err(t) if *t == Trouble::changed(Kind::Xbox) => State::Ready,
                        Err(t) => {
                            // the game on the Xbox may take hours: that isn't counted
                            if *t == still_playing() {
                                wait = IN_USE_AGAIN;
                            } else {
                                self.fails += 1;
                            }
                            State::Trouble(t.clone())
                        }
                    };
                    self.me.sent(r, state);
                    continue;
                }
                Next::Job(j) => {
                    self.fails = 0;
                    self.me.say(State::Looking);
                    if matches!(j, Job::Fix(Fix::SignIn)) && self.cloud.is_none() {
                        match self.connect() {
                            Ok(()) => {}
                            Err(t) => {
                                self.me.say(State::Trouble(t));
                                wait = SIGN_IN_AGAIN;
                                continue;
                            }
                        }
                    }
                }
                Next::Time if self.fails >= GIVE_UP => {
                    wait = LOOK_XBOX;
                    continue;
                }
                Next::Time => {}
            }
            wait = match self.look() {
                Ok(()) => LOOK_XBOX,
                Err(t) => {
                    let signed_out = self.cloud.is_none();
                    self.me.say(State::Trouble(t));
                    if signed_out { SIGN_IN_AGAIN } else { LOOK_XBOX }
                }
            };
        }
    }

    fn connect(&mut self) -> Result<(), Trouble> {
        let t = xbox::connect(self.how, &mut |_: &str| {}).map_err(|e| {
            let mut t = from_xbox(&e);
            if self.how == xbox::SignIn::Code {
                t.fix = Fix::SignIn;
            }
            t
        })?;
        self.cloud = Some(xbox::Cloud::new(t));
        self.seen = None;
        Ok(())
    }

    fn look(&mut self) -> Result<(), Trouble> {
        if self.cloud.is_none() {
            if self.how == xbox::SignIn::Code {
                return Err(sign_in());
            }
            self.connect()?;
        }
        let Some(c) = self.cloud.as_mut() else { return Err(sign_in()) };
        let versions = match c.versions() {
            Ok(v) => v,
            Err(e) => {
                let mut t = from_xbox(&e);
                self.lost += 1;
                // the sign-in may be over: a new one next time. One with a code needs the person, so it isn't given up
                // because the internet was away for a moment
                if self.how == xbox::SignIn::App || self.lost >= 5 {
                    self.cloud = None;
                    if self.how == xbox::SignIn::Code {
                        t.fix = Fix::SignIn;
                    }
                }
                return Err(t);
            }
        };
        self.lost = 0;
        if versions.is_empty() {
            self.seen = None;
            return Err(nothing_there());
        }
        if self.seen.as_ref() != Some(&versions) {
            self.me.say(State::Looking);
            let snap = self.fetch()?;
            self.me.read(snap);
            self.seen = Some(versions);
        }
        self.me.say(State::Ready);
        Ok(())
    }

    fn fetch(&mut self) -> Result<Snap, Trouble> {
        let Some(c) = self.cloud.as_mut() else { return Err(sign_in()) };
        let (saves, broken) = c.stories().map_err(|e| from_xbox(&e))?;
        if saves.is_empty() && broken.is_empty() {
            return Err(nothing_there());
        }
        Ok(Snap { key: format!("xbox:{}", c.xuid()), who: c.gamertag(), saves, broken })
    }

    fn send(&mut self, saves: &Saves, expect: &Snap) -> Result<(), Trouble> {
        let Some(c) = self.cloud.as_mut() else { return Err(sign_in()) };
        let slots: Vec<(String, Vec<u8>)> = saves.iter().map(|(s, d)| (s.clone(), d.clone())).collect();
        let dir = xbox::default_backup_dir();
        let r = c.send_quietly(slots, &expect.saves, &dir);
        tidy(&dir, xbox::SYNC_BACKUP);
        self.seen = None; // whatever happened, its list is new
        match r {
            Ok(xbox::Quiet::Sent) => {
                // read back in full by the send already; this is for the next round
                let snap = self.fetch()?;
                let ok = saves.iter().all(|(s, d)| snap.saves.get(s) == Some(d));
                self.me.read(snap);
                if ok { Ok(()) } else { Err(Trouble::changed(Kind::Xbox)) }
            }
            Ok(xbox::Quiet::InUse) => Err(still_playing()),
            Ok(xbox::Quiet::Changed) => {
                let snap = self.fetch()?;
                self.me.read(snap);
                Err(Trouble::changed(Kind::Xbox))
            }
            Err(e) => Err(from_xbox(&e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_of_folders() {
        assert_eq!(slot_of("sdimg_SAVEDATASARC0003").as_deref(), Some("SARC0003"));
        assert_eq!(slot_of("sdimg_sce_sdmemory").as_deref(), Some("SARC0015"));
        for f in ["sdimg_sce_bu_SAVEDATASARC0003", "sdimg_SAVEDATAPlayer", "sdimg_SAVEDATA00", "SARC0001"] {
            assert_eq!(slot_of(f), None, "{f}");
        }
    }

    #[test]
    fn xbox_messages_become_a_title_and_steps() {
        let t = from_xbox(&Error::user("The Xbox app on this PC isn't signed in.\nOpen the Xbox app, sign in with the account you play GTA VI on (top left), then press Convert again."));
        assert_eq!(t.title, "The Xbox app on this PC isn't signed in");
        assert_eq!(t.steps, ["Open the Xbox app, sign in with the account you play GTA VI on (top left), then press Try again."]);
        let t = from_xbox(&Error::user("Xbox Live is busy right now. Try again in a few minutes."));
        assert_eq!((t.title.as_str(), t.steps[0].as_str()), ("Xbox Live is busy right now", "Try again in a few minutes."));
        let t = from_xbox(&Error::user("No answer from Xbox Live (timeout).\nCheck your internet connection and try again."));
        assert_eq!((t.title.as_str(), t.steps.len(), t.detail.as_str()), ("No answer from Xbox Live", 1, "timeout"));
        let zip = xbox::default_backup_dir().join("a.zip");
        let t = from_xbox(&Error::user(format!("SARC0001: refused (HTTP 500)\n\nSARC0001 on the Xbox may have been changed.\nYour Xbox cloud saves from before are in the backup:\n  {}", zip.display())));
        assert_eq!((t.title.as_str(), t.detail.as_str()), ("Slot 2 couldn't be put on your Xbox", "refused (HTTP 500)"));
        assert_eq!(t.steps[1..], ["Slot 2 on the Xbox may have been changed.", "Your Xbox cloud saves from before are in the backup: Documents, GTA6 Save to Anything, Xbox backups, a.zip"]);
        assert!(!from_xbox(&Error::other("odd")).steps.is_empty());
    }

    #[test]
    fn only_the_newest_backups_stay() {
        let w = Work::new("tidy").unwrap();
        for i in 10..25 {
            std::fs::write(w.0.join(format!("A {i}.zip")), b"").unwrap();
        }
        std::fs::write(w.0.join("mine.zip"), b"").unwrap();
        tidy(&w.0, "A ");
        let mut v: Vec<String> = std::fs::read_dir(&w.0).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.sort();
        assert_eq!((v.len(), v[0].as_str(), v[10].as_str()), (11, "A 15.zip", "mine.zip"));
    }
}
