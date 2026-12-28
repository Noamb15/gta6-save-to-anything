//! Where things are on this computer: the home folder and the emulators' "AppData" folders.
//!
//! On Windows that is one AppData. On Linux most emulators are Windows programs run by Wine or Proton, and
//! every Wine folder ("prefix") has an AppData of its own, so all the usual prefixes are looked in.

use std::path::{Path, PathBuf};

/// A set (non-empty) environment variable as a path.
pub fn env_dir(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The person's own folder.
pub fn home() -> Option<PathBuf> {
    env_dir(if cfg!(unix) { "HOME" } else { "USERPROFILE" })
}

/// Linux: where programs keep their data ($XDG_DATA_HOME, usually ~/.local/share).
pub fn data_home() -> Option<PathBuf> {
    env_dir("XDG_DATA_HOME").filter(|p| p.is_absolute()).or_else(|| home().map(|h| h.join(".local").join("share")))
}

/// The folder for this app's own settings.
pub fn settings_base() -> PathBuf {
    let found = if cfg!(unix) {
        env_dir("XDG_CONFIG_HOME").filter(|p| p.is_absolute()).or_else(|| home().map(|h| h.join(".config")))
    } else {
        env_dir("LOCALAPPDATA")
    };
    found.unwrap_or_else(|| PathBuf::from("."))
}

/// "Downloads", "Documents" or "Pictures" of this person. Linux desktops can give them another name (user-dirs.dirs).
pub fn user_folder(name: &str) -> Option<PathBuf> {
    let h = home()?;
    if cfg!(unix) {
        let config = env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| h.join(".config"));
        let key = match name {
            "Downloads" => "XDG_DOWNLOAD_DIR",
            "Pictures" => "XDG_PICTURES_DIR",
            _ => "XDG_DOCUMENTS_DIR",
        };
        if let Some(d) = std::fs::read_to_string(config.join("user-dirs.dirs")).ok().and_then(|t| user_dir(&t, key, &h)) {
            return Some(d);
        }
    }
    Some(h.join(name))
}

/// One line of user-dirs.dirs: XDG_DOWNLOAD_DIR="$HOME/Downloads".
fn user_dir(text: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let v = text.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))?.trim().trim_matches('"');
    let p = match v.strip_prefix("$HOME/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(v),
    };
    (!v.is_empty() && v != "$HOME/" && v != "$HOME").then_some(p)
}

/// One AppData: %LOCALAPPDATA% and %APPDATA%, and on Linux the Wine drive C: it is on.
#[derive(Clone, Debug, PartialEq)]
pub struct AppData {
    pub local: Option<PathBuf>,
    pub roaming: Option<PathBuf>,
    pub drive_c: Option<PathBuf>,
}

impl AppData {
    /// A path written down by a Windows program, as a path this computer can open.
    pub fn real(&self, p: &Path) -> PathBuf {
        let Some(c) = &self.drive_c else { return p.to_path_buf() };
        let s = p.to_string_lossy().replace('\\', "/");
        let (Some(drive), Some(rest)) = (s.chars().next().filter(|d| d.is_ascii_alphabetic()), s.get(1..).and_then(|r| r.strip_prefix(":/"))) else {
            return p.to_path_buf();
        };
        match drive.to_ascii_lowercase() {
            'c' => c.join(rest),
            'z' => Path::new("/").join(rest),
            d => c.with_file_name("dosdevices").join(format!("{}:", d)).join(rest),
        }
    }
}

/// Every AppData to look in.
pub fn app_data() -> Vec<AppData> {
    if !cfg!(unix) {
        return vec![AppData { local: env_dir("LOCALAPPDATA"), roaming: env_dir("APPDATA"), drive_c: None }];
    }
    let (Some(h), Some(d)) = (home(), data_home()) else { return Vec::new() };
    wine_app_data(&wine_drives(&h, &d, env_dir("WINEPREFIX")))
}

fn folders_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// The drive C: of every Wine prefix in the usual places: a set WINEPREFIX, the emulators' own Linux scripts,
/// plain Wine, umu, Steam, Lutris, Heroic and Bottles.
pub fn wine_drives(home: &Path, data: &Path, set: Option<PathBuf>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = set.into_iter().collect();
    for p in ["vodka/proton", "vodka/wine", "larp/pfx", "palmline/pfx", "vcrr/pfx", "victory-proton/prefix"] {
        roots.push(data.join(p));
    }
    roots.extend(folders_in(&data.join("victory-proton/prefixes")));
    roots.push(home.join(".wine"));
    let flatpak = home.join(".var/app");
    for d in [
        data.join("wineprefixes"),
        home.join("Games"),
        home.join("Games/umu"),
        home.join("Games/Heroic/Prefixes"),
        home.join("Games/Heroic/Prefixes/default"),
        data.join("bottles/bottles"),
        flatpak.join("com.usebottles.bottles/data/bottles/bottles"),
        data.join("Steam/steamapps/compatdata"),
        home.join(".steam/steam/steamapps/compatdata"),
        flatpak.join("com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata"),
        flatpak.join("com.valvesoftware.Steam/data/Steam/steamapps/compatdata"),
    ] {
        roots.extend(folders_in(&d));
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for r in roots {
        // Proton keeps the prefix one folder deeper, in "pfx"
        for c in [r.join("drive_c"), r.join("pfx").join("drive_c")] {
            if c.is_dir() && !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

/// The AppData of every user on these Wine drives.
pub fn wine_app_data(drives: &[PathBuf]) -> Vec<AppData> {
    let mut out = Vec::new();
    for c in drives {
        for u in folders_in(&c.join("users")) {
            let a = u.join("AppData");
            if a.is_dir() {
                out.push(AppData { local: Some(a.join("Local")), roaming: Some(a.join("Roaming")), drive_c: Some(c.clone()) });
            }
        }
    }
    out
}

/// True when one of the programs listed in `proc` (/proc) is this Windows program, run by Wine or Proton, or
/// its native Linux build (the same name without ".exe").
pub fn runs_in(proc: &Path, exe: &str) -> bool {
    let exe = exe.to_lowercase();
    let bare = exe.strip_suffix(".exe").unwrap_or(&exe).to_string();
    let base = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or(s).to_lowercase();
    let Ok(rd) = std::fs::read_dir(proc) else { return false };
    rd.flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).any(|e| {
        let read = |f: &str| std::fs::read(e.path().join(f)).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
        // the kernel keeps 15 letters of a program's name
        let comm = read("comm").trim().to_lowercase();
        if !comm.is_empty() && comm == exe.chars().take(15).collect::<String>() {
            return true;
        }
        let args = read("cmdline");
        args.split('\0').enumerate().any(|(i, a)| base(a) == exe || (i == 0 && base(a) == bare))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gta6save-places-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn wine_folders_are_found() {
        let h = temp("wine");
        let data = h.join(".local/share");
        for p in [".wine/drive_c/users/me", ".local/share/vodka/proton/pfx/drive_c/users/steamuser", "Games/mandy/drive_c/users/me"] {
            std::fs::create_dir_all(h.join(p).join("AppData/Local")).unwrap();
        }
        std::fs::create_dir_all(h.join(".wine/drive_c/users/Public")).unwrap();
        let drives = wine_drives(&h, &data, None);
        assert_eq!(drives, [data.join("vodka/proton/pfx/drive_c"), h.join(".wine/drive_c"), h.join("Games/mandy/drive_c")].map(|p| p.components().collect::<PathBuf>()));
        let a = wine_app_data(&drives);
        assert_eq!(a.len(), 3); // not Public
        let c = a[1].drive_c.clone().unwrap();
        assert_eq!(a[1].real(Path::new("C:\\Games\\Leila")), c.join("Games/Leila"));
        assert_eq!(a[1].real(Path::new("Z:\\mnt\\x")), Path::new("/").join("mnt/x"));
        #[cfg(unix)] // "d:" isn't a folder name on Windows
        assert_eq!(a[1].real(Path::new("D:\\x")), h.join(".wine/dosdevices/d:/x"));
        assert_eq!(a[1].real(Path::new("/home/me")), Path::new("/home/me"));
        std::fs::remove_dir_all(h).unwrap();
    }

    #[test]
    fn running_programs_are_seen() {
        let p = temp("proc");
        let add = |pid: &str, comm: &str, cmd: &str| {
            std::fs::create_dir_all(p.join(pid)).unwrap();
            std::fs::write(p.join(pid).join("comm"), comm).unwrap();
            std::fs::write(p.join(pid).join("cmdline"), cmd).unwrap();
        };
        add("10", "bash\n", "bash\0/home/me/vodka.sh\0");
        add("11", "vodka-launcher\n", "./vodka-launcher\0");
        add("self", "larp.exe\n", "larp.exe\0");
        assert!(!runs_in(&p, "vodka.exe") && !runs_in(&p, "larp.exe"));
        add("12", "wine64-preload\n", "Z:\\home\\me\\vodka\\vodka.exe\0--play\0");
        add("13", "ReVictory-RDNA3\n", "");
        add("14", "victory\n", "/home/me/bin/victory\0");
        for e in ["vodka.exe", "ReVictory-RDNA3.exe", "victory.exe"] {
            assert!(runs_in(&p, e), "{e}");
        }
        assert!(!runs_in(&p, "leila.exe"));
        std::fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn renamed_folders_are_followed() {
        let h = Path::new("/home/me");
        let t = "# made by xdg\nXDG_DOWNLOAD_DIR=\"$HOME/Telechargements\"\nXDG_DOCUMENTS_DIR=\"/data/docs\"\nXDG_X_DIR=\"$HOME/\"\n";
        assert_eq!(user_dir(t, "XDG_DOWNLOAD_DIR", h), Some(h.join("Telechargements")));
        assert_eq!(user_dir(t, "XDG_DOCUMENTS_DIR", h), Some(PathBuf::from("/data/docs")));
        assert_eq!(user_dir(t, "XDG_X_DIR", h), None);
    }
}
