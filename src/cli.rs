//! The command line: one conversion from its arguments. Used by gta6save.exe and by the app when it is
//! started with arguments (then it runs without a window and writes its log next to the result).

use crate::victory::Emu;
use crate::victory_to_ps5::{Console, Edition, Options, Pack};
use crate::xbox::SignIn;
use crate::{emu_to_emu, ps5_to_victory, victory_to_ps5, xbox, Error, Log, Result};
use std::path::{Path, PathBuf};

/// One side of a conversion: the PS5, an Xbox Series X|S (its cloud saves), or a PC emulator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Ps5,
    Xbox,
    Pc(Emu),
}

impl Side {
    /// "ps5", "xbox", or an emulator's key (see Emu::from_key).
    pub fn parse(k: &str) -> Option<Side> {
        let k2 = k.trim().trim_start_matches('-').to_ascii_lowercase();
        match k2.as_str() {
            "ps5" => Some(Side::Ps5),
            "xbox" | "xbox-series" | "xbox-cloud" => Some(Side::Xbox),
            _ => Emu::from_key(k).map(Side::Pc),
        }
    }
    pub fn display(self) -> &'static str {
        match self {
            Side::Ps5 => "PS5",
            Side::Xbox => "Xbox",
            Side::Pc(e) => e.display(),
        }
    }
    /// The settings / command line key.
    pub fn key(self) -> &'static str {
        match self {
            Side::Ps5 => "ps5",
            Side::Xbox => "xbox",
            Side::Pc(e) => e.key(),
        }
    }
}

pub const USAGE: &str = "GTA VI save converter: PS5 <-> Xbox <-> any PC emulator, and PC emulator <-> PC emulator

  gta6save <from> <to> ...
      from / to: ps5, xbox, victory, mandy, vodka, vodka-continued, larpcity, minixs, larp-amd,
                 victory-bogdy, justcity, victory-xmem, darner, revictory, revictory-rdna3, kestrel-next,
                 victory-rx580, leila, revive, vodka-rdna, darlinglucia, gimmzy,
                 kelvaroq, yotikz, clancy-larp, pengvin, wingvin, larp-more-better, palmline,
                 tequila, suspect, coroq, vcrr, shadder, kytyps5,
                 other (any build with the same save files)

  PS5 -> emulator:       gta6save ps5 <emulator> <decrypted PS5 save> [where to save]
  emulator -> PS5:       gta6save <emulator> ps5 <decrypted PS5 save zip> [its saves, or -] [where to save]
                           [--normal-ps5] [--per-save | --all-in-one]
  emulator -> emulator:  gta6save <emulator> <emulator> [its saves, or -] [where to save]
  PS5 -> PS5:            gta6save ps5 ps5 <decrypted PS5 save> [where to save] --edition=PPSA01547
                           For another edition of the game, for example PPSA38500 to PPSA01547.
                           It needs no save from the new one.
                           PPSA01547 = US / Europe, PPSA38500 = Australia / NZ, PPSA29660 = Japan
                           [--normal-ps5] [--per-save | --all-in-one]
  Xbox -> emulator:      gta6save xbox <emulator> [Xbox backup folder, or -] [where to save]
  Xbox -> PS5:           gta6save xbox ps5 <decrypted PS5 save zip> [Xbox backup folder, or -] [where to save]
  emulator -> Xbox:      gta6save <emulator> xbox [its saves, or -] [Xbox backup folder]
  PS5 -> Xbox:           gta6save ps5 xbox <decrypted PS5 save> [Xbox backup folder]

  Xbox: the cloud saves of the account you sign in to. A backup zip of them is
        always made first (default folder: Documents\\GTA6 Save to Anything\\Xbox backups). Saves sent to
        the Xbox replace the same slots there; your Xbox needs a save in each slot you bring over.
        Quit GTA VI on the Xbox first.
        BETA: experimental. Xbox -> PC works in game; PC -> Xbox worked for two testers so far.
        It uses Xbox Live in a way Microsoft doesn't officially support. Use it at your own risk.
  --code          Xbox only: sign in with a code at microsoft.com/link instead of the Xbox app. gta6save.exe
                  needs it, because only GTA6-Save-to-Anything.exe can use the Xbox app. Linux always does it.
                  Much more experimental, and sending with it is riskier than downloading.
                  Microsoft will show \"Minecraft for Android\". This isn't official and your account could
                  be at risk, but we found no reports of anyone getting banned for it so far.
  --only=1,3,auto only these saves: slot numbers as the app shows them, and auto for the autosave
                  (default: all of them). The other slots stay as they are.
  --take-over     to the Xbox only: when the cloud saves stay in use although the Xbox is off, take them over.
                  Progress that Xbox hasn't uploaded yet can be lost. If it doesn't work, tell me on GitHub.

  its saves:      a data folder, a save folder or a save zip. - (or nothing) = the one on this PC.
  where to save:  Victory: your game's Saves folder (or a .zip name). Mandy: any folder (or a .zip name).
                  Every other emulator: its data folder (found by itself when left out). The saves go
                  straight in, after a backup of the ones there, and never while it runs.
                  PS5: a folder or a .zip name.
  --normal-ps5    for a normal (not jailbroken) PS5: files and steps for garlicsaves.com
                  (default: a jailbroken PS5 with Garlic Save Manager's IMPORT)
  --per-save | --all-in-one   one zip per save, or all in one zip

  The older forms still work:
  gta6save ps5-to-victory <decrypted PS5 save> [where to save] [--mandy | --vodka | --larpcity | --<emulator>]
  gta6save victory-to-ps5 <decrypted PS5 save zip> [saves, or -] [where to save] [--<emulator>] [--normal-ps5] ...

Run it without anything after the name (or double-click it) to be asked step by step.
";

fn usage_error(msg: &str) -> Error {
    Error::user(format!("{}\n\n{}", msg, USAGE))
}

/// Where the saves go when no place was given: a direct emulator's data folder on this PC, else `cwd`.
pub fn default_target(to: Side, cwd: &Path) -> Result<PathBuf> {
    match to {
        Side::Xbox => Ok(xbox::default_backup_dir()),
        Side::Pc(e) if e.is_direct() => e.data_folder().ok_or_else(|| {
            Error::user(format!(
                "{d}'s data folder wasn't found on this PC. Give it as the place to save ({}).\nStart the game in {d} once if it has never run.",
                e.data_hint(),
                d = e.display()
            ))
        }),
        _ => Ok(cwd.to_path_buf()),
    }
}

/// The PS5 options from the flags.
pub fn ps5_options(flags: &[String]) -> Options {
    let console = if flags.iter().any(|f| f == "--normal-ps5") { Console::Normal } else { Console::Jailbroken };
    let mut opts = Options::for_console(console);
    if flags.iter().any(|f| f == "--per-save") {
        opts.pack = Pack::PerSave;
    }
    if flags.iter().any(|f| f == "--all-in-one") {
        opts.pack = Pack::AllInOne;
    }
    opts.take_over = flags.iter().any(|f| f == "--take-over");
    opts
}

/// One conversion, any direction. `source`: the PC saves (None = the emulator's on this PC); `ps5`: the
/// decrypted PS5 save (the saves when coming from the PS5, the template when going to it). Returns the
/// result's path, how many saves, the skipped ones, and the "what next" text.
pub fn convert(from: Side, to: Side, ps5: Option<&Path>, source: Option<&Path>, target: &Path, opts: Options, how: SignIn, log: Log) -> Result<(PathBuf, usize, Vec<String>, String)> {
    let backups = |p: Option<&Path>| p.map(Path::to_path_buf).unwrap_or_else(xbox::default_backup_dir);
    match (from, to) {
        (Side::Ps5, Side::Ps5) => {
            let ps5 = ps5.ok_or_else(|| Error::user("Choose your decrypted PS5 save."))?;
            let edition = opts.edition.ok_or_else(|| Error::user("Say which edition of the game the saves are for."))?;
            let o = victory_to_ps5::change_edition(ps5, edition, target, opts, log)?;
            let (main, more) = victory_to_ps5::next_steps(opts, o.converted, &o.zip);
            Ok((o.zip, o.converted, o.skipped, format!("{}\n{}", main, more)))
        }
        (Side::Xbox, Side::Xbox) => Err(Error::user("Both sides are the Xbox. Pick the PS5 or a PC emulator on one side.")),
        (Side::Xbox, Side::Pc(e)) => {
            let mut d = xbox::download(how, &backups(source), log)?;
            opts.only_picked(&mut d.saves, log)?;
            let (slots, skipped) = emu_to_emu::check_saves(&d.saves, log)?;
            let o = ps5_to_victory::deliver(slots, skipped, target, e, "Xbox", log)?;
            Ok((o.zip, o.converted, o.skipped, ps5_to_victory::next_steps(e)))
        }
        (Side::Xbox, Side::Ps5) => {
            let ps5 = ps5.ok_or_else(|| Error::user("Choose your decrypted PS5 save zip (from YOUR PS5)."))?;
            let d = xbox::download(how, &backups(source), log)?;
            log("");
            let o = victory_to_ps5::run(ps5, Some(&d.zip), target, opts, log)?;
            let (main, more) = victory_to_ps5::next_steps(opts, o.converted, &o.zip);
            Ok((o.zip, o.converted, o.skipped, format!("{}\n{}", main, more)))
        }
        (Side::Ps5, Side::Xbox) => {
            let ps5 = ps5.ok_or_else(|| Error::user("Choose your decrypted PS5 save."))?;
            let (slots, skipped) = ps5_to_victory::convert_ps5(ps5, opts, log)?;
            let o = xbox::send(how, opts.take_over, slots, skipped, target, "PS5", log)?;
            Ok((o.zip, o.converted, o.skipped, xbox::NEXT_STEPS.to_string()))
        }
        (Side::Pc(e), Side::Xbox) => {
            let (slots, skipped) = emu_to_emu::read_checked(source, e, opts, log)?;
            let what = if e == Emu::Other { "emulator" } else { e.display() };
            let o = xbox::send(how, opts.take_over, slots, skipped, target, what, log)?;
            Ok((o.zip, o.converted, o.skipped, xbox::NEXT_STEPS.to_string()))
        }
        (Side::Ps5, Side::Pc(e)) => {
            let ps5 = ps5.ok_or_else(|| Error::user("Choose your decrypted PS5 save."))?;
            let o = ps5_to_victory::run(ps5, target, e, opts, log)?;
            Ok((o.zip, o.converted, o.skipped, ps5_to_victory::next_steps(e)))
        }
        (Side::Pc(e), Side::Ps5) => {
            let ps5 = ps5.ok_or_else(|| Error::user("Choose your decrypted PS5 save zip (from YOUR PS5)."))?;
            let src = emu_to_emu::source_path(source, e)?;
            let o = victory_to_ps5::run(ps5, Some(&src), target, opts, log)?;
            let (main, more) = victory_to_ps5::next_steps(opts, o.converted, &o.zip);
            Ok((o.zip, o.converted, o.skipped, format!("{}\n{}", main, more)))
        }
        (Side::Pc(a), Side::Pc(b)) => {
            let o = emu_to_emu::run(source, a, target, b, opts, log)?;
            Ok((o.zip, o.converted, o.skipped, ps5_to_victory::next_steps(b)))
        }
    }
}

/// "1,3,auto" as slot bits: slot 1 is SARC0000 (as the app shows it), auto is the autosave.
fn picked_slots(only: &str) -> Option<u32> {
    only.split(',').map(str::trim).try_fold(0, |bits, s| match (s, s.parse::<u32>()) {
        ("auto", _) => Some(bits | victory_to_ps5::slot_bit(victory_to_ps5::AUTOSAVE)),
        (_, Ok(n @ 1..=15)) => Some(bits | 1 << (n - 1)),
        _ => None,
    })
}

/// The arguments (without the program name) split into plain ones and "--" flags.
pub fn split(all: &[String]) -> (Vec<String>, Vec<String>) {
    let flags = all.iter().filter(|a| a.starts_with("--")).cloned().collect();
    let args = all.iter().filter(|a| !a.starts_with("--")).cloned().collect();
    (args, flags)
}

/// The emulator named by a flag (--vodka, --larpcity, ...), if any; an error for two of them.
fn emu_flag(flags: &[String]) -> Result<Option<Emu>> {
    let named: Vec<Emu> = flags.iter().filter_map(|f| Emu::from_key(f)).collect();
    match named.as_slice() {
        [] => Ok(None),
        [e] => Ok(Some(*e)),
        _ => Err(usage_error("Name only one emulator.")),
    }
}

/// Runs the conversion the arguments ask for. Returns the result's path, the number of saves, the skipped
/// ones and the "what next" text.
pub fn run(all: &[String], cwd: &Path, log: Log) -> Result<(PathBuf, usize, Vec<String>, String)> {
    let (args, flags) = split(all);
    let known_flag = |f: &str| ["--normal-ps5", "--per-save", "--all-in-one", "--code", "--take-over"].contains(&f) || f.starts_with("--edition=") || f.starts_with("--only=") || Emu::from_key(f).is_some();
    if let Some(bad) = flags.iter().find(|f| !known_flag(f)) {
        return Err(usage_error(&format!("Unknown option: {}", bad)));
    }
    let mut opts = ps5_options(&flags);
    if let Some(only) = flags.iter().find_map(|f| f.strip_prefix("--only=")) {
        opts.leave_out = !picked_slots(only).ok_or_else(|| usage_error("--only= takes slot numbers and \"auto\", with commas between them. For example: --only=1,3,auto"))?;
    }
    let path = |i: usize| args.get(i).filter(|s| s.as_str() != "-").map(PathBuf::from);
    let (from, to, rest) = match args.first().map(|s| s.to_lowercase()) {
        Some(c) if c == "ps5-to-victory" => (Side::Ps5, Side::Pc(emu_flag(&flags)?.unwrap_or(Emu::Victory)), 1),
        Some(c) if c == "victory-to-ps5" => (Side::Pc(emu_flag(&flags)?.unwrap_or(Emu::Victory)), Side::Ps5, 1),
        Some(_) => match (args.first().and_then(|a| Side::parse(a)), args.get(1).and_then(|a| Side::parse(a))) {
            (Some(f), Some(t)) => {
                if emu_flag(&flags)?.is_some() {
                    return Err(usage_error("Name the emulators as <from> <to>, not with --."));
                }
                (f, t, 2)
            }
            _ => return Err(usage_error("Say what to convert: <from> <to>, for example: gta6save ps5 vodka ...")),
        },
        None => return Err(usage_error("Say what to convert.")),
    };
    let edition = flags.iter().find_map(|f| f.strip_prefix("--edition="));
    match ((from, to) == (Side::Ps5, Side::Ps5), edition) {
        (true, id) => {
            opts.edition = id.and_then(Edition::from_id);
            if opts.edition.is_none() {
                return Err(usage_error("Say which edition the saves are for: --edition=PPSA01547 (US / Europe), --edition=PPSA38500 (Australia / NZ)\nor --edition=PPSA29660 (Japan)."));
            }
        }
        (false, Some(_)) => return Err(usage_error("--edition is only for PS5 to PS5.")),
        _ => {}
    }
    let code = flags.iter().any(|f| f == "--code");
    if code && from != Side::Xbox && to != Side::Xbox {
        return Err(usage_error("--code is only for the Xbox."));
    }
    let how = if code { SignIn::Code } else { SignIn::usual() };
    // never the riskier way without being asked for it
    if cfg!(windows) && !code && how == SignIn::Code && (from == Side::Xbox || to == Side::Xbox) {
        return Err(usage_error("gta6save.exe signs in to the Xbox with a code (much more experimental, riskier): add --code to do that.\nThe recommended way, through the Xbox app on this PC, is in GTA6-Save-to-Anything.exe. It takes the same arguments."));
    }
    log(&format!("GTA VI  {} save -> {}\n", from.display(), to.display()));
    let (ps5, source, target) = match (from, to) {
        (Side::Ps5, _) => (path(rest), None, path(rest + 1)),
        (_, Side::Ps5) => (path(rest), path(rest + 1), path(rest + 2)),
        _ => (None, path(rest), path(rest + 1)),
    };
    let max = match (from, to) {
        (f, Side::Ps5) if f != Side::Ps5 => rest + 3,
        _ => rest + 2,
    };
    if args.len() > max {
        return Err(usage_error("Too many paths."));
    }
    if matches!(from, Side::Ps5) || matches!(to, Side::Ps5) {
        if ps5.is_none() {
            return Err(usage_error("Give your decrypted PS5 save."));
        }
    }
    let target = match target {
        Some(t) => t,
        None => default_target(to, cwd)?,
    };
    convert(from, to, ps5.as_deref(), source.as_deref(), &target, opts, how, log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_takes_the_app_slot_numbers() {
        assert_eq!(picked_slots("1,3,auto"), Some(1 | 4 | 1 << 15));
        assert_eq!(picked_slots(" 15 "), Some(1 << 14));
        for bad in ["", "0", "16", "1,", "x", "-1"] {
            assert_eq!(picked_slots(bad), None, "{bad}");
        }
        let o = Options { leave_out: !picked_slots("2").unwrap(), ..Options::default() };
        let mut saves: std::collections::BTreeMap<String, u8> = ["SARC0000", "SARC0001", "SARC0015"].map(|s| (s.to_string(), 0)).into();
        o.only_picked(&mut saves, &mut |_: &str| {}).unwrap();
        assert_eq!(saves.keys().collect::<Vec<_>>(), ["SARC0001"]);
        saves.remove("SARC0001");
        saves.insert("SARC0000".into(), 0);
        assert!(o.only_picked(&mut saves, &mut |_: &str| {}).is_err());
    }
}
