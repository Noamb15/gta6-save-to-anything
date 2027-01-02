//! GTA6-Save-to-Anything.exe: one window for every direction.
//!
//! "From" and "To" pick the two sides: the PS5, an Xbox Series X|S (its cloud saves, through the Xbox app's
//! sign-in on this PC), or any of the PC emulators (Victory, Mandy, VODKA, vodka-continued, LarpCity,
//! MiniXS, larp-amd, victory-bogdy, JustCity, VIctory-xmem, Darner, ReVIctory, ReVictory-RDNA3,
//! kestrel-next, victory-rx580, Leila, ReVive, vodka-rdna, DarlingLucia, Gimmzy, Kelvaroq, yotikz,
//! clancy-larp, PengVIn, WingVIn, larp-more-better, Palmline, TEQUILA, Suspect, coroq, vcrr, SHADDER, KytyPS5, or another build with the same save files). The steps follow the choice:
//!   PS5 -> PC:  your decrypted PS5 save, then where it goes
//!   PC -> PS5:  your PC saves (found by themselves), your decrypted PS5 save (the template), save as
//!   PC -> PC:   your PC saves (found by themselves), then where they go
//!   Xbox -> ...: the folder for the Xbox backup, then as above; ... -> Xbox: the saves, then that folder
//! For the Xbox there are two ways to sign in: the Xbox app on this PC (recommended), or a code from Microsoft
//! (riskier; the only way on Linux).
//! Victory gets a zip for F1 > IMPORT SAVE, Mandy a zip for Saves > Restore; every other emulator gets the
//! saves straight into its save folder (after a backup, never while it runs).
//! Command line (no window): GTA6-Save-to-Anything.exe <from> <to> ... (like gta6save.exe; the log is
//! written next to the result).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[path = "../gui/m3.rs"]
mod m3;
#[path = "../gui/ui.rs"]
mod ui;
#[path = "../gui/viewer.rs"]
mod viewer;
#[path = "../gui/save_card.rs"]
mod save_card;
#[path = "../gui/wrapped.rs"]
mod wrapped;
#[path = "../gui/pick.rs"]
mod pick;
#[path = "../gui/party.rs"]
mod party;
#[path = "../gui/folder.rs"]
mod folder;
#[path = "../gui/time_page.rs"]
mod time_page;
#[path = "../gui/console_cards.rs"]
mod console_cards;
#[path = "../gui/sync_page.rs"]
mod sync_page;
#[path = "../gui/ask.rs"]
mod ask;
#[path = "../gui/vote_page.rs"]
mod vote_page;

use gta6save::auto_sync;
use gta6save::cli::{self, Side};
use gta6save::victory::Emu;
use gta6save::xbox::{self, SignIn};
use gta6save::xbox_code;
use gta6save::victory_to_ps5::{self, Console, Edition, Options, Pack};
use std::path::{Path, PathBuf};
use ui::{Converter, Dialogs, Done, Job, Look, Settings};

const XBOX_READ_WARNING: &str = "Xbox to PC works in game, for Xbox Series X and Series S; Xbox to PS5 is not tested on a real PS5 yet. It uses Xbox Live in a way Microsoft doesn't officially support, so it may stop working. Downloading only READS your Xbox cloud saves: it never changes anything on your Xbox. Use it at your own risk.";
const XBOX_SEND_WARNING: &str = "Sending PC saves to a real Xbox worked for two testers so far. It uses Xbox Live in a way Microsoft doesn't officially support. Sending REPLACES saves on your Xbox, and if something goes wrong your Xbox may not load them. All your Xbox cloud saves are backed up first: keep that zip. Use it at your own risk.";
const KYTY_NOTE: &str = "One player loaded a converted VODKA autosave in the game on KytyPS5-Native; story saves in other slots aren't confirmed in the game yet. GTA VI plays in KytyPS5-Native (Linux on a BC-250); in the regular KytyPS5 it still crashes while loading. Your KytyPS5 saves are backed up first.";
const XBOX_CODE_WARNING: &str = "Much more experimental than the Xbox app's sign-in. Microsoft will show \"Minecraft for Android\". This isn't official and your account could be at risk, but we found no reports of anyone getting banned for it so far. It only downloads: it never changes anything on your Xbox.";
const XBOX_CODE_SEND_WARNING: &str = "Sending REPLACES saves on your Xbox, so it is riskier than downloading, and the code sign-in is much more experimental than the Xbox app. Microsoft will show \"Minecraft for Android\". This isn't official and your account could be at risk, but we found no reports of anyone getting banned for it so far. All your Xbox cloud saves are backed up first: keep that zip.";
const APP_NAME: &str = "GTA VI Save to Anything";
const NOT_A_SAVE: &str = "That doesn't look like a GTA VI save from a PC emulator, or a decrypted PS5 save.";

/// What each step asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    /// the decrypted PS5 save (the saves from the PS5, or the template going to it)
    Ps5,
    /// the PC emulator's saves
    PcSaves,
    /// where the PS5 zip goes
    SaveAs,
    /// where the saves go on the PC (a data folder, or where the import zip goes)
    PcDest,
    /// the Xbox: the folder its cloud saves are backed up to (before a send, and on every download)
    Xbox,
}

struct App {
    from: Side,
    to: Side,
    ps5: String,
    source: String,
    out: String,
    dest: String,
    xbox: String,
    opts: Options,
    /// the slots that stay behind (Options::leave_out)
    leave_out: u32,
    /// PS5 to PS5: the edition the saves go to
    edition: Edition,
    how: SignIn,
    settings: Settings,
}

/// The choice cards, in the order they are shown.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Card {
    Edition,
    Console,
    Files,
    SignIn,
    /// after a send that gave up because the cloud saves stayed in use
    InUse,
}

/// The sides in the dropdowns' order: the PS5, the Xbox, then every emulator.
fn sides() -> Vec<Side> {
    [Side::Ps5, Side::Xbox].into_iter().chain(Emu::ALL.into_iter().map(Side::Pc)).collect()
}

fn side_index(s: Side) -> usize {
    sides().iter().position(|x| *x == s).unwrap_or(0)
}

fn side_key(s: Side) -> &'static str {
    s.key()
}

/// The emulator's saves on this PC, as shown in step 1 (…\data\7952987A\saves), or "".
fn found_saves(e: Emu) -> String {
    if e == Emu::Kyty {
        // only the game's own folder: KytyPS5 keeps its caches next to it
        return e.save_folder().map(|f| ui::norm(&f)).unwrap_or_default();
    }
    e.save_folder().and_then(|f| f.parent().and_then(|p| p.parent()).map(ui::norm)).unwrap_or_default()
}

fn opts_from(settings: &Settings) -> Options {
    let console = if settings.get("console") == "normal" { Console::Normal } else { Console::Jailbroken };
    let mut o = Options::for_console(console);
    match settings.get("pack").as_str() {
        "per_save" => o.pack = Pack::PerSave,
        "all_in_one" => o.pack = Pack::AllInOne,
        _ => {}
    }
    o
}

impl App {
    fn cards(&self) -> Vec<Card> {
        let mut v = Vec::new();
        if self.new_edition() {
            v.push(Card::Edition);
        }
        if self.to == Side::Ps5 {
            v.extend([Card::Console, Card::Files]);
        }
        // on Linux there is no Xbox app, so nothing to choose
        if (self.from == Side::Xbox) != (self.to == Side::Xbox) && cfg!(windows) && !ui::linux_look() {
            v.push(Card::SignIn);
        }
        if self.to == Side::Xbox && self.from != Side::Xbox && xbox::stayed_in_use() {
            v.push(Card::InUse);
        }
        v
    }
    /// PS5 to PS5: the same saves for another edition of the game.
    fn new_edition(&self) -> bool {
        self.from == Side::Ps5 && self.to == Side::Ps5
    }
    /// The PS5 options of this route.
    fn options(&self) -> Options {
        Options { edition: self.new_edition().then_some(self.edition), take_over: self.taking_over(), leave_out: self.leave_out, ..self.opts }
    }
    /// True when the next send takes the cloud saves over from the device that holds them.
    fn taking_over(&self) -> bool {
        self.opts.take_over && self.cards().contains(&Card::InUse)
    }
    /// After a choice changed: a "Save as" name that is still the old default name follows it.
    fn rename_out(&mut self, old_name: &str) {
        if Path::new(&self.out).file_name().is_some_and(|n| n.to_string_lossy() == old_name) {
            self.out = Path::new(&self.out).with_file_name(self.options().out_name()).to_string_lossy().to_string();
        }
    }
    /// True when this run signs in to the Xbox with a code.
    fn with_code(&self) -> bool {
        (self.from == Side::Xbox) != (self.to == Side::Xbox) && self.how == SignIn::Code
    }

    fn steps(&self) -> Vec<Step> {
        match (self.from, self.to) {
            (Side::Xbox, Side::Xbox) => vec![],
            (Side::Ps5, Side::Ps5) => vec![Step::Ps5, Step::SaveAs],
            (Side::Ps5, Side::Pc(_)) => vec![Step::Ps5, Step::PcDest],
            (Side::Pc(_), Side::Ps5) => vec![Step::PcSaves, Step::Ps5, Step::SaveAs],
            (Side::Pc(_), Side::Pc(_)) => vec![Step::PcSaves, Step::PcDest],
            (Side::Xbox, Side::Pc(_)) => vec![Step::Xbox, Step::PcDest],
            (Side::Xbox, Side::Ps5) => vec![Step::Xbox, Step::Ps5, Step::SaveAs],
            (Side::Pc(_), Side::Xbox) => vec![Step::PcSaves, Step::Xbox],
            (Side::Ps5, Side::Xbox) => vec![Step::Ps5, Step::Xbox],
        }
    }

    fn value(&self, s: Step) -> &str {
        match s {
            Step::Ps5 => &self.ps5,
            Step::PcSaves => &self.source,
            Step::SaveAs => &self.out,
            Step::PcDest => &self.dest,
            Step::Xbox => &self.xbox,
        }
    }

    /// "Step 2 of 3: " for the dialog titles.
    fn step_of(&self, s: Step) -> String {
        let all = self.steps();
        let i = all.iter().position(|x| *x == s).unwrap_or(0);
        format!("Step {} of {}: ", i + 1, all.len())
    }

    fn dest_key(&self) -> String {
        format!("dest_{}", side_key(self.to))
    }

    /// The remembered place for the saves going to this emulator (a direct one: its data folder on this PC).
    fn dest_for(&self) -> String {
        let Side::Pc(e) = self.to else { return String::new() };
        let d = self.settings.get(&self.dest_key());
        // up to v3.2.1-beta the app pointed JustCity at Darner's folder: don't go on using that one
        let wrong = self.to == Side::Pc(Emu::JustCity) && Emu::in_darner_default(Path::new(&d));
        if !d.is_empty() && !wrong && Path::new(&d).is_dir() {
            return d;
        }
        if e.is_direct() {
            e.data_folder().map(|f| ui::norm(&f)).unwrap_or_default()
        } else {
            String::new()
        }
    }

    /// Fills in what the new route can find by itself.
    fn refill(&mut self) {
        self.source = match self.from {
            Side::Pc(e) => found_saves(e),
            Side::Ps5 | Side::Xbox => String::new(),
        };
        self.dest = self.dest_for();
        self.xbox = match self.settings.get("xbox_dir") {
            d if !d.is_empty() => d,
            _ => ui::norm(&xbox::default_backup_dir()),
        };
        self.settings.set("from", side_key(self.from));
        self.settings.set("to", side_key(self.to));
    }

    fn use_ps5(&mut self, path: &str, d: &mut Dialogs) -> bool {
        if victory_to_ps5::zip_kind(Path::new(path)) == Some("victory") {
            d.warn(
                APP_NAME,
                "That is a PC emulator save, not your PS5 save.\n\nHere, choose the zip you got from Garlic Save Manager\n(for example PPSA38500_saves_dec.zip, usually in your Downloads).",
            );
            return false;
        }
        self.ps5 = path.to_string();
        self.settings.set("ps5_dir", &ui::dir_of(path));
        true
    }

    fn use_source(&mut self, path: &str, d: &mut Dialogs) -> bool {
        if self.from == Side::Pc(Emu::Kyty) {
            let Some(f) = gta6save::kyty::title_folder(Path::new(path)) else {
                d.warn(APP_NAME, "KytyPS5's saves for GTA VI aren't in that folder.\n\nChoose the folder with KytyPS5's _SaveData folder in it.");
                return false;
            };
            self.source = ui::norm(&f);
            self.settings.set("source_dir", path);
            return true;
        }
        if victory_to_ps5::zip_kind(Path::new(path)) == Some("ps5") {
            d.warn(
                APP_NAME,
                "That is your PS5 save, not PC emulator saves.\n\nTo bring a PS5 save over, pick PS5 under From.",
            );
            return false;
        }
        self.source = path.to_string();
        // "another emulator" takes zips and folders: each window opens where the last one of its kind was
        let key = if self.from == Side::Pc(Emu::Other) && Path::new(path).is_file() { "source_zip_dir" } else { "source_dir" };
        self.settings.set(key, &ui::dir_of(path));
        true
    }

    /// "Another emulator": a save zip (an emulator's, or a backup zip this app made) instead of a folder.
    fn pick_source_zip(&mut self, d: &mut Dialogs) -> bool {
        let start = match self.settings.get("source_zip_dir") {
            s if !s.is_empty() => s,
            _ => ui::downloads(),
        };
        loop {
            let title = format!("{}choose a save zip (from an emulator, or a backup zip this app made)", self.step_of(Step::PcSaves));
            let Some(p) = d.open_zip(&title, &start) else { return false };
            if victory_to_ps5::zip_kind(Path::new(&p)).is_none() {
                d.warn(APP_NAME, NOT_A_SAVE);
                if d.in_app {
                    return false; // the message is in the app itself: show it instead of the file window
                }
                continue;
            }
            if self.use_source(&p, d) {
                return true;
            }
            if d.in_app {
                return false;
            }
        }
    }

    fn pick_ps5(&mut self, d: &mut Dialogs) -> bool {
        loop {
            let start = match self.settings.get("ps5_dir") {
                s if !s.is_empty() => s,
                _ => ui::downloads(),
            };
            let title = format!("{}choose your DECRYPTED PS5 save zip (from Garlic Save Manager)", self.step_of(Step::Ps5));
            let Some(p) = d.open_zip(&title, &start) else {
                return false;
            };
            if self.use_ps5(&p, d) {
                return true;
            }
            if d.in_app {
                return false;
            }
        }
    }

    fn pick_source(&mut self, d: &mut Dialogs) -> bool {
        let Side::Pc(e) = self.from else { return false };
        let start = match self.settings.get("source_dir") {
            s if !s.is_empty() => s,
            _ => e.data_folder().map(|f| ui::norm(&f)).unwrap_or_default(),
        };
        loop {
            // Victory and Mandy make save zips (F1 > EXPORT SAVE, Saves > Back up); the others: their data folder
            let p = match e {
                Emu::Victory => d.open_zip(&format!("{}choose a Victory save zip (F1 › EXPORT SAVE)", self.step_of(Step::PcSaves)), &start),
                Emu::Mandy => d.open_zip(&format!("{}choose a Mandy save backup zip (Leonida launcher › Saves › Back up)", self.step_of(Step::PcSaves)), &start),
                e => d.folder(&format!("{}choose {}'s data folder ({})", self.step_of(Step::PcSaves), e.display(), e.data_hint()), &start),
            };
            let Some(p) = p else { return false };
            if self.use_source(&p, d) {
                return true;
            }
            if d.in_app {
                return false;
            }
        }
    }

    fn pick_save_as(&mut self, d: &mut Dialogs) -> bool {
        let start = if !self.out.is_empty() {
            ui::dir_of(&self.out)
        } else {
            match self.settings.get("dest_dir") {
                s if !s.is_empty() => s,
                _ => ui::downloads(),
            }
        };
        let Some(p) = d.save_zip(&format!("{}save the new PS5 save as...", self.step_of(Step::SaveAs)), &start, &self.options().out_name()) else {
            return false;
        };
        self.settings.set("dest_dir", &ui::dir_of(&p));
        self.out = p;
        true
    }

    fn pick_dest(&mut self, d: &mut Dialogs) -> bool {
        let Side::Pc(e) = self.to else { return false };
        let start = if !self.dest.is_empty() {
            self.dest.clone()
        } else if e == Emu::Mandy {
            ui::downloads()
        } else if Path::new("C:\\Games").is_dir() && e == Emu::Victory {
            "C:\\Games".to_string()
        } else {
            String::new()
        };
        let step = self.step_of(Step::PcDest);
        let title = match e {
            Emu::Victory => format!("{step}where to save? Choose your game's Saves folder (next to game_scarlett_master.exe)"),
            Emu::Mandy => format!("{step}where to save the zip for Mandy? (any folder, e.g. Downloads)"),
            e => format!("{step}choose {}'s data folder ({})", e.display(), e.data_hint()),
        };
        let Some(mut p) = d.folder(&title, &start) else {
            return false;
        };
        if e == Emu::Victory && Path::new(&p).join("game_scarlett_master.exe").is_file() {
            p = ui::norm(&Path::new(&p).join("Saves")); // the game folder was chosen: use its Saves folder
        }
        self.dest = p.clone();
        let key = self.dest_key();
        self.settings.set(&key, &p);
        true
    }

    fn pick_xbox(&mut self, d: &mut Dialogs) -> bool {
        let start = self.xbox.clone();
        let _ = std::fs::create_dir_all(&start);
        let Some(p) = d.folder(&format!("{}choose a folder for the backups of your Xbox cloud saves", self.step_of(Step::Xbox)), &start) else {
            return false;
        };
        self.settings.set("xbox_dir", &p);
        self.xbox = p;
        true
    }

    fn step_text(&self, s: Step) -> (String, String) {
        match (s, self.from, self.to) {
            (Step::Xbox, Side::Xbox, _) if self.with_code() => (
                "Your Xbox cloud saves".into(),
                "On the Xbox: save, quit GTA VI and wait a minute for the cloud sync. When you press Convert you get a code to type at microsoft.com/link. Your cloud saves are downloaded and kept as a backup zip in this folder.".into(),
            ),
            (Step::Xbox, Side::Xbox, _) => (
                "Your Xbox cloud saves".into(),
                "Sign in to the Xbox app on this PC with the account you play GTA VI on. On the Xbox: save, quit GTA VI and wait a minute for the cloud sync. Your cloud saves are downloaded and kept as a backup zip in this folder.".into(),
            ),
            (Step::Xbox, _, _) if self.with_code() => (
                "Send to your Xbox".into(),
                "Quit GTA VI on the Xbox first. When you press Send to Xbox you get a code to type at microsoft.com/link. The saves replace the same slots there, so your Xbox needs a save in each slot you bring over. Your Xbox cloud saves are backed up to this folder first.".into(),
            ),
            (Step::Xbox, _, _) => (
                "Send to your Xbox".into(),
                "Uses the Xbox app's account on this PC. Quit GTA VI on the Xbox first. The saves replace the same slots there, so your Xbox needs a save in each slot you bring over. Your Xbox cloud saves are backed up to this folder first.".into(),
            ),
            (Step::Ps5, Side::Ps5, Side::Ps5) => (
                "Your decrypted PS5 save".into(),
                "The zip with the saves of the game you had, from Garlic Save Manager: BROWSE › ⋮ next to GTA VI › Export All Decrypted. No need to unzip it, and the new game doesn't need a save. You can also drop it on this window.".into(),
            ),
            (Step::Ps5, Side::Ps5, _) => (
                "Your decrypted PS5 save".into(),
                "PPSA38500_saves_dec.zip, from Garlic Save Manager: BROWSE › ⋮ next to GTA VI › Export All Decrypted. No need to unzip it. You can also drop it on this window.".into(),
            ),
            (Step::Ps5, _, _) => (
                "Your decrypted PS5 save".into(),
                "A fresh PPSA38500_saves_dec.zip from YOUR PS5: Garlic Save Manager › BROWSE › ⋮ next to GTA VI › Export All Decrypted. It holds your PS5 account's files. Your PS5 needs a save in each slot you bring back.".into(),
            ),
            (Step::PcSaves, Side::Pc(Emu::Other), _) => (
                "Your emulator's saves".into(),
                "Press Zip… for a save zip (for example a backup zip this app made), or Folder… for your emulator's data folder (the one with 7952987A in it). You can also drop either one on this window.".into(),
            ),
            (Step::PcSaves, Side::Pc(e), _) => (
                format!("Your {} saves", e.display()),
                format!(
                    "Found on this PC by themselves when it has saves. Or choose {}.",
                    match e {
                        Emu::Victory => "a zip made by F1 › EXPORT SAVE".to_string(),
                        Emu::Mandy => "a backup zip from the Leonida launcher › Saves › Back up".to_string(),
                        e => format!("its data folder ({})", e.data_hint()),
                    }
                ),
            ),
            (Step::SaveAs, _, _) => (
                "Save as".into(),
                "Where to save. All in one: this zip. One zip per save: a folder with this name, with a zip for each save in it.".into(),
            ),
            (Step::PcDest, _, Side::Pc(Emu::Victory)) => (
                "Save it in".into(),
                "Your game's Saves folder, next to game_scarlett_master.exe (the game folder works too). Then F1 › IMPORT SAVE in the game.".into(),
            ),
            (Step::PcDest, _, Side::Pc(Emu::Mandy)) => (
                "Save it in".into(),
                "Any folder. Then the Leonida launcher › Saves › Restore, and pick the zip.".into(),
            ),
            (Step::PcDest, _, Side::Pc(Emu::Other)) => (
                "Your emulator's data folder".into(),
                "The folder with 7952987A in it. It must already have a save, so the layout can be checked. Close the emulator first: its saves are backed up, then the new ones go straight in.".into(),
            ),
            (Step::PcDest, _, Side::Pc(e)) => (
                format!("{}'s data folder", e.display()),
                format!(
                    "Found by itself when {} has run once ({}). Close it first: its saves are backed up, then the new ones go straight in.",
                    e.display(),
                    e.data_hint()
                ),
            ),
            (Step::PcDest, _, Side::Ps5 | Side::Xbox) | (Step::PcSaves, Side::Ps5 | Side::Xbox, _) => (String::new(), String::new()),
        }
    }
}

impl Converter for App {
    fn look(&self) -> Look {
        let options = self
            .cards()
            .into_iter()
            .map(|c| match c {
                Card::Edition => (
                    "Which game do you have now?",
                    "Pick the new game, the one the saves go to. Its ID is in Garlic Save Manager, next to GTA VI. The app reads the old ID from your zip.",
                    vec!["US / Europe (PPSA01547)", "Australia / NZ (PPSA38500)", "Japan (PPSA29660)"],
                ),
                Card::Console => (
                    "Your PS5",
                    "Decides the steps you get for putting the saves on your PS5.",
                    vec!["Jailbroken PS5 (Garlic Save Manager)", "Normal PS5 (garlicsaves.com)"],
                ),
                Card::Files => (
                    "Files",
                    "garlicsaves.com encrypts one save at a time, so \"One zip per save\" fits it. Garlic's IMPORT takes them all at once.",
                    vec!["All in one zip", "One zip per save"],
                ),
                Card::SignIn => (
                    "Xbox sign-in",
                    "The Xbox app is the tested way. A code works without the Xbox app, but it is riskier.",
                    vec!["Xbox app on this PC (recommended)", "Code from Microsoft (riskier)"],
                ),
                Card::InUse => (
                    "Cloud saves in use",
                    "First start GTA VI on the Xbox, load your story, wait a minute and quit. Take over only if it still stays in use: progress the Xbox hasn't uploaded yet can be lost. If it doesn't work, tell me on GitHub.",
                    vec!["Wait for the Xbox (recommended)", "Take over"],
                ),
            })
            .collect();
        Look {
            window_title: APP_NAME,
            title: "GTA VI Save to Anything",
            subtitle: "Moves your GTA VI story saves between your PS5, your Xbox and 33 PC emulators, or from one emulator to another.",
            chip: "PS5 ⇄ XBOX ⇄ 33 PC EMULATORS",
            banner: if self.to == Side::Xbox && self.with_code() {
                Some(("Sending with a code is the riskiest way", XBOX_CODE_SEND_WARNING, true))
            } else if self.to == Side::Xbox {
                Some(("Xbox support is experimental (BETA), but it works", XBOX_SEND_WARNING, true))
            } else if self.with_code() {
                Some(("Signing in with a code is riskier", XBOX_CODE_WARNING, true))
            } else if self.from == Side::Xbox {
                Some(("Xbox support is BETA: experimental", XBOX_READ_WARNING, true))
            } else if self.from == Side::Pc(Emu::Kyty) || self.to == Side::Pc(Emu::Kyty) {
                Some(("KytyPS5 support is BETA", KYTY_NOTE, false))
            } else {
                None
            },
            go_text: match self.to {
                Side::Ps5 if self.new_edition() => "Convert",
                Side::Ps5 => "Convert to PS5",
                Side::Xbox => "Send to Xbox",
                Side::Pc(_) => "Convert",
            },
            route: Some((
                "Move saves",
                if self.new_edition() {
                    "PS5 to PS5 moves your saves to another edition of the game. Example: you played PPSA38500 (Australia / NZ) and now have PPSA01547 (US / Europe). The app takes your PPSA38500 saves and makes them PPSA01547 saves, so the new game can see them. Your story progress stays the same."
                } else {
                    "The PC emulators run the Xbox Series build, so an Xbox and all of them keep the same save files. KytyPS5 runs the PS5 build and keeps the PS5's."
                },
                vec![
                    "PS5",
                    "Xbox Series X|S (cloud saves, BETA)",
                    "Victory",
                    "Mandy (Leonida launcher)",
                    "VODKA",
                    "vodka-continued",
                    "LarpCity",
                    "MiniXS",
                    "larp-amd",
                    "victory-bogdy",
                    "JustCity",
                    "VIctory-xmem",
                    "Darner",
                    "ReVIctory",
                    "ReVictory-RDNA3",
                    "kestrel-next",
                    "victory-rx580",
                    "Leila",
                    "ReVive",
                    "vodka-rdna",
                    "DarlingLucia",
                    "Gimmzy",
                    "Kelvaroq",
                    "yotikz",
                    "clancy-larp",
                    "PengVIn (Linux)",
                    "WingVIn",
                    "larp-more-better",
                    "Palmline",
                    "TEQUILA",
                    "Suspect",
                    "coroq",
                    "vcrr",
                    "SHADDER",
                    "KytyPS5 (PS5 emulator, BETA)",
                    "Another emulator",
                ],
            )),
            steps: self.steps().into_iter().map(|s| self.step_text(s)).collect(),
            options,
            icon: include_bytes!("../../assets/anything.rgba"),
        }
    }
    fn values(&self) -> Vec<String> {
        self.steps().into_iter().map(|s| self.value(s).to_string()).collect()
    }
    fn choose(&mut self, i: usize, d: &mut Dialogs) -> bool {
        match self.steps().get(i) {
            Some(Step::Ps5) => self.pick_ps5(d),
            Some(Step::PcSaves) => self.pick_source(d),
            Some(Step::SaveAs) => self.pick_save_as(d),
            Some(Step::PcDest) => self.pick_dest(d),
            Some(Step::Xbox) => self.pick_xbox(d),
            None => false,
        }
    }
    fn takes_zip_too(&self, i: usize) -> bool {
        self.from == Side::Pc(Emu::Other) && self.steps().get(i) == Some(&Step::PcSaves)
    }
    fn choose_zip(&mut self, i: usize, d: &mut Dialogs) -> bool {
        self.takes_zip_too(i) && self.pick_source_zip(d)
    }
    // The window opens without asking anything (the route comes first). Test runs answer every step here.
    fn first_run(&mut self, d: &mut Dialogs) -> bool {
        if d.test.is_none() {
            return false;
        }
        for (i, s) in self.steps().into_iter().enumerate() {
            if !self.value(s).is_empty() {
                continue;
            }
            let zip = self.takes_zip_too(i) && d.test.as_ref().is_some_and(|t| t.zip_button);
            if !(if zip { self.choose_zip(i, d) } else { self.choose(i, d) }) {
                return false;
            }
        }
        self.ready().is_none()
    }
    fn on_drop(&mut self, path: &str, d: &mut Dialogs) {
        let steps = self.steps();
        match victory_to_ps5::zip_kind(Path::new(path)) {
            Some("ps5") if steps.contains(&Step::Ps5) => {
                self.use_ps5(path, d);
            }
            Some("ps5") => d.warn(APP_NAME, "That is a PS5 save. To use it, pick PS5 under From (or under To, to bring PC saves back to it)."),
            Some("victory") if steps.contains(&Step::PcSaves) => {
                self.use_source(path, d);
            }
            _ if Path::new(path).is_dir() && steps.contains(&Step::PcDest) && self.to != Side::Pc(Emu::Mandy) => {
                self.dest = path.to_string();
                let key = self.dest_key();
                self.settings.set(&key, path);
            }
            _ => d.warn(APP_NAME, NOT_A_SAVE),
        }
    }
    fn ready(&self) -> Option<String> {
        if self.from == Side::Xbox && self.to == Side::Xbox {
            return Some("Both sides are the Xbox. Pick the PS5 or a PC emulator under From or To.".into());
        }
        if (self.from == Side::Xbox || self.to == Side::Xbox) && !self.with_code() && !xbox::app_installed() {
            return Some("Install the Xbox app from the Microsoft Store and sign in with the account you play GTA VI on.".into());
        }
        if self.from == self.to && self.from != Side::Pc(Emu::Other) && !self.new_edition() {
            return Some("From and To are the same. Pick where the saves should go under To.".into());
        }
        for (i, s) in self.steps().into_iter().enumerate() {
            if !self.value(s).is_empty() {
                continue;
            }
            let n = i + 1;
            return Some(match (s, self.from, self.to) {
                (Step::Ps5, _, _) => format!("Choose your decrypted PS5 save zip (step {n})."),
                (Step::PcSaves, Side::Pc(Emu::Victory), _) => format!("No Victory saves on this PC: choose a zip made by F1 › EXPORT SAVE (step {n})."),
                (Step::PcSaves, Side::Pc(Emu::Mandy), _) => format!("No Mandy saves on this PC: choose a backup zip from the Leonida launcher › Saves (step {n})."),
                (Step::PcSaves, Side::Pc(Emu::Other), _) => format!("Choose a save zip or your emulator's data folder (step {n})."),
                (Step::PcSaves, Side::Pc(e), _) => format!("No {} saves found on this PC: choose its data folder (step {n}).", e.display()),
                (Step::SaveAs, _, _) => format!("Choose where to save the new zip (step {n})."),
                (Step::PcDest, _, Side::Pc(Emu::Victory)) => format!("Choose where to save it: your game's Saves folder (step {n})."),
                (Step::PcDest, _, Side::Pc(Emu::Mandy)) => format!("Choose where to save the zip for Mandy (step {n})."),
                (Step::PcDest, _, Side::Pc(e)) => format!("Choose {}'s data folder (step {n}). Start the game in it once if it has never run.", e.display()),
                (Step::Xbox, _, _) => format!("Choose a folder for the Xbox backups (step {n})."),
                _ => format!("Step {n} is missing."),
            });
        }
        None
    }
    fn confirm(&self) -> Option<(String, String, &'static str)> {
        let over = if self.taking_over() { "\n\nTAKE OVER is on: if the cloud saves are still in use, this app takes them from the Xbox that holds them. Progress that Xbox hasn't uploaded yet can be lost." } else { "" };
        if self.with_code() && self.to == Side::Xbox {
            let better = if cfg!(windows) { " The Xbox app's sign-in is the recommended way." } else { "" };
            return Some((
                "Send with a code? (riskiest)".to_string(),
                format!(
                    "{}\n\nThis REPLACES the same story save slots on your Xbox, which is riskier than downloading.{} If something goes wrong, your Xbox may not load them.\n\n\
                     First, all your Xbox cloud saves are backed up to:\n{}\nKeep that zip: it is how you undo this.\n\n\
                     GTA VI must be closed on your Xbox.{}\n\n\
                     You get a code to type on Microsoft's own page. The saves are sent right after you sign in. This app never sees your password, and it forgets the sign-in when it's done.",
                    xbox_code::WARNING, better, self.xbox, over
                ),
                "Get a code and send",
            ));
        }
        if self.with_code() {
            let better = if cfg!(windows) { "The Xbox app's sign-in is the recommended way.\n\n" } else { "" };
            return Some((
                "Sign in with a code?".to_string(),
                format!(
                    "{}\n\n{}You get a code to type on Microsoft's own page. This app never sees your password, and it forgets the sign-in when it's done.",
                    xbox_code::WARNING, better
                ),
                "Get a code",
            ));
        }
        (self.to == Side::Xbox).then(|| {
            (
                "Send to your Xbox? (BETA)".to_string(),
                format!(
                    "Xbox support is experimental (BETA). Sending PC saves to a real Xbox worked for two testers so far.\n\n\
                     This REPLACES the same story save slots in your Xbox cloud saves (Xbox Live account: the one signed in \
                     to the Xbox app on this PC). If something goes wrong, your Xbox may not load them.\n\n\
                     First, all your Xbox cloud saves are backed up to:\n{}\nKeep that zip: it is how you undo this.\n\n\
                     GTA VI must be closed on your Xbox.{}\n\nUse it at your own risk. Send now?",
                    self.xbox, over
                ),
                "Yes, send",
            )
        })
    }

    fn job(&self) -> Job {
        let (from, to, opts, how) = (self.from, self.to, self.options(), self.how);
        let ps5 = (!self.ps5.is_empty()).then(|| PathBuf::from(&self.ps5));
        let source = if from == Side::Xbox {
            (!self.xbox.is_empty()).then(|| PathBuf::from(&self.xbox))
        } else {
            (!self.source.is_empty()).then(|| PathBuf::from(&self.source))
        };
        let target = PathBuf::from(match to {
            Side::Ps5 => &self.out,
            Side::Xbox => &self.xbox,
            Side::Pc(_) => &self.dest,
        });
        Box::new(move |log| cli::convert(from, to, ps5.as_deref(), source.as_deref(), &target, opts, how, log).map(|(p, n, skipped, _)| (p, n, skipped)))
    }
    fn saves_to_pick(&self) -> Option<&str> {
        match self.from {
            Side::Ps5 => Some(self.ps5.as_str()),
            Side::Pc(_) => Some(self.source.as_str()),
            Side::Xbox => None, // they are only known after the download
        }
        .filter(|p| !p.is_empty())
    }
    fn leave_out(&mut self, slots: u32) {
        self.leave_out = slots;
    }
    fn route(&self) -> (usize, usize) {
        (side_index(self.from), side_index(self.to))
    }
    fn viewable(&self, i: usize) -> bool {
        matches!(self.steps().get(i), Some(Step::Ps5) | Some(Step::PcSaves))
    }
    /// The saves chosen in the steps, then every emulator's saves found on this PC (emulators that share
    /// one save folder are shown once, with all their names).
    fn save_sources(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        let mut add = |label: String, path: String| {
            if path.is_empty() || !Path::new(&path).exists() {
                return;
            }
            let key = path.to_lowercase();
            match out.iter_mut().find(|(_, p)| p.to_lowercase() == key) {
                Some((l, _)) => {
                    if !l.split(" / ").any(|x| x == label) {
                        l.push_str(" / ");
                        l.push_str(&label);
                    }
                }
                None => out.push((label, path)),
            }
        };
        if !self.ps5.is_empty() {
            add("Your PS5 save".to_string(), self.ps5.clone());
        }
        if let (Side::Pc(e), false) = (self.from, self.source.is_empty()) {
            add(e.display().to_string(), self.source.clone());
        }
        for e in Emu::ALL {
            if e != Emu::Other {
                add(e.display().to_string(), found_saves(e));
            }
        }
        out
    }
    fn set_route(&mut self, from: usize, to: usize) {
        let all = sides();
        let (new_from, new_to) = (all.get(from).copied().unwrap_or(Side::Ps5), all.get(to).copied().unwrap_or(Side::Pc(Emu::Victory)));
        let old_name = self.options().out_name();
        self.from = new_from;
        self.to = new_to;
        self.rename_out(&old_name);
        self.refill(); // the chosen PS5 zip stays: it is the same file either way (the saves, or the template)
    }
    fn option(&self, i: usize) -> usize {
        match self.cards().get(i) {
            Some(Card::Edition) => Edition::ALL.iter().position(|e| *e == self.edition).unwrap_or(0),
            Some(Card::Console) => (self.opts.console == Console::Normal) as usize,
            Some(Card::Files) => (self.opts.pack == Pack::PerSave) as usize,
            Some(Card::SignIn) => (self.how == SignIn::Code) as usize,
            Some(Card::InUse) => self.opts.take_over as usize,
            None => 0,
        }
    }
    fn set_option(&mut self, i: usize, choice: usize) {
        let Some(card) = self.cards().get(i).copied() else { return };
        if card == Card::SignIn {
            // not remembered: the app always opens with the recommended way
            self.how = if choice == 1 { SignIn::Code } else { SignIn::App };
        } else if card == Card::InUse {
            self.opts.take_over = choice == 1; // not remembered either
        } else if card == Card::Edition {
            let old_name = self.options().out_name();
            self.edition = Edition::ALL.get(choice).copied().unwrap_or(Edition::Us);
            self.settings.set("edition", self.edition.id());
            self.rename_out(&old_name);
        } else if card == Card::Console {
            let old_name = self.options().out_name();
            self.opts = Options::for_console(if choice == 1 { Console::Normal } else { Console::Jailbroken });
            self.settings.set("console", if choice == 1 { "normal" } else { "jailbroken" });
            self.settings.set("pack", "");
            self.rename_out(&old_name);
        } else {
            self.opts.pack = if choice == 1 { Pack::PerSave } else { Pack::AllInOne };
            self.settings.set("pack", if choice == 1 { "per_save" } else { "all_in_one" });
        }
    }
    fn success(&self, done: &Done) -> (String, Vec<(String, bool, Option<ui::Color32>)>) {
        let n = done.1;
        let mut next = match self.to {
            Side::Ps5 => {
                let (main, more) = victory_to_ps5::next_steps(self.options(), n, &done.0);
                vec![(main, true, None), (more, false, None)]
            }
            Side::Xbox => vec![
                ("Next: on your Xbox, start GTA VI (it gets the cloud saves first) and load your save.".to_string(), true, None),
                ("Your Xbox's old cloud saves were backed up first: the zip in this folder. Show details says how to undo.".to_string(), false, None),
            ],
            Side::Pc(Emu::Mandy) => vec![
                ("Next: close the game. In the Leonida launcher open Saves, press Restore …, and pick this zip.".to_string(), true, None),
                ("Mandy backs up your current saves first and keeps your own profile and settings. Then start the game and load your save.".to_string(), false, None),
            ],
            Side::Pc(Emu::Victory) => vec![
                ("Next: in the game press F1 › IMPORT SAVE, pick this zip, and restart the game.".to_string(), true, None),
                ("Victory puts the import in place at the next start, after saving your old save as \"backup before import\".".to_string(), false, None),
            ],
            Side::Pc(e) => {
                let d = e.display();
                vec![
                    (format!("Next: start the game in {d} and load your save. The saves are already in {d}'s save folder."), true, None),
                    (format!("{d}'s old saves were backed up first (Show details says where), and the profile and settings there were kept."), false, None),
                ]
            }
        };
        if !done.2.is_empty() {
            next.push((format!("Skipped (see details): {}", done.2.join(", ")), true, None));
        }
        let what = match self.to {
            Side::Ps5 => "converted",
            Side::Xbox => "sent to the Xbox",
            Side::Pc(_) => "moved",
        };
        (format!("✓  {} save{} {}", n, if n == 1 { "" } else { "s" }, what), next)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = xbox::helper(&args) {
        std::process::exit(code);
    }
    xbox::allow_app_way();
    // Auto Sync without the app's window, and its question window
    match args.first().map(String::as_str) {
        Some(auto_sync::WATCH_ARG) => return auto_sync::watch(),
        Some(auto_sync::ASK_ARG) => {
            let _ = ask::run(APP_NAME, include_bytes!("../../assets/anything.rgba"));
            return;
        }
        _ => {}
    }
    // with <from> <to> ...: no window, like gta6save.exe; the log goes next to the result
    if args.len() >= 2 && (Side::parse(&args[0]).is_some() || args[0].ends_with("-to-victory") || args[0].ends_with("-to-ps5")) {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let dest = args.iter().rev().find(|a| !a.starts_with("--")).cloned().unwrap_or_default();
        let job: Job = Box::new(move |log| cli::run(&args, &cwd, log).map(|(p, n, s, _)| (p, n, s)));
        std::process::exit(ui::headless("gta6-save-to-anything.log", &dest, job));
    }
    let settings = Settings::load("settings-anything.json");
    let from = Side::parse(&settings.get("from")).unwrap_or(Side::Ps5);
    let mut to = Side::parse(&settings.get("to")).unwrap_or(Side::Pc(Emu::Victory));
    if from == to && from != Side::Ps5 {
        to = Side::Ps5;
    }
    let opts = opts_from(&settings);
    let mut app = App { from, to, ps5: String::new(), source: String::new(), out: String::new(), dest: String::new(), xbox: String::new(), opts, leave_out: 0, edition: Edition::from_id(&settings.get("edition")).unwrap_or(Edition::Us), how: if ui::linux_look() { SignIn::Code } else { SignIn::usual() }, settings };
    app.refill();
    if let Some(p) = args.first().filter(|p| Path::new(p).exists()) {
        // a save was dropped onto the .exe: a PS5 save starts PS5 -> (the last emulator)
        let p = ui::norm(Path::new(p));
        match victory_to_ps5::zip_kind(Path::new(&p)) {
            Some("ps5") => {
                if app.from != Side::Ps5 && app.to != Side::Ps5 {
                    let to = app.to;
                    app.set_route(0, side_index(to));
                }
                app.ps5 = p;
            }
            Some("victory") if app.from != Side::Ps5 => app.source = p,
            _ => {}
        }
    }
    if let Err(e) = ui::run(app) {
        ui::no_window(&e.to_string());
    }
}
