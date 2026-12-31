//! PS5 save -> Victory import zip.
//!
//! Give it your PS5 GTA VI save, already decrypted by a PS5 save tool (the zip from Garlic Save
//! Manager, a folder, or a single SARC file). It makes a zip for Victory's F1 menu > IMPORT SAVE:
//! saves/<player>/<title>/<slot>/v1/{0,1,manifest}, plus this PC's Victory profile if it is found.

use crate::asav::{self, HDR};
use crate::files::{self, free_name};
use crate::params;
use crate::victory::{self, build_header_file, build_manifest, slot_folder, Container, Emu};
use crate::victory_to_ps5::Options;
use crate::{Error, Log, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const OUT_NAME: &str = "PS5 save for Victory import.zip";

pub const NEXT_STEPS: &str = "Next: make sure this zip is in the Saves folder next to your game (where Victory puts its\nexport zips). In the game press F1 > IMPORT SAVE, pick it, and restart the game.";
pub const OUT_NAME_MANDY: &str = "PS5 save for Mandy restore.zip";
pub const NEXT_STEPS_MANDY: &str = "Next: close the game. In the Leonida launcher open Saves, press Restore ..., and pick this zip.\nMandy backs up your current saves first. Then start the game and load your save.";

/// The zip name and the next steps for each emulator.
pub fn out_name(emu: Emu) -> &'static str {
    match emu {
        Emu::Victory => OUT_NAME,
        Emu::Mandy => OUT_NAME_MANDY,
        _ => "",
    }
}
pub fn next_steps(emu: Emu) -> String {
    match emu {
        Emu::Victory => NEXT_STEPS.to_string(),
        Emu::Mandy => NEXT_STEPS_MANDY.to_string(),
        e => {
            let d = e.display();
            format!(
                "Next: start the game in {d} and load your save. The saves are already in {d}'s save folder.\n{d}'s old saves were backed up first (the zip named above), and the profile and settings there were kept."
            )
        }
    }
}

/// The encrypted save inside a "SLAYER1" file (chives.dat), if it is one:
/// "SLAYER1\0", u32 version, then entries of (u32 name length, name, u64 size, data).
pub(crate) fn slayer_asav(data: &[u8]) -> Option<(&[u8], &[u8])> {
    if !data.starts_with(b"SLAYER1\0") {
        return None;
    }
    let mut remaining = data.get(12..)?; // magic (8) + version (4)
    while !remaining.is_empty() {
        let (name_len, rest) = remaining.split_first_chunk::<4>()?;
        let (name, rest) = rest.split_at_checked(u32::from_le_bytes(*name_len) as usize)?;
        let (size, rest) = rest.split_first_chunk::<8>()?;
        let (body, next) = rest.split_at_checked(usize::try_from(u64::from_le_bytes(*size)).ok()?)?;
        if body.starts_with(b"ASAV") {
            return Some((name, body));
        }
        remaining = next;
    }
    None
}

/// A save inside a chives.dat, and the readable copy Garlic puts beside it ("SARC0000" or "memory.dat").
pub(crate) struct Wrapped {
    pub sidecar: usize,
    pub beside: Option<usize>,
    /// the save to use: the one inside or, when the readable copy was edited, that one packed again.
    /// An error when the edited copy can't be used: the old save must never be used without saying so.
    pub save: Result<Vec<u8>>,
    /// the file beside it is an encrypted save itself, so the one inside is only a spare
    pub spare: bool,
}

/// Every chives.dat save in `files` (name, bytes), with the copy beside it. When a zip holds two sets of saves
/// under the same names, each chives.dat goes with the copy of its own set.
pub(crate) fn wrapped_saves(files: &[(&str, &[u8])]) -> Vec<Wrapped> {
    let mut out = Vec::new();
    for (i, (path, data)) in files.iter().enumerate() {
        let Some((name, body)) = slayer_asav(data) else { continue };
        let folder = &path[..path.rfind(['/', '\\', '!']).map(|p| p + 1).unwrap_or(0)];
        let target = format!("{}{}", folder, String::from_utf8_lossy(name));
        let set = files[..i].iter().filter(|f| f.0 == *path).count();
        let same: Vec<usize> = (0..files.len()).filter(|&k| k != i && files[k].0 == target).collect();
        let beside = same.get(set).or(same.last()).copied();
        let copy = beside.map(|k| files[k].1).unwrap_or(&[]);
        let save = with_edits(body, copy).map_err(|why| {
            Error::user(format!(
                "{} was changed after it left your PS5, and the changed save can't be used:\n{}.\n\nThe save inside chives.dat is still the old one, so nothing was converted. Undo the change,\nor export the save again.",
                target.replace('\\', "/").rsplit(['/', '!']).take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/"),
                why
            ))
        });
        out.push(Wrapped { sidecar: i, beside, save, spare: copy.starts_with(b"ASAV") });
    }
    out
}

/// `original` as it is, or with the game data of the readable `copy` when that was edited.
fn with_edits(original: &[u8], copy: &[u8]) -> Result<Vec<u8>> {
    let keep = || Ok(original.to_vec());
    let json = strip_start(copy).starts_with(JSON_START);
    if !copy.starts_with(b"JSAV") && !json {
        return keep();
    }
    let Some(old) = asav::decrypt_save(&params::SAVE, original).ok().filter(|r| r.ok) else {
        return keep(); // damaged: the conversion says so
    };
    if json {
        let start = old.jsav.windows(JSON_START.len()).position(|w| w == JSON_START).unwrap_or(0);
        let read = |b: &[u8]| serde_json::from_slice::<serde_json::Value>(strip_end(b)).ok();
        return match (read(&old.jsav[start..]), read(strip_start(copy))) {
            (Some(a), Some(b)) if a == b => keep(),
            _ => Err(Error::other("It is plain JSON now, without the index the game needs")),
        };
    }
    // a copy can be padded with zeros (memory.dat): only the data counts
    let (data, before) = (strip_end(copy), strip_end(&old.jsav));
    if data == before {
        return keep();
    }
    let mut jsav = data.to_vec();
    jsav.resize(data.len() + old.jsav.len() - before.len(), 0);
    asav::rebuild(&params::SAVE, original, &jsav)
}

const JSON_START: &[u8] = b"{\"CodeSaveBlocks\":[";

fn strip_start(b: &[u8]) -> &[u8] {
    &b[b.iter().take_while(|c| [0xEF, 0xBB, 0xBF, b' ', b'\r', b'\n', b'\t'].contains(c)).count()..]
}

fn strip_end(b: &[u8]) -> &[u8] {
    &b[..b.iter().rposition(|&c| c != 0).map(|p| p + 1).unwrap_or(0)]
}

/// Every PS5 story save, wherever it is: {slot: [(label, raw), ...]} with the best copy first, and notes
/// about files that look like GTA VI saves but can't be used.
///   - manual saves:  sdimg_SAVEDATASARCnnnn/SARCnnnn
///   - the autosave:  sdimg_sce_sdmemory/memory.dat  (a 2 MB file; the save is at its start)
///   - backup copies: sdimg_sce_bu_* (used only if the main copy is missing or damaged)
pub fn read_ps5_saves(path: &Path) -> Result<(BTreeMap<String, Vec<(String, Vec<u8>)>>, Vec<String>)> {
    let mut found: BTreeMap<String, Vec<((bool, bool, u64), String, Vec<u8>)>> = BTreeMap::new();
    let mut notes: Vec<String> = Vec::new();
    let files = files::iter_files(path)?;
    // Some PS5 save tools keep the original encrypted save inside chives.dat ("SLAYER1" format), next to a
    // fully decrypted copy: use the original from inside, with the copy's changes if it was edited.
    let mut inside: BTreeMap<usize, (Vec<u8>, bool)> = BTreeMap::new();
    let mut copies = std::collections::HashSet::new();
    for w in wrapped_saves(&files.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect::<Vec<_>>()) {
        if !w.spare {
            copies.extend(w.beside);
        }
        inside.insert(w.sidecar, (w.save?, w.spare));
    }
    for (i, (name, data)) in files.into_iter().enumerate() {
        if copies.contains(&i) {
            continue;
        }
        let (data, spare) = inside.remove(&i).unwrap_or((data, false));
        let short = files::short_name(&name);
        if data.starts_with(b"JSAV") || strip_start(&data).starts_with(JSON_START) {
            notes.push(format!(
                "{} is save data that was already fully decrypted (JSAV/JSON). This tool needs the\n    zip straight from your PS5 save tool (for example Garlic Save Manager).",
                short
            ));
            continue;
        }
        if !data.starts_with(b"ASAV") || data.len() < HDR {
            continue;
        }
        let Ok(hdr) = asav::parse_header(&data) else { continue };
        if !hdr.slot.starts_with("SARC") {
            continue; // Player / settings files: not needed
        }
        if hdr.version == 2 {
            notes.push(format!("{} ({}) is already an Xbox/Victory save, not a PS5 save.", short, hdr.slot));
            continue;
        }
        if hdr.version != 1 {
            notes.push(format!(
                "{} ({}) uses save format version {}, which this tool does not know yet\n    (maybe a newer game update). Please open an issue on GitHub.",
                short, hdr.slot, hdr.version
            ));
            continue;
        }
        if hdr.flags != 0x180 {
            notes.push(format!(
                "{} ({}) has unusual save flags 0x{:X}, which this tool does not know.\n    Please open an issue on GitHub.",
                short, hdr.slot, hdr.flags
            ));
            continue;
        }
        let is_backup = name.replace('\\', "/").contains("sce_bu"); // PS5 backup copies live in sdimg_sce_bu_*
        let label = format!("{}{}", short, if is_backup { " (PS5 backup copy)" } else { "" });
        found.entry(hdr.slot.clone()).or_default().push(((!is_backup, !spare, hdr.timestamp), label, data));
    }
    notes.sort();
    notes.dedup();
    if found.is_empty() {
        if !notes.is_empty() {
            return Err(Error::user(format!(
                "No PS5 story saves this tool can use were found in:\n  {}\n\n- {}",
                path.to_string_lossy(),
                notes.join("\n- ")
            )));
        }
        return Err(Error::user(format!(
            "No PS5 GTA VI story saves (SARC files) were found in:\n  {}\n\nIt has to be your PS5 save AFTER decrypting it.\n\nGet the decrypted one in Garlic Save Manager: BROWSE > the dots next to GTA VI >\nExport All Decrypted. That gives PPSA38500_saves_dec.zip, with folders like\n'sdimg_SAVEDATASARC0000' that have a file called 'SARC0000' inside.\n(Export All Saves gives PPSA38500_saves.zip, which is still encrypted.)",
            path.to_string_lossy()
        )));
    }
    let mut out = BTreeMap::new();
    for (slot, mut cands) in found {
        cands.sort_by(|a, b| b.0.cmp(&a.0)); // main copy first, then newest (stable)
        out.insert(slot, cands.into_iter().map(|(_, l, d)| (l, d)).collect());
    }
    Ok((out, notes))
}

/// The zip Victory's F1 > IMPORT SAVE reads (no 'storage' folder, so Victory keeps the player's own), or
/// for Mandy the zip its launcher's Saves > Restore reads: the same files, with paths starting at the user
/// folder ("<user>/<scid>/<container>/v<N>/<file>") and no folder entries, as Mandy's restore checks.
pub fn write_import_zip(out: &Path, slots: &[(String, Vec<u8>)], keep: &[Container], emu: Emu) -> Result<()> {
    let root = match emu {
        Emu::Victory => victory::zip_root(),
        _ => format!("{}/{}/", victory::VICTORY_USER, victory::VICTORY_SCID),
    };
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (slot, ver, data) in keep {
        for (fname, bytes) in data {
            files.push((format!("{}{}/{}/{}", root, slot, ver, fname), bytes.clone()));
        }
    }
    for (name, f0) in slots {
        let base = format!("{}{}/v1/", root, slot_folder(name));
        files.push((format!("{}0", base), f0.clone()));
        files.push((format!("{}1", base), build_header_file(f0)));
        files.push((format!("{}manifest", base), build_manifest(name)));
    }
    let mut dirs: Vec<String> = files
        .iter()
        .flat_map(|(p, _)| {
            let parts: Vec<&str> = p.split('/').collect();
            (1..parts.len()).map(move |i| format!("{}/", parts[..i].join("/"))).collect::<Vec<_>>()
        })
        .collect();
    dirs.sort();
    dirs.dedup();
    let when = files::zip_now();
    let mut entries: Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> = Vec::new();
    if emu == Emu::Victory {
        for d in &dirs {
            entries.push((d.clone(), true, zip::CompressionMethod::Stored, when, &[]));
        }
    }
    for (p, data) in &files {
        entries.push((p.clone(), false, zip::CompressionMethod::Deflated, when, data.as_slice()));
    }
    files::write_zip(out, &entries)
}

/// target: a folder (the game's Saves folder, or the game folder itself) or a .zip file name.
pub fn output_path(target: &Path, emu: Emu) -> Result<PathBuf> {
    if target.to_string_lossy().to_lowercase().ends_with(".zip") {
        return Ok(target.to_path_buf());
    }
    let mut t = target.to_path_buf();
    if t.join("game_scarlett_master.exe").is_file() {
        t = t.join("Saves"); // the game folder was chosen: use its Saves folder
    }
    std::fs::create_dir_all(&t)?;
    Ok(free_name(&t.join(out_name(emu))))
}

pub struct Outcome {
    pub zip: PathBuf,
    pub converted: usize,
    pub skipped: Vec<String>,
}

pub(crate) fn pad(s: &str, w: usize) -> String {
    format!("{:<w$}", s, w = w)
}

/// Held while saves are written into an emulator, so a conversion, the Time Machine and Auto Sync never write at
/// the same time.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn writing() -> std::sync::MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(|e| e.into_inner())
}

/// The first of these programs that is running, if any.
pub fn running(exes: &[&str]) -> Option<String> {
    exes.iter().find(|e| is_running(e)).map(|e| e.to_string())
}

/// The exe names of all running programs, asked from Windows itself. None when Windows won't say.
#[cfg(windows)]
pub(crate) fn running_programs() -> Option<Vec<String>> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    let mut names = Vec::new();
    // SAFETY: the snapshot handle is checked and closed once, and the entry has its size set as Windows asks
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            names.push(String::from_utf16_lossy(&e.szExeFile[..len]));
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    (!names.is_empty()).then_some(names)
}

/// True when a program with this exe name is running (Linux: /proc, where Wine's programs show up too).
pub fn is_running(exe: &str) -> bool {
    #[cfg(windows)]
    return running_programs().is_some_and(|all| all.iter().any(|n| n.eq_ignore_ascii_case(exe)));
    #[cfg(target_os = "linux")]
    return crate::places::runs_in(Path::new("/proc"), exe);
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = exe;
        false
    }
}

/// A direct emulator's (VODKA's, LarpCity's, ...) container folder inside `target` (its data folder, the folder
/// holding it, or any folder above or at the saves), made if it has no saves yet but its title folder is there.
pub(crate) fn direct_folder(target: &Path, emu: Emu) -> Result<PathBuf> {
    if let Some(f) = victory::find_save_folder(target) {
        return Ok(f);
    }
    for base in [target.to_path_buf(), target.join("data")] {
        let title = base.join(victory::TITLE_ID);
        if title.is_dir() {
            let f = title.join("saves").join(victory::VICTORY_USER).join(victory::VICTORY_SCID);
            std::fs::create_dir_all(&f)?;
            return Ok(f);
        }
    }
    let e = emu.display();
    Err(Error::user(format!(
        "{e}'s save folder wasn't found in:\n  {}\n\nChoose {e}'s data folder ({}). Start the game in {e} once\nif it has never run, so it makes its folders.",
        target.to_string_lossy(),
        emu.data_hint()
    )))
}

/// Where the backups of a save folder go: <...>\data\7952987A\saves\<user>\<scid> -> <...>\save-backups
/// (next to "data", so the emulator never reads it).
pub(crate) fn backups_folder(folder: &Path) -> PathBuf {
    let data = folder.ancestors().nth(4).unwrap_or(folder);
    data.parent().unwrap_or(data).join("save-backups")
}

/// A zip of every container in the emulator's save folder (paths from the user folder, like a Mandy backup),
/// in "save-backups\" next to its data folder. `why` goes into the zip's name ("before PS5 import").
/// Returns its path, or None when there was nothing to save.
pub(crate) fn backup_direct(folder: &Path, emu: Emu, why: &str) -> Result<Option<PathBuf>> {
    let saves = folder
        .parent()
        .and_then(|p| p.parent())
        .ok_or_else(|| Error::user(format!("{}'s save folder looks wrong.", emu.display())))?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
        let mut entries: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out)?;
            } else {
                let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                out.push((rel, std::fs::read(&p)?));
            }
        }
        Ok(())
    }
    walk(saves, folder, &mut files)?;
    if files.is_empty() {
        return Ok(None);
    }
    let dir = backups_folder(folder);
    std::fs::create_dir_all(&dir)?;
    let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M-%S");
    let tag = if emu == Emu::Other { "Emulator" } else { emu.display() };
    let out = free_name(&dir.join(format!("{} saves {} {}.zip", tag, why, stamp)));
    let when = files::zip_now();
    let entries: Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> =
        files.iter().map(|(n, d)| (n.clone(), false, zip::CompressionMethod::Deflated, when, d.as_slice())).collect();
    files::write_zip(&out, &entries)?;
    Ok(Some(out))
}

/// The files of one version of a story save's container (name, bytes), the manifest last.
pub fn build_slot_files(name: &str, f0: &[u8], emu: Emu) -> Vec<(&'static str, Vec<u8>)> {
    let mut v = vec![("0", f0.to_vec()), ("1", build_header_file(f0))];
    if emu.writes_blobs() {
        v.push(("blobs", 2u32.to_le_bytes().to_vec())); // blobs "0" and "1"
    }
    v.push(("manifest", build_manifest(name)));
    v
}

/// Puts the converted saves into the emulator's save folder the way it commits a save itself: a new version
/// one higher than any there (it loads the highest complete version and removes older ones), written as
/// "v<N>.new" and made live with one rename. LarpCity also keeps the number of blobs (u32 LE) in a "blobs"
/// file next to the manifest. The profile and settings containers are not touched.
pub(crate) fn install_direct(folder: &Path, slots: &[(String, Vec<u8>)], emu: Emu, log: Log) -> Result<()> {
    for (name, f0) in slots {
        let dir = folder.join(slot_folder(name));
        std::fs::create_dir_all(&dir)?;
        let highest = std::fs::read_dir(&dir)?
            .flatten()
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                let n = n.strip_suffix(".new").unwrap_or(&n).to_string();
                n.strip_prefix('v').filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| d.parse::<u64>().ok())
            })
            .max()
            .unwrap_or(0);
        let v = highest + 1;
        let staged = dir.join(format!("v{}.new", v));
        if staged.exists() {
            std::fs::remove_dir_all(&staged)?;
        }
        std::fs::create_dir_all(&staged)?;
        for (file, data) in build_slot_files(name, f0, emu) {
            std::fs::write(staged.join(file), data)?;
        }
        std::fs::rename(&staged, dir.join(format!("v{}", v)))?;
        log(&format!("  {}  -> {}\\v{}", name, slot_folder(name), v));
    }
    Ok(())
}

/// The whole conversion. target: where to save (a folder, or a .zip name); emu: any emulator (for the direct
/// ones: their data folder; the saves are put straight into it).
pub fn run(ps5_path: &Path, target: &Path, emu: Emu, opts: Options, log: Log) -> Result<Outcome> {
    let (slots, skipped) = convert_ps5(ps5_path, opts, log)?;
    deliver(slots, skipped, target, emu, "PS5", log)
}

/// Every PS5 story save in `ps5_path` made into an Xbox save (name, Xbox save bytes), each one decrypted again
/// and checked; the names of the ones that couldn't be converted.
pub fn convert_ps5(ps5_path: &Path, opts: Options, log: Log) -> Result<(Vec<(String, Vec<u8>)>, Vec<String>)> {
    log(&format!("Reading PS5 save: {}", ps5_path.to_string_lossy()));
    let (mut ps5, notes) = read_ps5_saves(ps5_path)?;
    log(&format!("  found {} story save(s)", ps5.len()));
    opts.only_picked(&mut ps5, log)?;
    for n in &notes {
        log(&format!("  note: {}", n));
    }
    log("");
    let (mut slots, mut skipped) = (Vec::new(), Vec::new());
    log("Converting:");
    for (name, candidates) in &ps5 {
        let mut done = false;
        for (label, raw) in candidates {
            match asav::convert(&params::SAVE, raw, 1, 2) {
                Ok((f0, hdr)) => {
                    log(&format!("  {}  {}  {}  OK  (from {})", name, files::local_time(hdr.timestamp), pad(&hdr.title, 32), label));
                    slots.push((name.clone(), f0));
                    done = true;
                    break;
                }
                Err(e) => log(&format!("  {}  copy '{}' is damaged ({}), trying the next copy...", name, label, e)),
            }
        }
        if !done {
            log(&format!("  {}  SKIPPED: no undamaged copy of this save was found", name));
            skipped.push(name.clone());
        }
    }
    if slots.is_empty() {
        return Err(Error::user(
            "None of the PS5 saves could be converted, so no zip was made.\n\nIf your saves are not damaged, they may come from a game region or update this tool\ndoes not support yet. Please open an issue on GitHub with the messages above.",
        ));
    }
    if !skipped.is_empty() {
        log("\nNote: if a save was skipped but works on your PS5, please open an issue on GitHub.");
    }
    log("");
    Ok((slots, skipped))
}

/// The saves already in a direct emulator's folder must read with this tool's layout (folder name = name +
/// FNV hash, a complete committed version), so nothing is written into a build that keeps them another way.
/// For "another emulator" there must be at least one, so the layout is known to be the same.
pub(crate) fn check_layout(folder: &Path, emu: Emu) -> Result<()> {
    let (mut good, mut bad) = (0, Vec::new());
    for e in std::fs::read_dir(folder)?.flatten() {
        let slot = e.file_name().to_string_lossy().to_string();
        if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) || !slot.contains('~') {
            continue;
        }
        let name = slot.split('~').next().unwrap_or("").to_string();
        if slot.eq_ignore_ascii_case(&slot_folder(&name)) && victory::read_container(folder, &slot).is_some() {
            good += 1;
        } else {
            bad.push(slot);
        }
    }
    let e = emu.display();
    if good == 0 && !bad.is_empty() {
        return Err(Error::user(format!(
            "The saves in {e}'s folder use a layout this tool does not know ({}).\nStopping so nothing gets broken. Please open an issue on GitHub.",
            bad.join(", ")
        )));
    }
    if good == 0 && emu == Emu::Other {
        return Err(Error::user(format!(
            "There are no saves in that folder yet:\n  {}\n\nStart the game in your emulator and save once, so this tool can check that it keeps its saves\nthe same way, then press Convert again.",
            folder.to_string_lossy()
        )));
    }
    Ok(())
}

/// Puts finished saves (name, Xbox save bytes) into the emulator: straight into its save folder for the
/// direct ones (after a backup, never while it runs), or as Victory's / Mandy's import zip. `what` names
/// where the saves came from ("PS5", "VODKA", ...), for the backup's name.
pub fn deliver(slots: Vec<(String, Vec<u8>)>, skipped: Vec<String>, target: &Path, emu: Emu, what: &str, log: Log) -> Result<Outcome> {
    if emu == Emu::Kyty {
        return crate::kyty::install(slots, skipped, target, what, log);
    }
    let extra = if skipped.is_empty() { String::new() } else { format!(", {} skipped: {}", skipped.len(), skipped.join(", ")) };
    if emu.is_direct() {
        let _writing = writing();
        let e = emu.display();
        if let Some(exe) = running(emu.exes()) {
            // PengVIn is no Windows program
            let exe = if emu == Emu::PengVin { emu.display().to_string() } else { exe };
            return Err(Error::user(format!("{exe} is running. Close the emulator (and the game) first, then press Convert again.")));
        }
        let folder = direct_folder(target, emu)?;
        log(&format!("{e}'s saves: {}", folder.to_string_lossy()));
        check_layout(&folder, emu)?;
        let backup = backup_direct(&folder, emu, &format!("before {} import", what))?;
        match &backup {
            Some(b) => log(&format!("Backed up {e}'s current saves to:\n  {}", b.to_string_lossy())),
            None => log(&format!("{e} has no saves yet, so there was nothing to back up.")),
        }
        log(&format!("\nPutting the saves into {e}:"));
        install_direct(&folder, &slots, emu, log)?;
        log(&format!("\n{} save(s) converted{}.", slots.len(), extra));
        log(&format!("\nDone! Your saves are in {e} now:\n  {}\n", folder.to_string_lossy()));
        if let Some(other) = victory::other_playthrough(&folder) {
            log(&format!("{e} shows {other} now. Your new saves are in the first playthrough, on page 1:\nchoose that one in {e}'s menu to see them.\n"));
        }
        if let Some(b) = &backup {
            log(&format!("To undo: close {e}, empty that folder, and unzip the backup into\n  {}\n(backup: {})\n",
                folder.parent().and_then(|p| p.parent()).map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
                b.to_string_lossy()));
        }
        return Ok(Outcome { zip: folder, converted: slots.len(), skipped });
    }
    let keep = victory::read_profile(emu, log)?;
    let out = output_path(target, emu)?;
    write_import_zip(&out, &slots, &keep, emu)?;
    log(&format!("\n{} save(s) converted{}.", slots.len(), extra));
    if emu == Emu::Mandy {
        log(&format!("\nDone! Your file for Mandy's Saves > Restore is:\n  {}\n", out.to_string_lossy()));
    } else {
        log(&format!("\nDone! Your import file is:\n  {}\n", out.to_string_lossy()));
    }
    Ok(Outcome { zip: out, converted: slots.len(), skipped })
}

#[cfg(all(test, windows))]
mod running_tests {
    use super::{is_running, running};

    #[test]
    fn finds_this_program_and_not_a_made_up_one() {
        let me = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_string();
        assert!(is_running(&me) && is_running(&me.to_uppercase()));
        assert_eq!(running(&["no-such-program-1f3a.exe", &me]), Some(me.clone()));
        assert_eq!(running(&["no-such-program-1f3a.exe"]), None);
    }
}
