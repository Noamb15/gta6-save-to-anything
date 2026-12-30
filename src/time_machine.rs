//! The Save Time Machine: copies of a PC emulator's saves over time, and putting one of them back.
//!
//! A copy is the same zip the app makes before it puts saves into an emulator (ps5_to_victory::backup_direct), in
//! the "save-backups" folder next to the emulator's data folder, so the backups of earlier conversions are part of
//! the timeline too. Going back never removes anything: the saves there now are copied first, and an old save goes
//! in as a new, higher version, the way the emulator saves by itself. Saves in other slots, the profile and the
//! settings stay as they are.

use crate::inspect::{self, SaveInfo};
use crate::ps5_to_victory as put;
use crate::victory::{self, Emu};
use crate::{emu_to_emu, places, show_path, victory_to_ps5, Error, Log, Result};
use std::path::{Path, PathBuf};

/// One save folder on this PC, with every emulator that uses it.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub emus: Vec<Emu>,
    /// the save folder (…\7952987A\saves\<user>\<scid>)
    pub folder: PathBuf,
}

impl Place {
    /// "VODKA", or "VODKA / MiniXS" when they share the folder.
    pub fn label(&self) -> String {
        self.emus.iter().map(|e| e.display()).collect::<Vec<_>>().join(" / ")
    }
    /// The emulator the files are written for: builds that share a folder read each other's saves.
    pub(crate) fn emu(&self) -> Emu {
        self.emus.first().copied().unwrap_or(Emu::Other)
    }
    /// Where its copies are kept.
    pub fn copies_folder(&self) -> PathBuf {
        put::backups_folder(&self.folder)
    }
    fn data(&self) -> &Path {
        self.folder.ancestors().nth(4).unwrap_or(&self.folder)
    }
}

/// An emulator whose folder the person chose, because the app doesn't find it by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub emu: Emu,
    /// the save folder, as in [`Place`]
    pub folder: PathBuf,
}

impl Chosen {
    pub fn is_there(&self) -> bool {
        self.folder.is_dir()
    }
    /// The data folder it is in, for the window.
    pub fn data(&self) -> &Path {
        self.folder.ancestors().nth(4).unwrap_or(&self.folder)
    }
}

/// {"larp-more-better": "D:\\...\\data\\7952987A\\saves\\<user>\\<scid>"}
fn chosen_file() -> PathBuf {
    places::settings_base().join("gta6-ps5-to-victory").join("folders.json")
}

/// KytyPS5 keeps its saves the PS5's way, and for "another emulator" the app couldn't tell whether it is running.
pub fn can_choose(e: Emu) -> bool {
    !matches!(e, Emu::Kyty | Emu::Other)
}

/// The folders the person chose.
pub fn chosen() -> Vec<Chosen> {
    read_chosen(&chosen_file())
}

fn read_chosen(file: &Path) -> Vec<Chosen> {
    let v: serde_json::Value = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    Emu::ALL
        .into_iter()
        .filter(|e| can_choose(*e))
        .filter_map(|e| Some(Chosen { emu: e, folder: PathBuf::from(v[e.key()].as_str()?) }))
        .collect()
}

/// Written next to the old file first, so a crash never leaves half a file.
fn write_chosen(file: &Path, all: &[Chosen]) -> Result<()> {
    let v: serde_json::Map<String, serde_json::Value> = all.iter().map(|c| (c.emu.key().to_string(), c.folder.to_string_lossy().into())).collect();
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let new = file.with_extension("new");
    std::fs::write(&new, serde_json::Value::Object(v).to_string())?;
    Ok(std::fs::rename(&new, file)?)
}

/// Uses the saves in this folder for the emulator, from now on. Nothing in the folder is changed.
pub fn choose(e: Emu, dir: &Path) -> Result<Place> {
    choose_in(&chosen_file(), e, dir, &places())
}

fn choose_in(file: &Path, e: Emu, dir: &Path, known: &[Place]) -> Result<Place> {
    let found = victory::save_folders_near(dir);
    if found.len() > 1 {
        return Err(Error::user("There is more than one emulator in that folder. Choose the folder of just the one you want."));
    }
    let Some(folder) = found.first().and_then(|f| f.first()).cloned() else {
        return Err(Error::user(format!(
            "There are no GTA VI saves from {} in that folder:\n{}\n\nWhere to look: {}. If you haven't saved in the game yet, save once first.",
            e.display(),
            show_path(dir),
            e.data_hint()
        )));
    };
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    if let Some(p) = known.iter().find(|p| real(&p.folder) == real(&folder)) {
        return Err(Error::user(format!("The app already uses that folder. It's shown as {}.", p.label())));
    }
    put::check_layout(&folder, e)?;
    let mut all = read_chosen(file);
    all.retain(|c| c.emu != e);
    all.push(Chosen { emu: e, folder: folder.clone() });
    write_chosen(file, &all)?;
    Ok(Place { emus: vec![e], folder })
}

/// The app looks for this emulator by itself again.
pub fn forget(e: Emu) -> Result<()> {
    let file = chosen_file();
    let mut all = read_chosen(&file);
    all.retain(|c| c.emu != e);
    write_chosen(&file, &all)
}

/// Every emulator's save folder on this PC, each folder once.
pub fn places() -> Vec<Place> {
    places_with(&chosen())
}

fn places_with(chosen: &[Chosen]) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    // KytyPS5 keeps its saves the PS5's way, without versions: not here (and so not in Auto Sync) yet
    for e in Emu::ALL.into_iter().filter(|e| *e != Emu::Kyty) {
        // a chosen folder that isn't there now (a drive that isn't plugged in) is left out: another one isn't meant
        let folder = match chosen.iter().find(|c| c.emu == e) {
            Some(c) => c.is_there().then(|| c.folder.clone()),
            None => e.save_folder(),
        };
        let Some(folder) = folder else { continue };
        let real = std::fs::canonicalize(&folder).unwrap_or_else(|_| folder.clone());
        match out.iter_mut().find(|p| std::fs::canonicalize(&p.folder).unwrap_or_else(|_| p.folder.clone()) == real) {
            Some(p) => p.emus.push(e),
            None => out.push(Place { emus: vec![e], folder }),
        }
    }
    out
}

/// Why a copy was made, from its file name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// "Save a copy now" was pressed
    Asked,
    /// before saves from somewhere ("PS5", "VODKA", ...) were put in
    BeforeImport(String),
    /// before an older copy was put back
    BeforeGoingBack,
    /// before Auto Sync put a newer save in
    BeforeSync,
    Unknown,
}

const ASKED: &str = "copy";
const GOING_BACK: &str = "before going back";
pub(crate) const SYNC: &str = "before Auto Sync";

/// One copy on the timeline.
#[derive(Clone, Debug)]
pub struct Moment {
    pub zip: PathBuf,
    /// "2026-12-23 19:48", local time
    pub when: String,
    pub why: Why,
    pub size: u64,
    /// the story saves in it, the newest first
    pub saves: Vec<SaveInfo>,
}

/// The date and the reason in a copy's file name: "VODKA saves before PS5 import 2026-12-12 21-14-05.zip"
/// (" (2)" at the end when the name was taken).
fn read_name(stem: &str) -> Option<(String, Why)> {
    let stem = match stem.rsplit_once(" (") {
        Some((a, n)) if n.strip_suffix(')').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())) => a,
        _ => stem,
    };
    let at = stem.len().checked_sub(19)?;
    let (head, stamp) = (stem.get(..at)?.trim_end(), stem.get(at..)?);
    let when = chrono::NaiveDateTime::parse_from_str(stamp, "%Y-%m-%d %H-%M-%S").ok()?;
    let why = match head.split_once(" saves ").map(|x| x.1) {
        Some(ASKED) => Why::Asked,
        Some(GOING_BACK) => Why::BeforeGoingBack,
        Some(SYNC) => Why::BeforeSync,
        Some(w) => match w.strip_prefix("before ").and_then(|w| w.strip_suffix(" import")) {
            Some(from) => Why::BeforeImport(from.to_string()),
            None => Why::Unknown,
        },
        None => Why::Unknown,
    };
    Some((when.format("%Y-%m-%d %H:%M:%S").to_string(), why))
}

/// The saves in the emulator now, the newest first.
pub fn now(place: &Place) -> Vec<SaveInfo> {
    inspect::inspect(&place.folder, false).map(|i| i.saves).unwrap_or_default()
}

/// The copies of this place, the newest first. Zips without a GTA VI story save in them are left out.
pub fn moments(place: &Place) -> Vec<Moment> {
    let mut out: Vec<(String, Moment)> = Vec::new();
    for e in std::fs::read_dir(place.copies_folder()).into_iter().flatten().flatten() {
        let zip = e.path();
        if !zip.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) {
            continue;
        }
        let Ok(found) = inspect::inspect(&zip, false) else { continue };
        let meta = e.metadata().ok();
        let stem = zip.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let (when, why) = read_name(&stem).unwrap_or_else(|| {
            let t = meta.as_ref().and_then(|m| m.modified().ok()).unwrap_or(std::time::UNIX_EPOCH);
            (chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d %H:%M:%S").to_string(), Why::Unknown)
        });
        let short = when.get(..16).unwrap_or(&when).to_string();
        out.push((when, Moment { zip, when: short, why, size: meta.map(|m| m.len()).unwrap_or(0), saves: found.saves }));
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.zip.cmp(&a.1.zip)));
    out.into_iter().map(|x| x.1).collect()
}

/// Copies the saves there are now. Works while the game runs too: the emulator makes a finished save live with
/// one rename. It may remove an older version while it is being read, so that is tried again.
pub fn keep(place: &Place) -> Result<PathBuf> {
    let mut last = None;
    for _ in 0..3 {
        match put::backup_direct(&place.folder, place.emu(), ASKED) {
            Ok(Some(zip)) => return Ok(zip),
            Ok(None) => return Err(Error::user(format!("{} has no saves yet, so there is nothing to copy.", place.label()))),
            Err(e) => last = Some(e),
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    Err(last.unwrap_or_else(|| Error::user("The saves couldn't be read.")))
}

/// What going back did.
#[derive(Debug)]
pub struct Back {
    /// the slots put back ("SARC0000", ...)
    pub slots: Vec<String>,
    /// the copy of the saves that were there before
    pub before: Option<PathBuf>,
    /// slots of the copy that didn't pass the check, so they weren't used
    pub skipped: Vec<String>,
}

/// Puts the saves of a copy back into the emulator: all of them, or only the slots in `only`.
pub fn go_back(place: &Place, zip: &Path, only: Option<&[String]>, log: Log) -> Result<Back> {
    let _writing = put::writing();
    for e in &place.emus {
        if let Some(exe) = put::running(e.exes()) {
            let exe = if *e == Emu::PengVin { e.display().to_string() } else { exe };
            return Err(Error::user(format!("{exe} is running. Close the emulator (and the game) first, then try again.")));
        }
    }
    put_back(place, zip, only, log)
}

fn put_back(place: &Place, zip: &Path, only: Option<&[String]>, log: Log) -> Result<Back> {
    let mut found = victory_to_ps5::read_victory_saves(Some(zip), log)?;
    if let Some(only) = only {
        found.retain(|name, _| only.contains(name));
        if found.is_empty() {
            return Err(Error::user("That save isn't in this copy."));
        }
    }
    let (slots, skipped) = emu_to_emu::check_saves(&found, log)?;
    let emu = place.emu();
    let folder = put::direct_folder(place.data(), emu)?;
    put::check_layout(&folder, emu)?;
    let before = put::backup_direct(&folder, emu, GOING_BACK)?;
    put::install_direct(&folder, &slots, emu, log)?;
    // what the emulator will load now must be exactly the old save
    for (name, f0) in &slots {
        let live = victory::read_container(&folder, &victory::slot_folder(name)).and_then(|(_, mut f)| f.remove("0"));
        if live.as_ref() != Some(f0) {
            let hint = before.as_ref().map(|b| format!("\n\nThe saves from before are in:\n  {}", b.to_string_lossy())).unwrap_or_default();
            return Err(Error::user(format!("{name} was written but doesn't read back the same.{hint}")));
        }
    }
    Ok(Back { slots: slots.into_iter().map(|s| s.0).collect(), before, skipped })
}

/// Auto Sync makes a copy every time, so only its newest `newest` are kept. Copies with a name stay, and so does every
/// copy made for another reason.
pub(crate) fn tidy_sync_copies(place: &Place, newest: usize, named: &dyn Fn(&Path) -> bool) {
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(place.copies_folder())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "zip"))
        .filter_map(|p| match read_name(&p.file_stem()?.to_string_lossy())? {
            (when, Why::BeforeSync) => Some((when, p)),
            _ => None,
        })
        .collect();
    found.sort();
    let old = found.len().saturating_sub(newest);
    for (_, zip) in found.into_iter().take(old).filter(|(_, z)| !named(z)) {
        let _ = std::fs::remove_file(zip);
    }
}

/// Deletes a copy. Only a zip in this place's own copies folder is ever deleted.
pub fn delete(place: &Place, zip: &Path) -> Result<()> {
    let is_zip = zip.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip"));
    if !is_zip || zip.parent() != Some(place.copies_folder().as_path()) {
        return Err(Error::user("That isn't one of the Time Machine's copies."));
    }
    Ok(std::fs::remove_file(zip)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copys_name_gives_its_date_and_reason() {
        let r = |s: &str| read_name(s).unwrap();
        assert_eq!(r("VODKA saves before PS5 import 2026-12-12 21-14-05"), ("2026-12-12 21:14:05".into(), Why::BeforeImport("PS5".into())));
        assert_eq!(r("larp-more-better saves before going back 2026-12-12 21-14-05").1, Why::BeforeGoingBack);
        assert_eq!(r("VODKA saves copy 2026-12-12 21-14-05 (2)"), ("2026-12-12 21:14:05".into(), Why::Asked));
        assert_eq!(r("something else 2026-12-12 21-14-05").1, Why::Unknown);
        assert!(read_name("my old save").is_none());
        assert!(read_name("é").is_none());
    }

    #[test]
    fn a_chosen_folder_is_used_until_it_is_removed() {
        let base = std::env::temp_dir().join(format!("gta6-chosen-{}", std::process::id()));
        let file = base.join("settings").join("folders.json");
        let tail = |data: &Path| data.join(victory::TITLE_ID).join("saves").join(victory::VICTORY_USER).join(victory::VICTORY_SCID);
        let save = |data: &Path| {
            let v = tail(data).join(victory::slot_folder("SARC0000")).join("v1");
            std::fs::create_dir_all(&v).unwrap();
            tail(data)
        };
        let choose = |e, dir: &Path, known: &[Place]| victory::save_folders_near(dir).len().min(2) + usize::from(choose_in(&file, e, dir, known).is_ok()) * 10;
        // its folder has any name, and the zip's own folder may be around it
        let lmb = base.join("ports").join("my gta").join("LMB");
        let folder = save(&lmb.join("data"));
        assert_eq!(victory::save_folders_near(&lmb), [[folder.clone()]]);
        for inside in [lmb.join("data"), lmb.parent().unwrap().to_path_buf(), folder.clone(), folder.parent().unwrap().to_path_buf(), lmb.join("data").join(victory::TITLE_ID)] {
            assert_eq!(victory::save_folders_near(&inside), [[folder.clone()]], "{}", inside.display());
        }
        // nothing in it; two emulators in it
        std::fs::create_dir_all(base.join("empty")).unwrap();
        assert_eq!(choose(Emu::LarpMoreBetter, &base.join("empty"), &[]), 0);
        save(&base.join("two").join("a").join("data"));
        save(&base.join("two").join("b").join("data"));
        assert_eq!(choose(Emu::LarpMoreBetter, &base.join("two"), &[]), 2);
        assert!(!file.exists());
        // one the app already has
        let vodka = Place { emus: vec![Emu::Vodka], folder: folder.clone() };
        assert!(choose_in(&file, Emu::LarpMoreBetter, &lmb, &[vodka]).unwrap_err().to_string().contains("shown as VODKA"));
        // remembered, and used instead of what is found; gone: left out, and still remembered
        write_chosen(&file, &[Chosen { emu: Emu::LarpMoreBetter, folder: folder.clone() }]).unwrap();
        let all = read_chosen(&file);
        assert_eq!(all, [Chosen { emu: Emu::LarpMoreBetter, folder: folder.clone() }]);
        assert_eq!(all[0].data(), lmb.join("data"));
        let has = |all: &[Chosen]| places_with(all).iter().any(|p| p.folder == folder && p.emus == [Emu::LarpMoreBetter]);
        assert!(has(&all) && !has(&[]));
        std::fs::rename(&lmb, base.join("moved")).unwrap();
        assert!(!has(&all) && !all[0].is_there() && read_chosen(&file) == all);
        // half a file, or a name from another version
        std::fs::write(&file, b"{\"larp-more").unwrap();
        assert!(read_chosen(&file).is_empty());
        std::fs::write(&file, b"{\"no-such\": \"C:/x\", \"kytyps5\": 3}").unwrap();
        assert!(read_chosen(&file).is_empty());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn only_its_own_copies_are_deleted() {
        let base = std::env::temp_dir().join(format!("gta6-time-delete-{}", std::process::id()));
        let folder = base.join("data").join(victory::TITLE_ID).join("saves").join(victory::VICTORY_USER).join(victory::VICTORY_SCID);
        let place = Place { emus: vec![Emu::Vodka], folder: folder.clone() };
        assert_eq!(place.copies_folder(), base.join("save-backups"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(place.copies_folder()).unwrap();
        let (outside, note, copy) = (base.join("a.zip"), place.copies_folder().join("a.txt"), place.copies_folder().join("a.zip"));
        for f in [&outside, &note, &copy] {
            std::fs::write(f, b"x").unwrap();
        }
        assert!(delete(&place, &outside).is_err() && delete(&place, &note).is_err());
        assert!(delete(&place, &copy).is_ok());
        assert!(outside.exists() && note.exists() && !copy.exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// The whole round on a COPY of real saves: GTA6SAVE_TIME_TEST is a data folder made for this test.
    #[test]
    #[ignore = "needs GTA6SAVE_TIME_TEST, a copy of an emulator's data folder"]
    fn goes_back_and_keeps_everything_else() {
        let data = PathBuf::from(std::env::var_os("GTA6SAVE_TIME_TEST").expect("GTA6SAVE_TIME_TEST"));
        let folder = victory::find_save_folder(&data).expect("no saves in it");
        for emu in [Emu::Vodka, Emu::LarpCity, Emu::Victory, Emu::Mandy] {
            let place = Place { emus: vec![emu], folder: folder.clone() };
            let read = || victory_to_ps5::read_victory_saves(Some(&folder), &mut |_: &str| {}).unwrap();
            let others = || -> Vec<(String, Vec<u8>)> {
                let mut v = Vec::new();
                for e in std::fs::read_dir(&folder).unwrap().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with("SARC")) {
                    let slot = e.file_name().to_string_lossy().to_string();
                    if let Some((ver, files)) = victory::read_container(&folder, &slot) {
                        v.extend(files.into_iter().map(|(n, b)| (format!("{slot}/{ver}/{n}"), b)));
                    }
                }
                v.sort();
                v
            };
            let (old, profile) = (read(), others());
            assert!(old.len() >= 2, "two story saves are needed");
            let zip = keep(&place).unwrap();
            assert_eq!(moments(&place)[0].saves.len(), old.len());
            // "play on": the first slot becomes a copy of the second one
            let names: Vec<String> = old.keys().cloned().collect();
            let (a, b) = (&names[0], &names[1]);
            put::install_direct(&folder, &[(a.clone(), old[b].1.clone())], emu, &mut |_: &str| {}).unwrap();
            assert_eq!(read()[a].1, old[b].1);
            // one slot that isn't the changed one: the change stays
            put_back(&place, &zip, Some(&[b.clone()]), &mut |_: &str| {}).unwrap();
            assert_eq!(read()[a].1, old[b].1);
            // everything: as it was, and the changed save is in the copy made before
            let back = put_back(&place, &zip, None, &mut |_: &str| {}).unwrap();
            assert_eq!(back.slots, names);
            assert!(back.skipped.is_empty());
            let after = read();
            assert!(names.iter().all(|n| after[n].1 == old[n].1));
            let before = victory_to_ps5::read_victory_saves(back.before.as_deref(), &mut |_: &str| {}).unwrap();
            assert_eq!(before[a].1, old[b].1);
            assert_eq!(others(), profile, "the profile and settings must not change");
        }
    }
}
