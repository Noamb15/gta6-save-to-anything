//! The converter on the website: the app's own conversion code, built for the browser (wasm32-wasip1).
//!
//! site/convert.js gives it a small file system in memory with the files the person chose, and reads the
//! result back from /out. Nothing is uploaded. A web page can't look into the emulators' folders, so:
//!   - the saves come from a zip or a folder the person gives it (under /in, /ps5 and /keep),
//!   - an emulator without a save import gets a zip to copy into its data folder by hand (see copy_zip).
//!
//! Commands:
//!   inspect <saves>                                   what's in the saves (for the page's list)
//!   convert <from> <to> <saves> [--ps5 <PS5 save>] [--keep <saves>] [--normal-ps5] [--edition <ID>]
//! The messages go to stdout and the result to /out/result.json.

use crate::files;
use crate::ps5_to_victory::{self, build_slot_files};
use crate::victory::{self, Emu};
use crate::victory_to_ps5::{self, Console, Edition, Options};
use crate::{emu_to_emu, inspect, Error, Log, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const OUT: &str = "/out";

/// What a conversion made: the zip's name in /out, how many saves are in it, and the skipped ones.
pub struct Made {
    pub file: String,
    pub converted: usize,
    pub skipped: Vec<String>,
    /// going to the PS5: the folder in the zip that holds the saves
    pub top: Option<String>,
}

pub fn main(args: &[String]) {
    let mut log = |m: &str| println!("{}", for_page(m));
    let result = match run(args, Path::new(OUT), &mut log) {
        Ok(v) => v,
        Err(e) => json!({ "error": for_page(&e.to_string()), "known": e.is_user() }),
    };
    if let Err(e) = std::fs::write(Path::new(OUT).join("result.json"), result.to_string()) {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

/// The app's messages, without the in-memory folders and the app's own buttons.
fn for_page(m: &str) -> String {
    let mut m = m.replace('\\', "/");
    for dir in ["/in/", "/ps5/", "/keep/", "/out/"] {
        m = m.replace(dir, "");
    }
    m.replace(" (step 1 fills it in by itself)", "")
}

fn run(args: &[String], out: &Path, log: Log) -> Result<Value> {
    let path = |i: usize| args.get(i).map(PathBuf::from).ok_or_else(|| Error::other("missing argument"));
    let flag = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).map(PathBuf::from);
    match args.first().map(String::as_str) {
        Some("inspect") => {
            let found = inspect::inspect(&path(1)?, false)?;
            let saves: Vec<Value> = found.saves.iter().map(|s| {
                json!({
                    "slot": s.slot,
                    "title": s.clean_title(),
                    "percent": s.percent.map(inspect::menu_percent),
                    "time": s.timestamp,
                    "autosave": s.autosave,
                    "ps5": s.platform == inspect::Platform::Ps5,
                })
            }).collect();
            Ok(json!({ "saves": saves }))
        }
        Some("convert") => {
            let (from, to) = (args.get(1).map(String::as_str).unwrap_or(""), args.get(2).map(String::as_str).unwrap_or(""));
            let mut opts = Options::for_console(if args.iter().any(|a| a == "--normal-ps5") { Console::Normal } else { Console::Jailbroken });
            opts.edition = flag("--edition").and_then(|e| Edition::from_id(&e.to_string_lossy()));
            let m = convert(from, to, &path(3)?, flag("--ps5").as_deref(), flag("--keep").as_deref(), opts, out, log)?;
            Ok(json!({ "file": m.file, "converted": m.converted, "skipped": m.skipped, "top": m.top }))
        }
        _ => Err(Error::other("unknown command")),
    }
}

/// One conversion. from / to: "ps5" or an emulator's key. `ps5`: the decrypted PS5 save when going to the PS5
/// (the template). `keep`: the target's own saves (Victory's export or Mandy's backup), so its profile is kept.
#[allow(clippy::too_many_arguments)]
pub fn convert(from: &str, to: &str, saves: &Path, ps5: Option<&Path>, keep: Option<&Path>, opts: Options, out: &Path, log: Log) -> Result<Made> {
    let emu = |k: &str| Emu::from_key(k).ok_or_else(|| Error::user(format!("This page can't convert \"{}\". Use the app.", k)));
    if to == "ps5" {
        let o = if from == "ps5" {
            let edition = opts.edition.ok_or_else(|| Error::user("Choose which game is on your PS5 now."))?;
            victory_to_ps5::change_edition(saves, edition, out, opts, log)?
        } else {
            emu(from)?;
            let ps5 = ps5.ok_or_else(|| Error::user("Choose your decrypted PS5 save zip (from YOUR PS5)."))?;
            victory_to_ps5::run(ps5, Some(saves), out, opts, log)?
        };
        let top = (!o.zip.is_dir()).then(|| victory_to_ps5::top_folder(&o.zip));
        // one zip per save: the page gives them as one download, to be unzipped first
        let zip = if o.zip.is_dir() { zip_folder(&o.zip)? } else { o.zip };
        return Ok(Made { file: name_of(&zip), converted: o.converted, skipped: o.skipped, top });
    }
    let to = emu(to)?;
    if to == Emu::Kyty {
        return Err(Error::user("Only the app can put saves into KytyPS5, because they go into the folder it already has."));
    }
    if to == Emu::Other {
        return Err(Error::user("Only the app can put saves into another emulator: it first checks how that emulator keeps its saves."));
    }
    let ((slots, skipped), what) = if from == "ps5" {
        (ps5_to_victory::convert_ps5(saves, Options::default(), log)?, "PS5")
    } else {
        let from = emu(from)?;
        (emu_to_emu::read_checked(Some(saves), from, Options::default(), log)?, if from == Emu::Other { "Emulator" } else { from.display() })
    };
    let zip = if to.is_direct() {
        let zip = out.join(format!("{} save for {}.zip", what, to.display()));
        copy_zip(&zip, &slots, to, chrono::Utc::now().timestamp().max(1) as u64)?;
        zip
    } else {
        let kept = match keep {
            Some(k) => {
                let folder = unpack_saves(k, &out.join("keep"))?;
                victory::read_profile_in(&folder, to, log)?
            }
            None => Vec::new(),
        };
        let use_ = if to == Emu::Mandy { "Mandy restore" } else { "Victory import" };
        let zip = out.join(format!("{} save for {}.zip", what, use_));
        ps5_to_victory::write_import_zip(&zip, &slots, &kept, to)?;
        zip
    };
    log(&format!("{} save(s) converted.", slots.len()));
    Ok(Made { file: name_of(&zip), converted: slots.len(), skipped, top: None })
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// A zip to copy into an emulator's data folder by hand: 7952987A/saves/<user>/<scid>/<slot>/v<version>/...
/// Every emulator loads the highest complete v<N> and counts on from it, so `version` is the current time: it is
/// above any version the game has made, the copy never overwrites a file, and a later copy wins again.
fn copy_zip(out: &Path, slots: &[(String, Vec<u8>)], emu: Emu, version: u64) -> Result<()> {
    let root = format!("{}/{}", victory::TITLE_ID, victory::zip_root());
    let mut list = Vec::new();
    for (name, f0) in slots {
        let dir = format!("{}{}/v{}/", root, victory::slot_folder(name), version);
        for (file, data) in build_slot_files(name, f0, emu) {
            list.push((format!("{}{}", dir, file), data));
        }
    }
    let when = files::zip_now();
    let entries: Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> =
        list.iter().map(|(n, d)| (n.clone(), false, zip::CompressionMethod::Deflated, when, d.as_slice())).collect();
    files::write_zip(out, &entries)
}

/// Every file of a folder in one zip next to it.
fn zip_folder(dir: &Path) -> Result<PathBuf> {
    let out = PathBuf::from(format!("{}.zip", dir.to_string_lossy()));
    let mut list: Vec<(String, Vec<u8>)> = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        list.push((e.file_name().to_string_lossy().to_string(), std::fs::read(e.path())?));
    }
    list.sort();
    let when = files::zip_now();
    let entries: Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> =
        list.iter().map(|(n, d)| (n.clone(), false, zip::CompressionMethod::Deflated, when, d.as_slice())).collect();
    files::write_zip(&out, &entries)?;
    Ok(out)
}

/// The container folder in an emulator's saves: a folder as it is, or a save zip unpacked into `to`.
fn unpack_saves(src: &Path, to: &Path) -> Result<PathBuf> {
    let none = || Error::user("The file you chose to keep your profile from has no GTA VI saves in it.\nChoose the zip from Victory's F1 > EXPORT SAVE or Mandy's Saves > Back up, or leave that box empty.");
    if src.is_dir() {
        if let Some(f) = victory::find_save_folder(src) {
            return Ok(f);
        }
    }
    let mark = format!("{}/{}/", victory::VICTORY_USER, victory::VICTORY_SCID);
    let folder = to.join(victory::VICTORY_USER).join(victory::VICTORY_SCID);
    let mut any = false;
    for (name, data) in files::iter_files(src)? {
        let name = name.replace('\\', "/");
        let Some(at) = name.find(&mark) else { continue };
        let parts: Vec<&str> = name[at + mark.len()..].split('/').collect();
        if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || *p == "." || *p == "..") {
            continue; // <slot>/<version>/<file>
        }
        let dir = folder.join(parts[0]).join(parts[1]);
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join(parts[2]), data)?;
        any = true;
    }
    if any { Ok(folder) } else { Err(none()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_save_is_what_the_emulators_load() {
        let dir = std::env::temp_dir().join(format!("gta6save-web-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f0 = vec![7u8; 0x200];
        for emu in [Emu::Vodka, Emu::LarpCity] {
            let zip = dir.join(format!("{}.zip", emu.key()));
            copy_zip(&zip, &[("SARC0000".into(), f0.clone())], emu, 1_797_000_000).unwrap();
            let folder = unpack_saves(&zip, &dir.join(emu.key())).unwrap();
            // an older version made by the game is there too: the copied one wins
            let slot = victory::slot_folder("SARC0000");
            let old = folder.join(&slot).join("v12");
            std::fs::create_dir_all(&old).unwrap();
            for (n, d) in build_slot_files("SARC0000", &[1u8; 0x200], emu) {
                std::fs::write(old.join(n), d).unwrap();
            }
            let (v, files) = victory::read_container(&folder, &slot).unwrap();
            assert_eq!((v.as_str(), &files["0"]), ("v1797000000", &f0));
            assert_eq!(files.contains_key("blobs"), emu == Emu::LarpCity);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
