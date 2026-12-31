//! Victory (Xbox) save -> PS5 save. The opposite of ps5_to_victory.
//!
//! Give it your Victory saves (this PC's, or a zip from F1 > EXPORT SAVE) and your own decrypted PS5 save
//! (the zip from Garlic Save Manager) as the template: a PS5 save holds files only your PS5 account can
//! make. It writes a zip with only the save folders Garlic Save Manager's IMPORT needs: one per story save
//! (the PS5's main copy, not its sce_bu_ backup copy), plus "HOW TO IMPORT INTO GARLIC.txt".
//! Per story save it changes: the save file (SARCnnnn, or memory.dat for the autosave) and what the PS5
//! load menu shows (SUBTITLE and SAVEDATA_LIST_PARAM in sce_sys/param.sfo).

use crate::asav::{self, HDR};
use crate::files::{self, free_name};
use crate::params;
use crate::ps5_to_victory::{pad, slayer_asav, wrapped_saves};
use crate::victory;
use crate::{Error, Log, Result};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub const OUT_NAME: &str = "Victory save for PS5 (Garlic import).zip";
pub const OUT_NAME_NORMAL: &str = "Victory save for PS5 (garlicsaves.com).zip";
pub const HOW_TO: &str = "HOW TO IMPORT INTO GARLIC.txt";
pub const HOW_TO_NORMAL: &str = "HOW TO PUT IT ON YOUR PS5 (garlicsaves.com).txt";
pub const AUTOSAVE: &str = "SARC0015"; // on PS5 it lives in sce_sdmemory/memory.dat

/// Which PS5 the saves go to, which decides the steps to put them on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Console {
    /// a jailbroken PS5: Garlic Save Manager's IMPORT (tested on a real PS5)
    Jailbroken,
    /// a normal PS5: encrypt on garlicsaves.com with your account ID, then put it on the PS5
    Normal,
}

/// How the save folders are packed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pack {
    /// one zip with all the save folders in one top folder
    AllInOne,
    /// one zip per save (garlicsaves.com's Encrypt takes one save per zip), all in one folder
    PerSave,
}

/// The PS5 editions of GTA VI: the same game and the same saves, but each edition only sees saves with its own ID.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edition {
    Us,
    Australia,
    Japan,
}

impl Edition {
    pub const ALL: [Edition; 3] = [Edition::Us, Edition::Australia, Edition::Japan];
    pub fn id(self) -> &'static str {
        match self {
            Edition::Us => "PPSA01547",
            Edition::Australia => "PPSA38500",
            Edition::Japan => "PPSA29660",
        }
    }
    pub fn place(self) -> &'static str {
        match self {
            Edition::Us => "US / Europe",
            Edition::Australia => "Australia / NZ",
            Edition::Japan => "Japan",
        }
    }
    pub fn from_id(id: &str) -> Option<Edition> {
        Edition::ALL.into_iter().find(|e| e.id().eq_ignore_ascii_case(id.trim()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    pub console: Console,
    pub pack: Pack,
    /// PS5 to PS5 only: the edition the saves go to
    pub edition: Option<Edition>,
    /// to the Xbox only: take the cloud's lock from the device that holds it (xbox::send)
    pub take_over: bool,
    /// the slots that stay behind: a bit for each (slot_bit)
    pub leave_out: u32,
}

/// SARC0000 is 1, SARC0001 is 2, SARC0002 is 4, ...; 0 for a name that isn't a story save's.
pub fn slot_bit(slot: &str) -> u32 {
    slot.strip_prefix("SARC").and_then(|n| n.parse::<u32>().ok()).and_then(|n| 1u32.checked_shl(n)).unwrap_or(0)
}

impl Default for Options {
    fn default() -> Self {
        Options::for_console(Console::Jailbroken)
    }
}

impl Options {
    /// The usual way for each PS5: all in one for Garlic's IMPORT, one zip per save for garlicsaves.com.
    pub fn for_console(console: Console) -> Self {
        Options { console, pack: if console == Console::Jailbroken { Pack::AllInOne } else { Pack::PerSave }, edition: None, take_over: false, leave_out: 0 }
    }
    /// Takes the slots that stay behind out of `saves`. An error when none is left.
    pub fn only_picked<T>(&self, saves: &mut BTreeMap<String, T>, log: Log) -> Result<()> {
        let left: Vec<String> = saves.keys().filter(|k| self.leave_out & slot_bit(k) != 0).cloned().collect();
        if left.is_empty() {
            return Ok(());
        }
        saves.retain(|k, _| !left.contains(k));
        log(&format!("  not picked, so left out: {}", left.join(", ")));
        if saves.is_empty() {
            return Err(Error::user("None of the saves you picked are there, so nothing was changed."));
        }
        Ok(())
    }
    pub fn out_name(&self) -> String {
        match (self.edition, self.console) {
            (None, Console::Jailbroken) => OUT_NAME.to_string(),
            (None, Console::Normal) => OUT_NAME_NORMAL.to_string(),
            (Some(e), Console::Jailbroken) => format!("PS5 save for {} (Garlic import).zip", e.id()),
            (Some(e), Console::Normal) => format!("PS5 save for {} (garlicsaves.com).zip", e.id()),
        }
    }
    fn how_to_name(&self) -> &'static str {
        match self.console {
            Console::Jailbroken => HOW_TO,
            Console::Normal => HOW_TO_NORMAL,
        }
    }
}

/// The folder the saves are in, inside a zip made here: the game's ID.
pub fn top_folder(made: &Path) -> String {
    let first = std::fs::read(made).ok().and_then(|d| files::read_zip(&d).ok()).and_then(|e| e.into_iter().next());
    first.and_then(|e| e.name.split_once('/').map(|x| x.0.to_string())).unwrap_or_else(|| Edition::Australia.id().to_string())
}

/// What to do next: (the main step, the details). `n` = number of saves; `made` = the zip or folder made here.
pub fn next_steps(o: Options, n: usize, made: &Path) -> (String, String) {
    let top = if o.pack == Pack::AllInOne { top_folder(made) } else { String::new() };
    let s = if n == 1 { "" } else { "s" };
    match (o.console, o.pack) {
        (Console::Jailbroken, Pack::AllInOne) => (
            format!("Next: unzip it and open the folder inside ({}). Select all {} folder{} in it (Ctrl+A) and drag them together onto Garlic Save Manager's IMPORT page.", top, n, s),
            format!("Don't drag the {} folder itself. The how-to file in the zip says which save each folder is. Keep a copy of your original PS5 save.", top),
        ),
        (Console::Jailbroken, Pack::PerSave) => (
            format!("Next: in this folder, unzip all {} zip{} (select them, right-click, Extract). Then drag all the sdimg_ folders together onto Garlic Save Manager's IMPORT page.", n, s),
            "Each zip holds one save. The how-to file in the folder says which save each zip is. Keep a copy of your original PS5 save.".to_string(),
        ),
        (Console::Normal, Pack::PerSave) => (
            format!("Next: open garlicsaves.com › Encrypt, pick your profile (your account ID), and upload the {} zip{} in this folder one at a time. Download each encrypted save and put it on your PS5 the way garlicsaves.com shows.", n, s),
            "Each zip holds one save, as garlicsaves.com wants. Keep a copy of your original PS5 save.".to_string(),
        ),
        (Console::Normal, Pack::AllInOne) => (
            format!("Next: garlicsaves.com › Encrypt takes one save at a time. Unzip this zip, open the {} folder, and upload its {} sdimg_ folder{} one by one with \"browse folder\".", top, n, s),
            "Tip: choose \"One zip per save\" to get ready-to-upload zips instead. Keep a copy of your original PS5 save.".to_string(),
        ),
    }
}

/// The steps in the how-to file, with the saves it holds: (slot, folder, title, zip name if one zip per save).
fn how_to(o: Options, top: &str, import: &[(String, String, String, String)]) -> String {
    let mut t = String::new();
    let line = |t: &mut String, x: &str| {
        t.push_str(x);
        t.push_str("\r\n");
    };
    let n = import.len();
    let what = match o.edition {
        None => "your Victory saves".to_string(),
        Some(e) => format!("your PS5 saves, now for {} ({})", e.id(), e.place()),
    };
    let heading = |t: &mut String, x: String| {
        t.push_str(&format!("{}\r\n{}\r\n", x, "=".repeat(x.len())));
    };
    match o.console {
        Console::Jailbroken => {
            heading(&mut t, format!("GTA VI: {what}, ready to import into your JAILBROKEN PS5 with Garlic Save Manager"));
            line(&mut t, "");
            line(&mut t, "Before you start: keep a copy of your original PS5 save (the zip Garlic gave you when you decrypted it).");
            line(&mut t, "");
            if o.pack == Pack::AllInOne {
                line(&mut t, &format!("1. Unzip this zip and open the \"{}\" folder inside it.", top));
                line(&mut t, &format!("2. Select ALL {} folder(s) in it (click one, then press Ctrl+A).", n));
            } else {
                line(&mut t, &format!("1. In this folder, unzip all {} zip(s): select them, right-click, Extract (each holds one save folder).", n));
                line(&mut t, &format!("2. Select ALL {} sdimg_ folder(s) you got (click one, then Ctrl+click the others).", n));
            }
            line(&mut t, "3. In Garlic Save Manager, open the IMPORT tab and drag the selected folders onto it, all together.");
            line(&mut t, "   Garlic imports each folder as its own save and replaces that slot on your PS5.");
            line(&mut t, &format!("   Do NOT drag the \"{}\" folder itself: Garlic would say \"Folder must contain one sce_sys/param.sfo\".", top));
            line(&mut t, "4. Start the game and load your save.");
        }
        Console::Normal => {
            heading(&mut t, format!("GTA VI: {what}, ready to encrypt on garlicsaves.com for a NORMAL (not jailbroken) PS5"));
            line(&mut t, "");
            line(&mut t, "Before you start: keep a copy of your original PS5 save.");
            line(&mut t, "");
            line(&mut t, "1. Open https://garlicsaves.com/encrypt and pick your profile (PROFILE / ACCOUNT ID): it must be the PS5");
            line(&mut t, "   account the save goes to.");
            if o.pack == Pack::PerSave {
                line(&mut t, &format!("2. Upload ONE zip from this folder (\"browse zip\") and press Encrypt. Do it for each of the {} zip(s).", n));
            } else {
                line(&mut t, &format!("2. Unzip this zip and open the \"{}\" folder. garlicsaves.com takes ONE save at a time, so upload", top));
                line(&mut t, &format!("   each of its {} sdimg_ folder(s) on its own (\"browse folder\") and press Encrypt each time.", n));
            }
            line(&mut t, "3. Download each encrypted save and put it on your PS5 the way garlicsaves.com shows.");
            line(&mut t, "4. Start the game and load your save.");
        }
    }
    line(&mut t, "");
    line(&mut t, if o.pack == Pack::PerSave { "What each zip is:" } else { "What each folder is:" });
    for (slot, folder, title, zip) in import {
        let what = if slot == AUTOSAVE { "autosave" } else { "story save" };
        let name = if o.pack == Pack::PerSave { zip.as_str() } else { folder.as_str() };
        line(&mut t, &format!("  {}  ->  {} ({}, {})", name, title, what, slot));
    }
    line(&mut t, "");
    if o.edition.is_some() {
        line(&mut t, "Keep your original zip.");
        line(&mut t, "");
        line(&mut t, "Only the game's ID was changed. Your story progress is the same, byte for byte.");
        line(&mut t, "Not included, on purpose: your PS5 profile and settings. The game makes its own.");
        line(&mut t, "");
        line(&mut t, "Made with https://github.com/Noamb15/gta6-save-to-anything");
        return t;
    }
    line(&mut t, "Not included, on purpose (they stay as they are on your PS5, and you don't need them):");
    line(&mut t, "  sdimg_SAVEDATAPlayer                   your PS5 profile, not story progress. Victory's profile is laid out");
    line(&mut t, "                                         differently (the PS5 one has extra PS5-only fields), so your PS5 keeps its own.");
    line(&mut t, "  sdimg_SAVEDATASettingsProfileSettings  your PS5 game settings. Victory has no such save (it uses settings.xml).");
    line(&mut t, "  sdimg_SAVEDATA00                       an empty save the game makes: just a name, with no save data in it.");
    line(&mut t, "  sdimg_sce_bu_...                       the PS5's backup copies. They point at the same slots as the saves above.");
    line(&mut t, "  any slot Victory has no save for.");
    line(&mut t, "");
    line(&mut t, "Made with https://github.com/Noamb15/gta6-save-to-anything");
    t
}

/// A file name made from a save's title (no characters Windows doesn't allow in names).
fn safe_name(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    out = out.trim().trim_end_matches('.').to_string();
    out.chars().take(80).collect()
}

/// `path`, or "path (2)", "path (3)"... if it's taken (for a folder).
fn free_dir(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let base = path.to_string_lossy().to_string();
    (2..).map(|n| PathBuf::from(format!("{} ({})", base, n))).find(|p| !p.exists()).unwrap()
}

fn parent(name: &str) -> &str {
    name.trim_end_matches('/').rsplit_once('/').map(|x| x.0).unwrap_or("")
}

/// A quick look at a chosen zip/folder: "ps5" (decrypted PS5 save), "victory" (Victory save) or None.
pub fn zip_kind(path: &Path) -> Option<&'static str> {
    let names: Vec<String> = if path.is_dir() {
        files::iter_files(path).ok()?.into_iter().map(|(n, _)| n.replace('\\', "/")).collect()
    } else {
        let data = std::fs::read(path).ok()?;
        files::read_zip(&data).ok()?.into_iter().map(|e| e.name).collect()
    };
    if names.iter().any(|n| n.contains("sdimg_")) {
        Some("ps5")
    } else if names.iter().any(|n| n.starts_with("saves/") || n.contains("/saves/") || is_container_file(n)) {
        Some("victory")
    } else {
        None
    }
}

/// "<...>/SARC0000~<hash>/v<N>/0": a story save's data file in Victory's / Mandy's layout.
fn is_container_file(n: &str) -> bool {
    let parts: Vec<&str> = n.split('/').collect();
    parts.len() >= 3
        && parts[parts.len() - 1] == "0"
        && parts[parts.len() - 2].strip_prefix('v').map(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).unwrap_or(false)
        && parts[parts.len() - 3].contains('~')
}

/// The story saves in an emulator's save folder (…\saves\<user>\<scid>): the newest complete version of each.
fn read_save_folder(folder: &Path, found: &mut BTreeMap<String, (String, Vec<u8>)>, log: Log) -> Result<()> {
    if let Some(other) = victory::other_playthrough(folder) {
        log(&format!("  note: the emulator shows {other} now. The app reads the first playthrough's saves on page 1."));
    }
    let mut slots: Vec<String> = std::fs::read_dir(folder)?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    slots.sort();
    for slot in slots {
        if !slot.starts_with("SARC") || !slot.contains('~') {
            continue;
        }
        let name = slot.split('~').next().unwrap().to_string();
        match victory::read_container(folder, &slot) {
            None => log(&format!("  note: {} could not be read cleanly (is the game saving right now?), skipped", name)),
            Some((ver, files)) => {
                found.insert(name.clone(), (format!("{}/{}", name, ver), files["0"].clone()));
            }
        }
    }
    Ok(())
}

/// {slot: (description, Xbox save bytes)} from this PC's Victory saves (source None), or from a Victory
/// export zip, a Mandy backup zip, or a save folder of either emulator.
pub fn read_victory_saves(source: Option<&Path>, log: Log) -> Result<BTreeMap<String, (String, Vec<u8>)>> {
    if let Some(title) = source.and_then(crate::kyty::title_folder) {
        return crate::kyty::read(&title, log); // PS5 saves, made into Xbox saves
    }
    let mut found: BTreeMap<String, (String, Vec<u8>)> = BTreeMap::new();
    let folder = match source {
        None => Some(victory::victory_save_folder().ok_or_else(|| {
            Error::user("No Victory saves found on this PC.\nStart the game in Victory and save, or choose a zip from F1 > EXPORT SAVE.")
        })?),
        Some(src) if src.is_dir() => victory::find_save_folder(src),
        Some(_) => None,
    };
    match (source, folder) {
        (None, Some(folder)) => {
            log(&format!("Reading this PC's Victory saves: {}", folder.to_string_lossy()));
            read_save_folder(&folder, &mut found, log)?;
        }
        (Some(_), Some(folder)) => {
            log(&format!("Reading the saves in: {}", folder.to_string_lossy()));
            read_save_folder(&folder, &mut found, log)?;
        }
        (None, None) => unreachable!(),
        (Some(src), None) => {
            log(&format!("Reading saves: {}", src.to_string_lossy()));
            let mut best: BTreeMap<String, (u64, String, Vec<u8>)> = BTreeMap::new();
            for (name, data) in files::iter_files(src)? {
                let norm = name.replace('\\', "/");
                let after = norm.rsplit('!').next().unwrap_or(&norm);
                let parts: Vec<&str> = after.split('/').collect();
                if parts.len() < 3 || parts[parts.len() - 1] != "0" {
                    continue;
                }
                // PengVIn's and WingVIn's other playthroughs have saves with the same names
                if parts.iter().any(|p| p.ends_with(victory::PLAYTHROUGHS)) {
                    continue;
                }
                let v = parts[parts.len() - 2];
                let Some(ver) = v.strip_prefix('v').filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| d.parse::<u64>().ok())
                else {
                    continue;
                };
                let slot = parts[parts.len() - 3];
                if !slot.starts_with("SARC") || !slot.contains('~') || !data.starts_with(b"ASAV") {
                    continue;
                }
                let n = slot.split('~').next().unwrap().to_string();
                if best.get(&n).map(|b| ver > b.0).unwrap_or(true) {
                    best.insert(n.clone(), (ver, format!("{}/v{}", n, ver), data));
                }
            }
            found = best.into_iter().map(|(n, (_, d, data))| (n, (d, data))).collect();
        }
    }
    if found.is_empty() {
        if let Some(src) = source {
            if files::iter_files(src).map(|v| v.iter().any(|(n, _)| n.contains("sdimg_"))).unwrap_or(false) {
                return Err(Error::user(
                    "The zip you chose as your emulator saves is a PS5 save, not a PC emulator save.\nUse your emulator's saves folder (step 1 fills it in by itself),\nor a save zip from it (Victory: F1 > EXPORT SAVE).",
                ));
            }
        }
        return Err(Error::user("No GTA VI story saves (SARC) were found there.\nSave in the game first, or choose the emulator's data folder or a save zip (Victory: F1 > EXPORT SAVE)."));
    }
    Ok(found)
}

/// One entry of the PS5 save (template): name, how it was stored, and its bytes.
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub method: zip::CompressionMethod,
    pub modified: Option<zip::DateTime>,
    pub data: Vec<u8>,
}

/// All entries of the decrypted PS5 save, in order. Accepts the Garlic zip (also a zip inside a zip) or
/// an unzipped folder.
pub fn read_template(path: &Path) -> Result<Vec<Entry>> {
    Ok(restore_wrapped_saves(read_entries(path)?))
}

/// The same, where the saves themselves are what counts: a readable copy that was edited is used, with its changes.
fn read_with_edits(path: &Path) -> Result<Vec<Entry>> {
    let mut entries = read_entries(path)?;
    let found = wrapped_saves(&entries.iter().map(|e| (e.name.as_str(), e.data.as_slice())).collect::<Vec<_>>());
    let mut drop_: HashSet<usize> = HashSet::new();
    for w in found {
        drop_.insert(w.sidecar); // what the save was before: not for the new one
        if let (Some(i), false) = (w.beside, w.spare) {
            entries[i].data = w.save?;
        }
    }
    let mut i = 0;
    entries.retain(|_| (!drop_.contains(&i), i += 1).0);
    Ok(entries)
}

fn read_entries(path: &Path) -> Result<Vec<Entry>> {
    if path.is_dir() {
        // Same layout as the Garlic zip ("PPSA38500/sdimg_.../..."): when the chosen folder holds the
        // sdimg_* folders itself, its name is the first part of every path.
        let holds_sdimg = std::fs::read_dir(path)?.flatten().any(|e| e.file_name().to_string_lossy().starts_with("sdimg_"));
        let base = if holds_sdimg { path.parent().unwrap_or(path).to_path_buf() } else { path.to_path_buf() };
        let mut out = Vec::new();
        collect(path, &base, &mut out)?;
        return Ok(out);
    }
    let data = std::fs::read(path)?;
    if !files::is_zip(&data) {
        return Err(Error::user(format!(
            "Not a zip file: {}\nChoose the zip from your PS5 save tool (Garlic Save Manager).",
            path.to_string_lossy()
        )));
    }
    let entries = files::read_zip(&data)?;
    let inner: Vec<&files::ZipEntry> = entries.iter().filter(|e| e.name.to_lowercase().ends_with(".zip")).collect();
    let src = if !entries.iter().any(|e| e.name.contains("sdimg_")) && inner.len() == 1 {
        files::read_zip(&inner[0].data)? // zip inside a zip
    } else {
        entries
    };
    Ok(src.into_iter().map(|e| Entry { name: e.name, is_dir: e.is_dir, method: e.method, modified: e.modified, data: e.data }).collect())
}

/// GarlicTransfer can export a decoded JSAV beside the original game file in chives.dat.
/// Restore the game file in the in-memory template so the normal ASAV replacement path applies.
fn restore_wrapped_saves(mut entries: Vec<Entry>) -> Vec<Entry> {
    let mut originals = BTreeMap::new();
    for entry in &entries {
        let Some((folder, "chives.dat")) = entry.name.rsplit_once('/') else { continue };
        let Some((name, body)) = slayer_asav(&entry.data) else { continue };
        let Ok(header) = asav::parse_header(body) else { continue };
        if header.version != 1 || !header.checksum_ok || !header.slot.starts_with("SARC") {
            continue;
        }
        let expected = if header.slot == AUTOSAVE { "memory.dat" } else { &header.slot };
        if name == expected.as_bytes() {
            originals.entry(format!("{folder}/{expected}")).or_insert((&entry.name, body));
        }
    }

    let replacements: Vec<_> = entries.iter().enumerate().filter_map(|(index, entry)| {
        let (sidecar, body) = originals.get(&entry.name)?;
        entry.data.starts_with(b"JSAV").then(|| (index, (*sidecar).clone(), body.to_vec()))
    }).collect();
    let mut consumed = HashSet::new();
    for (index, sidecar, body) in replacements {
        entries[index].data = body;
        consumed.insert(sidecar);
    }
    // The converted ASAV goes at its actual game path. Leave the old export sidecar out.
    entries.retain(|entry| !consumed.contains(&entry.name));
    entries
}

fn is_title(t: &str) -> bool {
    t.strip_prefix("PPSA").is_some_and(|n| n.len() == 5 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The game ID of a save folder: param.sfo's, as the PS5 reads it. chives.json can still name the edition the
/// save was first made in.
fn folder_title(entries: &[Entry], folder: &str) -> Option<String> {
    let sfo = format!("{folder}/sce_sys/param.sfo");
    if let Some(t) = entries.iter().find(|e| e.name == sfo).and_then(|e| sfo_string(&e.data, "TITLE_ID")).filter(|t| is_title(t)) {
        return Some(t);
    }
    let name = format!("{folder}/chives.json");
    let metadata = entries.iter().find(|entry| entry.name == name)?;
    let metadata: serde_json::Value = serde_json::from_slice(&metadata.data).ok()?;
    metadata.get("title_id")?.as_str().filter(|t| is_title(t)).map(str::to_owned)
}

fn collect(dir: &Path, base: &Path, out: &mut Vec<Entry>) -> Result<()> {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            dirs.push(e.path())
        } else {
            files.push(e.path())
        }
    }
    files.sort();
    dirs.sort();
    for f in files {
        let rel = f.strip_prefix(base).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        out.push(Entry { name: rel, is_dir: false, method: zip::CompressionMethod::Deflated, modified: None, data: std::fs::read(&f)? });
    }
    for d in dirs {
        collect(&d, base, out)?;
    }
    Ok(())
}

/// Where each story save lives in the PS5 save: {slot: [entry index, ...]} (main + backup).
pub fn ps5_slot_files(entries: &[Entry]) -> BTreeMap<String, Vec<usize>> {
    let mut where_ = BTreeMap::new();
    for (i, e) in entries.iter().enumerate() {
        if !e.data.starts_with(b"ASAV") || e.data.len() < HDR {
            continue;
        }
        if let Ok(h) = asav::parse_header(&e.data) {
            if h.slot.starts_with("SARC") && h.version == 1 {
                where_.entry(h.slot).or_insert_with(Vec::new).push(i);
            }
        }
    }
    where_
}

fn sfo_fields(sfo: &[u8]) -> Option<Vec<(String, u16, u32, u32, usize)>> {
    if sfo.len() < 20 || &sfo[..4] != b"\0PSF" {
        return None;
    }
    let (key_table, data_table, count) = (asav::u32_at(sfo, 8) as usize, asav::u32_at(sfo, 12) as usize, asav::u32_at(sfo, 16) as usize);
    let mut out = Vec::new();
    for i in 0..count {
        let at = 20 + 16 * i;
        if at + 16 > sfo.len() {
            return None;
        }
        let key_off = u16::from_le_bytes([sfo[at], sfo[at + 1]]) as usize;
        let fmt = u16::from_le_bytes([sfo[at + 2], sfo[at + 3]]);
        let (len, max_len, data_off) = (asav::u32_at(sfo, at + 4), asav::u32_at(sfo, at + 8), asav::u32_at(sfo, at + 12) as usize);
        let ks = key_table + key_off;
        let ke = sfo.get(ks..)?.iter().position(|&b| b == 0)? + ks;
        out.push((String::from_utf8_lossy(&sfo[ks..ke]).into_owned(), fmt, len, max_len, data_table + data_off));
    }
    Some(out)
}

/// Changes one text field of a PS5 param.sfo in place (within its maximum length).
pub fn set_sfo_string(sfo: &[u8], key: &str, value: &str) -> Option<Vec<u8>> {
    let fields = sfo_fields(sfo)?;
    for (i, (name, fmt, _len, max_len, start)) in fields.into_iter().enumerate() {
        if name != key {
            continue;
        }
        if fmt != 0x0204 {
            return None;
        }
        let mut v = value.to_string();
        while v.len() + 1 > max_len as usize {
            v.pop(); // cut at a character boundary
        }
        let mut raw = v.into_bytes();
        raw.push(0);
        let mut out = sfo.to_vec();
        let end = start + max_len as usize;
        if end > out.len() {
            return None;
        }
        out[start..end].fill(0);
        out[start..start + raw.len()].copy_from_slice(&raw);
        asav::put_u32(&mut out, 20 + 16 * i + 4, raw.len() as u32);
        return Some(out);
    }
    None
}

/// Changes one 4-byte number field of a PS5 param.sfo in place.
pub fn set_sfo_u32(sfo: &[u8], key: &str, value: [u8; 4]) -> Option<Vec<u8>> {
    let (_, fmt, len, _max, start) = sfo_fields(sfo)?.into_iter().find(|f| f.0 == key)?;
    if fmt != 0x0404 || len != 4 || start + 4 > sfo.len() {
        return None;
    }
    let mut out = sfo.to_vec();
    out[start..start + 4].copy_from_slice(&value);
    Some(out)
}

/// The save's "list" number (SAVEDATA_LIST_PARAM): the game keeps it in every save header at 0x154 and
/// in param.sfo, and the PS5 load menu's "(32%)" comes from it.
pub fn list_param(save: &[u8]) -> Option<[u8; 4]> {
    save.get(0x154..0x158)?.try_into().ok()
}

/// param.sfo with another game ID: TITLE_ID, and the copies of it the PS5 keeps in PARAMS. Returns the old ID too.
fn set_title(sfo: &[u8], id: &str) -> Option<(Vec<u8>, String)> {
    let old = sfo_string(sfo, "TITLE_ID").filter(|t| is_title(t))?;
    let mut out = set_sfo_string(sfo, "TITLE_ID", id)?;
    if let Some((_, _, len, _, start)) = sfo_fields(sfo)?.into_iter().find(|f| f.0 == "PARAMS") {
        let params = out.get_mut(start..start + len as usize)?;
        for at in 0..params.len().saturating_sub(id.len() - 1) {
            if &params[at..at + id.len()] == old.as_bytes() {
                params[at..at + id.len()].copy_from_slice(id.as_bytes());
            }
        }
    }
    Some((out, old))
}

pub fn sfo_number(sfo: &[u8], key: &str) -> Option<u64> {
    let (_, fmt, len, _, at) = sfo_fields(sfo)?.into_iter().find(|f| f.0 == key)?;
    let b = sfo.get(at..at + len as usize)?;
    match (fmt, len) {
        (0x0004 | 0x0404, 4) => Some(asav::u32_at(b, 0) as u64),
        (0x0004 | 0x0404, 8) => Some(u64::from_le_bytes(b.try_into().ok()?)),
        _ => None,
    }
}

pub fn sfo_string(sfo: &[u8], key: &str) -> Option<String> {
    for (name, _fmt, len, _max, start) in sfo_fields(sfo)? {
        if name == key {
            let raw = sfo.get(start..start + len as usize)?;
            let mut r = raw;
            while let Some((&0, rest)) = r.split_last() {
                r = rest;
            }
            return Some(String::from_utf8_lossy(r).into_owned());
        }
    }
    None
}

pub fn output_path(target: &Path, opts: Options) -> Result<PathBuf> {
    if target.to_string_lossy().to_lowercase().ends_with(".zip") {
        return Ok(target.to_path_buf());
    }
    std::fs::create_dir_all(target)?;
    Ok(free_name(&target.join(opts.out_name())))
}

pub struct Outcome {
    pub zip: PathBuf,
    pub converted: usize,
    pub skipped: Vec<String>,
}

fn no_ps5_saves(entries: &[Entry]) -> Error {
    if entries.iter().any(|e| e.name.replace('\\', "/").starts_with("saves/") || (e.data.starts_with(b"ASAV") && e.data.get(4..8) == Some(&[2, 0, 0, 0][..])))
    {
        return Error::user(
            "The zip you chose as your PS5 save is a Victory save (made by F1 > EXPORT SAVE),\nnot your PS5 save.\n\nFor your PS5 save, choose the zip from Garlic Save Manager\n(for example PPSA38500_saves_dec.zip, usually in your Downloads).",
        );
    }
    Error::user(
        "No PS5 GTA VI story saves were found in the PS5 save you chose.\nIt has to be your PS5 save AFTER decrypting it.\n\nGet the decrypted one in Garlic Save Manager: BROWSE > the dots next to GTA VI >\nExport All Decrypted. That gives PPSA38500_saves_dec.zip, with folders like\n'sdimg_SAVEDATASARC0000' that have a file called 'SARC0000' inside.\n(Export All Saves gives PPSA38500_saves.zip, which is still encrypted.)",
    )
}

/// The whole conversion. source None = this PC's Victory saves.
pub fn run(ps5_template: &Path, source: Option<&Path>, target: &Path, opts: Options, log: Log) -> Result<Outcome> {
    let mut xbox = read_victory_saves(source, log)?;
    log(&format!("  found {} story save(s)", xbox.len()));
    opts.only_picked(&mut xbox, log)?;
    log("");

    log(&format!("Reading your decrypted PS5 save (template): {}", ps5_template.to_string_lossy()));
    let entries = read_template(ps5_template)?;
    let where_ = ps5_slot_files(&entries);
    if where_.is_empty() {
        return Err(no_ps5_saves(&entries));
    }
    log(&format!("  it has these story save slots: {}\n", where_.keys().cloned().collect::<Vec<_>>().join(", ")));

    let mut new: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    let mut import: Vec<Import> = Vec::new();
    let (mut done, mut skipped) = (0usize, Vec::new());
    log("Converting:");
    for (slot, (desc, raw)) in &xbox {
        let Some(idxs) = where_.get(slot) else {
            if slot == AUTOSAVE {
                log(&format!(
                    "  {}  SKIPPED: your PS5 save has no autosave yet. Let the game autosave once on your PS5,\n            decrypt it again, and run this again.",
                    slot
                ));
            } else {
                log(&format!(
                    "  {}  SKIPPED: your PS5 save has no {} save yet. Make a save in that slot on your PS5,\n            decrypt it again, and run this again.",
                    slot, slot
                ));
            }
            skipped.push(slot.clone());
            continue;
        };
        let (f, hdr) = match asav::convert(&params::SAVE, raw, 2, 1) {
            Ok(x) => x,
            Err(e) => {
                log(&format!("  {}  SKIPPED: {}", slot, e));
                skipped.push(slot.clone());
                continue;
            }
        };
        let mut staged: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
        let mut fits = true;
        for &i in idxs {
            let e = &entries[i];
            let data = if e.name.ends_with("memory.dat") {
                if e.data.len() >= f.len() {
                    let mut d = f.clone();
                    d.extend_from_slice(&e.data[f.len()..]); // memory.dat keeps its fixed size; the rest stays as the PS5 left it
                    d
                } else {
                    fits = false; // would not fit the PS5 autosave file
                    break;
                }
            } else {
                f.clone()
            };
            staged.insert(i, data);
            let sfo_name = format!("{}/sce_sys/param.sfo", e.name.rsplit_once('/').map(|x| x.0).unwrap_or(""));
            for (j, e2) in entries.iter().enumerate() {
                if e2.name == sfo_name {
                    // the PS5 load menu shows "<SUBTITLE> (<percent from SAVEDATA_LIST_PARAM>%)"
                    let mut sfo = e2.data.clone();
                    if let Some(s) = set_sfo_string(&sfo, "SUBTITLE", &hdr.title) {
                        sfo = s;
                    }
                    if let Some(s) = list_param(&f).and_then(|v| set_sfo_u32(&sfo, "SAVEDATA_LIST_PARAM", v)) {
                        sfo = s;
                    }
                    if sfo != e2.data {
                        staged.insert(j, sfo);
                    }
                }
            }
        }
        if !fits {
            log(&format!("  {}  SKIPPED: too big for the PS5 autosave file", slot));
            skipped.push(slot.clone());
            continue;
        }
        new.extend(staged);
        // the folder Garlic imports: the PS5's main copy (a sce_bu_ backup copy goes to the same slot), or the
        // backup copy if that is all this PS5 save has
        let folders: Vec<&str> = idxs.iter().map(|&i| parent(&entries[i].name)).collect();
        let is_bu = |f: &&str| f.rsplit('/').next().unwrap_or("").starts_with("sdimg_sce_bu_");
        let folder = folders.iter().find(|f| !is_bu(f)).or(folders.first()).copied().unwrap_or("").to_string();
        import.push(Import { slot: slot.clone(), folder, title: hdr.title.clone(), set: 0 });
        log(&format!("  {}  {}  {}  OK  (from {})", slot, files::local_time(hdr.timestamp), pad(&hdr.title, 32), desc));
        done += 1;
    }
    if done == 0 {
        return Err(Error::user("None of your Victory saves could be put into your PS5 save, so no zip was made."));
    }
    let untouched: Vec<String> = where_.keys().filter(|s| !xbox.contains_key(*s)).cloned().collect();
    if !untouched.is_empty() {
        log(&format!("\nKept as they were on your PS5 (no Victory save for them): {}", untouched.join(", ")));
    }

    let top = import.first().and_then(|i| folder_title(&entries, &i.folder)).or_else(|| {
        import.first().and_then(|i| parent(&i.folder).rsplit('/').next()).filter(|t| !t.is_empty()).map(str::to_string)
    });
    pack(&entries, &new, &import, &top.unwrap_or_else(|| Edition::Australia.id().to_string()), target, opts, skipped, log)
}

/// One save folder to pack: the slot, its folder in the PS5 save, its title, and which set of files it is when a
/// zip holds more than one under the same names (0 = the first).
struct Import {
    slot: String,
    folder: String,
    title: String,
    set: usize,
}

/// Writes the zip (or the folder with one zip per save): only the save folders in `import`, with the changed files
/// from `new`, under the top folder `top` (the game's ID), and the how-to file.
#[allow(clippy::too_many_arguments)]
fn pack(entries: &[Entry], new: &BTreeMap<usize, Vec<u8>>, import: &[Import], top: &str, target: &Path, opts: Options, skipped: Vec<String>, log: Log) -> Result<Outcome> {
    let done = import.len();
    let out = output_path(target, opts)?;
    let now = files::zip_now();
    let top_in = parent(import.first().map(|x| x.folder.as_str()).unwrap_or("")).to_string();
    let inner = |name: &str| -> String {
        if top_in.is_empty() { name.to_string() } else { name.strip_prefix(&format!("{}/", top_in)).unwrap_or(name).to_string() }
    };
    // the files of one save folder, once each (some PS5 save zips hold every file twice)
    let folder_files = |one: &Import| -> Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> {
        let f = one.folder.as_str();
        let mut sets: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, e) in entries.iter().enumerate() {
            let name = e.name.trim_end_matches('/');
            // a chives.dat holds the save as it was before
            if (name == f || name.starts_with(&format!("{}/", f))) && !e.data.starts_with(b"SLAYER1\0") {
                sets.entry(&e.name).or_default().push(i);
            }
        }
        let mut picked: Vec<usize> = sets.values().map(|v| v[one.set.min(v.len() - 1)]).collect();
        picked.sort();
        let mut v = Vec::new();
        for i in picked {
            let e = &entries[i];
            let name = e.name.trim_end_matches('/');
            let data: &[u8] = new.get(&i).map(|v| v.as_slice()).unwrap_or(&e.data);
            let method = if e.is_dir { zip::CompressionMethod::Stored } else { e.method };
            let mut n = inner(name);
            if e.is_dir {
                n.push('/');
            }
            v.push((n, e.is_dir, method, e.modified.unwrap_or(now), data));
        }
        v
    };
    let zip_name = |slot: &str, title: &str| -> String {
        if slot == AUTOSAVE {
            // the title starts with "(Autosave) " in the game's language: drop that part, the name already says it
            let t = title.trim();
            let t = if t.starts_with('(') { t.split_once(')').map(|x| x.1.trim()).filter(|x| !x.is_empty()).unwrap_or(t) } else { t };
            format!("Autosave - {}.zip", safe_name(t))
        } else {
            format!("{} - {}.zip", slot, safe_name(title))
        }
    };
    let shown: Vec<(String, String, String, String)> = import
        .iter()
        .map(|i| (i.slot.clone(), i.folder.rsplit('/').next().unwrap_or(&i.folder).to_string(), i.title.clone(), zip_name(&i.slot, &i.title)))
        .collect();
    let text = how_to(opts, top, &shown);
    let result = match opts.pack {
        Pack::AllInOne => {
            let mut list: Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> = Vec::new();
            list.push((format!("{}/", top), true, zip::CompressionMethod::Stored, now, &[]));
            for one in import {
                for (n, d, m, w, data) in folder_files(one) {
                    list.push((format!("{}/{}", top, n), d, m, w, data));
                }
            }
            list.push((opts.how_to_name().to_string(), false, zip::CompressionMethod::Deflated, now, text.as_bytes()));
            files::write_zip(&out, &list)?;
            out.clone()
        }
        Pack::PerSave => {
            // a folder named like the zip would be, with one zip per save in it
            let dir = free_dir(&out.with_extension(""));
            std::fs::create_dir_all(&dir)?;
            for (one, (_, _, _, zname)) in import.iter().zip(&shown) {
                files::write_zip(&dir.join(zname), &folder_files(one))?;
            }
            std::fs::write(dir.join(opts.how_to_name()), text.as_bytes())?;
            dir
        }
    };
    let extra = if skipped.is_empty() { String::new() } else { format!(", {} skipped: {}", skipped.len(), skipped.join(", ")) };
    log(&format!("\n{} save(s) converted{}.", done, extra));
    match (opts.console, opts.pack) {
        (Console::Jailbroken, Pack::AllInOne) => log(&format!("\nDone! Your zip for Garlic's IMPORT is:\n  {}\n", result.to_string_lossy())),
        (Console::Normal, Pack::AllInOne) => log(&format!("\nDone! Your zip for garlicsaves.com is:\n  {}\n", result.to_string_lossy())),
        (_, Pack::PerSave) => log(&format!("\nDone! Your saves, one zip each, are in:\n  {}\n", result.to_string_lossy())),
    }
    for (slot, folder, title, zname) in &shown {
        let name = if opts.pack == Pack::PerSave { zname } else { folder };
        log(&format!("  {}  ->  {}{}", name, title, if slot == AUTOSAVE { "  (autosave)" } else { "" }));
    }
    log("");
    Ok(Outcome { zip: result, converted: done, skipped })
}

/// PS5 to PS5: every story save of one edition, made ready for `edition`. The saves themselves stay as they are;
/// only the game ID in param.sfo changes (and in chives.json, if there is one). Nothing from the new game is needed.
pub fn change_edition(ps5: &Path, edition: Edition, target: &Path, opts: Options, log: Log) -> Result<Outcome> {
    let opts = Options { edition: Some(edition), ..opts };
    log(&format!("Reading your decrypted PS5 save: {}", ps5.to_string_lossy()));
    let entries = read_with_edits(ps5)?;
    let mut where_ = ps5_slot_files(&entries);
    if where_.is_empty() {
        return Err(no_ps5_saves(&entries));
    }
    log(&format!("  found {} story save(s)", where_.len()));
    opts.only_picked(&mut where_, log)?;
    log("");
    let set_of = |i: usize| entries[..i].iter().filter(|e| e.name == entries[i].name).count();
    // a file of the same folder, from the same set
    let beside = |i: usize, file: &str| -> Option<usize> {
        let name = format!("{}/{}", parent(&entries[i].name), file);
        let all: Vec<usize> = (0..entries.len()).filter(|&k| entries[k].name == name).collect();
        all.get(set_of(i)).or(all.last()).copied()
    };
    let is_bu = |i: usize| parent(&entries[i].name).rsplit('/').next().unwrap_or("").starts_with("sdimg_sce_bu_");
    let time = |i: usize| asav::parse_header(&entries[i].data).map(|h| h.timestamp).unwrap_or(0);

    let mut new: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    let (mut import, mut skipped, mut same) = (Vec::new(), Vec::new(), 0);
    log(&format!("Changing the game ID to {} ({}):", edition.id(), edition.place()));
    for (slot, mut idxs) in where_ {
        idxs.sort_by_key(|&i| (is_bu(i), std::cmp::Reverse(time(i)))); // main copy first, then newest
        let mut why = "no undamaged copy of this save was found";
        let mut found = false;
        for i in idxs {
            let Some(r) = asav::decrypt_save(&params::SAVE, &entries[i].data).ok().filter(|r| r.ok && r.header.flags == 0x180) else {
                log(&format!("  {}  {} is damaged, trying the next copy...", slot, entries[i].name));
                continue;
            };
            let Some((j, (sfo, old))) = beside(i, "sce_sys/param.sfo").and_then(|j| set_title(&entries[j].data, edition.id()).map(|x| (j, x))) else {
                why = "its sce_sys/param.sfo is missing or unusual. Export All Decrypted puts it in the zip";
                continue;
            };
            same += (old == edition.id()) as usize;
            new.insert(j, sfo);
            if let Some(k) = beside(i, "chives.json") {
                if let Some(json) = std::str::from_utf8(&entries[k].data).ok().filter(|t| t.contains("\"title_id\"")) {
                    let json = Edition::ALL.iter().fold(json.to_string(), |t, e| t.replace(&format!("\"{}\"", e.id()), &format!("\"{}\"", edition.id())));
                    new.insert(k, json.replace(&format!("\"{}\"", old), &format!("\"{}\"", edition.id())).into_bytes());
                }
            }
            log(&format!("  {}  {}  {}  OK  ({} -> {})", slot, files::local_time(r.header.timestamp), pad(&r.header.title, 32), old, edition.id()));
            import.push(Import { slot: slot.clone(), folder: parent(&entries[i].name).to_string(), title: r.header.title, set: set_of(i) });
            found = true;
            break;
        }
        if !found {
            log(&format!("  {}  SKIPPED: {}", slot, why));
            skipped.push(slot);
        }
    }
    if import.is_empty() {
        return Err(Error::user("None of the PS5 saves could be used, so no zip was made."));
    }
    if same == import.len() {
        return Err(Error::user(format!(
            "These saves are already for {} ({}).\nPick the edition you want to move them to.",
            edition.id(),
            edition.place()
        )));
    }
    pack(&entries, &new, &import, edition.id(), target, opts, skipped, log)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, data: Vec<u8>) -> Entry {
        Entry { name: name.into(), is_dir: false, method: zip::CompressionMethod::Stored, modified: None, data }
    }

    fn asav(slot: &str, len: usize) -> Vec<u8> {
        let mut data = vec![0; len];
        data[..4].copy_from_slice(b"ASAV");
        asav::put_u32(&mut data, 4, 1);
        asav::put_u32(&mut data, 0x14, HDR as u32);
        data[0x128..0x128 + slot.len()].copy_from_slice(slot.as_bytes());
        let checksum = asav::header_checksum(&data);
        asav::put_u32(&mut data, 0x160, checksum);
        data
    }

    fn wrapped(name: &str, data: &[u8]) -> Vec<u8> {
        let mut wrapper = b"SLAYER1\0".to_vec();
        wrapper.extend(1u32.to_le_bytes());
        wrapper.extend((name.len() as u32).to_le_bytes());
        wrapper.extend(name.as_bytes());
        wrapper.extend((data.len() as u64).to_le_bytes());
        wrapper.extend(data);
        wrapper
    }

    #[test]
    fn discovers_wrapped_story_and_autosave_alongside_raw_save() {
        let story = asav("SARC0000", HDR);
        let auto = asav(AUTOSAVE, 2 * 1024 * 1024);
        let raw = asav("SARC0001", HDR);
        let entries = restore_wrapped_saves(vec![
            entry("sdimg_SAVEDATASARC0000/chives.dat", wrapped("SARC0000", &story)),
            entry("sdimg_SAVEDATASARC0000/SARC0000", b"JSAV".to_vec()),
            entry("sdimg_sce_sdmemory/memory.dat", b"JSAV".to_vec()),
            entry("sdimg_sce_sdmemory/chives.dat", wrapped("memory.dat", &auto)),
            entry("sdimg_SAVEDATASARC0001/SARC0001", raw.clone()),
            entry("sdimg_SAVEDATASARC0000/chives.json", br#"{"title_id":"PPSA12345"}"#.to_vec()),
        ]);
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].data, story);
        assert_eq!(entries[1].data, auto);
        assert_eq!(entries[2].data, raw);
        let slots = ps5_slot_files(&entries);
        assert_eq!(slots["SARC0000"], [0]);
        assert_eq!(slots[AUTOSAVE], [1]);
        assert_eq!(slots["SARC0001"], [2]);
        assert_eq!(folder_title(&entries, "sdimg_SAVEDATASARC0000").as_deref(), Some("PPSA12345"));
    }

    #[test]
    fn rejects_truncated_and_mismatched_wrappers() {
        let data = asav("SARC0000", HDR);
        let mut truncated = wrapped("SARC0000", &data);
        truncated.pop();
        for sidecar in [truncated, wrapped("SARC0001", &data)] {
            let entries = restore_wrapped_saves(vec![
                entry("slot/SARC0000", b"JSAV".to_vec()),
                entry("slot/chives.dat", sidecar),
            ]);
            assert!(ps5_slot_files(&entries).is_empty());
        }
    }

    fn sfo(title: &str) -> Vec<u8> {
        let mut params = vec![0u8; 0x60];
        params[0x30..0x39].copy_from_slice(title.as_bytes());
        params[0x40..0x49].copy_from_slice(title.as_bytes());
        let mut id = title.as_bytes().to_vec();
        id.resize(12, 0);
        let keys = b"PARAMS\0TITLE_ID\0\0\0\0";
        let mut v = b"\0PSF\x01\x01\0\0".to_vec();
        for n in [52u32, 52 + keys.len() as u32, 2] {
            v.extend(n.to_le_bytes());
        }
        for (key, fmt, len, max, at) in [(0u16, 4u16, 0x60u32, 0x60u32, 0u32), (7, 0x0204, 10, 12, 0x60)] {
            v.extend(key.to_le_bytes());
            v.extend(fmt.to_le_bytes());
            for n in [len, max, at] {
                v.extend(n.to_le_bytes());
            }
        }
        v.extend(keys);
        v.extend(params);
        v.extend(id);
        v
    }

    /// A whole save with `value` as its game data, and that data.
    fn real(slot: &str, value: u32) -> (Vec<u8>, Vec<u8>) {
        let blocks = [format!("{{\"A\":{{\"$0x00000001\":{value}}}}}"), "{\"B\":{\"$0x00000002\":2}}".to_string()];
        let body = format!("{{\"CodeSaveBlocks\":[{}],\"ScriptSaveBlocks\":[{}]}}", blocks[0], blocks[1]);
        let mut jsav = b"JSAV".to_vec();
        for n in [3u32, 1, 1] {
            jsav.extend(n.to_le_bytes());
        }
        for (k, b) in blocks.iter().enumerate() {
            for n in [k as u32 + 1, 1, 0, 56 + body.find(b.as_str()).unwrap() as u32, b.len() as u32] {
                jsav.extend(n.to_le_bytes());
            }
        }
        jsav.extend(body.as_bytes());
        let mut header = asav(slot, HDR);
        asav::put_u32(&mut header, 0x10, 0x180);
        asav::put_u32(&mut header, 0x168, HDR as u32);
        (asav::rebuild(&params::SAVE, &header, &jsav).unwrap(), jsav)
    }

    fn zip_of(name: &str, files: &[(&str, Vec<u8>)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gta6save-edition-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let list: Vec<_> = files.iter().map(|(n, d)| (n.to_string(), false, zip::CompressionMethod::Deflated, files::zip_now(), d.as_slice())).collect();
        let p = dir.join("PPSA38500_saves_dec.zip");
        files::write_zip(&p, &list).unwrap();
        p
    }

    #[test]
    fn another_edition_changes_only_the_id() {
        let save = real("SARC0000", 7).0;
        let src = zip_of("id", &[
            ("PPSA38500/sdimg_SAVEDATASARC0000/SARC0000", save.clone()),
            ("PPSA38500/sdimg_SAVEDATASARC0000/sce_sys/param.sfo", sfo("PPSA38500")),
            ("PPSA38500/sdimg_SAVEDATASARC0000/sce_sys/keystone", b"key".to_vec()),
            ("PPSA38500/sdimg_SAVEDATASARC0000/chives.json", br#"{"title_id":"PPSA38500"}"#.to_vec()),
            ("PPSA38500/sdimg_sce_bu_SAVEDATASARC0000/SARC0000", save.clone()),
            ("PPSA38500/sdimg_SAVEDATAPlayer/Player", b"profile".to_vec()),
        ]);
        let mut log = |_: &str| {};
        let o = change_edition(&src, Edition::Us, src.parent().unwrap(), Options::default(), &mut log).unwrap();
        assert_eq!(o.zip.file_name().unwrap(), "PS5 save for PPSA01547 (Garlic import).zip");
        assert_eq!((o.converted, top_folder(&o.zip).as_str()), (1, "PPSA01547"));
        let got: BTreeMap<String, Vec<u8>> = files::read_zip(&std::fs::read(&o.zip).unwrap()).unwrap().into_iter().filter(|e| !e.is_dir).map(|e| (e.name, e.data)).collect();
        let f = "PPSA01547/sdimg_SAVEDATASARC0000";
        assert_eq!(got[&format!("{f}/SARC0000")], save);
        assert_eq!(got[&format!("{f}/sce_sys/param.sfo")], sfo("PPSA01547"));
        assert_eq!(got[&format!("{f}/sce_sys/keystone")], b"key");
        assert_eq!(got[&format!("{f}/chives.json")], br#"{"title_id":"PPSA01547"}"#);
        assert_eq!(got.len(), 5); // and the how-to
        assert!(change_edition(&src, Edition::Australia, src.parent().unwrap(), Options::default(), &mut log).is_err());
        let _ = std::fs::remove_dir_all(src.parent().unwrap());
    }

    #[test]
    fn an_edited_copy_beside_chives_dat_is_used() {
        let ((old, jsav), (_, edited)) = (real("SARC0000", 7), real("SARC0000", 9));
        let files = |copy: Vec<u8>| {
            vec![
                ("sdimg_SAVEDATASARC0000/SARC0000", copy),
                ("sdimg_SAVEDATASARC0000/chives.dat", wrapped("SARC0000", &old)),
                ("sdimg_SAVEDATASARC0000/sce_sys/param.sfo", sfo("PPSA38500")),
            ]
        };
        let data = |p: &Path| crate::ps5_to_victory::read_ps5_saves(p).map(|x| asav::decrypt_save(&params::SAVE, &x.0["SARC0000"][0].1).unwrap().jsav);
        let same = zip_of("same", &files(jsav.clone()));
        assert_eq!(data(&same).unwrap(), jsav);
        let p = zip_of("edited", &files(edited.clone()));
        assert_eq!(data(&p).unwrap(), edited);
        let o = change_edition(&p, Edition::Japan, p.parent().unwrap(), Options::default(), &mut |_: &str| {}).unwrap();
        assert_eq!(data(&o.zip).unwrap(), edited);
        assert_eq!(top_folder(&o.zip), "PPSA29660");
        let mut broken = edited.clone();
        broken.truncate(edited.len() - 3);
        let b = zip_of("broken", &files(broken));
        assert!(data(&b).unwrap_err().to_string().contains("SARC0000 was changed"));
        for p in [same, p, b] {
            let _ = std::fs::remove_dir_all(p.parent().unwrap());
        }
    }
}
