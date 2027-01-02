//! Victory's side: its fixed save layout (from Victory's save_share.rs), the slot files, and reading
//! this PC's Victory saves and profile.

use crate::asav::{joaat_signed, put_u32};
use crate::places::{self, env_dir};
use crate::{Error, Log, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const TITLE_ID: &str = "7952987A";
pub const VICTORY_USER: &str = "0009000000000001"; // Victory's one player
pub const VICTORY_SCID: &str = "00000000-0000-0000-0000-00007952987a"; // GTA VI

pub fn zip_root() -> String {
    format!("saves/{}/{}/", VICTORY_USER, VICTORY_SCID)
}

pub fn fnv1a64(text: &str) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for c in text.bytes() {
        h = (h ^ c as u64).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

pub fn slot_folder(name: &str) -> String {
    format!("{}~{:016x}", name, fnv1a64(name))
}

pub fn build_manifest(name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for s in [name, name, "Save Game Data", "Save Game Header"] {
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    out
}

/// The 296-byte "Save Game Header" (file '1') for a slot whose data file ('0') is f0.
pub fn build_header_file(f0: &[u8]) -> Vec<u8> {
    let mut f1 = vec![0u8; 0x128];
    put_u32(&mut f1, 0x00, 6);
    put_u32(&mut f1, 0x04, f0.len() as u32);
    let h0 = joaat_signed(f0, 0);
    put_u32(&mut f1, 0x08, h0);
    f1[0x10..0x18].copy_from_slice(&f0[0x20..0x28]); // timestamp
    f1[0x18..0x1C].copy_from_slice(&f0[0x154..0x158]); // slot info
    f1[0x1C..0x20].copy_from_slice(&f0[0x18..0x1C]); // compressed size
    f1[0x20..0x24].copy_from_slice(&f0[0x1C..0x20]); // decompressed size
    f1[0x24..0x124].copy_from_slice(&f0[0x28..0x128]); // title (UTF-16)
    let mut h = 0u32;
    for (a, b) in [(0x10, 0x18), (0x24, 0x124), (0x18, 0x1C), (0x1C, 0x20), (0x20, 0x24), (0x08, 0x0C)] {
        h = joaat_signed(&f1[a..b], h);
    }
    put_u32(&mut f1, 0x0C, h);
    f1
}

/// The PC emulators this tool works with. All keep GTA VI's saves in the same Xbox layout
/// (<data>\7952987A\saves\<user>\<scid>\<Name>~<FNV-1a 64>\v<N>\{0, 1, manifest}) with the same files:
/// their save code (xgamesave.rs) is the same in every one of them (container folder names, manifest,
/// file names, and the "highest complete v<N> wins" rule). Only the data folder, the program name and how
/// saves get in differ. LarpCity also keeps a "blobs" file per version (and reads versions without it).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Emu {
    /// VIctory: imports a zip with F1 > IMPORT SAVE (paths start with "saves/")
    Victory,
    /// Mandy (Leonida launcher): Saves > Restore takes a zip whose paths start at the user folder
    Mandy,
    /// VODKA (skuza-oss/vodka): no save import, so saves are written into its save folder (after a backup)
    Vodka,
    /// vodka-continued (ClemEsBot1/vodka-continued on codefloe.com and gtahub.st): VODKA carried on by someone else. It
    /// keeps VODKA's data folder and launcher settings (app.skuza.vodka), but its programs have names of their own
    VodkaContinued,
    /// LarpCity (larpcity/larp): like VODKA (VODKA uses LarpCity's save code), plus a "blobs" file per version
    LarpCity,
    /// MiniXS (Androtim/MiniXS): LarpCity's code, MiniXS.exe
    MiniXs,
    /// larp-amd (iceboerg00/larp-amd): a LarpCity fork for AMD cards
    LarpAmd,
    /// victory-bogdy (ByBogdy/victory-bogdy): a Victory fork; its PLAY_AMD launcher keeps its data in
    /// %LOCALAPPDATA%\VIctoryBogdy\data
    VictoryBogdy,
    /// JustCity (JustNowaa/JustCity): a Darner build with a home of its own, %LOCALAPPDATA%\JustCity (DARNER_DATA_DIR,
    /// DARNER_HOME, or the folder named in ev-klasoru.txt beside JustCity.exe)
    JustCity,
    /// VIctory-xmem (lobomfz/VIctory-xmem): a Victory fork with Victory's data folder
    VictoryXmem,
    /// Darner: Victory's sibling (DARNER_DATA_DIR, %LOCALAPPDATA%\darner\data)
    Darner,
    /// ReVIctory (ReTerryDavis/ReVIctory): a Victory fork with its own data folder,
    /// %LOCALAPPDATA%\revictory\data (VICTORY_DATA_DIR). Its default profile keeps the saves in data\...\saves.
    ReVictory,
    /// ReVictory-RDNA3 (VGLALALA/ReVictory-RDNA3): LarpCity's code without the blobs file (like VODKA); its
    /// launchers set LARP_DATA_DIR to the data folder in its own folder
    ReVictoryRdna3,
    /// kestrel-next (niansi12580/kestrel-next): larp-amd's save code; KN_DATA_DIR (its start script: the data
    /// folder in its own folder), else %LOCALAPPDATA%\kestrel-next\data (or an older %LOCALAPPDATA%\larp\data).
    /// Its Native engine (a Darner, the default since 0.40.0) keeps saves of its own in native\data in that folder
    KestrelNext,
    /// victory-rx580 (bymsec/victory-rx580): a victory-bogdy relative with Victory's data folder
    VictoryRx580,
    /// Leila (tshadofr/Leila): LarpCity's code renamed to leila; its launcher sets LEILA_DATA_DIR to
    /// <install folder>\data (default %LOCALAPPDATA%\Leila, set in %APPDATA%\Leila\config.json)
    Leila,
    /// ReVive (VictoryX-dev/Revive, formerly VictoryX): Victory's save code; its launcher sets REVIVE_DATA_DIR
    /// to %LOCALAPPDATA%\VictoryX\game\data, or to game_data_dir in %LOCALAPPDATA%\VictoryX\launcher.toml
    ReVive,
    /// vodka-rdna (VGLALALA/vodka-rdna): VODKA for AMD cards, with VODKA's save code; its launcher keeps the data
    /// folder in %APPDATA%\app.vglalala.vodka-rdna, or where its launcher-config.json says
    VodkaRdna,
    /// DarlingLucia (Praisser/DarlingLucia): MiniXS's save code; its launcher keeps the data folder in
    /// %LOCALAPPDATA%\DarlingLucia, or where its launcher-settings.json says
    DarlingLucia,
    /// Gimmzy (GIMZZY larp): a LarpCity build given out privately; its V4 source has LarpCity's data folder and
    /// VODKA's save layout (no "blobs" file)
    Gimmzy,
    /// Kelvaroq (fablinoo/kelvaroq): VODKA's save layout; its launcher keeps the data folder in
    /// %LOCALAPPDATA%\Kelvaroq, or where its settings file says (a folder, or the player profile in use)
    Kelvaroq,
    /// yotikz (Kosko4578/yotikz): VODKA's save layout; its launcher keeps the data folder beside Yotikz.exe
    Yotikz,
    /// clancy-larp (ka1qux/clancy-larp, "Clancy"): VODKA's save layout with LarpCity's "blobs" file; its launcher
    /// keeps the data folder beside Clancy Launcher.exe, or where launcher.ini says (data_dir)
    ClancyLarp,
    /// PengVIn (a native Linux build, on Radicle): the same saves in ~/.local/share/PengVIn/saves, or where its
    /// config.toml says (paths.saves, also per profile)
    PengVin,
    /// WingVIn (on Radicle): PengVIn for Windows, with PengVIn's save code; everything stays beside WingVIn.exe, the
    /// saves in "saves" there, or where its config.toml says inside that folder (paths.saves, also per profile)
    WingVin,
    /// larp-more-better (larp-more-better/larp-more-better): a LarpCity fork; its launcher keeps the data folder
    /// beside larp-launcher.exe
    LarpMoreBetter,
    /// Palmline (DismalWraps/Palmline): a LarpCity fork with the "blobs" file and a data folder of its own,
    /// %LOCALAPPDATA%\palmline\data
    Palmline,
    /// TEQUILA (recompdev/tequila): VODKA's save layout; its launcher keeps the data folder in
    /// %APPDATA%\app.tequila.launcher, or where its settings say. neon-agi's first TEQUILA: runner\data in its folder
    Tequila,
    /// Suspect (DKSus17/Suspect, "VIctory Suspect" before 3.0.0): VODKA's save layout; its launcher keeps everything in
    /// %LOCALAPPDATA%\Suspect (VIctorySuspect before 3.0.0), and its two engines keep their saves apart there
    Suspect,
    /// coroq (on Radicle): VODKA's save layout; its launcher keeps the data folder in %LOCALAPPDATA%\Coroq, or
    /// where its settings file says (a folder, or the player profile in use), like Kelvaroq's
    Coroq,
    /// vcrr (sh4rron/vcrr): VODKA's save layout; its launchers keep the data folder in the VCRR folder, or where
    /// options.ini there says (data_dir)
    Vcrr,
    /// SHADDER (shadder6/SHADDER): LarpCity's save layout with its "blobs" file; its launcher keeps the data folder
    /// beside Shadder.exe, or where its settings file there says (DataDir in shadder-v<N>.ini)
    Shadder,
    /// KytyPS5 (KytyPS5/KytyPS5 and its forks, like KytyPS5-Native): runs the PS5 build of the game and keeps the
    /// PS5's save files, so it has a module of its own (kyty.rs)
    Kyty,
    /// Any other build with the same save files: the user picks its data folder, and the saves already in it
    /// must read with this layout before anything is written
    Other,
}

impl Emu {
    /// Every emulator, in the order they are offered.
    pub const ALL: [Emu; 34] = [
        Emu::Victory,
        Emu::Mandy,
        Emu::Vodka,
        Emu::VodkaContinued,
        Emu::LarpCity,
        Emu::MiniXs,
        Emu::LarpAmd,
        Emu::VictoryBogdy,
        Emu::JustCity,
        Emu::VictoryXmem,
        Emu::Darner,
        Emu::ReVictory,
        Emu::ReVictoryRdna3,
        Emu::KestrelNext,
        Emu::VictoryRx580,
        Emu::Leila,
        Emu::ReVive,
        Emu::VodkaRdna,
        Emu::DarlingLucia,
        Emu::Gimmzy,
        Emu::Kelvaroq,
        Emu::Yotikz,
        Emu::ClancyLarp,
        Emu::PengVin,
        Emu::WingVin,
        Emu::LarpMoreBetter,
        Emu::Palmline,
        Emu::Tequila,
        Emu::Suspect,
        Emu::Coroq,
        Emu::Vcrr,
        Emu::Shadder,
        Emu::Kyty,
        Emu::Other,
    ];

    /// A short lowercase name for settings and the command line (--from vodka, --to larpcity).
    pub fn key(self) -> &'static str {
        match self {
            Emu::Victory => "victory",
            Emu::Mandy => "mandy",
            Emu::Vodka => "vodka",
            Emu::VodkaContinued => "vodka-continued",
            Emu::LarpCity => "larpcity",
            Emu::MiniXs => "minixs",
            Emu::LarpAmd => "larp-amd",
            Emu::VictoryBogdy => "victory-bogdy",
            Emu::JustCity => "justcity",
            Emu::VictoryXmem => "victory-xmem",
            Emu::Darner => "darner",
            Emu::ReVictory => "revictory",
            Emu::ReVictoryRdna3 => "revictory-rdna3",
            Emu::KestrelNext => "kestrel-next",
            Emu::VictoryRx580 => "victory-rx580",
            Emu::Leila => "leila",
            Emu::ReVive => "revive",
            Emu::VodkaRdna => "vodka-rdna",
            Emu::DarlingLucia => "darlinglucia",
            Emu::Gimmzy => "gimmzy",
            Emu::Kelvaroq => "kelvaroq",
            Emu::Yotikz => "yotikz",
            Emu::ClancyLarp => "clancy-larp",
            Emu::PengVin => "pengvin",
            Emu::WingVin => "wingvin",
            Emu::LarpMoreBetter => "larp-more-better",
            Emu::Palmline => "palmline",
            Emu::Tequila => "tequila",
            Emu::Suspect => "suspect",
            Emu::Coroq => "coroq",
            Emu::Vcrr => "vcrr",
            Emu::Shadder => "shadder",
            Emu::Kyty => "kytyps5",
            Emu::Other => "other",
        }
    }
    /// The emulator for a key (also "larp" for LarpCity, "leonida" for Mandy, "bogdy", "xmem", "rdna3",
    /// "kestrel", "rx580", "victoryx" for ReVive, "vodkardna", "vodkacontinued", "gimzzy" for Gimmzy, "clancy", "lmb").
    pub fn from_key(k: &str) -> Option<Emu> {
        let k = k.trim().trim_start_matches('-').to_lowercase();
        let alias = match k.as_str() {
            "larp" => Some(Emu::LarpCity),
            "leonida" => Some(Emu::Mandy),
            "bogdy" => Some(Emu::VictoryBogdy),
            "xmem" | "vxmem" => Some(Emu::VictoryXmem),
            "rdna3" => Some(Emu::ReVictoryRdna3),
            "kestrel" => Some(Emu::KestrelNext),
            "rx580" => Some(Emu::VictoryRx580),
            "victoryx" => Some(Emu::ReVive),
            "vodkardna" => Some(Emu::VodkaRdna),
            "vodkacontinued" | "vodka-plus" => Some(Emu::VodkaContinued),
            "gimzzy" => Some(Emu::Gimmzy),
            "kyty" | "kytyps5-native" | "kytyplus" => Some(Emu::Kyty),
            "clancy" | "clancylarp" => Some(Emu::ClancyLarp),
            "lmb" | "larpmorebetter" => Some(Emu::LarpMoreBetter),
            _ => None,
        };
        alias.or_else(|| Emu::ALL.into_iter().find(|e| e.key() == k))
    }
    /// The name as people write it (in messages).
    pub fn display(self) -> &'static str {
        match self {
            Emu::Victory => "Victory",
            Emu::Mandy => "Mandy",
            Emu::Vodka => "VODKA",
            Emu::VodkaContinued => "vodka-continued",
            Emu::LarpCity => "LarpCity",
            Emu::MiniXs => "MiniXS",
            Emu::LarpAmd => "larp-amd",
            Emu::VictoryBogdy => "victory-bogdy",
            Emu::JustCity => "JustCity",
            Emu::VictoryXmem => "VIctory-xmem",
            Emu::Darner => "Darner",
            Emu::ReVictory => "ReVIctory",
            Emu::ReVictoryRdna3 => "ReVictory-RDNA3",
            Emu::KestrelNext => "kestrel-next",
            Emu::VictoryRx580 => "victory-rx580",
            Emu::Leila => "Leila",
            Emu::ReVive => "ReVive",
            Emu::VodkaRdna => "vodka-rdna",
            Emu::DarlingLucia => "DarlingLucia",
            Emu::Gimmzy => "Gimmzy",
            Emu::Kelvaroq => "Kelvaroq",
            Emu::Yotikz => "yotikz",
            Emu::ClancyLarp => "clancy-larp",
            Emu::PengVin => "PengVIn",
            Emu::WingVin => "WingVIn",
            Emu::LarpMoreBetter => "larp-more-better",
            Emu::Palmline => "Palmline",
            Emu::Tequila => "TEQUILA",
            Emu::Suspect => "Suspect",
            Emu::Coroq => "coroq",
            Emu::Vcrr => "vcrr",
            Emu::Shadder => "SHADDER",
            Emu::Kyty => "KytyPS5",
            Emu::Other => "your emulator",
        }
    }
    /// False for the two with a save import of their own (Victory's F1 > IMPORT SAVE, Mandy's Saves >
    /// Restore), which get a zip. All others get the saves straight into their save folder, after a backup.
    pub fn is_direct(self) -> bool {
        !matches!(self, Emu::Victory | Emu::Mandy)
    }
    /// True when the saves written for it carry LarpCity's "blobs" file (the number of blobs, u32 LE).
    pub fn writes_blobs(self) -> bool {
        matches!(self, Emu::LarpCity | Emu::ClancyLarp | Emu::Palmline | Emu::Shadder)
    }
    /// The programs that use its data folder (checked so saves are never written while one runs). The builds
    /// that share a data folder are checked together.
    pub fn exes(self) -> &'static [&'static str] {
        match self {
            // vodka-native.exe: vodka-continued's own renderer (Settings > Graphics > Renderer > Native)
            Emu::Vodka | Emu::VodkaContinued | Emu::LarpCity | Emu::MiniXs | Emu::LarpAmd | Emu::ReVictoryRdna3 | Emu::VodkaRdna | Emu::Gimmzy => {
                &["vodka.exe", "vodka-continued.exe", "vodka-native.exe", "larp.exe", "MiniXS.exe", "bandaid.exe", "ReVictory-RDNA3.exe"]
            }
            Emu::Victory | Emu::VictoryBogdy | Emu::VictoryXmem | Emu::VictoryRx580 | Emu::ReVictory => {
                &["victory.exe", "victory-amd.exe"]
            }
            // kestrel-next may still use an older %LOCALAPPDATA%\larp\data, so the larp builds count too
            Emu::KestrelNext => {
                &["kestrel-next.exe", "Kestrel-Native.exe", "vodka.exe", "vodka-continued.exe", "vodka-native.exe", "larp.exe", "MiniXS.exe", "bandaid.exe", "ReVictory-RDNA3.exe"]
            }
            Emu::Leila => &["leila.exe"],
            Emu::DarlingLucia => &["DarlingLucia.exe", "larp.exe"],
            // the game runs in kelvaroq-engine.exe (Kelvaroq.exe is only the launcher)
            Emu::Kelvaroq => &["kelvaroq-engine.exe"],
            // the launcher is Yotikz.exe, the program the game runs in bin\yotikz.exe
            Emu::Yotikz => &["yotikz.exe"],
            // the launcher is "Clancy Launcher.exe"; the game runs in bin\clancy.exe, or in bin\native\clancy-game.exe
            // with the Native engine (3.0.0), which has the same saves
            Emu::ClancyLarp => &["clancy.exe", "clancy-game.exe"],
            // a Linux program: it shows up as "pengvin" (its launcher window too)
            Emu::PengVin => &["pengvin.exe"],
            // its launcher and the game are the same program
            Emu::WingVin => &["WingVIn.exe"],
            // the second one is for AMD's Zen 5 processors
            Emu::LarpMoreBetter => &["larp.exe", "larp-znver5.exe"],
            Emu::Palmline => &["palmline.exe"],
            // launch.exe only starts runner\bin\tequila.exe, which the game runs in
            Emu::Tequila => &["tequila.exe"],
            // its two engines, Classic (with one for AMD's Zen 5 processors) and Native; "victory-..." before 3.0.0
            Emu::Suspect => {
                &["suspect-classic.exe", "suspect-classic-znver5.exe", "suspect-native.exe", "victory-suspect.exe", "victory-suspect-znver5.exe", "victory-suspect-native.exe"]
            }
            // the other ones are for AMD's Zen 4 and Zen 5 processors
            Emu::Coroq => &["coroq-engine.exe", "coroq-engine-znver4.exe", "coroq-engine-znver5.exe"],
            Emu::Vcrr => &["vcrr.exe"],
            // the game runs in engine\shadder-v<N>-engine.exe, a name that changes with the version (10 and 11 are
            // known); its launcher starts it and stays open, so that one counts too
            Emu::Shadder => &["Shadder.exe", "shadder-v10-engine.exe", "shadder-v11-engine.exe", "shadder-v12-engine.exe"],
            Emu::Kyty => &["kyty_emulator.exe"],
            // the runtime was called victory.exe while the project was VictoryX (and in older source builds)
            Emu::ReVive => &["revive-runtime.exe", "victory.exe"],
            // JustCity.exe is darner.exe when built from source, and both follow DARNER_HOME / DARNER_DATA_DIR
            Emu::JustCity | Emu::Darner => &["JustCity.exe", "darner.exe", "darner-3d-rtx-pareto-residency.exe"],
            Emu::Mandy => &["leonida.exe"],
            Emu::Other => &[],
        }
    }
    /// Where its data folder usually is, for messages.
    pub fn data_hint(self) -> &'static str {
        if cfg!(unix) {
            return match self {
                Emu::Vodka | Emu::VodkaContinued => "usually ~/.local/share/vodka/data",
                Emu::LarpCity => "usually ~/.local/share/larp/data",
                Emu::VictoryXmem => "local/data in your VIctory-xmem folder",
                Emu::Victory | Emu::VictoryRx580 | Emu::VictoryBogdy => "usually ~/.local/share/victory-proton/profiles/<profile>/data, or AppData/Local in its Wine folder",
                Emu::ReVictoryRdna3 | Emu::KestrelNext | Emu::MiniXs | Emu::LarpAmd | Emu::Gimmzy | Emu::Yotikz | Emu::ClancyLarp | Emu::LarpMoreBetter => "the data folder next to its .exe, or AppData/Local in its Wine folder",
                Emu::ReVictory | Emu::Leila | Emu::ReVive | Emu::Mandy | Emu::JustCity | Emu::Darner | Emu::DarlingLucia | Emu::Kelvaroq | Emu::Coroq => "usually AppData/Local in its Wine folder",
                Emu::VodkaRdna => "usually AppData/Roaming in its Wine folder",
                Emu::PengVin => "usually ~/.local/share/PengVIn/saves",
                Emu::WingVin => "the saves folder next to WingVIn.exe",
                Emu::Palmline => "usually ~/.local/share/palmline/data",
                Emu::Tequila => "usually AppData/Roaming/app.tequila.launcher in its Wine folder",
                Emu::Suspect => "usually ~/.local/share/Suspect/data",
                Emu::Vcrr => "usually ~/.local/share/vcrr/data",
                Emu::Shadder => "the data folder next to Shadder.exe",
                Emu::Kyty => "the one with _SaveData in it, for KytyPS5-Native usually ~/.local/share/KytyPS5-Native/data",
                Emu::Other => "the folder that holds 7952987A",
            };
        }
        match self {
            Emu::Victory | Emu::VictoryXmem | Emu::VictoryRx580 => "usually %LOCALAPPDATA%\\victory\\data",
            Emu::ReVictory => "usually %LOCALAPPDATA%\\revictory\\data",
            Emu::ReVictoryRdna3 => "the data folder in your ReVictory-RDNA3 folder, next to bin, or %LOCALAPPDATA%\\larp\\data",
            Emu::KestrelNext => "native\\data in your kestrel-next folder, or the data folder there if you play Classic",
            Emu::Leila => "the data folder in Leila's install folder, usually %LOCALAPPDATA%\\Leila\\data",
            Emu::ReVive => "the Data folder in ReVive's launcher, usually %LOCALAPPDATA%\\ReVIve\\data (VictoryX\\game\\data before 2026-12-30)",
            Emu::VictoryBogdy => "usually %LOCALAPPDATA%\\VIctoryBogdy\\data",
            Emu::Mandy => "usually %LOCALAPPDATA%\\Leonida\\d3d12\\data",
            Emu::Vodka | Emu::VodkaContinued => "the data folder in its launcher, usually %APPDATA%\\app.skuza.vodka\\data",
            Emu::LarpCity => "the data folder in your Larp folder, next to series-s.cmd, or %LOCALAPPDATA%\\larp\\data",
            Emu::VodkaRdna => "the data folder in vodka-rdna's launcher, usually %APPDATA%\\app.vglalala.vodka-rdna\\data",
            Emu::DarlingLucia => "the saves folder in DarlingLucia's launcher, usually %LOCALAPPDATA%\\DarlingLucia\\data",
            Emu::Kelvaroq => "the saves folder in Kelvaroq's launcher, usually %LOCALAPPDATA%\\Kelvaroq\\data",
            Emu::Yotikz => "the data folder next to Yotikz.exe",
            Emu::ClancyLarp => "the data folder next to Clancy Launcher.exe",
            Emu::PengVin => "PengVIn runs on Linux: ~/.local/share/PengVIn/saves there",
            Emu::WingVin => "the saves folder next to WingVIn.exe",
            Emu::LarpMoreBetter => "the data folder next to larp-launcher.exe",
            Emu::Palmline => "usually %LOCALAPPDATA%\\palmline\\data",
            Emu::Tequila => "the data folder in its launcher, usually %APPDATA%\\app.tequila.launcher\\data",
            Emu::Suspect => "usually %LOCALAPPDATA%\\Suspect\\data, or Suspect\\native\\home\\data for Suspect Native",
            Emu::Coroq => "the saves folder in coroq's launcher, usually %LOCALAPPDATA%\\Coroq\\data",
            Emu::Vcrr => "the data folder in your VCRR folder, next to vcrr-launcher.exe",
            Emu::Shadder => "the data folder next to Shadder.exe",
            Emu::Kyty => "the one with _SaveData in it, usually next to kyty_emulator.exe",
            Emu::MiniXs | Emu::LarpAmd | Emu::Gimmzy => "the data folder next to its .exe, or %LOCALAPPDATA%\\larp\\data",
            Emu::JustCity => "usually %LOCALAPPDATA%\\JustCity\\data",
            Emu::Darner => "usually %LOCALAPPDATA%\\darner\\data",
            Emu::Other => "the folder that holds 7952987A",
        }
    }
    /// The data folders (the ones holding 7952987A) to look in, in order.
    pub fn data_dirs(self) -> Vec<PathBuf> {
        match self {
            Emu::VictoryXmem => linux_xmem_dirs().into_iter().chain(victory_data_dirs()).collect(),
            Emu::VictoryRx580 => linux_profile_dirs("simo").into_iter().chain(victory_data_dirs()).collect(),
            Emu::Victory => victory_data_dirs(),
            Emu::ReVictory => env_dir("VICTORY_DATA_DIR").into_iter().chain(local(&["revictory", "data"])).collect(),
            Emu::ReVictoryRdna3 => larp_data_dirs(&["ReVictory-RDNA3"]),
            Emu::KestrelNext => {
                // like kestrel-next itself: the older %LOCALAPPDATA%\larp\data only while its own folder isn't there
                let mut v: Vec<PathBuf> = env_dir("KN_DATA_DIR").into_iter().collect();
                v.extend(kestrel_folders(&unzip_parents()));
                for l in places::app_data().into_iter().filter_map(|a| a.local) {
                    let own = l.join("kestrel-next").join("data");
                    let legacy = (!own.exists()).then(|| l.join("larp").join("data"));
                    v.push(own);
                    v.extend(legacy);
                }
                v
            }
            Emu::Leila => leila_data_dirs(),
            Emu::ReVive => revive_data_dirs(),
            Emu::VodkaRdna => vodka_rdna_data_dirs(),
            Emu::DarlingLucia => darlinglucia_data_dirs(),
            Emu::Kelvaroq => kelvaroq_data_dirs(),
            Emu::Yotikz => yotikz_data_dirs(),
            Emu::ClancyLarp => clancy_data_dirs(),
            Emu::PengVin => pengvin_data_dirs(),
            Emu::WingVin => wingvin_folders(&unzip_parents()),
            Emu::LarpMoreBetter => env_dir("LARP_DATA_DIR").into_iter().chain(folders_called("larpmorebetter", &unzip_parents())).collect(),
            Emu::Palmline => palmline_data_dirs(),
            Emu::Tequila => tequila_data_dirs(),
            Emu::Suspect => suspect_data_dirs(),
            Emu::Coroq => coroq_data_dirs(),
            Emu::Vcrr => vcrr_data_dirs(),
            Emu::Shadder => shadder_folders(&unzip_parents()),
            Emu::Kyty => crate::kyty::data_dirs(),
            Emu::Gimmzy => larp_data_dirs(&["Gimmzy", "GIMZZY", "GimmzyLARP", "GIMZZY LARP"]),
            Emu::VictoryBogdy => {
                let mut v = local(&["VIctoryBogdy", "data"]);
                v.extend(victory_data_dirs());
                v
            }
            Emu::Mandy => env_dir("LEONIDA_DATA_DIR").into_iter().chain(local(&["Leonida", "d3d12", "data"])).collect(),
            Emu::Vodka => vodka_data_dirs(),
            Emu::VodkaContinued => vodka_continued_data_dirs(),
            Emu::LarpCity => larp_data_dirs(&["Larp", "LarpCity"]),
            Emu::MiniXs => larp_data_dirs(&["MiniXS"]),
            Emu::LarpAmd => larp_data_dirs(&["larp-amd"]),
            Emu::JustCity | Emu::Darner => {
                let mut v: Vec<PathBuf> = env_dir("DARNER_DATA_DIR").into_iter().collect();
                v.extend(env_dir("DARNER_HOME").map(|h| h.join("data")));
                v.extend(local(&[if self == Emu::JustCity { "JustCity" } else { "darner" }, "data"]));
                v
            }
            Emu::Other => Vec::new(),
        }
    }
    /// The emulator's GTA VI save folder on this PC (…\saves\<user>\<scid>), or None.
    pub fn save_folder(self) -> Option<PathBuf> {
        if self == Emu::Kyty {
            return self.data_dirs().iter().find_map(|d| crate::kyty::title_folder(d));
        }
        saves_in(self.data_dirs())
    }
    /// True for a path in Darner's own default data folder, %LOCALAPPDATA%\darner\data.
    pub fn in_darner_default(path: &Path) -> bool {
        local(&["darner", "data"]).iter().any(|d| path.starts_with(d))
    }
    /// The data folder on this PC that already has GTA VI's title folder (7952987A) in it, or None.
    pub fn data_folder(self) -> Option<PathBuf> {
        if self == Emu::Kyty {
            return self.data_dirs().into_iter().find(|d| crate::kyty::title_folder(d).is_some());
        }
        self.data_dirs().into_iter().find(|d| d.join(TITLE_ID).is_dir())
    }
}

/// %LOCALAPPDATA%\<parts...> (on Linux: in every Wine folder that has an AppData)
fn local(parts: &[&str]) -> Vec<PathBuf> {
    places::app_data().into_iter().filter_map(|a| a.local).map(|l| parts.iter().fold(l, |p, s| p.join(s))).collect()
}

/// Linux: ~/.local/share/<parts...>, where the emulators' own Linux scripts keep their saves.
fn linux_data(parts: &[&str]) -> Option<PathBuf> {
    places::data_home().filter(|_| cfg!(unix)).map(|d| parts.iter().fold(d, |p, s| p.join(s)))
}

/// Linux: the saves of victory-proton's profiles (a profile is one Victory build), the one called `first` first.
fn linux_profile_dirs(first: &str) -> Vec<PathBuf> {
    let Some(p) = linux_data(&["victory-proton", "profiles"]) else { return Vec::new() };
    let mut names: Vec<String> = std::fs::read_dir(&p).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
    names.sort_by_key(|n| (n != first, n.clone()));
    names.into_iter().map(|n| p.join(n).join("data")).collect()
}

/// Linux: VIctory-xmem keeps its saves in local/data of the folder it was installed to.
fn linux_xmem_dirs() -> Vec<PathBuf> {
    if cfg!(unix) { home_places().into_iter().map(|p| p.join("VIctory-xmem").join("local").join("data")).collect() } else { Vec::new() }
}

/// The folders in the home folder where people unzip things.
fn home_places() -> Vec<PathBuf> {
    let Some(u) = places::home() else { return Vec::new() };
    let mut v: Vec<PathBuf> = ["Desktop", "Downloads", "Documents", "Games"].iter().map(|s| u.join(s)).collect();
    if cfg!(unix) {
        v.extend(places::user_folder("Downloads"));
        v.push(u);
    }
    v
}

/// Victory's data folders, like in Victory itself: a set VICTORY_DATA_DIR, VICTORY_HOME\data, then the
/// default %LOCALAPPDATA%\victory\data.
pub fn victory_data_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = env_dir("VICTORY_DATA_DIR").into_iter().collect();
    v.extend(env_dir("VICTORY_HOME").map(|h| h.join("data")));
    v.extend(linux_profile_dirs("victory"));
    v.extend(local(&["victory", "data"]));
    v
}

/// The data folders of LarpCity's code (LarpCity, MiniXS, larp-amd), in order: a set LARP_DATA_DIR, the
/// default %LOCALAPPDATA%\larp\data, then "<folder>\data" for the packaged builds in the usual places people
/// unzip them (see [`unzip_parents`]).
pub fn larp_data_dirs(folders: &[&str]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("LARP_DATA_DIR").into_iter().collect();
    out.extend(env_dir("LARP_HOME").filter(|_| cfg!(unix)).map(|h| h.join("data")));
    out.extend(linux_data(&["larp", "data"]));
    out.extend(local(&["larp", "data"]));
    out.extend(unzip_places(folders));
    out
}

/// The usual places people unzip things. On Windows also every main folder of every drive ("E:\gta 6 builds"), after
/// the others. The list is kept for some seconds: each emulator asks for it.
pub(crate) fn unzip_parents() -> Vec<PathBuf> {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut places = home_places();
    #[cfg(windows)]
    {
        type Kept = Option<(std::time::Instant, Vec<PathBuf>)>;
        static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(None);
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if kept.as_ref().is_none_or(|(at, _)| at.elapsed() > std::time::Duration::from_secs(10)) {
            *kept = Some((std::time::Instant::now(), drive_places(&pc_drives())));
        }
        places.extend(kept.iter().flat_map(|(_, v)| v.iter().cloned()));
    }
    places
}

/// C:\, D:\, ...: the drives in this PC, and USB ones. Network and disc drives can take long to answer, so they only
/// count as D: and E:.
#[cfg(windows)]
fn pc_drives() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    // SAFETY: no arguments; the path is a UTF-16 string that ends with 0.
    let there = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| there & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|d| {
            let kind = unsafe { GetDriveTypeW(d.encode_utf16().chain([0]).collect::<Vec<u16>>().as_ptr()) };
            kind == DRIVE_FIXED || kind == DRIVE_REMOVABLE || d.starts_with(['D', 'E'])
        })
        .map(PathBuf::from)
        .collect()
}

/// "Games" in each of these drives, the drives, then their other main folders, without Windows' own.
#[cfg(windows)]
fn drive_places(drives: &[PathBuf]) -> Vec<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_SYSTEM_OR_LINK: u32 = 0x2 | 0x4 | 0x400;
    let mut out: Vec<PathBuf> = drives.iter().map(|d| d.join("Games")).chain(drives.iter().cloned()).collect();
    for e in drives.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        let plain = e.metadata().is_ok_and(|m| m.is_dir() && m.file_attributes() & HIDDEN_SYSTEM_OR_LINK == 0);
        if plain && !["games", "windows", "windows.old", "users", "programdata", "perflogs"].contains(&name.as_str()) {
            out.push(e.path());
        }
    }
    out
}

/// "<folder>\data" for a packaged build unzipped in the usual places.
fn unzip_places(folders: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in unzip_parents() {
        for f in folders {
            out.push(p.join(f).join("data"));
        }
    }
    out
}

/// Leila's data folders: a set LEILA_DATA_DIR, the launcher's "<install folder>\data" (install_dir in
/// %APPDATA%\Leila\config.json), then its default %LOCALAPPDATA%\Leila\data.
pub fn leila_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("LEILA_DATA_DIR").into_iter().collect();
    for a in places::app_data() {
        let Some(text) = a.roaming.as_ref().and_then(|r| std::fs::read_to_string(r.join("Leila").join("config.json")).ok()) else { continue };
        let install = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v.get("install_dir").and_then(|d| d.as_str()).map(PathBuf::from));
        out.extend(install.filter(|d| !d.as_os_str().is_empty()).map(|d| a.real(&d).join("data")));
    }
    out.extend(local(&["Leila", "data"]));
    out
}

/// ReVive's data folders: a set REVIVE_DATA_DIR (VICTORYX_DATA_DIR before 2026-12-30, still read), then the one
/// its launcher uses.
pub fn revive_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("REVIVE_DATA_DIR").or_else(|| env_dir("VICTORYX_DATA_DIR")).into_iter().collect();
    for a in places::app_data() {
        if let Some(l) = &a.local {
            out.extend(revive_homes(l, |p| a.real(p)));
        }
    }
    out
}

/// ReVive's data folders in %LOCALAPPDATA%. Since the builds of 2026-12-30: the folder chosen in its launcher
/// (game_data_dir in ReVIve\launcher.toml), or ReVIve\data; the old folder was copied there once and isn't read any
/// more. Older builds: the folder chosen in VictoryX\launcher.toml, or VictoryX\game\data ("game" is still called
/// "larp" until the launcher has renamed it), or VictoryX\data when it is started without the launcher.
fn revive_homes(local: &Path, real: impl Fn(&Path) -> PathBuf) -> Vec<PathBuf> {
    let chosen = |home: &Path| std::fs::read_to_string(home.join("launcher.toml")).ok().and_then(|t| toml_path(&t, "game_data_dir")).map(|d| real(&d));
    let (new, old) = (local.join("ReVIve"), local.join("VictoryX"));
    if new.join("launcher.toml").is_file() || new.join("data").is_dir() {
        return vec![chosen(&new).unwrap_or_else(|| new.join("data"))];
    }
    if let Some(d) = chosen(&old) {
        return vec![d];
    }
    let mut out = vec![old.join("game").join("data")];
    if !old.join("game").exists() {
        out.push(old.join("larp").join("data"));
    }
    out.push(old.join("data"));
    out
}

/// A path in a launcher's JSON settings (the keys lead to it), or None when it isn't set.
fn json_path(text: &str, keys: &[&str]) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let s = keys.iter().try_fold(&v, |v, k| v.get(k))?.as_str()?.trim();
    (!s.is_empty()).then(|| PathBuf::from(s))
}

/// vodka-rdna's data folders: a set LARP_DATA_DIR, then what its launcher uses: the folder named in its
/// launcher-config.json (then only that one), or the data folder beside that file. The file is in
/// %APPDATA%\app.vglalala.vodka-rdna, or beside vodka.exe in a portable copy. It never uses LarpCity's folder.
pub fn vodka_rdna_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("LARP_DATA_DIR").into_iter().collect();
    let portable = unzip_places(&["vodka-rdna", "vodka-rdna-win64"]);
    for data in &portable {
        // (on Linux the path is one inside some Wine folder, so only the folder beside the file is looked in)
        let chosen = data.parent().and_then(launcher_config_dir);
        out.push(chosen.filter(|_| !cfg!(unix)).unwrap_or_else(|| data.clone()));
    }
    for a in places::app_data() {
        let Some(base) = a.roaming.as_ref().map(|r| r.join("app.vglalala.vodka-rdna")) else { continue };
        let chosen = launcher_config_dir(&base);
        out.push(chosen.map(|d| a.real(&d)).unwrap_or_else(|| base.join("data")));
    }
    out
}

/// DarlingLucia's data folders: a set LARP_DATA_DIR, then what its launcher uses: savesDir in
/// launcher-settings.json, or "data" in its dataDir, or %LOCALAPPDATA%\DarlingLucia\data. Last, the data folder
/// of a portable copy. It keeps its saves apart from LarpCity's, so LarpCity's folder is not looked in.
pub fn darlinglucia_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("LARP_DATA_DIR").into_iter().collect();
    for a in places::app_data() {
        let Some(base) = a.local.as_ref().map(|l| l.join("DarlingLucia")) else { continue };
        let set = std::fs::read_to_string(base.join("launcher-settings.json")).unwrap_or_default();
        out.push(match (json_path(&set, &["savesDir"]), json_path(&set, &["dataDir"])) {
            (Some(saves), _) => a.real(&saves),
            (None, Some(data)) => a.real(&data).join("data"),
            (None, None) => base.join("data"),
        });
    }
    out.extend(unzip_places(&["DarlingLucia"]));
    out
}

/// Kelvaroq's data folders: a set KELVAROQ_DATA_DIR, then the one its launcher uses (its settings file is
/// %APPDATA%\Kelvaroq\settings), or the default, %LOCALAPPDATA%\Kelvaroq\data.
pub fn kelvaroq_data_dirs() -> Vec<PathBuf> {
    env_dir("KELVAROQ_DATA_DIR").into_iter().chain(chosen_in_settings("Kelvaroq")).collect()
}

/// coroq's data folders: a set COROQ_DATA_DIR, then the one its launcher uses (its settings file is
/// %APPDATA%\Coroq\settings, written like Kelvaroq's), or the default, %LOCALAPPDATA%\Coroq\data.
pub fn coroq_data_dirs() -> Vec<PathBuf> {
    env_dir("COROQ_DATA_DIR").into_iter().chain(chosen_in_settings("Coroq")).collect()
}

/// The data folder in %APPDATA%\<name>\settings, or %LOCALAPPDATA%\<name>\data when none is chosen there.
fn chosen_in_settings(name: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for a in places::app_data() {
        let set = a.roaming.as_ref().and_then(|r| std::fs::read_to_string(r.join(name).join("settings")).ok());
        let chosen = set.and_then(|t| kelvaroq_chosen(&t)).map(|d| a.real(&d));
        out.extend(chosen.or_else(|| a.local.as_ref().map(|l| l.join(name).join("data"))));
    }
    out
}

/// The data folder in Kelvaroq's (and coroq's) settings: that of the player profile in use, else "data".
fn kelvaroq_chosen(text: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let path = |v: &serde_json::Value, k: &str| v.get(k)?.as_str().map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from);
    let profile = v.get("profile").and_then(|p| p.as_str()).and_then(|id| {
        v.get("profiles")?.as_array()?.iter().find(|p| p.get("id").and_then(|i| i.as_str()) == Some(id)).and_then(|p| path(p, "folder"))
    });
    profile.map(|f| f.join("data")).or_else(|| path(&v, "data"))
}

/// yotikz's data folders: a set YOTIKZ_DATA_DIR, then the data folder beside Yotikz.exe, where its launcher
/// keeps it. Every version unzips to a folder of its own (yotikz-v2.13-windows-x64), so each "yotikz..." folder
/// in the usual places is looked in, the one saved in last first. Last, the program's own default.
pub fn yotikz_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("YOTIKZ_DATA_DIR").into_iter().collect();
    out.extend(folders_called("yotikz", &unzip_parents()));
    out.extend(local(&["yotikz", "data"]));
    out
}

/// The data folders of the folders in these places whose name starts with `start` (small letters; "-", "_" and
/// spaces don't count: "larp-more-better-v0.6.3" and "LarpMoreBetter-0.7.0" are both larpmorebetter), the one
/// saved in last first.
fn folders_called(start: &str, parents: &[PathBuf]) -> Vec<PathBuf> {
    folders_called_with(start, parents, &["data"])
}

/// Like [`folders_called`], with the data folder at `inside` (["runner", "data"] for TEQUILA).
pub(crate) fn folders_called_with(start: &str, parents: &[PathBuf], inside: &[&str]) -> Vec<PathBuf> {
    let mut found: Vec<(Option<std::time::SystemTime>, PathBuf)> = Vec::new();
    for e in parents.iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten() {
        let data = inside.iter().fold(e.path(), |p, s| p.join(s));
        let name = e.file_name().to_string_lossy().to_lowercase().replace(['-', '_', ' '], "");
        if name.starts_with(start) && data.is_dir() && !found.iter().any(|(_, d)| *d == data) {
            found.push((last_saved(&data), data));
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().map(|(_, d)| d).collect()
}

/// The data folders in the "kestrel-next..." folders in these places, the one saved in last first. Since 0.40.0 the
/// Native engine, its VR and Classic each have their own; Native's start as a copy of Classic's, once.
fn kestrel_folders(parents: &[PathBuf]) -> Vec<PathBuf> {
    let each: [&[&str]; 3] = [&["native", "data"], &["native", "vr-data"], &["data"]];
    let mut found: Vec<PathBuf> = each.iter().flat_map(|inside| folders_called_with("kestrelnext", parents, inside)).collect();
    found.sort_by_cached_key(|d| std::cmp::Reverse(last_saved(d)));
    found
}

/// clancy-larp's data folders: a set CLANCY_DATA_DIR, then the one its launcher uses: the data folder beside
/// Clancy Launcher.exe, or the one chosen there (data_dir in launcher.ini). Its zip has no folder inside, so each
/// "clancy..." folder in the usual places is looked in, the one saved in last first. Last, clancy.exe's own
/// default when it is started without the launcher, %LOCALAPPDATA%\clancy\data.
pub fn clancy_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("CLANCY_DATA_DIR").into_iter().collect();
    out.extend(clancy_folders(&unzip_parents()));
    out.extend(local(&["clancy", "data"]));
    out
}

/// The data folders of the Clancy folders ("clancy..." with its launcher or bin\clancy.exe in it) in these
/// places, the one saved in last first.
fn clancy_folders(parents: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<(Option<std::time::SystemTime>, PathBuf)> = Vec::new();
    for e in parents.iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten() {
        let dir = e.path();
        let ours = dir.join("Clancy Launcher.exe").is_file() || dir.join("bin").join("clancy.exe").is_file() || dir.join("data").is_dir();
        if !e.file_name().to_string_lossy().to_lowercase().starts_with("clancy") || !ours {
            continue;
        }
        let ini = std::fs::read_to_string(dir.join("launcher.ini")).unwrap_or_default();
        let data = clancy_chosen(&ini).unwrap_or_else(|| dir.join("data"));
        if !found.iter().any(|(_, d)| *d == data) {
            found.push((last_saved(&data), data));
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().map(|(_, d)| d).collect()
}

/// The data folder chosen in Clancy's launcher.ini (a line "data_dir = D:\x"), or None when it isn't set.
fn clancy_chosen(ini: &str) -> Option<PathBuf> {
    ini.lines().map(|l| l.trim_start_matches('\u{feff}')).find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == "data_dir" && !v.trim().is_empty()).then(|| PathBuf::from(v.trim()))
    })
}

/// TEQUILA's data folders: a set TEQUILA_DATA_DIR, then, the one saved in last first: the folder chosen in its
/// launcher (%APPDATA%\app.tequila.launcher\launcher-config.json) or the launcher's default beside that file, those
/// of its portable copies in the usual places, and runner\data in each "tequila..." folder there (neon-agi's first
/// TEQUILA, by default in C:\Games\TEQUILA). Last, that one's tequila.exe without its launcher,
/// %LOCALAPPDATA%\tequila\data.
pub fn tequila_data_dirs() -> Vec<PathBuf> {
    let parents = unzip_parents();
    let mut found: Vec<PathBuf> = Vec::new();
    for a in places::app_data() {
        let Some(base) = a.roaming.as_ref().map(|r| r.join("app.tequila.launcher")) else { continue };
        found.push(launcher_config_dir(&base).map(|d| a.real(&d)).unwrap_or_else(|| base.join("data")));
    }
    found.extend(portable_launchers("tequila", &["tequila-portable.txt", "vodka-portable.txt"], &parents));
    found.extend(folders_called_with("tequila", &parents, &["runner", "data"]));
    found.sort_by_cached_key(|d| std::cmp::Reverse(last_saved(d)));
    let mut out: Vec<PathBuf> = env_dir("TEQUILA_DATA_DIR").into_iter().collect();
    out.extend(found);
    out.extend(local(&["tequila", "data"]));
    out
}

/// Suspect's data folders: a set SUSPECT_DATA_DIR, then those of its two engines in its launcher's folder: a set
/// SUSPECT_HOME (VICTORY_SUSPECT_HOME before 3.0.0), or the one in %LOCALAPPDATA% (on Linux ~/.local/share).
pub fn suspect_data_dirs() -> Vec<PathBuf> {
    let mut homes: Vec<PathBuf> = env_dir("SUSPECT_HOME").or_else(|| env_dir("VICTORY_SUSPECT_HOME")).into_iter().collect();
    if let Some(d) = places::data_home().filter(|_| cfg!(unix)) {
        homes.extend(suspect_homes(&d, Path::to_path_buf));
    }
    for a in places::app_data() {
        if let Some(l) = &a.local {
            homes.extend(suspect_homes(l, |p| a.real(p)));
        }
    }
    env_dir("SUSPECT_DATA_DIR").into_iter().chain(homes.iter().flat_map(|h| suspect_engines(h))).collect()
}

/// The folders Suspect's launcher may use in %LOCALAPPDATA%, the likeliest first: the one the player chose (its path
/// is in Suspect\home.txt), then "Suspect" and "VIctorySuspect", its name before 3.0.0. The launcher renames the old
/// one, but not always: it stays in use while a game was played in it and no 3.x launcher has taken "Suspect".
fn suspect_homes(base: &Path, real: impl Fn(&Path) -> PathBuf) -> Vec<PathBuf> {
    let (new, old) = (base.join("Suspect"), base.join("VIctorySuspect"));
    let note = std::fs::read_to_string(new.join("home.txt")).unwrap_or_default();
    let note = note.trim_start_matches('\u{feff}').trim();
    let mut out: Vec<PathBuf> = (!note.is_empty()).then(|| real(Path::new(note))).filter(|d| d.is_dir()).into_iter().collect();
    let old_in_use = old.join("data").join(TITLE_ID).is_dir() && !new.join("launcher").join("home.lock").is_file();
    out.extend(if old_in_use { [old, new] } else { [new, old] });
    out
}

/// The data folders of Suspect's engines in its launcher's folder, the one chosen there first ("engine" in its
/// config.json): Classic's is "data", Native's (a Darner) "native\home\data".
fn suspect_engines(home: &Path) -> [PathBuf; 2] {
    let (classic, native) = (home.join("data"), home.join("native").join("home").join("data"));
    let set = std::fs::read_to_string(home.join("launcher").join("config.json")).unwrap_or_default();
    let set: serde_json::Value = serde_json::from_str(set.trim_start_matches('\u{feff}')).unwrap_or_default();
    if set["engine"] == "native" { [native, classic] } else { [classic, native] }
}

/// vcrr's data folders: a set VCRR_DATA_DIR, then (Linux) its own script's ~/.local/share/vcrr/data, then the one
/// its launchers use: the data folder in the VCRR folder, or the one chosen in options.ini there. Each "vcrr..."
/// folder in the usual places is looked in, the one saved in last first. Last, vcrr.exe's own default when it is
/// started without a launcher, %LOCALAPPDATA%\vcrr\data.
pub fn vcrr_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("VCRR_DATA_DIR").into_iter().collect();
    out.extend(env_dir("VCRR_HOME").filter(|_| cfg!(unix)).map(|h| h.join("data")));
    out.extend(linux_data(&["vcrr", "data"]));
    out.extend(vcrr_folders(&unzip_parents()));
    out.extend(local(&["vcrr", "data"]));
    out
}

/// The data folders of the VCRR folders ("vcrr..." with its launcher or bin\vcrr.exe in it, or one folder deeper,
/// where "Extract all" puts it) in these places, the one saved in last first.
fn vcrr_folders(parents: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<(Option<std::time::SystemTime>, PathBuf)> = Vec::new();
    for e in parents.iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten() {
        if !e.file_name().to_string_lossy().to_lowercase().starts_with("vcrr") {
            continue;
        }
        for dir in [e.path(), e.path().join("VCRR")] {
            if !dir.join("vcrr-launcher.exe").is_file() && !dir.join("bin").join("vcrr.exe").is_file() {
                continue;
            }
            let ini = std::fs::read(dir.join("options.ini")).unwrap_or_default();
            let data = vcrr_chosen(&String::from_utf8_lossy(&ini), &dir);
            if !found.iter().any(|(_, d)| *d == data) {
                found.push((last_saved(&data), data));
            }
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().map(|(_, d)| d).collect()
}

/// The data folder vcrr's launchers use for this options.ini: the last "data_dir = ..." in it (from the VCRR folder
/// when it isn't a whole path), or "data" in the VCRR folder when it isn't set or is "default".
fn vcrr_chosen(ini: &str, dir: &Path) -> PathBuf {
    let set = ini.trim_start_matches('\u{feff}').lines().filter_map(|l| {
        let (k, v) = l.split_once('=')?;
        k.trim().eq_ignore_ascii_case("data_dir").then(|| v.trim().trim_matches('"'))
    });
    match set.last() {
        None | Some("" | "default") => dir.join("data"),
        // (join keeps a whole path as it is)
        Some(d) => dir.join(d),
    }
}

/// SHADDER's data folders: the one its launcher uses in each "shadder..." folder in these places, or one folder deeper,
/// where "Extract all" can put it. The one saved in last comes first.
fn shadder_folders(parents: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for e in parents.iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten() {
        if !e.file_name().to_string_lossy().to_lowercase().starts_with("shadder") {
            continue;
        }
        let inside = std::fs::read_dir(e.path()).into_iter().flatten().flatten().map(|d| d.path());
        for dir in std::iter::once(e.path()).chain(inside).filter(|d| d.join("Shadder.exe").is_file()) {
            let data = shadder_chosen(&dir);
            if !found.contains(&data) {
                found.push(data);
            }
        }
    }
    found.sort_by_cached_key(|d| std::cmp::Reverse(last_saved(d)));
    found
}

/// The data folder SHADDER's launcher uses in this folder: the last "DataDir=" in its settings file, or "data" there.
/// Each big version has a settings file of its own (shadder-v10.ini, shadder-v11.ini); the newest one counts.
fn shadder_chosen(dir: &Path) -> PathBuf {
    let number = |p: &Path| -> Option<u32> {
        let name = p.file_name()?.to_string_lossy().to_lowercase();
        name.strip_prefix("shadder-v")?.strip_suffix(".ini")?.parse().ok()
    };
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    let newest = files.filter_map(|p| Some((number(&p)?, p))).max();
    let ini = newest.and_then(|(_, p)| std::fs::read(p).ok()).unwrap_or_default();
    let ini = String::from_utf8_lossy(&ini);
    let set = ini.trim_start_matches('\u{feff}').lines().filter_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == "DataDir" && !v.trim().is_empty()).then(|| v.trim())
    });
    // (join keeps a whole path as it is)
    dir.join(set.last().unwrap_or("data"))
}

/// Palmline's data folders: a set PALMLINE_DATA_DIR, then (Linux) its own script's ~/.local/share/palmline/data,
/// then the save chosen in its launcher (%LOCALAPPDATA%\Palmline-Launcher\saves\<name>), or palmline.exe's own
/// default, %LOCALAPPDATA%\palmline\data. Last, a data folder beside palmline.exe, for those who keep it there.
pub fn palmline_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("PALMLINE_DATA_DIR").into_iter().collect();
    out.extend(env_dir("PALMLINE_HOME").filter(|_| cfg!(unix)).map(|h| h.join("data")));
    out.extend(linux_data(&["palmline", "data"]));
    for l in places::app_data().into_iter().filter_map(|a| a.local) {
        let launcher = l.join("Palmline-Launcher");
        let chosen = std::fs::read_to_string(launcher.join("launcher.json")).ok().and_then(|t| json_path(&t, &["save"]));
        // (a name, never a path)
        let chosen = chosen.filter(|n| n.components().count() == 1 && n.file_name().is_some());
        out.push(chosen.map_or_else(|| l.join("palmline").join("data"), |n| launcher.join("saves").join(n)));
    }
    out.extend(folders_called("palmline", &unzip_parents()));
    out
}

/// PengVIn's data folders (it calls them "saves"; 7952987A is right in them): the ones named in its config.toml
/// (paths.saves, for everybody and per profile) or its default, ~/.local/share/PengVIn/saves. With more than one
/// profile, the one saved in last comes first.
pub fn pengvin_data_dirs() -> Vec<PathBuf> {
    if !cfg!(unix) {
        return Vec::new();
    }
    let (Some(home), Some(data)) = (places::home(), places::data_home()) else { return Vec::new() };
    let config = env_dir("XDG_CONFIG_HOME").filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
    let text = std::fs::read_to_string(config.join("PengVIn").join("config.toml")).unwrap_or_default();
    let mut out = pengvin_chosen(&text, &home, &data.join("PengVIn").join("saves"));
    out.sort_by_key(|d| std::cmp::Reverse(last_saved(d)));
    out
}

/// WingVIn's data folders ("saves", like PengVIn's) in the "wingvin..." folders in these places, or one folder deeper,
/// where "Extract all" can put it. The one saved in last comes first, also with more profiles or copies.
fn wingvin_folders(parents: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for e in parents.iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten() {
        if !e.file_name().to_string_lossy().to_lowercase().starts_with("wingvin") {
            continue;
        }
        let inside = std::fs::read_dir(e.path()).into_iter().flatten().flatten().map(|d| d.path());
        for dir in std::iter::once(e.path()).chain(inside).filter(|d| d.join("WingVIn.exe").is_file()) {
            let text = std::fs::read_to_string(dir.join("config.toml")).unwrap_or_default();
            for data in wingvin_chosen(&text, &dir) {
                if !found.contains(&data) {
                    found.push(data);
                }
            }
        }
    }
    found.sort_by_cached_key(|d| std::cmp::Reverse(last_saved(d)));
    found
}

/// The save folders in WingVIn's config.toml. Its saves never leave its own folder: a path outside it (from a copied
/// config) counts as the default, "saves" there.
fn wingvin_chosen(text: &str, dir: &Path) -> Vec<PathBuf> {
    let default = dir.join("saves");
    let mut out: Vec<PathBuf> = Vec::new();
    for p in pengvin_chosen(text, dir, &default) {
        // (join keeps a whole path as it is)
        let p = Some(dir.join(p)).filter(|p| p.starts_with(dir)).unwrap_or_else(|| default.clone());
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// PengVIn and WingVIn can keep more playthroughs, and more pages of saves, beside the save folder
/// ("<scid>.playthroughs"). The app uses the save folder itself: the first playthrough's first page. When the
/// emulator shows another one, this says which ("the playthrough "x"", "page 2").
pub(crate) fn other_playthrough(folder: &Path) -> Option<String> {
    let mut name = folder.file_name()?.to_os_string();
    name.push(PLAYTHROUGHS);
    let all = folder.with_file_name(name);
    let read = |p: PathBuf| std::fs::read_to_string(p).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    if let Some(n) = read(all.join("active")) {
        return Some(format!("the playthrough \"{n}\""));
    }
    let page = read(all.join(".main-pages").join("active"))?.parse::<u32>().ok()?;
    (page > 1).then(|| format!("page {page}"))
}

/// The end of the name of the folder PengVIn and WingVIn keep their other playthroughs in.
pub(crate) const PLAYTHROUGHS: &str = ".playthroughs";

/// The save folders in PengVIn's config.toml, the main one (or the default) first.
fn pengvin_chosen(text: &str, home: &Path, default: &Path) -> Vec<PathBuf> {
    let (mut main, mut more, mut section) = (default.to_path_buf(), Vec::new(), String::new());
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(s) = line.strip_prefix('[') {
            section = s.split(']').next().unwrap_or_default().trim().to_string();
            continue;
        }
        // "saves = ..." in [paths] or [profile.x.paths], or "paths.saves = ..." one level up
        let of_profile = section.starts_with("profile.");
        let found = match section.as_str() {
            "paths" => toml_path(line, "saves"),
            s if of_profile && s.ends_with(".paths") => toml_path(line, "saves"),
            s if s.is_empty() || of_profile => toml_path(line, "paths.saves"),
            _ => None,
        };
        let Some(p) = found else { continue };
        let p = p.strip_prefix("~").map(|r| home.join(r)).unwrap_or(p);
        if of_profile { more.push(p) } else { main = p }
    }
    let mut out = vec![main];
    for p in more {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// When a game was last saved in this data folder (each save makes a new version folder in its container).
fn last_saved(data: &Path) -> Option<std::time::SystemTime> {
    let saves = data.join(TITLE_ID).join("saves").join(VICTORY_USER).join(VICTORY_SCID);
    std::fs::read_dir(saves).ok()?.flatten().filter_map(|e| e.metadata().ok()?.modified().ok()).max()
}

/// A path set at the top level of a TOML file (key = 'C:\x' or key = "C:\\x"), or None.
fn toml_path(text: &str, key: &str) -> Option<PathBuf> {
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim).take_while(|l| !l.starts_with('[')) {
        let Some(v) = line.strip_prefix(key).and_then(|r| r.trim_start().strip_prefix('=')) else { continue };
        let v = v.trim_start();
        let s = match v.strip_prefix('\'') {
            Some(literal) => literal.split_once('\'')?.0.to_string(),
            // a basic string: the escapes a path needs are JSON's too; anything after it is a comment
            None => serde_json::Deserializer::from_str(v).into_iter::<String>().next()?.ok()?,
        };
        return Some(s).filter(|s| !s.trim().is_empty()).map(PathBuf::from);
    }
    None
}

/// The first GTA VI save folder (…\saves\<user>\<scid>) under these data folders, or None.
fn saves_in(dirs: Vec<PathBuf>) -> Option<PathBuf> {
    dirs.into_iter()
        .map(|b| b.join(TITLE_ID).join("saves").join(VICTORY_USER).join(VICTORY_SCID))
        .find(|f| f.is_dir())
}

/// VODKA's data folders to look in, in order: a set LARP_DATA_DIR, the folder chosen in its launcher
/// (%APPDATA%\app.skuza.vodka\launcher-config.json, then only that one), the launcher's default
/// %APPDATA%\app.skuza.vodka\data, then vodka.exe's own default %LOCALAPPDATA%\larp\data.
pub fn vodka_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("LARP_DATA_DIR").into_iter().collect();
    out.extend(linux_data(&["vodka", "data"]));
    for a in places::app_data() {
        let base = a.roaming.as_ref().map(|r| r.join("app.skuza.vodka"));
        if let Some(d) = base.as_ref().and_then(|b| launcher_config_dir(b)) {
            out.push(a.real(&d));
            continue;
        }
        out.extend(base.map(|b| b.join("data")));
        out.extend(a.local.map(|l| l.join("larp").join("data")));
    }
    out
}

/// vodka-continued's data folders: a set LARP_DATA_DIR, then those of its portable copies in the usual places,
/// then VODKA's, because it uses VODKA's launcher settings and data folder.
pub fn vodka_continued_data_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = env_dir("LARP_DATA_DIR").into_iter().collect();
    out.extend(portable_launchers("vodkacontinued", &["vodka-portable.txt"], &unzip_parents()));
    out.extend(vodka_data_dirs());
    out
}

/// The data folders of the portable copies of an emulator with VODKA's launcher in these places, the one saved in last
/// first: folders whose name starts with `start` (like in [`folders_called`]) with launcher-config.json or one of these
/// `markers` in them. Without one of those, the launcher uses the settings in %APPDATA%, also for a "data" folder beside it.
fn portable_launchers(start: &str, markers: &[&str], parents: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<(Option<std::time::SystemTime>, PathBuf)> = Vec::new();
    for e in parents.iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten() {
        let dir = e.path();
        let name = e.file_name().to_string_lossy().to_lowercase().replace(['-', '_', ' '], "");
        let portable = dir.join("launcher-config.json").is_file() || markers.iter().any(|m| dir.join(m).is_file());
        if !name.starts_with(start) || !portable {
            continue;
        }
        // (on Linux the path in it is one inside some Wine folder)
        let data = launcher_config_dir(&dir).filter(|_| !cfg!(unix)).unwrap_or_else(|| dir.join("data"));
        if !found.iter().any(|(_, d)| *d == data) {
            found.push((last_saved(&data), data));
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().map(|(_, d)| d).collect()
}

/// The data folder named in VODKA's launcher-config.json in this folder (paths.dataDir), or None.
fn launcher_config_dir(base: &Path) -> Option<PathBuf> {
    std::fs::read_to_string(base.join("launcher-config.json")).ok().and_then(|t| json_path(&t, &["paths", "dataDir"]))
}

/// VODKA's GTA VI save folder on this PC (…\saves\<user>\<scid>), or None.
pub fn vodka_save_folder() -> Option<PathBuf> {
    Emu::Vodka.save_folder()
}

/// Mandy's GTA VI save folder on this PC, or None (LEONIDA_DATA_DIR, else %LOCALAPPDATA%\Leonida\d3d12\data).
pub fn mandy_save_folder() -> Option<PathBuf> {
    Emu::Mandy.save_folder()
}

/// The container folder (…\saves\<user>\<scid>) inside a chosen folder: the folder itself, or its saves
/// folder somewhere below (Victory's or Mandy's data folder, a "saves" folder, an unzipped export...).
pub fn find_save_folder(dir: &Path) -> Option<PathBuf> {
    let has_containers = |d: &Path| {
        std::fs::read_dir(d)
            .map(|rd| rd.flatten().any(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false) && e.file_name().to_string_lossy().contains('~')))
            .unwrap_or(false)
    };
    let tail = |d: &Path| d.join(VICTORY_USER).join(VICTORY_SCID);
    [
        dir.to_path_buf(),
        tail(dir),
        tail(&dir.join("saves")),
        tail(&dir.join(TITLE_ID).join("saves")),
        tail(&dir.join("data").join(TITLE_ID).join("saves")),
    ]
    .into_iter()
    .find(|d| d.is_dir() && has_containers(d))
}

/// The save folders (…\7952987A\saves\<user>\<scid>, with saves in them) of the emulator in this folder, the one saved
/// in last first; more than one list: there are several emulators in it. `dir`: the emulator's folder (or the one around it, where "Extract all" puts it), its data folder,
/// or any folder inside that.
pub fn save_folders_near(dir: &Path) -> Vec<Vec<PathBuf>> {
    // where the emulators keep the data folder in their own folder
    const INSIDE: [&[&str]; 8] =
        [&[], &["data"], &["saves"], &["runner", "data"], &["native", "data"], &["native", "vr-data"], &["game", "data"], &["native", "home", "data"]];
    let in_one = |d: &Path| -> Vec<PathBuf> {
        let mut data: Vec<PathBuf> =
            INSIDE.iter().map(|parts| parts.iter().fold(d.to_path_buf(), |p, s| p.join(s))).filter(|data| last_saved(data).is_some()).collect();
        data.sort_by_cached_key(|d| std::cmp::Reverse(last_saved(d)));
        data.into_iter().map(|d| d.join(TITLE_ID).join("saves").join(VICTORY_USER).join(VICTORY_SCID)).collect()
    };
    // a folder inside the data folder was chosen
    let above = dir.ancestors().find(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case(TITLE_ID))).and_then(Path::parent);
    let mut found = vec![in_one(above.unwrap_or(dir))];
    if found[0].is_empty() && above.is_none() {
        found = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| in_one(&e.path())).collect();
    }
    found.retain(|f| !f.is_empty());
    found
}

/// Victory's GTA VI save folder on this PC, or None (VICTORY_DATA_DIR, VICTORY_HOME\data, then
/// %LOCALAPPDATA%\victory\data, like in Victory itself).
pub fn victory_save_folder() -> Option<PathBuf> {
    Emu::Victory.save_folder()
}

/// One Victory save container: (folder name, version folder, file name -> bytes).
pub type Container = (String, String, BTreeMap<String, Vec<u8>>);

/// The newest complete, self-consistent version of one Victory save container, or None.
/// The game is often running while this runs, so Victory may be writing a save right now: an
/// unfinished newest version is retried for a moment, then the previous complete one is used.
pub fn read_container(folder: &Path, slot: &str) -> Option<(String, BTreeMap<String, Vec<u8>>)> {
    // the website reads a copy, which nothing is writing to
    let tries = if cfg!(target_family = "wasm") { 1 } else { 4 };
    read_container_with(folder, slot, tries, std::time::Duration::from_millis(500))
}

pub fn read_container_with(folder: &Path, slot: &str, tries: usize, wait: std::time::Duration) -> Option<(String, BTreeMap<String, Vec<u8>>)> {
    let name = slot.split('~').next().unwrap_or(slot);
    let mut versions: Vec<(u64, String)> = std::fs::read_dir(folder.join(slot))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let num = n.strip_prefix('v').filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))?.parse().ok()?;
            Some((num, n))
        })
        .collect();
    versions.sort_by(|a, b| b.0.cmp(&a.0));
    for (i, (_, ver)) in versions.iter().enumerate() {
        let attempts = if i == 0 { tries } else { 1 };
        for attempt in 0..attempts {
            let d = folder.join(slot).join(ver);
            let mut files = BTreeMap::new();
            if let Ok(rd) = std::fs::read_dir(&d) {
                for e in rd.flatten() {
                    if e.file_type().map(|t| t.is_file()).unwrap_or(false) {
                        if let Ok(b) = std::fs::read(e.path()) {
                            files.insert(e.file_name().to_string_lossy().to_string(), b);
                        }
                    }
                }
            }
            let good = match (files.get("0"), files.get("1"), files.get("manifest")) {
                (Some(f0), Some(f1), Some(m)) => f0.len() >= 0x170 && *f1 == build_header_file(f0) && *m == build_manifest(name),
                _ => false,
            };
            if good {
                return Some((ver.clone(), files));
            }
            if attempt + 1 < attempts {
                std::thread::sleep(wait);
            }
        }
    }
    None
}

/// Everything in this PC's Victory save that is not a story save, so the import keeps it.
/// Victory replaces the whole saves folder on import (it keeps only the game settings), so the
/// profile ('Player') and any other non-story container are carried over unchanged.
/// Reading them also proves that Victory still uses the slot layout this tool writes.
pub fn read_victory_profile(log: Log) -> Result<Vec<Container>> {
    read_profile(Emu::Victory, log)
}

/// The profile of the emulator the saves go to (see read_victory_profile).
pub fn read_profile(emu: Emu, log: Log) -> Result<Vec<Container>> {
    let who = emu.display();
    let Some(folder) = emu.save_folder() else {
        log(&format!("No {} saves found on this PC: the game makes a new profile after the import.", who));
        return Ok(Vec::new());
    };
    read_profile_in(&folder, emu, log)
}

/// The profile in this save folder (…\saves\<user>\<scid>).
pub fn read_profile_in(folder: &Path, emu: Emu, log: Log) -> Result<Vec<Container>> {
    let who = emu.display();
    let mut slots: Vec<String> = std::fs::read_dir(folder)?
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    slots.sort();
    let (mut keep, mut good, mut bad) = (Vec::new(), 0, Vec::new());
    for slot in slots {
        if !slot.contains('~') {
            continue;
        }
        let name = slot.split('~').next().unwrap().to_string();
        if name.starts_with("SettingsProfileSettings") {
            continue; // Victory keeps the game settings itself
        }
        let got = if slot == slot_folder(&name) { read_container(folder, &slot) } else { None };
        match got {
            None => bad.push(slot),
            Some((ver, files)) => {
                good += 1;
                if !name.starts_with("SARC") {
                    keep.push((slot, ver, files)); // story saves are replaced by the PS5 ones
                }
            }
        }
    }
    if !bad.is_empty() && good == 0 {
        return Err(Error::user(format!(
            "{}'s saves use a layout this tool does not know ({}).\nStopping so nothing gets broken. Please open an issue on GitHub.",
            who,
            bad.join(", ")
        )));
    }
    let lost: Vec<String> = bad.iter().filter(|s| !s.starts_with("SARC")).map(|s| s.split('~').next().unwrap().to_string()).collect();
    if !lost.is_empty() {
        return Err(Error::user(format!(
            "Could not read your {} profile ({}) cleanly.\nIf the game is saving right now, wait a few seconds and try again.\nStopping so your profile isn't lost. If it keeps happening, please open an issue on GitHub.",
            who,
            lost.join(", ")
        )));
    }
    for s in &bad {
        log(&format!("note: your old {} save {} looks damaged; it is replaced by the import anyway.", who, s.split('~').next().unwrap()));
    }
    if keep.is_empty() {
        log(&format!("No {} profile found on this PC: the game makes a new one after the import.", who));
    } else {
        let list: Vec<String> = keep.iter().map(|(s, v, _)| format!("{} ({})", s.split('~').next().unwrap(), v)).collect();
        log(&format!("Keeping your {} profile: {}", who, list.join(", ")));
    }
    Ok(keep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_chosen_in_revives_launcher_is_read() {
        let p = |t: &str| toml_path(t, "game_data_dir");
        assert_eq!(p("frame_rate = 60\ngame_data_dir = 'D:\\My Saves\\revive'\n"), Some(PathBuf::from(r"D:\My Saves\revive")));
        assert_eq!(p("game_data_dir = \"D:\\\\it's\" # moved\r\n"), Some(PathBuf::from(r"D:\it's")));
        assert_eq!(p("game_data_dir_old = 'D:\\x'\n"), None);
        assert_eq!(p("game_data_dir = ''\n"), None);
        assert_eq!(p("[extra_env]\ngame_data_dir = 'D:\\x'\n"), None);
        assert_eq!(p("console = 'auto'\n"), None);
    }

    #[test]
    fn folders_in_json_settings_are_read() {
        let p = |t: &str| json_path(t, &["paths", "dataDir"]);
        assert_eq!(p(r#"{"paths":{"dataDir":"D:\\My Saves\\rdna"}}"#), Some(PathBuf::from(r"D:\My Saves\rdna")));
        assert_eq!(p(r#"{"paths":{"dataDir":" "}}"#), None);
        assert_eq!(p(r#"{"dataDir":"D:\\x"}"#), None);
        assert_eq!(p("not json"), None);
        assert_eq!(json_path(r#"{"savesDir":"E:\\s"}"#, &["savesDir"]), Some(PathBuf::from(r"E:\s")));
    }

    #[test]
    fn kelvaroqs_settings_give_its_data_folder() {
        assert_eq!(kelvaroq_chosen(r#"{"schema_version":2,"data":"D:\\Kelvaroq\\data","profile":null,"profiles":[]}"#), Some(PathBuf::from(r"D:\Kelvaroq\data")));
        let two = r#"{"data":"C:\\k\\data","profile":"PICK","profiles":[{"id":"aaaaaaaaaaaa","folder":"C:\\k\\profiles\\a"},{"id":"bbbbbbbbbbbb","folder":"C:\\k\\profiles\\b"}]}"#;
        assert_eq!(kelvaroq_chosen(&two.replace("PICK", "bbbbbbbbbbbb")), Some(Path::new(r"C:\k\profiles\b").join("data")));
        // a profile that is gone: Kelvaroq goes back to its own folder
        assert_eq!(kelvaroq_chosen(&two.replace("PICK", "cccccccccccc")), Some(PathBuf::from(r"C:\k\data")));
        assert_eq!(kelvaroq_chosen("{}"), None);
        assert_eq!(kelvaroq_chosen("not json"), None);
    }

    #[test]
    fn the_yotikz_folder_saved_in_last_comes_first() {
        let root = std::env::temp_dir().join(format!("gta6save-yotikz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let container = |v: &str| root.join(v).join("data").join(TITLE_ID).join("saves").join(VICTORY_USER).join(VICTORY_SCID).join("SARC0000~f3a9b4e1a0576c96");
        std::fs::create_dir_all(container("yotikz-v2.13-windows-x64")).unwrap();
        std::fs::create_dir_all(root.join("Yotikz-new").join("data")).unwrap();
        std::fs::create_dir_all(root.join("something else").join("data")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::fs::create_dir_all(container("yotikz-v2.12-windows-x64")).unwrap();
        let found = folders_called("yotikz", &[root.clone(), root.clone()]);
        let _ = std::fs::remove_dir_all(&root);
        let names = ["yotikz-v2.12-windows-x64", "yotikz-v2.13-windows-x64", "Yotikz-new"];
        assert_eq!(found, names.map(|n| root.join(n).join("data")));
    }

    #[test]
    fn clancys_folder_saved_in_last_comes_first_and_its_chosen_folder_counts() {
        let root = std::env::temp_dir().join(format!("gta6save-clancy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let container = |d: &Path| d.join(TITLE_ID).join("saves").join(VICTORY_USER).join(VICTORY_SCID).join("SARC0000~f3a9b4e1a0576c96");
        std::fs::create_dir_all(container(&root.join("Clancy-1.9.8").join("data"))).unwrap();
        std::fs::write(root.join("Clancy-1.9.8").join("Clancy Launcher.exe"), b"").unwrap();
        // a folder without Clancy in it, and one that isn't called clancy...
        std::fs::create_dir_all(root.join("clancy notes")).unwrap();
        std::fs::create_dir_all(root.join("other").join("data")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        // the newer copy saves somewhere else, chosen in its launcher
        let chosen = root.join("my saves");
        std::fs::create_dir_all(container(&chosen)).unwrap();
        std::fs::create_dir_all(root.join("Clancy-1.9.9").join("bin")).unwrap();
        std::fs::write(root.join("Clancy-1.9.9").join("bin").join("clancy.exe"), b"").unwrap();
        let ini = format!("; Clancy launcher settings\r\ngame_dir = C:\\game\r\ndata_dir = {}\r\n", chosen.display());
        std::fs::write(root.join("Clancy-1.9.9").join("launcher.ini"), ini).unwrap();
        let found = clancy_folders(&[root.clone()]);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(found, vec![chosen, root.join("Clancy-1.9.8").join("data")]);
        assert_eq!(clancy_chosen("data_dir = \r\n"), None);
        assert_eq!(clancy_chosen("cache_dir = D:\\c"), None);
    }

    #[test]
    fn larp_more_betters_folders_are_found_by_both_names() {
        let root = std::env::temp_dir().join(format!("gta6save-lmb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for n in ["larp-more-better-v0.6.3-universal", "LarpMoreBetter-0.7.0-hotfix2", "Larp"] {
            std::fs::create_dir_all(root.join(n).join("data")).unwrap();
        }
        let mut found = folders_called("larpmorebetter", &[root.clone()]);
        let _ = std::fs::remove_dir_all(&root);
        found.sort();
        let mut want = vec![root.join("LarpMoreBetter-0.7.0-hotfix2").join("data"), root.join("larp-more-better-v0.6.3-universal").join("data")];
        want.sort();
        assert_eq!(found, want);
    }

    #[test]
    fn tequilas_runner_data_folders_are_found() {
        let root = std::env::temp_dir().join(format!("gta6save-tequila-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for n in ["TEQUILA", "TEQUILA-v3.1.1-portable-windows-x64"] {
            std::fs::create_dir_all(root.join(n).join("runner").join("data")).unwrap();
        }
        std::fs::create_dir_all(root.join("tequila-old").join("data")).unwrap(); // no runner folder: not TEQUILA's
        let mut found = folders_called_with("tequila", &[root.clone()], &["runner", "data"]);
        let _ = std::fs::remove_dir_all(&root);
        found.sort();
        let r = |n: &str| root.join(n).join("runner").join("data");
        let mut want = vec![r("TEQUILA"), r("TEQUILA-v3.1.1-portable-windows-x64")];
        want.sort();
        assert_eq!(found, want);
        assert_eq!(Emu::from_key("tequila"), Some(Emu::Tequila));
    }

    #[test]
    fn tequilas_portable_copies_are_found_with_the_chosen_data_folder() {
        let root = std::env::temp_dir().join(format!("gta6save-tequila-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |f: PathBuf, text: &str| {
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, text).unwrap();
        };
        put(root.join("tequila-win64").join("tequila-portable.txt"), "");
        let chosen = root.join("my saves");
        let config = serde_json::json!({ "paths": { "dataDir": chosen } }).to_string();
        put(root.join("Tequila 2").join("launcher-config.json"), &config);
        std::fs::create_dir_all(root.join("tequila-plain").join("data")).unwrap(); // its launcher uses %APPDATA%
        let found = portable_launchers("tequila", &["tequila-portable.txt", "vodka-portable.txt"], &[root.clone()]);
        let _ = std::fs::remove_dir_all(&root);
        let second = if cfg!(unix) { root.join("Tequila 2").join("data") } else { chosen };
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.contains(&root.join("tequila-win64").join("data")) && found.contains(&second), "{found:?}");
    }

    #[test]
    fn vcrrs_folders_are_found_with_the_chosen_data_folder() {
        let root = std::env::temp_dir().join(format!("gta6save-vcrr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |f: PathBuf, text: &str| {
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, text).unwrap();
        };
        put(root.join("VCRR").join("bin").join("vcrr.exe"), "");
        // unzipped with "Extract all": the VCRR folder is one deeper
        let deep = root.join("vcrr-v0.5.1-windows-nvidia-FULL").join("VCRR");
        put(deep.join("vcrr-launcher.exe"), "");
        put(deep.join("options.ini"), "\u{feff}; data_dir = x\r\ngame_dir = C:\\g\r\ndata_dir = \"my saves\"\r\n");
        std::fs::create_dir_all(root.join("vcrr notes").join("data")).unwrap(); // no vcrr in it
        std::fs::create_dir_all(deep.join("my saves").join(TITLE_ID).join("saves").join(VICTORY_USER).join(VICTORY_SCID).join("SARC0000~1")).unwrap();
        let found = vcrr_folders(&[root.clone()]);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(found, vec![deep.join("my saves"), root.join("VCRR").join("data")]);

        let dir = Path::new("v");
        assert_eq!(vcrr_chosen("data_dir = default\n", dir), dir.join("data"));
        assert_eq!(vcrr_chosen("data_dir =\n", dir), dir.join("data"));
        let whole = std::env::temp_dir();
        assert_eq!(vcrr_chosen(&format!("data_dir = a\nDATA_DIR = {}\n", whole.display()), dir), whole);
    }

    #[test]
    fn pengvins_config_gives_its_save_folders() {
        let (home, def) = (Path::new("/home/me"), Path::new("/home/me/.local/share/PengVIn/saves"));
        let p = |t: &str| pengvin_chosen(t, home, def);
        assert_eq!(p(""), [def]);
        assert_eq!(p("game = \"/g\"\n[display]\nsaves = \"/no\"\n"), [def]);
        assert_eq!(p("[paths]\nsaves = \"~/my saves\" # here\n"), [home.join("my saves")]);
        assert_eq!(p("paths.saves = '/main'\n"), [Path::new("/main")]);
        assert_eq!(
            p("[paths]\ncache = \"/c\"\n\n[profile.old.paths]\nsaves = \"/old\"\n[profile.same.paths]\nsaves = \"/old\"\n[profile.new]\npaths.saves = \"/new\"\n"),
            [def, Path::new("/old"), Path::new("/new")]
        );
    }

    /// Issues 47 and 48: a build in a folder of its own on another drive ("E:\gta 6 builds\WingVIn-Download\WingVIn").
    #[cfg(windows)]
    #[test]
    fn main_folders_of_a_drive_are_looked_in() {
        let t = std::env::temp_dir().join(format!("gta6save-drive-{}", std::process::id()));
        let wing = t.join("gta 6 builds").join("WingVIn-Download").join("WingVIn");
        std::fs::create_dir_all(wing.join("saves")).unwrap();
        std::fs::write(wing.join("WingVIn.exe"), "").unwrap();
        let lmb = t.join("emulators").join("LarpMoreBetter").join("data");
        std::fs::create_dir_all(&lmb).unwrap();
        std::fs::create_dir_all(t.join("Windows").join("LarpMoreBetter").join("data")).unwrap();
        let places = drive_places(std::slice::from_ref(&t));
        assert_eq!(places[..2], [t.join("Games"), t.clone()]);
        assert_eq!(places.len(), 4);
        assert_eq!(wingvin_folders(&places), [wing.join("saves")]);
        assert_eq!(folders_called("larpmorebetter", &places), [lmb]);
        let start = std::time::Instant::now();
        for e in Emu::ALL {
            e.data_dirs();
        }
        println!("{} places, every emulator in {:?}", unzip_parents().len(), start.elapsed());
        assert!(pc_drives().iter().any(|d| d.as_path() == Path::new("C:\\")));
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn wingvins_folders_are_found() {
        let t = std::env::temp_dir().join(format!("gta6save-wingvin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let make = |dir: &Path, config: &str| {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("WingVIn.exe"), "").unwrap();
            std::fs::write(dir.join("config.toml"), config).unwrap();
        };
        let save = |data: &Path| {
            std::fs::create_dir_all(data.join(TITLE_ID).join("saves").join(VICTORY_USER).join(VICTORY_SCID).join("SARC0000~1")).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(30));
        };
        std::fs::create_dir_all(t.join("WingVIn-Download").join("saves")).unwrap(); // the git folder: no program in it
        assert!(wingvin_folders(std::slice::from_ref(&t)).is_empty());
        let (one, deep) = (t.join("WingVIn"), t.join("WingVIn-windows-x64").join("WingVIn"));
        make(&one, "");
        make(&deep, "[profile.second.paths]\nsaves = 'profiles/second/saves'\n");
        save(&deep.join("saves"));
        save(&one.join("saves"));
        save(&deep.join("profiles/second/saves"));
        assert_eq!(wingvin_folders(std::slice::from_ref(&t)), [deep.join("profiles/second/saves"), one.join("saves"), deep.join("saves")]);
        let _ = std::fs::remove_dir_all(&t);

        // a whole path in its folder counts, one outside it doesn't
        let inside = one.join("mine");
        assert_eq!(wingvin_chosen(&format!("[paths]\nsaves = '{}'\n", inside.display()), &one), [inside]);
        assert_eq!(wingvin_chosen(&format!("[paths]\nsaves = '{}'\n", t.join("other").display()), &one), [one.join("saves")]);
        assert_eq!(wingvin_chosen("[paths]\nsaves = \"~/mine\"\n", &one), [one.join("mine")]);
        assert!(Emu::WingVin.is_direct() && !Emu::WingVin.writes_blobs() && Emu::WingVin.exes() == ["WingVIn.exe"]);
    }

    #[test]
    fn shadders_folders_are_found_with_the_chosen_data_folder() {
        let t = std::env::temp_dir().join(format!("gta6save-shadder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let make = |dir: &Path| {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("Shadder.exe"), "").unwrap();
        };
        let save = |data: &Path| {
            std::fs::create_dir_all(data.join(TITLE_ID).join("saves").join(VICTORY_USER).join(VICTORY_SCID).join("SARC0000~1")).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(30));
        };
        std::fs::create_dir_all(t.join("SHADDER-main").join("data")).unwrap(); // the source: no program in it
        assert!(shadder_folders(std::slice::from_ref(&t)).is_empty());
        let (old, new) = (t.join("SHADDER-v11.5-Windows"), t.join("SHADDER-v12.0-Windows").join("SHADDER"));
        make(&old);
        make(&new);
        save(&new.join("data"));
        save(&old.join("data"));
        assert_eq!(shadder_folders(std::slice::from_ref(&t)), [old.join("data"), new.join("data")]);

        // the newest version's settings count (11 is newer than 9), and only DataDir in them
        std::fs::write(new.join("shadder-v9.ini"), "DataDir=nine\n").unwrap();
        std::fs::write(new.join("shadder-v11.ini"), "\u{feff}# SHADDER v11\r\nGameExe=C:\\g.exe\r\nDataDir=mine\r\nCacheDir=c\r\n").unwrap();
        assert_eq!(shadder_chosen(&new), new.join("mine"));
        let whole = t.join("elsewhere");
        std::fs::write(new.join("shadder-v12.ini"), format!("DataDir = {}\r\n", whole.display())).unwrap();
        assert_eq!(shadder_chosen(&new), whole);
        std::fs::write(new.join("shadder-v12.ini"), "DataDir=\r\n").unwrap();
        assert_eq!(shadder_chosen(&new), new.join("data"));
        let _ = std::fs::remove_dir_all(&t);
        assert!(Emu::Shadder.is_direct() && Emu::Shadder.writes_blobs() && Emu::Shadder.exes().contains(&"Shadder.exe"));
    }

    #[test]
    fn another_playthrough_or_page_is_noticed() {
        let t = std::env::temp_dir().join(format!("gta6save-playthrough-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let folder = t.join(VICTORY_SCID);
        let all = t.join(format!("{VICTORY_SCID}{PLAYTHROUGHS}"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(all.join(".main-pages")).unwrap();
        assert_eq!(other_playthrough(&folder), None);
        std::fs::write(all.join("active"), "\n").unwrap();
        std::fs::write(all.join(".main-pages").join("active"), "1").unwrap();
        assert_eq!(other_playthrough(&folder), None);
        std::fs::write(all.join(".main-pages").join("active"), "2").unwrap();
        assert_eq!(other_playthrough(&folder).as_deref(), Some("page 2"));
        std::fs::write(all.join("active"), "Second run\n").unwrap();
        assert_eq!(other_playthrough(&folder).as_deref(), Some("the playthrough \"Second run\""));
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn vodka_continued_uses_vodkas_folder_and_is_seen_running() {
        for e in [Emu::Vodka, Emu::VodkaContinued, Emu::LarpCity, Emu::KestrelNext] {
            for exe in ["vodka.exe", "vodka-continued.exe", "vodka-native.exe"] {
                assert!(e.exes().contains(&exe), "{} doesn't check for {exe}", e.display());
            }
        }
        let (a, b) = (vodka_data_dirs(), vodka_continued_data_dirs());
        assert!(a.iter().all(|d| b.contains(d)));
        assert!(Emu::VodkaContinued.is_direct() && !Emu::VodkaContinued.writes_blobs());

        let t = std::env::temp_dir().join(format!("gta6save-vodka-continued-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let make = |n: &str, files: &[(&str, &str)]| {
            let d = t.join(n);
            std::fs::create_dir_all(&d).unwrap();
            files.iter().for_each(|(f, text)| std::fs::write(d.join(f), text).unwrap());
            d
        };
        // a normal copy: its settings are in %APPDATA%, so its folder isn't looked in
        std::fs::create_dir_all(make("vodka-continued-win64", &[]).join("data")).unwrap();
        make("vodka-1.0", &[("vodka-portable.txt", "")]);
        assert!(portable_launchers("vodkacontinued", &["vodka-portable.txt"], std::slice::from_ref(&t)).is_empty());
        let marked = make("Vodka Continued 1.1.2", &[("vodka-portable.txt", "")]);
        assert_eq!(portable_launchers("vodkacontinued", &["vodka-portable.txt"], std::slice::from_ref(&t)), [marked.join("data")]);
        let chosen = make("chosen", &[]);
        let text = serde_json::json!({ "paths": { "dataDir": chosen } }).to_string();
        let set = make("Vodka Continued 1.1.2", &[("launcher-config.json", &text)]);
        assert_eq!(launcher_config_dir(&set), Some(chosen.clone()));
        if cfg!(windows) {
            assert_eq!(portable_launchers("vodkacontinued", &["vodka-portable.txt"], std::slice::from_ref(&t)), [chosen]);
        }
        assert_eq!(launcher_config_dir(&make("empty", &[("launcher-config.json", r#"{"paths":{"dataDir":""}}"#)])), None);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn kestrels_engine_saved_in_last_comes_first() {
        let t = std::env::temp_dir().join(format!("gta6save-kestrel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let home = t.join("Kestrel-Next-v0.40.0-win64");
        let (classic, native, vr) = (home.join("data"), home.join("native").join("data"), home.join("native").join("vr-data"));
        let save = |data: &Path, name: &str| {
            std::fs::create_dir_all(data.join(TITLE_ID).join("saves").join(VICTORY_USER).join(VICTORY_SCID).join(name)).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(30));
        };
        let found = || kestrel_folders(&[t.clone()]);
        assert!(found().is_empty());
        save(&classic, "SARC0000");
        assert_eq!(found(), [classic.clone()]);
        // Native is there but was never started: its saves would begin as Classic's
        std::fs::create_dir_all(&native).unwrap();
        assert_eq!(found(), [classic.clone(), native.clone()]);
        save(&native, "SARC0000");
        assert_eq!(found(), [native.clone(), classic.clone()]);
        save(&vr, "SARC0000");
        save(&classic, "SARC0001");
        assert_eq!(found(), [classic, vr, native]);
        assert!(Emu::KestrelNext.exes().contains(&"Kestrel-Native.exe") && Emu::ClancyLarp.exes().contains(&"clancy-game.exe"));
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn revive_is_found_in_its_new_and_its_old_folder() {
        let t = std::env::temp_dir().join(format!("gta6save-revive-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let homes = || revive_homes(&t, Path::to_path_buf);
        let (new, old) = (t.join("ReVIve"), t.join("VictoryX"));
        // nothing there yet, or only an older build
        assert_eq!(homes(), [old.join("game/data"), old.join("larp/data"), old.join("data")]);
        std::fs::create_dir_all(old.join("game/data")).unwrap();
        assert_eq!(homes(), [old.join("game/data"), old.join("data")]);
        let mine = t.join("mine");
        let toml = format!("game_data_dir = '{}'\n", mine.display());
        std::fs::write(old.join("launcher.toml"), &toml).unwrap();
        assert_eq!(homes(), [mine.clone()]);
        // only its logs or cache there: no new build has kept a save yet
        std::fs::create_dir_all(new.join("logs")).unwrap();
        assert_eq!(homes(), [mine.clone()]);
        // a new build: what the old one used doesn't count any more
        std::fs::create_dir_all(new.join("data")).unwrap();
        assert_eq!(homes(), [new.join("data")]);
        std::fs::write(new.join("launcher.toml"), "theme = 'dark'\n").unwrap();
        assert_eq!(homes(), [new.join("data")]);
        std::fs::write(new.join("launcher.toml"), &toml).unwrap();
        assert_eq!(homes(), [mine]);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn suspect_is_found_under_both_names_and_engines() {
        let t = std::env::temp_dir().join(format!("gta6save-suspect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let homes = || suspect_homes(&t, Path::to_path_buf);
        let put = |p: &Path, text: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let (new, old) = (t.join("Suspect"), t.join("VIctorySuspect"));
        // nothing there yet, then only the folder from before 3.0.0
        assert_eq!(homes(), [new.clone(), old.clone()]);
        std::fs::create_dir_all(old.join("data").join(TITLE_ID)).unwrap();
        assert_eq!(homes(), [old.clone(), new.clone()]);
        // both, and a 3.x launcher uses the new one
        put(&new.join("launcher").join("home.lock"), "");
        assert_eq!(homes(), [new.clone(), old.clone()]);
        // a folder the player chose; one that isn't there now is passed over
        let chosen = t.join("my games");
        put(&new.join("home.txt"), &format!("\u{feff}{}\r\n", chosen.display()));
        assert_eq!(homes(), [new.clone(), old.clone()]);
        std::fs::create_dir_all(&chosen).unwrap();
        assert_eq!(homes(), [chosen, new.clone(), old]);
        // the engine chosen in the launcher comes first
        let (classic, native) = (new.join("data"), new.join("native").join("home").join("data"));
        assert_eq!(suspect_engines(&new), [classic.clone(), native.clone()]);
        put(&new.join("launcher").join("config.json"), r#"{"lang":"en","engine":"native"}"#);
        assert_eq!(suspect_engines(&new), [native.clone(), classic.clone()]);
        put(&new.join("launcher").join("config.json"), r#"{"engine":"classic"}"#);
        assert_eq!(suspect_engines(&new), [classic, native]);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn every_emulator_is_found_by_its_key() {
        for e in Emu::ALL {
            assert_eq!(Emu::from_key(e.key()), Some(e));
        }
        assert_eq!(Emu::from_key("GIMZZY"), Some(Emu::Gimmzy));
        assert_eq!(Emu::from_key("clancy"), Some(Emu::ClancyLarp));
        assert_eq!(Emu::from_key("LMB"), Some(Emu::LarpMoreBetter));
        assert!(Emu::Palmline.writes_blobs() && !Emu::PengVin.writes_blobs());
        assert!(!Emu::Tequila.writes_blobs() && Emu::Tequila.is_direct());
        for e in [Emu::Suspect, Emu::Coroq, Emu::Vcrr] {
            assert!(e.is_direct() && !e.writes_blobs() && !e.exes().is_empty());
        }
        assert!(Emu::ClancyLarp.writes_blobs() && !Emu::Vodka.writes_blobs());
    }
}
