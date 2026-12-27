//! KytyPS5's side. It runs the PS5 build of the game, so it keeps the PS5's own save files (ASAV version 1), in
//! "_SaveData" in the folder it is started from (libs/libSaveData.cpp, the same in its forks):
//!   _SaveData/<title id>/SAVEDATASARCnnnn/SARCnnnn          a story save, with sce_sys/param.bin and blocks.bin
//!   _SaveData/<title id>/sce_sdmemory/<user id>/memory.dat  the autosave (SARC0015), with param.bin beside it
//! param.bin is what the load menu shows (SaveDataParam: title, subtitle, detail, user_param, time), blocks.bin
//! the size (u64). Nothing in them belongs to a PS5 account, so no PS5 save is needed as a template.

use crate::asav;
use crate::files::{self, free_name};
use crate::params;
use crate::places;
use crate::ps5_to_victory::{pad, running, writing, Outcome};
use crate::victory::{self, Emu};
use crate::victory_to_ps5::{list_param, Edition};
use crate::{Error, Log, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SAVE_DATA: &str = "_SaveData";
const AUTOSAVE: &str = "SARC0015";
const MEMORY: &str = "sce_sdmemory";
/// KytyPS5's user ID unless it was changed in its settings (emulatorConfig.h: DEFAULT_USER_ID).
const USER: &str = "1000";
/// The size of the game's memory.dat on a PS5.
const MEMORY_SIZE: usize = 2 * 1024 * 1024;
/// The blocks a PS5 story save has (param.sfo: SAVEDATA_BLOCKS).
const BLOCKS: u64 = 64;

// SaveDataParam: char title[128], sub_title[128], detail[1024]; u32 user_param; i32; i64 mtime; u8[32]
const PARAM_SIZE: usize = 1328;
const SUB_TITLE: std::ops::Range<usize> = 128..256;
const USER_PARAM: std::ops::Range<usize> = 1280..1284;

/// The folders KytyPS5 may have been started from: KytyPS5-Native's data folder on Linux, and every "KytyPS5..." or
/// "KytyPlus..." folder in the usual places.
pub fn data_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    if cfg!(unix) {
        v.extend(places::data_home().map(|d| d.join("KytyPS5-Native").join("data")));
    }
    for start in ["kyty", "gta6kyty"] {
        v.extend(victory::folders_called_with(start, &victory::unzip_parents(), &[SAVE_DATA]).iter().filter_map(|d| d.parent().map(Path::to_path_buf)));
    }
    v
}

/// GTA VI's folder (_SaveData/<title id>) for a chosen folder: KytyPS5's own, its _SaveData, or that folder itself.
/// With more than one edition of the game there, the one played last.
pub fn title_folder(dir: &Path) -> Option<PathBuf> {
    let is_title = |d: &Path| d.file_name().and_then(|n| n.to_str()).is_some_and(|n| Edition::from_id(n).is_some());
    if is_title(dir) && dir.is_dir() && dir.parent().and_then(|p| p.file_name()).is_some_and(|n| n == SAVE_DATA) {
        return Some(dir.to_path_buf());
    }
    let roots = [dir.join(SAVE_DATA), dir.join("data").join(SAVE_DATA), dir.to_path_buf()];
    let root = roots.into_iter().find(|r| r.file_name().is_some_and(|n| n == SAVE_DATA) && r.is_dir())?;
    Edition::ALL.into_iter().map(|e| root.join(e.id())).filter(|d| d.is_dir()).max_by_key(|d| last_change(d))
}

fn last_change(title: &Path) -> Option<SystemTime> {
    let time = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let saves = folders(title).into_iter().map(|d| {
        let name = d.file_name().unwrap_or_default().to_string_lossy().trim_start_matches("SAVEDATA").to_string();
        d.join(name)
    });
    saves.chain(memory_files(title)).filter_map(time).max()
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn memory_files(title: &Path) -> Vec<PathBuf> {
    folders(&title.join(MEMORY)).into_iter().map(|d| d.join("memory.dat")).filter(|p| p.is_file()).collect()
}

/// The PS5 story saves in GTA VI's folder: (slot, file, bytes). With an autosave of more than one user, the newest.
fn story_saves(title: &Path) -> Result<Vec<(String, PathBuf, Vec<u8>)>> {
    let mut out: BTreeMap<String, (u64, PathBuf, Vec<u8>)> = BTreeMap::new();
    let manual = folders(title).into_iter().filter_map(|d| {
        let slot = d.file_name()?.to_str()?.strip_prefix("SAVEDATA").filter(|s| s.starts_with("SARC"))?.to_string();
        Some(d.join(slot)).filter(|f| f.is_file())
    });
    for file in manual.chain(memory_files(title)) {
        let data = std::fs::read(&file)?;
        let Ok(h) = asav::parse_header(&data) else { continue };
        if h.slot.starts_with("SARC") && out.get(&h.slot).is_none_or(|b| h.timestamp > b.0) {
            out.insert(h.slot, (h.timestamp, file, data));
        }
    }
    Ok(out.into_iter().map(|(slot, (_, file, data))| (slot, file, data)).collect())
}

/// KytyPS5's story saves as Xbox saves: {slot: (where it came from, save bytes)}, like read_victory_saves.
pub fn read(title: &Path, log: Log) -> Result<BTreeMap<String, (String, Vec<u8>)>> {
    log(&format!("Reading KytyPS5's saves: {}", title.to_string_lossy()));
    let mut out = BTreeMap::new();
    for (slot, file, raw) in story_saves(title)? {
        let name = file.strip_prefix(title).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        match asav::convert(&params::SAVE, &raw, 1, 2) {
            Ok((f, _)) => {
                out.insert(slot, (name, f));
            }
            Err(e) => log(&format!("  {slot}  SKIPPED: {e}")),
        }
    }
    if out.is_empty() {
        return Err(Error::user(format!("No GTA VI story saves were found in KytyPS5's folder:\n  {}\n\nSave in the game first.", title.to_string_lossy())));
    }
    Ok(out)
}

/// param.bin for a save: the old one with the new name and progress, or a new one like the game's own on a PS5.
fn param(old: Option<Vec<u8>>, title: &str, save: &[u8]) -> Vec<u8> {
    let mut p = old.filter(|o| o.len() == PARAM_SIZE).unwrap_or_else(|| {
        let mut n = vec![0u8; PARAM_SIZE];
        n[..6].copy_from_slice(b"GTA VI");
        n
    });
    let room = SUB_TITLE.len() - 1;
    let end = (0..=title.len().min(room)).rev().find(|&i| title.is_char_boundary(i)).unwrap_or(0);
    p[SUB_TITLE].fill(0);
    p[SUB_TITLE.start..SUB_TITLE.start + end].copy_from_slice(&title.as_bytes()[..end]);
    if let Some(v) = list_param(save) {
        p[USER_PARAM].copy_from_slice(&v);
    }
    p
}

/// Written whole or not at all, like KytyPS5 does it. The time is the save's own: the game lists saves by it.
fn write(path: &Path, data: &[u8], time: SystemTime) -> Result<()> {
    let tmp = PathBuf::from(format!("{}.tmp", path.to_string_lossy()));
    std::fs::write(&tmp, data)?;
    let f = std::fs::File::options().write(true).open(&tmp)?;
    f.set_modified(time)?;
    f.sync_all()?;
    drop(f);
    Ok(std::fs::rename(&tmp, path)?)
}

/// Puts one PS5 save (ASAV version 1) into GTA VI's folder. Returns the file it went to.
fn put(title: &Path, slot: &str, save: &[u8], h: &asav::Header) -> Result<PathBuf> {
    let time = UNIX_EPOCH + Duration::from_secs(h.timestamp);
    if slot == AUTOSAVE {
        // the user who has an autosave already, or KytyPS5's usual one
        let newest = memory_files(title).into_iter().max_by_key(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok());
        let used = newest.and_then(|f| f.parent().map(Path::to_path_buf)).or_else(|| folders(&title.join(MEMORY)).into_iter().next());
        let dir = used.unwrap_or_else(|| title.join(MEMORY).join(USER));
        let file = dir.join("memory.dat");
        let mut data = std::fs::read(&file).ok().filter(|d| !d.is_empty()).unwrap_or_else(|| vec![0; MEMORY_SIZE]);
        let Some(start) = data.get_mut(..save.len()) else {
            return Err(Error::user(format!("{slot}: too big for KytyPS5's autosave file")));
        };
        start.copy_from_slice(save); // the file keeps its size, the rest stays as the game left it
        std::fs::create_dir_all(&dir)?;
        write(&dir.join("param.bin"), &param(std::fs::read(dir.join("param.bin")).ok(), &h.title, save), time)?;
        write(&file, &data, time)?;
        return Ok(file);
    }
    let dir = title.join(format!("SAVEDATA{slot}"));
    let sys = dir.join("sce_sys");
    std::fs::create_dir_all(&sys)?;
    let file = dir.join(slot);
    write(&file, save, time)?;
    if std::fs::metadata(sys.join("blocks.bin")).map(|m| m.len()).ok() != Some(8) {
        write(&sys.join("blocks.bin"), &BLOCKS.to_le_bytes(), time)?;
    }
    // last: KytyPS5 lists a save only when its param.bin is there
    write(&sys.join("param.bin"), &param(std::fs::read(sys.join("param.bin")).ok(), &h.title, save), time)?;
    Ok(file)
}

/// A zip of GTA VI's whole folder, in "save-backups" next to _SaveData, or None when it is empty.
fn backup(title: &Path, why: &str) -> Result<Option<PathBuf>> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
        for e in std::fs::read_dir(dir)? {
            let p = e?.path();
            if p.is_dir() {
                walk(base, &p, out)?;
            } else {
                out.push((p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/"), std::fs::read(&p)?));
            }
        }
        Ok(())
    }
    let kyty = title.parent().and_then(|p| p.parent()).ok_or_else(|| Error::user("KytyPS5's save folder looks wrong."))?;
    let mut found = Vec::new();
    walk(kyty, title, &mut found)?;
    if found.is_empty() {
        return Ok(None);
    }
    found.sort();
    let dir = kyty.join("save-backups");
    std::fs::create_dir_all(&dir)?;
    let out = free_name(&dir.join(format!("KytyPS5 saves {} {}.zip", why, chrono::Local::now().format("%Y-%m-%d %H-%M-%S"))));
    let when = files::zip_now();
    let entries: Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> =
        found.iter().map(|(n, d)| (n.clone(), false, zip::CompressionMethod::Deflated, when, d.as_slice())).collect();
    files::write_zip(&out, &entries)?;
    Ok(Some(out))
}

/// Puts finished saves (name, Xbox save bytes) into KytyPS5, made into PS5 saves again, after a backup and never
/// while it runs.
pub fn install(slots: Vec<(String, Vec<u8>)>, mut skipped: Vec<String>, target: &Path, what: &str, log: Log) -> Result<Outcome> {
    let _writing = writing();
    if let Some(exe) = running(Emu::Kyty.exes()) {
        return Err(Error::user(format!("{exe} is running. Close KytyPS5 (and the game) first, then press Convert again.")));
    }
    let title = title_folder(target).ok_or_else(|| {
        Error::user(format!(
            "KytyPS5's saves for GTA VI weren't found in:\n  {}\n\nChoose the folder with KytyPS5's _SaveData folder in it. Start GTA VI in KytyPS5 once if it has never run,\nso it makes that folder.",
            target.to_string_lossy()
        ))
    })?;
    log(&format!("KytyPS5's saves: {}", title.to_string_lossy()));
    // all of them first: nothing is written when one can't be read
    let mut ready = Vec::new();
    for (slot, xbox) in &slots {
        let (save, h) = asav::convert(&params::SAVE, xbox, 2, 1)?;
        ready.push((slot, save, h));
    }
    let backup = backup(&title, &format!("before {what} import"))?;
    match &backup {
        Some(b) => log(&format!("Backed up KytyPS5's current saves to:\n  {}", b.to_string_lossy())),
        None => log("KytyPS5 has no saves yet, so there was nothing to back up."),
    }
    log("\nPutting the saves into KytyPS5:");
    let mut done = 0;
    for (slot, save, h) in &ready {
        match put(&title, slot, save, h) {
            Ok(file) => {
                log(&format!("  {}  {}  -> {}", slot, pad(&h.title, 32), file.strip_prefix(&title).unwrap_or(&file).to_string_lossy()));
                done += 1;
            }
            Err(e @ Error::User(_)) => {
                log(&format!("  {slot}  SKIPPED: {e}"));
                skipped.push(slot.to_string());
            }
            Err(e) => return Err(e),
        }
    }
    let extra = if skipped.is_empty() { String::new() } else { format!(", {} skipped: {}", skipped.len(), skipped.join(", ")) };
    log(&format!("\n{done} save(s) converted{extra}.\n\nDone! Your saves are in KytyPS5 now:\n  {}\n", title.to_string_lossy()));
    if let Some(b) = &backup {
        log(&format!(
            "To undo: close KytyPS5, delete that folder, and unzip the backup into\n  {}\n(backup: {})\n",
            title.parent().and_then(|p| p.parent()).map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            b.to_string_lossy()
        ));
    }
    Ok(Outcome { zip: title, converted: done, skipped })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn param_bin_is_kytys_struct() {
        let mut save = vec![0u8; 0x200];
        save[0x154..0x158].copy_from_slice(&[1, 2, 3, 4]);
        let p = param(None, "Day Release", &save);
        assert_eq!((p.len(), &p[..7], &p[128..140], &p[1280..1284]), (1328, &b"GTA VI\0"[..], &b"Day Release\0"[..], &[1u8, 2, 3, 4][..]));
        let mut old = p.clone();
        old[256..260].copy_from_slice(b"kept");
        let long = "é".repeat(100); // 200 bytes: cut at a letter, with a zero at the end
        let p = param(Some(old), &long, &save);
        assert_eq!((&p[256..260], p[128 + 126], p[128 + 127]), (&b"kept"[..], 0, 0));
        assert!(std::str::from_utf8(&p[128..128 + 126]).is_ok());
        assert_eq!(param(Some(vec![1; 5]), "x", &save).len(), PARAM_SIZE); // a broken one is made new
    }

    #[test]
    fn the_games_folder_is_found_from_any_of_its_parents() {
        let d = std::env::temp_dir().join(format!("gta6save-kyty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let title = d.join("_SaveData").join("PPSA38500");
        std::fs::create_dir_all(title.join("SAVEDATASARC0000")).unwrap();
        std::fs::create_dir_all(d.join("_SaveData/PPSA99999")).unwrap();
        for p in [d.clone(), d.join("_SaveData"), title.clone()] {
            assert_eq!(title_folder(&p), Some(title.clone()));
        }
        assert_eq!(title_folder(&title.join("SAVEDATASARC0000")), None);
        // a real PS5 save's folder isn't KytyPS5's
        std::fs::create_dir_all(d.join("PS5/PPSA38500")).unwrap();
        assert_eq!(title_folder(&d.join("PS5/PPSA38500")), None);
        std::fs::remove_dir_all(d).unwrap();
    }
}
