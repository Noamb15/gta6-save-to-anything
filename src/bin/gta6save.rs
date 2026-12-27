//! gta6save: the command-line converter.
//!
//!   gta6save <from> <to> ...        (from / to: ps5 or an emulator; see cli::USAGE)
//!   gta6save ps5-to-victory ... / victory-to-ps5 ...   (the older forms, still working)
//!
//! Double-clicked (no arguments), it asks its questions in the window instead, and waits for Enter
//! before closing so the result can be read.

use gta6save::cli::{self, Side};
use gta6save::victory::Emu;
use gta6save::victory_to_ps5::{Console, Edition, Options};
use gta6save::xbox::{self, SignIn};
use gta6save::Error;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = gta6save::xbox::helper(&all) {
        std::process::exit(code);
    }
    if all.is_empty() {
        let code = interactive();
        std::process::exit(code);
    }
    if all.iter().any(|a| a == "--help" || a == "-h" || a == "/?") {
        print!("{}", cli::USAGE);
        std::process::exit(0);
    }
    let mut log = |s: &str| println!("{}", s);
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let result = cli::run(&all, &cwd, &mut log).map(|(_, _, _, next)| next);
    std::process::exit(report(result));
}

fn report(result: gta6save::Result<String>) -> i32 {
    match result {
        Ok(next) => {
            println!("{}", next);
            0
        }
        Err(Error::User(m)) => {
            println!("\nERROR: {}", m);
            1
        }
        Err(Error::Other(m)) => {
            println!("\nERROR: {}", m);
            2
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Step by step (double-clicked)
// -------------------------------------------------------------------------------------------------

/// One answer typed or dragged into the window. None when the input has ended.
fn ask(question: &str) -> Option<String> {
    print!("{}", question);
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line).ok()? == 0 {
        return None;
    }
    // a file dragged into the window arrives in quotes
    Some(line.trim().trim_matches('"').trim().to_string())
}

/// Asks until the answer is an existing file or folder (or empty, when `empty_ok`).
fn ask_path(question: &str, empty_ok: bool) -> Option<String> {
    loop {
        let a = ask(question)?;
        if a.is_empty() && empty_ok {
            return Some(a);
        }
        if !a.is_empty() && Path::new(&a).exists() {
            return Some(a);
        }
        println!("  Can't find that. Drag the file or folder into this window, or type its full path.\n");
    }
}

fn pause() {
    print!("\nPress Enter to close this window...");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    let _ = std::io::stdin().lock().read_line(&mut s);
}

/// Every side, numbered as in the menu: 1 = PS5, 2 = Xbox, then the emulators.
fn sides() -> Vec<Side> {
    [Side::Ps5, Side::Xbox].into_iter().chain(Emu::ALL.into_iter().map(Side::Pc)).collect()
}

fn side_label(s: Side) -> String {
    match s {
        Side::Ps5 => "PS5 (a decrypted save from Garlic Save Manager)".to_string(),
        Side::Xbox => "Xbox Series X|S (its cloud saves) - BETA".to_string(),
        Side::Pc(Emu::Victory) => "Victory (F1 > IMPORT SAVE)".to_string(),
        Side::Pc(Emu::Mandy) => "Mandy (Leonida launcher > Saves > Restore)".to_string(),
        Side::Pc(Emu::Other) => "Another emulator with the same save files (you choose its data folder)".to_string(),
        Side::Pc(e) => e.display().to_string(),
    }
}

fn pick_side(question: &str, not: Option<Side>) -> Option<Side> {
    let all = sides();
    println!("{}", question);
    for (i, s) in all.iter().enumerate() {
        println!("  {:>2}) {}", i + 1, side_label(*s));
    }
    println!();
    loop {
        let a = ask(&format!("Type 1 to {} and press Enter: ", all.len()))?;
        match a.parse::<usize>().ok().filter(|n| (1..=all.len()).contains(n)).map(|n| all[n - 1]) {
            Some(s) if Some(s) == not && s != Side::Pc(Emu::Other) && s != Side::Ps5 => println!("  Pick a different one than the first."),
            Some(s) => return Some(s),
            None => println!("  Please type a number from 1 to {}.", all.len()),
        }
    }
}

fn interactive() -> i32 {
    println!("GTA VI Save to Anything (PS5 <-> Xbox <-> PC emulators, and emulator <-> emulator)");
    println!("Made by Noamb15 (@BusiNoam on X)  -  https://github.com/Noamb15/gta6-save-to-anything\n");
    println!("Tip: GTA6-Save-to-Anything.exe does the same with buttons.\n");
    let Some(from) = pick_side("Where are your saves now?", None) else { return 2 };
    println!();
    let Some(to) = pick_side("Where do you want them?", Some(from)) else { return 2 };
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut log = |s: &str| println!("{}", s);
    println!();
    // the PS5 save: the saves themselves (from the PS5), or the template (to the PS5)
    let ps5 = match (from, to) {
        (Side::Ps5, _) => match ask_path("Drag your DECRYPTED PS5 save zip (from Garlic Save Manager) into this window, then press Enter:\n> ", false) {
            Some(p) => Some(PathBuf::from(p)),
            None => return 2,
        },
        _ => None,
    };
    // the PC saves
    let mut source: Option<PathBuf> = None;
    if let Side::Pc(e) = from {
        let found = e.save_folder();
        let q = match &found {
            Some(f) => format!(
                "Your {} saves: press Enter to use this PC's ({}),\nor drag its data folder or a save zip here:\n> ",
                e.display(),
                f.parent().and_then(|p| p.parent()).map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
            ),
            None => format!("No {} saves found on this PC. Drag its data folder ({}) or a save zip here:\n> ", e.display(), e.data_hint()),
        };
        let Some(s) = ask_path(&q, found.is_some()) else { return 2 };
        source = if s.is_empty() { found } else { Some(PathBuf::from(s)) };
    }
    let mut how = SignIn::usual();
    if from == Side::Xbox || to == Side::Xbox {
        if cfg!(windows) {
            println!("How do you want to sign in to your Xbox account?");
            println!("  1) the Xbox app on this PC (recommended)");
            println!("  2) a code from Microsoft, without the Xbox app (much more experimental, riskier)\n");
            how = loop {
                match ask("Type 1 or 2 and press Enter: ").as_deref() {
                    None => return 2,
                    Some("1") => break SignIn::App,
                    Some("2") => break SignIn::Code,
                    _ => println!("  Please type 1 or 2."),
                }
            };
        }
        if how == SignIn::Code {
            println!("\n{}", gta6save::xbox_code::WARNING);
            if to == Side::Xbox {
                println!("Sending with a code is riskier than downloading, because it changes saves on your Xbox.");
            }
            if ask("Press Enter to go on (or close this window to stop): ").is_none() {
                return 2;
            }
        }
        println!();
    }
    if from == Side::Xbox || to == Side::Xbox {
        println!("BETA: Xbox support is experimental. Getting saves from an Xbox to a PC works in game;\nsending PC saves to a real Xbox worked for two testers so far.\nIt uses Xbox Live in a way Microsoft doesn't officially support. Use it at your own risk.\n");
        println!(
            "Xbox: {} (the one you play GTA VI on).\nOn the Xbox: save, quit GTA VI and wait a minute for the cloud sync. A backup of your Xbox cloud\nsaves goes to {} first.",
            if how == SignIn::Code { "this uses the account you sign in to with the code" } else { "this uses the account signed in to the Xbox app on this PC" },
            xbox::default_backup_dir().to_string_lossy()
        );
        if to == Side::Xbox {
            println!("The saves replace the same slots on your Xbox: it needs a save in each slot you bring over.");
            if ask("Press Enter to go on (or close this window to stop): ").is_none() {
                return 2;
            }
        }
        println!();
    }
    let ps5 = match (ps5, to) {
        (None, Side::Ps5) => match ask_path("\nDrag your DECRYPTED PS5 save zip (from Garlic Save Manager, made from YOUR PS5) here:\n> ", false) {
            Some(p) => Some(PathBuf::from(p)),
            None => return 2,
        },
        (p, _) => p,
    };
    // where to
    let target = match to {
        Side::Xbox => gta6save::xbox::default_backup_dir(),
        Side::Ps5 => {
            let Some(d) = ask_path("\nWhere to save? Drag a folder here, or just press Enter to save it next to this program:\n> ", true) else { return 2 };
            if d.is_empty() { cwd.clone() } else { PathBuf::from(d) }
        }
        Side::Pc(e) if e.is_direct() => {
            let data = e.data_folder();
            let q = match &data {
                Some(f) => format!(
                    "\nClose the emulator first. Press Enter to put the saves into this PC's {d} ({}),\nor drag {d}'s data folder here:\n> ",
                    f.to_string_lossy(),
                    d = e.display()
                ),
                None => format!("\nClose the emulator first. Drag {d}'s data folder here ({}):\n> ", e.data_hint(), d = e.display()),
            };
            let Some(d) = ask_path(&q, data.is_some()) else { return 2 };
            if d.is_empty() { data.unwrap_or(cwd.clone()) } else { PathBuf::from(d) }
        }
        Side::Pc(Emu::Victory) => {
            let Some(d) = ask_path("\nWhere to save? Drag your game's Saves folder (next to game_scarlett_master.exe) here,\nor just press Enter to save it next to this program:\n> ", true) else { return 2 };
            if d.is_empty() { cwd.clone() } else { PathBuf::from(d) }
        }
        Side::Pc(_) => {
            let Some(d) = ask_path("\nWhere to save? Drag a folder here, or just press Enter to save it next to this program:\n> ", true) else { return 2 };
            if d.is_empty() { cwd.clone() } else { PathBuf::from(d) }
        }
    };
    let mut opts = Options::default();
    if to == Side::Ps5 {
        println!("\nWhich PS5 is it for?");
        println!("  1) a jailbroken PS5: you import with Garlic Save Manager");
        println!("  2) a normal PS5: you encrypt on garlicsaves.com with your account ID\n");
        let console = loop {
            match ask("Type 1 or 2 and press Enter: ").as_deref() {
                None => return 2,
                Some("1") => break Console::Jailbroken,
                Some("2") => break Console::Normal,
                _ => println!("  Please type 1 or 2."),
            }
        };
        opts = Options::for_console(console);
        if from == Side::Ps5 {
            println!("\nWhich edition of the game do you have now?");
            for (i, e) in Edition::ALL.iter().enumerate() {
                println!("  {}) {} ({})", i + 1, e.place(), e.id());
            }
            println!();
            opts.edition = loop {
                let Some(a) = ask("Type 1, 2 or 3 and press Enter: ") else { return 2 };
                match a.parse::<usize>().ok().and_then(|n| Edition::ALL.get(n.wrapping_sub(1))) {
                    Some(e) => break Some(*e),
                    None => println!("  Please type 1, 2 or 3."),
                }
            };
        }
    }
    println!("\nGTA VI  {} save -> {}\n", from.display(), to.display());
    let r = cli::convert(from, to, ps5.as_deref(), source.as_deref(), &target, opts, how, &mut log).map(|(_, _, _, next)| next);
    let code = report(r);
    pause();
    code
}
