//! The log of the last conversion, kept in a file, and the report people can paste into a GitHub issue.
//!
//! The report holds the app version, the system, the processor type, on Windows the Xbox app and Gaming
//! Services versions, and the log. The Windows user name, the Xbox gamertag, sign-in tokens and email
//! addresses are hidden before it goes on the clipboard.

use std::path::PathBuf;
use std::sync::OnceLock;

/// The "Save problem" form on GitHub (it has a box for the report).
pub const ISSUE_URL: &str = "https://github.com/Noamb15/gta6-save-to-anything/issues/new?template=save_problem.yml";

/// Where the log of the last conversion is kept (next to the app's settings).
pub fn last_log_path() -> PathBuf {
    crate::places::settings_base().join("gta6-ps5-to-victory").join("last-log.txt")
}

/// Writes the log of the conversion that just finished. Any older one is replaced.
pub fn save_last_log(text: &str) -> Option<PathBuf> {
    let p = last_log_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(&p, text).ok().map(|_| p)
}

/// The text of one conversion: when, what, the result and the log (as kept in last-log.txt).
pub fn conversion_text(version: &str, route: &str, steps: &[String], result: &str, log: &str) -> String {
    let mut t = String::new();
    t.push_str(&format!("GTA 6 Save to Anything v{}\n", version));
    t.push_str(&format!("Time: {}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S")));
    if !route.is_empty() {
        t.push_str(&format!("Conversion: {}\n", route));
    }
    for (i, s) in steps.iter().enumerate() {
        if !s.is_empty() {
            t.push_str(&format!("Step {}: {}\n", i + 1, s));
        }
    }
    t.push_str(&format!("Result: {}\n\nLog:\n{}", if result.is_empty() { "(not finished)" } else { result }, log.trim_end()));
    t.push('\n');
    t
}

/// The report for the clipboard: the system and the conversion, with private details hidden.
pub fn report(conversion: &str) -> String {
    let body = format!("{}\n{}", system_info(), conversion.trim_end());
    format!("Report from GTA 6 Save to Anything\n{}\n", scrub(&body))
}

/// The system, looked up once.
pub fn system_info() -> String {
    static INFO: OnceLock<String> = OnceLock::new();
    INFO.get_or_init(look_up_system).clone()
}

/// Starts looking up the system in the background, so "Copy report" doesn't wait for it.
pub fn warm_up() {
    std::thread::spawn(|| {
        let _ = system_info();
    });
}

fn look_up_system() -> String {
    let mut t = String::new();
    t.push_str(&format!("App build: {} {}\n", std::env::consts::OS, std::env::consts::ARCH));
    #[cfg(windows)]
    {
        // the processor itself: an x64 app on an ARM PC still says "x86_64" above
        let arch = std::env::var("PROCESSOR_ARCHITEW6432").or_else(|_| std::env::var("PROCESSOR_ARCHITECTURE")).unwrap_or_default();
        t.push_str(&format!("Processor: {}\n", arch));
        t.push_str(&format!("{}\n", windows::version().unwrap_or_else(|| "Windows: (couldn't look it up)".into())));
        for name in ["Microsoft.GamingApp", "Microsoft.GamingServices"] {
            t.push_str(&format!("{name}: {}\n", windows::package(name).unwrap_or_else(|| "not installed".into())));
        }
    }
    #[cfg(not(windows))]
    {
        let os = std::fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|s| s.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())))
            .unwrap_or_else(|| "unknown".into());
        let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
        t.push_str(&format!("System: {} (kernel {})\n", os, kernel.trim()));
        let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        t.push_str(&format!("Desktop: {} {}\n", desktop, session));
    }
    t
}

/// What Windows itself says, without starting another program.
#[cfg(windows)]
mod windows {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::Storage::Packaging::Appx::GetPackagesByPackageFamily;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// A value of "Windows NT\CurrentVersion", as it is kept there.
    fn read(name: &str, kind: u32) -> Option<Vec<u8>> {
        let (key, name) = (wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), wide(name));
        let mut data = [0u8; 512];
        let mut size = data.len() as u32;
        // Safety: both names end with a zero, and `size` is the size of `data`.
        let e = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), kind, std::ptr::null_mut(), data.as_mut_ptr().cast(), &mut size) };
        (e == ERROR_SUCCESS).then(|| data[..(size as usize).min(data.len())].to_vec())
    }

    fn text(name: &str) -> Option<String> {
        let b = read(name, RRF_RT_REG_SZ)?;
        let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        Some(String::from_utf16_lossy(&w))
    }

    /// "Windows: Windows 11 Pro 10.0.26200.1234"
    pub fn version() -> Option<String> {
        let build = text("CurrentBuildNumber")?;
        let mut name = text("ProductName")?;
        if build.parse::<u32>().is_ok_and(|b| b >= 22000) {
            name = name.replace("Windows 10", "Windows 11"); // Windows 11 still calls itself 10 there
        }
        let update = read("UBR", RRF_RT_REG_DWORD).and_then(|b| Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?)));
        Some(format!("Windows: {name} 10.0.{build}{}", update.map(|u| format!(".{u}")).unwrap_or_default()))
    }

    /// The version and processor type of an installed Microsoft Store app: "2512.1001.5.0 x64".
    pub fn package(name: &str) -> Option<String> {
        let family = wide(&format!("{name}_8wekyb3d8bbwe"));
        let (mut count, mut size) = (0u32, 0u32);
        // Safety: asks only how much room is needed.
        unsafe { GetPackagesByPackageFamily(family.as_ptr(), &mut count, std::ptr::null_mut(), &mut size, std::ptr::null_mut()) };
        if count == 0 || size == 0 {
            return None;
        }
        let mut names = vec![std::ptr::null_mut(); count as usize];
        let mut buffer = vec![0u16; size as usize];
        // Safety: both have the room Windows asked for; the names point into `buffer`.
        let e = unsafe { GetPackagesByPackageFamily(family.as_ptr(), &mut count, names.as_mut_ptr(), &mut size, buffer.as_mut_ptr()) };
        if e != ERROR_SUCCESS {
            return None;
        }
        // <name>_<version>_<processor>_<resources>_<publisher>
        let full = String::from_utf16_lossy(buffer.split(|c| *c == 0).next()?);
        let mut parts = full.split('_').skip(1);
        Some(format!("{} {}", parts.next()?, parts.next()?))
    }
}

/// Hides the user name in folder paths, the Xbox gamertag, sign-in tokens and email addresses.
pub fn scrub(text: &str) -> String {
    let mut t = text.to_string();
    // the gamertag, from the log's "Signed in as <gamertag> (" line, everywhere it shows up
    let tags: Vec<String> = t
        .lines()
        .filter_map(|l| l.split("Signed in as ").nth(1))
        .filter_map(|rest| rest.split(" (").next())
        .map(|g| g.trim().trim_end_matches('.').to_string())
        .filter(|g| !g.is_empty())
        .collect();
    for g in tags {
        t = replace_ci(&t, &g, "[gamertag]");
    }
    // the user name: the last part of the home folder, and the usual variables
    let mut names: Vec<String> = Vec::new();
    if let Some(h) = crate::places::home() {
        if let Some(n) = h.file_name() {
            names.push(n.to_string_lossy().to_string());
        }
    }
    for k in ["USERNAME", "USER", "LOGNAME"] {
        if let Ok(v) = std::env::var(k) {
            names.push(v);
        }
    }
    names.retain(|n| n.chars().count() >= 2);
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    for n in &names {
        for (before, after) in [("\\Users\\", "\\"), ("/Users/", "/"), ("/home/", "/"), ("/users/", "/")] {
            t = replace_ci(&t, &format!("{}{}{}", before, n, after), &format!("{}[user]{}", before, after));
            // at the very end of a line or path
            t = replace_ci_at_end(&t, &format!("{}{}", before, n), &format!("{}[user]", before));
        }
    }
    // any other "\Users\<name>\" too (another account, a Wine prefix)
    t = hide_after(&t, &["\\Users\\", "/Users/", "/home/", "drive_c/users/"]);
    // tokens and email addresses, word by word
    t.split_inclusive(|c: char| c.is_whitespace())
        .map(|w| {
            let word = w.trim_end();
            let space = &w[word.len()..];
            format!("{}{}", hide_word(word), space)
        })
        .collect()
}

fn hide_word(w: &str) -> String {
    let core = w.trim_matches(|c: char| "\"'(),;[]{}<>".contains(c));
    if core.is_empty() {
        return w.to_string();
    }
    let lower = core.to_ascii_lowercase();
    let token_like = lower.starts_with("xbl3.0")
        || lower.starts_with("eyj")
        || lower.starts_with("access_token=")
        || lower.starts_with("refresh_token=")
        || lower.starts_with("token=")
        || lower.starts_with("x=")
        || lower.starts_with("authorization:");
    let long_secret = core.len() >= 60
        && !core.chars().all(|c| c.is_ascii_hexdigit())
        && core.chars().all(|c| c.is_ascii_alphanumeric() || "+/=_-.".contains(c));
    let email = core.contains('@') && core.split('@').nth(1).map(|d| d.contains('.')).unwrap_or(false) && !core.contains('/');
    if token_like || long_secret {
        w.replace(core, "[hidden]")
    } else if email {
        w.replace(core, "[email hidden]")
    } else {
        w.to_string()
    }
}

/// Replaces every match, ignoring upper and lower case.
fn replace_ci(text: &str, find: &str, with: &str) -> String {
    if find.is_empty() {
        return text.to_string();
    }
    let lower = text.to_lowercase();
    let f = find.to_lowercase();
    if lower.len() != text.len() {
        return text.replace(find, with); // case folding changed the length: plain match only
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(p) = lower[i..].find(&f) {
        out.push_str(&text[i..i + p]);
        out.push_str(with);
        i += p + f.len();
    }
    out.push_str(&text[i..]);
    out
}

/// Like replace_ci, but only where the match ends a word (end of text, a space, a quote or a bracket).
fn replace_ci_at_end(text: &str, find: &str, with: &str) -> String {
    let lower = text.to_lowercase();
    let f = find.to_lowercase();
    if lower.len() != text.len() || f.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(p) = lower[i..].find(&f) {
        let end = i + p + f.len();
        let next = text[end..].chars().next();
        let at_end = next.map(|c| c.is_whitespace() || "\"')]},;:.".contains(c)).unwrap_or(true);
        out.push_str(&text[i..i + p]);
        out.push_str(if at_end { with } else { &text[i + p..end] });
        i = end;
    }
    out.push_str(&text[i..]);
    out
}

/// Hides the folder name right after each marker (for example any "\Users\<name>").
fn hide_after(text: &str, markers: &[&str]) -> String {
    let mut t = text.to_string();
    for m in markers {
        let mut out = String::new();
        let mut rest = t.as_str();
        while let Some(p) = rest.find(m) {
            out.push_str(&rest[..p + m.len()]);
            rest = &rest[p + m.len()..];
            let end = rest.find(|c: char| c == '\\' || c == '/' || c.is_whitespace() || "\"')]".contains(c)).unwrap_or(rest.len());
            let name = &rest[..end];
            let keep = name.is_empty() || name.starts_with('[') || ["public", "default", "all users", "steamuser"].contains(&name.to_ascii_lowercase().as_str());
            out.push_str(if keep { name } else { "[user]" });
            rest = &rest[end..];
        }
        out.push_str(rest);
        t = out;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_hides_private_details() {
        let log = "Signed in as Cool Player 7 (the Xbox app's account).\n\
            Backup: C:\\Users\\Someone\\Downloads\\Xbox cloud saves.zip\n\
            Folder /home/someone/.local/share/vodka/data and drive_c/users/someone/AppData\n\
            Header: XBL3.0 x=123;eyJhbGciOiJIUzI1NiJ9.abc\n\
            Mail me at a.b@example.com. Hash 11fe05246b9824da0b520c85979f662e56502a3bbfb755d70fb1ce9d60767be3\n\
            Cool Player 7 owns 10 saves.";
        let r = scrub(log);
        assert!(!r.contains("Cool Player 7"), "{}", r);
        assert!(r.contains("Signed in as [gamertag] ("), "{}", r);
        assert!(!r.contains("Someone") && !r.contains("someone"), "{}", r);
        assert!(r.contains("C:\\Users\\[user]\\Downloads"), "{}", r);
        assert!(r.contains("/home/[user]/.local"), "{}", r);
        assert!(!r.contains("eyJhbGci"), "{}", r);
        assert!(!r.contains("x=123"), "{}", r);
        assert!(!r.contains("a.b@example.com"), "{}", r);
        assert!(r.contains("11fe05246b9824da0b520c85979f662e56502a3bbfb755d70fb1ce9d60767be3"), "hashes stay: {}", r);
        assert!(r.contains("owns 10 saves"), "{}", r);
    }

    #[cfg(windows)]
    #[test]
    fn windows_says_what_it_is() {
        let s = look_up_system();
        println!("{s}");
        assert!(s.contains("\nWindows: Windows 1") && s.contains(" 10.0.") && !s.contains("couldn't"), "{s}");
        assert!(s.contains("\nMicrosoft.GamingApp: ") && s.contains("\nMicrosoft.GamingServices: "), "{s}");
        assert!(windows::package("Microsoft.NoSuchApp").is_none());
    }

    #[test]
    fn report_has_the_parts() {
        let c = conversion_text("9.9.9", "PS5 ➜ VODKA", &["a.zip".into(), String::new()], "Couldn't convert: no saves", "line 1\nline 2\n");
        assert!(c.contains("v9.9.9") && c.contains("Conversion: PS5 ➜ VODKA") && c.contains("Step 1: a.zip"));
        assert!(!c.contains("Step 2"));
        assert!(c.contains("Result: Couldn't convert: no saves") && c.ends_with("line 2\n"));
        let r = report(&c);
        assert!(r.starts_with("Report from GTA 6 Save to Anything") && r.contains("App build:") && r.contains("line 1"));
    }
}

#[cfg(test)]
mod show {
    /// `GTA6SAVE_SHOW_REPORT=<last-log.txt> cargo test --lib show_report -- --ignored --nocapture` prints the report.
    #[test]
    #[ignore]
    fn show_report() {
        let p = std::env::var("GTA6SAVE_SHOW_REPORT").unwrap();
        println!("{}", super::report(&std::fs::read_to_string(p).unwrap()));
    }
}
