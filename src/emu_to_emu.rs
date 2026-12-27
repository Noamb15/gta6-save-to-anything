//! One PC emulator's saves -> another PC emulator.
//!
//! Every supported emulator keeps GTA VI's saves in the same Xbox layout with the same files (see
//! victory::Emu), so a story save moves over unchanged: its file "0" (the ASAV save) is read from the source
//! (a save folder, a data folder, or a save zip of any emulator), checked in full (decrypted, unpacked and
//! re-tagged, and it must come out the same), and then put into the other emulator the way it takes saves
//! (straight into its save folder after a backup, or as Victory's / Mandy's import zip).

use crate::params;
use crate::ps5_to_victory::{self, Outcome};
use crate::victory::{self, Emu};
use crate::victory_to_ps5::{self, Options};
use crate::{asav, Error, Log, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where `from`'s saves are read from: the chosen folder or zip, or else its save folder on this PC.
pub fn source_path(source: Option<&Path>, from: Emu) -> Result<PathBuf> {
    if let Some(s) = source {
        return Ok(s.to_path_buf());
    }
    from.save_folder().ok_or_else(|| {
        Error::user(format!(
            "No {} saves were found on this PC.\nStart the game in it and save first, or choose its data folder ({})\nor a save zip.",
            from.display(),
            from.data_hint()
        ))
    })
}

fn same_folder(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// The whole move. source: a folder or zip with the saves (None = `from`'s saves on this PC); target: for a
/// direct emulator its data folder, for Victory / Mandy where to save the import zip.
pub fn run(source: Option<&Path>, from: Emu, target: &Path, to: Emu, opts: Options, log: Log) -> Result<Outcome> {
    let src = source_path(source, from)?;
    if to.is_direct() {
        let from_folder = if src.is_dir() { victory::find_save_folder(&src) } else { None };
        let to_folder = victory::find_save_folder(target);
        if let (Some(a), Some(b)) = (&from_folder, &to_folder) {
            if same_folder(a, b) {
                return Err(Error::user(format!(
                    "{} and {} use the same save folder here, so they already share these saves:\n  {}\n\nNothing to do. Start the game in {} and load your save.",
                    from.display(),
                    to.display(),
                    b.to_string_lossy(),
                    to.display()
                )));
            }
        }
    }
    let mut found = victory_to_ps5::read_victory_saves(Some(&src), log)?;
    log(&format!("  found {} story save(s)", found.len()));
    opts.only_picked(&mut found, log)?;
    let (slots, skipped) = check_saves(&found, log)?;
    let what = if from == Emu::Other { "emulator" } else { from.display() };
    ps5_to_victory::deliver(slots, skipped, target, to, what, log)
}

/// Xbox-format story saves ({name: (where it came from, save bytes)}) checked in full: decrypted, unpacked and
/// re-tagged, and each must come out the same. Returns the good ones (name, save bytes) and the skipped names.
pub fn check_saves(found: &BTreeMap<String, (String, Vec<u8>)>, log: Log) -> Result<(Vec<(String, Vec<u8>)>, Vec<String>)> {
    log("");
    log("Checking:");
    let (mut slots, mut skipped) = (Vec::new(), Vec::new());
    for (name, (desc, raw)) in found {
        match asav::convert(&params::SAVE, raw, 2, 2) {
            Ok((f0, hdr)) => {
                log(&format!("  {}  {}  OK  (from {})", name, ps5_to_victory::pad(&hdr.title, 32), desc));
                slots.push((name.clone(), f0));
            }
            Err(e) => {
                log(&format!("  {}  SKIPPED: {}", name, e));
                skipped.push(name.clone());
            }
        }
    }
    if slots.is_empty() {
        return Err(Error::user(
            "None of the saves passed the check, so nothing was written.\n\nIf they load in the game, please open an issue on GitHub with the messages above.",
        ));
    }
    log("");
    Ok((slots, skipped))
}

/// `from`'s story saves (see run), checked, for the Xbox: (name, save bytes) and the skipped names.
pub fn read_checked(source: Option<&Path>, from: Emu, opts: Options, log: Log) -> Result<(Vec<(String, Vec<u8>)>, Vec<String>)> {
    let src = source_path(source, from)?;
    let mut found = victory_to_ps5::read_victory_saves(Some(&src), log)?;
    log(&format!("  found {} story save(s)", found.len()));
    opts.only_picked(&mut found, log)?;
    check_saves(&found, log)
}
