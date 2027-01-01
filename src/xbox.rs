//! Xbox Series X|S: GTA VI's cloud saves, read and written through the Xbox app's sign-in on this PC.
//!
//! An Xbox keeps each story save in the cloud (Connected Storage) as a container per slot ("SARC0000" ...)
//! holding two blobs: "Save Game Data" (the ASAV save, version 2, the same bytes the PC emulators keep in their
//! file "0") and "Save Game Header" (the 296 bytes in their file "1"). The console syncs that cloud copy, so:
//!   - from the Xbox: every container is downloaded (and kept in a backup zip), and the story saves go on
//!     like any emulator's saves;
//!   - to the Xbox: under the cloud's lock, after a fresh backup, each save replaces the blobs of the same
//!     slot's container (new blobs, then the container is pointed at them with If-Match on its version),
//!     and is read back and compared. Only slots the Xbox already has are written.
//!
//! The requests are signed by the Xbox app's own sign-in, in a small PowerShell helper (xbox_broker.ps1) that
//! runs inside the Xbox app's package; no password or token reaches this program. The service addresses and
//! fields are Xbox Live's Connected Storage ("titlestorage") REST service, as documented by the community
//! (Save Garage's Xbox cloud support by LotteWS, the Xbox app on Windows). Microsoft doesn't offer this to
//! other apps, so it may stop working.
//!
//! There is a second, riskier sign-in, with a code instead of the Xbox app (xbox_code.rs).
//!
//! With GTA6SAVE_FAKE_XBOX_CLOUD set to a folder, a local stand-in for the service (xbox_fake.rs) answers
//! instead: the tests use it.

use crate::asav;
use crate::files::{self, free_name};
use crate::ps5_to_victory::Outcome;
use crate::victory::{build_header_file, build_manifest, slot_folder, VICTORY_SCID, VICTORY_USER};
use crate::{Error, Log, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// GTA VI's service configuration (its title ID 0x7952987A at the end).
pub const SCID: &str = VICTORY_SCID;
/// GTA VI's package family name (Microsoft Store catalog, product 9NL3WWNZLZZN).
pub const PFN: &str = "RockstarGamesInc.28872443D20A7_k2ss7vbb13xte";
pub const STORAGE: &str = "https://titlestorage.xboxlive.com/connectedstorage";
pub const BLOB_HOST_SUFFIX: &str = ".blob.core.windows.net";
const CONTRACT: &str = "107";
pub const DATA: &str = "Save Game Data";
pub const HEADER: &str = "Save Game Header";
pub const XBOX_APP: &str = "Microsoft.GamingApp_8wekyb3d8bbwe";
pub const FAKE_ENV: &str = "GTA6SAVE_FAKE_XBOX_CLOUD";
const BLOCK: usize = 4 * 1024 * 1024;
pub const NEXT_STEPS: &str = "Next: on your Xbox, start GTA VI (it gets the cloud saves first) and load your save.\nYour Xbox's old cloud saves were backed up first (the zip named above).";
const LOCK_FILE: &str = "xbox-cloud-lock.json";

// ---------------------------------------------------------------------------------------------------------
// small helpers

/// Base64 (standard alphabet, padded).
pub fn b64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(A[(n >> 18) as usize & 63] as char);
        s.push(A[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { A[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { A[n as usize & 63] as char } else { '=' });
    }
    s
}

/// Base64 back to bytes (whitespace ignored), or None.
pub fn unb64(text: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let body: Vec<u8> = clean.iter().copied().take_while(|c| *c != b'=').collect();
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for c in body.chunks(4) {
        if c.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (i, b) in c.iter().enumerate() {
            n |= val(*b)? << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if c.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if c.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

/// Percent-encodes everything but letters, digits, "-._~" and `safe`.
pub fn quote(text: &str, safe: &str) -> String {
    let mut s = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) || safe.as_bytes().contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{:02X}", b));
        }
    }
    s
}

/// Random bytes (from the standard library's randomly keyed hasher: unpredictable, never repeating here).
pub fn random_bytes(n: usize) -> Vec<u8> {
    use std::hash::{BuildHasher, Hasher};
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mut out = Vec::with_capacity(n + 8);
    let mut i = 0u64;
    while out.len() < n {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(now);
        h.write_u64(i);
        h.write_u32(std::process::id());
        out.extend_from_slice(&h.finish().to_le_bytes());
        i += 1;
    }
    out.truncate(n);
    out
}

/// A new random (version 4) UUID, upper case.
pub fn new_uuid() -> String {
    let mut b = random_bytes(16);
    b[6] = (b[6] & 0x0F) | 0x40;
    b[8] = (b[8] & 0x3F) | 0x80;
    let h: String = b.iter().map(|x| format!("{:02X}", x)).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// An atom reference without its ",binary" ending, lower case (the service writes them either way).
pub fn atom_id(r: &str) -> String {
    r.split(',').next().unwrap_or(r).trim().to_ascii_lowercase()
}

fn is_uuid(s: &str) -> bool {
    let p: Vec<&str> = s.split('-').collect();
    p.len() == 5 && [8, 4, 4, 4, 12].iter().zip(&p).all(|(n, x)| x.len() == *n && x.bytes().all(|c| c.is_ascii_hexdigit()))
}

/// The text Xbox Live sent back, short, for an error message.
fn reply_text(r: &Resp) -> String {
    let t = String::from_utf8_lossy(&r.body).replace(['\r', '\n'], " ");
    let t: String = t.chars().take(200).collect();
    let xerr = r.headers.get("x-err").map(|x| format!(", Xbox error {}", x)).unwrap_or_default();
    format!("HTTP {}{}{}", r.status, xerr, if t.trim().is_empty() { String::new() } else { format!(": {}", t.trim()) })
}

// ---------------------------------------------------------------------------------------------------------
// the connection

/// One request to Xbox Live (signed by the Xbox app's sign-in) or to an upload address (not signed).
pub struct Req {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub sign: bool,
    /// get a new sign-in token (after a 401)
    pub refresh: bool,
    /// use a new connection (after one failed)
    pub fresh: bool,
}

pub struct Resp {
    pub status: u16,
    /// lower-case names
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

/// What an "in use" answer says, for the log people put in public reports: numbers and field names only, because its
/// text could name one of their devices.
fn in_use_reply(r: &Resp) -> String {
    let mut out = format!("HTTP {}", r.status);
    let number = |s: &str| s.len() <= 12 && !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric());
    for (h, name) in [("x-err", "Xbox error"), ("retry-after", "try again after")] {
        if let Some(v) = r.headers.get(h).map(|v| v.trim()).filter(|v| number(v)) {
            out += &format!(", {} {}", name, v);
        }
    }
    if let Ok(Value::Object(m)) = serde_json::from_slice::<Value>(&r.body) {
        if let Some(c) = m.get("code").and_then(|c| c.as_i64()) {
            out += &format!(", code {}", c);
        }
        let names: Vec<&str> = m.keys().map(|k| k.as_str()).filter(|k| k.len() <= 40 && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).take(12).collect();
        if !names.is_empty() {
            out += &format!(", fields: {}", names.join(" "));
        }
    }
    out
}

/// Something that sends requests for one signed-in Xbox account.
pub trait Transport {
    /// The answer, or Err when none came (a network problem, or the helper stopped).
    fn send(&mut self, r: &Req) -> std::result::Result<Resp, String>;
    fn xuid(&self) -> &str;
    fn gamertag(&self) -> &str;
}

/// True when the Xbox app is installed for this Windows user (or the test stand-in is set).
pub fn app_installed() -> bool {
    if std::env::var_os(FAKE_ENV).is_some() {
        return std::env::var_os("GTA6SAVE_FAKE_NO_APP").is_none();
    }
    std::env::var_os("LOCALAPPDATA").map(|l| Path::new(&l).join("Packages").join(XBOX_APP).is_dir()).unwrap_or(false)
}

/// How to sign in to the Xbox account.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignIn {
    /// through the Xbox app on this PC (Windows): the recommended way
    App,
    /// with a code at microsoft.com/link (xbox_code.rs): riskier
    Code,
}

/// Starts the sign-in through the Xbox app. Only the app sets it (`allow_app_way`): it needs PowerShell, and the
/// console program (gta6save) is built without that, so it signs in with a code.
static APP_WAY: std::sync::OnceLock<fn(Log) -> Result<Box<dyn Transport>>> = std::sync::OnceLock::new();

/// Lets this program sign in through the Xbox app (Windows).
pub fn allow_app_way() {
    #[cfg(windows)]
    let _ = APP_WAY.set(|log| Ok(Box::new(broker::Broker::start(log)?)));
}

impl SignIn {
    /// The recommended way in this program, on this system.
    pub fn usual() -> SignIn {
        if APP_WAY.get().is_some() { SignIn::App } else { SignIn::Code }
    }
    /// Whose account it is, for messages.
    fn whose(self) -> &'static str {
        match self {
            SignIn::App => "the Xbox app's account",
            SignIn::Code => "signed in with a code",
        }
    }
    /// How to check it is the right account.
    fn check(self) -> &'static str {
        match self {
            SignIn::App => "Check the Xbox app on this PC.",
            SignIn::Code => "If not, convert again and sign in with the other one.",
        }
    }
}

/// This program started with it, inside the Xbox app's package, starts the sign-in helper there and ends.
pub const HELPER_ARG: &str = "--xbox-helper";

/// Does that when `args` ask for it: the exit code.
pub fn helper(args: &[String]) -> Option<i32> {
    if args.first().map(String::as_str) != Some(HELPER_ARG) {
        return None;
    }
    #[cfg(windows)]
    {
        Some(broker::helper(&args[1..]))
    }
    #[cfg(not(windows))]
    {
        Some(2)
    }
}

/// Signs in to the account.
pub fn connect(how: SignIn, log: Log) -> Result<Box<dyn Transport>> {
    if let Some(dir) = std::env::var_os(FAKE_ENV) {
        log("(test mode: a local stand-in for the Xbox cloud answers)");
        if how == SignIn::Code {
            crate::xbox_code::fake_wait(log)?;
        }
        return Ok(Box::new(crate::xbox_fake::FakeCloud::open(Path::new(&dir))?));
    }
    if how == SignIn::Code {
        return Ok(Box::new(crate::xbox_code::CodeSignIn::start(log)?));
    }
    match APP_WAY.get() {
        Some(start) => start(log),
        None => Err(Error::user("Signing in through the Xbox app only works in the GTA 6 Save to Anything app on Windows: sign in with a code instead.")),
    }
}

#[cfg(windows)]
mod broker {
    use super::{Req, Resp, Transport};
    use crate::{Error, Log, Result};
    use serde_json::{json, Value};
    use std::io::{BufRead, BufReader, Write};
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;

    const SCRIPT: &str = include_str!("xbox_broker.ps1");
    const SCRIPT_NAME: &str = "xbox-helper.ps1";
    const PIPE: &str = "GTA6SaveToAnything-";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub struct Broker {
        reader: BufReader<std::fs::File>,
        writer: std::fs::File,
        xuid: String,
        gamertag: String,
        dir: PathBuf,
    }

    fn powershell() -> PathBuf {
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        root.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe")
    }

    /// On a PC with an ARM processor: the kind of processor the Xbox app was built for (an IMAGE_FILE_MACHINE value).
    /// This program is x64, and so is what it starts there, but Windows can't load an ARM Xbox app's sign-in into an
    /// x64 PowerShell (BadImageFormatException, issue 54). None on other PCs, and outside the Xbox app's package.
    fn other_machine() -> Option<u16> {
        use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
        use windows_sys::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_ARM64;
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
        let (mut ours, mut pc) = (0u16, 0u16);
        // SAFETY: both point to a u16 of this function.
        if unsafe { IsWow64Process2(GetCurrentProcess(), &mut ours, &mut pc) } == 0 || pc != IMAGE_FILE_MACHINE_ARM64 {
            return None;
        }
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        // SAFETY: `len` is the length of `name`.
        if unsafe { GetCurrentPackageFullName(&mut len, name.as_mut_ptr()) } != 0 {
            return None;
        }
        package_machine(&String::from_utf16_lossy(&name[..(len as usize).saturating_sub(1).min(name.len())]))
    }

    /// The processor in a package's full name: "Microsoft.GamingApp_2701.1001.48.0_arm64__8wekyb3d8bbwe".
    pub(super) fn package_machine(full_name: &str) -> Option<u16> {
        use windows_sys::Win32::System::SystemInformation::{IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64};
        match full_name.split('_').nth(2)?.to_lowercase().as_str() {
            "arm64" => Some(IMAGE_FILE_MACHINE_ARM64),
            "x64" => Some(IMAGE_FILE_MACHINE_AMD64),
            _ => None,
        }
    }

    /// PowerShell's command line for the helper script. (Neither path has a quote in it: `start` refuses those.)
    pub(super) fn helper_line(script: &str, pipe: &str) -> String {
        format!("\"{}\" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File \"{script}\" -PipeName {pipe}", powershell().display())
    }

    /// Starts a command line as a program for this processor, without a window. False when Windows refuses.
    pub(super) fn start_as(machine: u16, line: &str) -> bool {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            CreateProcessW, DeleteProcThreadAttributeList, InitializeProcThreadAttributeList, UpdateProcThreadAttribute, EXTENDED_STARTUPINFO_PRESENT,
            PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_MACHINE_TYPE, STARTUPINFOEXW,
        };
        let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
        let mut size = 0usize;
        // SAFETY: the first call only gives the size; the list has that size (in usize, for its alignment) and lives,
        // like `machine`, until after CreateProcessW; the structs are all zeros, which is valid for both.
        unsafe {
            InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut size);
            let mut list = vec![0usize; size.div_ceil(size_of::<usize>()).max(1)];
            let attributes = list.as_mut_ptr().cast();
            if InitializeProcThreadAttributeList(attributes, 1, 0, &mut size) == 0 {
                return false;
            }
            let mut info: STARTUPINFOEXW = std::mem::zeroed();
            info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
            info.lpAttributeList = attributes;
            let mut process: PROCESS_INFORMATION = std::mem::zeroed();
            let set = UpdateProcThreadAttribute(
                attributes,
                0,
                PROC_THREAD_ATTRIBUTE_MACHINE_TYPE as usize,
                (&raw const machine).cast(),
                size_of::<u16>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            let started = set != 0
                && CreateProcessW(
                    std::ptr::null(),
                    line.as_mut_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    0,
                    CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT,
                    std::ptr::null(),
                    std::ptr::null(),
                    &info.StartupInfo,
                    &mut process,
                ) != 0;
            DeleteProcThreadAttributeList(attributes);
            if started {
                CloseHandle(process.hThread);
                CloseHandle(process.hProcess);
            }
            started
        }
    }

    /// Starts the helper script without a window; this program does it when it was started inside the Xbox app's
    /// package with `HELPER_ARG`. PowerShell started there directly gets a window: with Windows Terminal as the
    /// default terminal, "-WindowStyle Hidden" leaves an empty one open for as long as the helper runs.
    pub fn helper(args: &[String]) -> i32 {
        let [script, pipe] = args else { return 2 };
        let ours = pipe.strip_prefix(PIPE).is_some_and(|id| id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()));
        if !ours || !std::path::Path::new(script).ends_with(SCRIPT_NAME) {
            return 2;
        }
        if let Some(machine) = other_machine() {
            let line = helper_line(script, pipe);
            if start_as(machine, &line) {
                return 0;
            }
        }
        let started = std::process::Command::new(powershell())
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", script, "-PipeName", pipe])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        started.is_err() as i32
    }

    impl Broker {
        pub fn start(log: Log) -> Result<Broker> {
            if !super::app_installed() {
                return Err(Error::user(
                    "The Xbox app isn't installed on this PC.\nInstall it from the Microsoft Store, sign in with the account you play GTA VI on,\nthen press Convert again.",
                ));
            }
            log("Signing in with the Xbox app on this PC...");
            let id: String = super::random_bytes(16).iter().map(|b| format!("{:02x}", b)).collect();
            let pipe = format!("{PIPE}{id}");
            let dir = std::env::temp_dir().join(format!("gta6save-xbox-{}", &id[..12]));
            std::fs::create_dir_all(&dir)?;
            let script = dir.join(SCRIPT_NAME);
            std::fs::write(&script, SCRIPT)?;
            let ps = powershell();
            let me = std::env::current_exe()?;
            let (s, p) = (script.to_string_lossy().to_string(), me.to_string_lossy().replace('\'', "''"));
            if s.contains(['\'', '"']) {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(Error::user("The temp folder's path has a quote in it, which the Xbox sign-in can't use. Set TEMP to a plain folder."));
            }
            let args = format!("{} \"{}\" {}", super::HELPER_ARG, s, pipe);
            let cmd = format!(
                "Invoke-CommandInDesktopPackage -PackageFamilyName '{}' -AppId 'Microsoft.Xbox.App' -Command '{}' -Args '{}' -PreventBreakaway -ErrorAction Stop",
                super::XBOX_APP,
                p,
                args
            );
            let out = std::process::Command::new(&ps)
                .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &cmd])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            match out {
                Ok(o) if o.status.success() => {}
                Ok(o) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    let err = String::from_utf8_lossy(&o.stderr);
                    let first: String = err.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(200).collect();
                    return Err(Error::user(format!(
                        "Couldn't start the Xbox sign-in inside the Xbox app ({}).\nUpdate the Xbox app and Gaming Services in the Microsoft Store, then try again.",
                        first.trim()
                    )));
                }
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(Error::user(format!("Couldn't start Windows PowerShell for the Xbox sign-in ({}).", e)));
                }
            }
            let path = format!(r"\\.\pipe\{}", pipe);
            let started = std::time::Instant::now();
            let file = loop {
                match std::fs::OpenOptions::new().read(true).write(true).open(&path) {
                    Ok(f) => break f,
                    Err(_) if started.elapsed() < std::time::Duration::from_secs(45) => std::thread::sleep(std::time::Duration::from_millis(250)),
                    Err(_) => {
                        let _ = std::fs::remove_dir_all(&dir);
                        return Err(Error::user(
                            "The Xbox sign-in didn't start (no answer after 45 seconds).\nIf your PC blocks PowerShell scripts (a work or school PC), this can't work there.\nOtherwise update the Xbox app and try again.",
                        ));
                    }
                }
            };
            let writer = file.try_clone()?;
            let mut b = Broker { reader: BufReader::new(file), writer, xuid: String::new(), gamertag: String::new(), dir };
            let hello = b.read_line().map_err(|e| Error::user(format!("The Xbox sign-in stopped ({}).", e)))?;
            if hello.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                let reason = hello.get("reason").and_then(|v| v.as_str()).unwrap_or("");
                let detail = hello.get("detail").and_then(|v| v.as_str()).unwrap_or("").to_string();
                return Err(Error::user(match reason {
                    "not_signed_in" if detail.contains("0x89245106") || detail.contains("not signed in") => {
                        "The Xbox app on this PC isn't signed in.\nOpen the Xbox app, sign in with the account you play GTA VI on (top left), then press Convert again.".to_string()
                    }
                    "not_signed_in" => format!(
                        "The Xbox app's sign-in didn't work ({}).\nOpen the Xbox app, check you're signed in with the account you play GTA VI on, then try again.",
                        detail
                    ),
                    "xbox_live" => format!("Xbox Live didn't accept the Xbox app's sign-in ({}).\nOpen the Xbox app, check it's signed in and online, then try again.", detail),
                    _ => format!("The Xbox app's sign-in couldn't be loaded ({}).\nUpdate the Xbox app and Gaming Services in the Microsoft Store, then try again.", detail),
                }));
            }
            b.xuid = hello.get("xuid").and_then(|v| v.as_str()).unwrap_or("").to_string();
            b.gamertag = hello.get("gamertag").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if b.xuid.is_empty() || !b.xuid.bytes().all(|c| c.is_ascii_digit()) {
                return Err(Error::other("The Xbox sign-in gave no account."));
            }
            Ok(b)
        }

        fn read_line(&mut self) -> std::result::Result<Value, String> {
            let mut line = String::new();
            match self.reader.read_line(&mut line) {
                Ok(0) => Err("the helper closed".into()),
                Ok(_) => serde_json::from_str(line.trim()).map_err(|e| format!("bad answer: {}", e)),
                Err(e) => Err(e.to_string()),
            }
        }
    }

    impl Transport for Broker {
        fn send(&mut self, r: &Req) -> std::result::Result<Resp, String> {
            let mut headers = serde_json::Map::new();
            for (k, v) in &r.headers {
                headers.insert(k.clone(), Value::String(v.clone()));
            }
            let q = json!({"method": r.method, "url": r.url, "headers": headers, "body": super::b64(&r.body),
                           "sign": r.sign, "refresh": r.refresh, "fresh": r.fresh});
            let mut line = q.to_string();
            line.push('\n');
            self.writer.write_all(line.as_bytes()).map_err(|e| format!("the helper stopped ({})", e))?;
            self.writer.flush().map_err(|e| e.to_string())?;
            let a = self.read_line()?;
            if let Some(e) = a.get("error").and_then(|v| v.as_str()) {
                return Err(e.to_string());
            }
            let status = a.get("status").and_then(|v| v.as_u64()).ok_or("an answer without a status")? as u16;
            let mut hs = BTreeMap::new();
            if let Some(h) = a.get("headers").and_then(|v| v.as_object()) {
                for (k, v) in h {
                    hs.insert(k.to_ascii_lowercase(), v.as_str().unwrap_or("").to_string());
                }
            }
            let body = super::unb64(a.get("body").and_then(|v| v.as_str()).unwrap_or("")).ok_or("an answer that isn't base64")?;
            Ok(Resp { status, headers: hs, body })
        }
        fn xuid(&self) -> &str {
            &self.xuid
        }
        fn gamertag(&self) -> &str {
            &self.gamertag
        }
    }

    use std::collections::BTreeMap;

    impl Drop for Broker {
        fn drop(&mut self) {
            let _ = self.writer.write_all(b"{\"close\":true}\n");
            let _ = self.writer.flush();
            let mut line = String::new();
            let _ = self.reader.read_line(&mut line);
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// the cloud save service

/// GTA VI's cloud saves of the signed-in account.
pub struct Cloud {
    t: Box<dyn Transport>,
    root: String,
    lock: Option<String>,
}

/// One container in the cloud: its list entry, its manifest (name -> atom) and version, and its blobs.
pub struct CloudFile {
    pub file_name: String,
    pub display_name: String,
    pub entry: Value,
    pub manifest: Value,
    pub etag: String,
    /// (blob name, atom reference, bytes)
    pub atoms: Vec<(String, String, Vec<u8>)>,
}

impl CloudFile {
    fn blob(&self, name: &str) -> Option<&Vec<u8>> {
        self.atoms.iter().find(|a| a.0 == name).map(|a| &a.2)
    }
}

/// The (name, atom reference) pairs of a manifest, in either shape the service uses (a map or a list).
pub fn manifest_atoms(m: &Value) -> Result<Vec<(String, String)>> {
    let raw = m.get("atoms").or_else(|| m.get("Atoms")).ok_or_else(|| Error::other("an Xbox cloud save without a file list"))?;
    let mut out: Vec<(String, String)> = Vec::new();
    match raw {
        Value::Object(map) => {
            for (k, v) in map {
                out.push((k.clone(), v.as_str().unwrap_or("").to_string()));
            }
        }
        Value::Array(list) => {
            for item in list {
                let name = item.get("name").or_else(|| item.get("Name")).and_then(|v| v.as_str()).unwrap_or("");
                let atom = item.get("atom").or_else(|| item.get("Atom")).and_then(|v| v.as_str()).unwrap_or("");
                out.push((name.to_string(), atom.to_string()));
            }
        }
        _ => return Err(Error::other("an Xbox cloud save with a file list of an unknown shape")),
    }
    let mut seen = std::collections::BTreeSet::new();
    for (n, a) in &out {
        if n.is_empty() || !seen.insert(n.clone()) || !is_uuid(&atom_id(a)) {
            return Err(Error::other("an Xbox cloud save with a broken file list"));
        }
    }
    Ok(out)
}

impl Cloud {
    pub fn new(t: Box<dyn Transport>) -> Cloud {
        let root = format!("{}/users/xuid({})/scids/{}", STORAGE, t.xuid(), SCID);
        Cloud { t, root, lock: None }
    }

    pub fn gamertag(&self) -> String {
        self.t.gamertag().to_string()
    }
    pub fn xuid(&self) -> String {
        self.t.xuid().to_string()
    }

    /// A request to the save service. GETs (and anything `again`) are asked again after no answer or a busy
    /// service; a 401 is asked once more with a new token.
    fn call(&mut self, method: &str, suffix: &str, body: Option<&Value>, extra: &[(&str, &str)], again: bool) -> Result<Resp> {
        let url = format!("{}{}", self.root, suffix);
        let body_bytes = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
        let mut headers: Vec<(String, String)> = vec![
            ("x-xbl-contract-version".into(), CONTRACT.into()),
            ("Accept".into(), "application/json, */*".into()),
            ("Accept-Language".into(), "en-US".into()),
            ("x-xbl-pfn".into(), PFN.into()),
            ("Accept-Encoding".into(), "identity".into()),
            ("MS-CV".into(), format!("{}.0", b64(&random_bytes(12)).trim_end_matches('='))),
        ];
        if body.is_some() {
            headers.push(("Content-Type".into(), "application/json".into()));
        }
        if let Some(l) = &self.lock {
            headers.push(("x-xbl-lock-ext".into(), l.clone()));
        }
        for (k, v) in extra {
            headers.push((k.to_string(), v.to_string()));
        }
        let retry = again || method == "GET";
        let mut req = Req { method: method.into(), url, headers, body: body_bytes, sign: true, refresh: false, fresh: false };
        let mut refreshed = false;
        for attempt in 1..=4u64 {
            match self.t.send(&req) {
                Err(e) if retry && attempt < 4 => {
                    std::thread::sleep(std::time::Duration::from_secs(2 * attempt));
                    req.fresh = true;
                    let _ = e;
                }
                Err(e) => return Err(Error::user(format!("No answer from Xbox Live ({}).\nCheck your internet connection and try again.", e))),
                Ok(r) if r.status == 401 && !refreshed => {
                    refreshed = true;
                    req.refresh = true;
                }
                Ok(r) if retry && attempt < 4 && (r.status == 429 || r.status >= 500) => {
                    let wait = r.headers.get("retry-after").and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(2 * attempt).clamp(1, 10);
                    std::thread::sleep(std::time::Duration::from_secs(wait));
                }
                Ok(r) => return Ok(r),
            }
        }
        Err(Error::user("Xbox Live is busy right now. Try again in a few minutes."))
    }

    fn expect(r: Resp, ok: &[u16], what: &str) -> Result<Resp> {
        if ok.contains(&r.status) {
            Ok(r)
        } else {
            Err(Error::user(format!("Xbox Live refused {} ({}).", what, reply_text(&r))))
        }
    }

    /// Every container in the cloud (their list entries), page by page.
    pub fn list(&mut self) -> Result<Vec<Value>> {
        let (mut out, mut names): (Vec<Value>, BTreeMap<String, Value>) = (Vec::new(), BTreeMap::new());
        let mut token: Option<String> = None;
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..1000 {
            let mut q = "?maxItems=100".to_string();
            if let Some(t) = &token {
                q.push_str(&format!("&continuationToken={}", quote(t, "")));
            }
            let r = self.call("GET", &q, None, &[], false)?;
            // 404 on the first page: this account has no GTA VI cloud storage at all (it never saved GTA VI on an Xbox)
            if r.status == 404 && token.is_none() {
                return Ok(Vec::new());
            }
            let r = Self::expect(r, &[200], "the list of your cloud saves")?;
            let p: Value = serde_json::from_slice(&r.body).map_err(|_| Error::other("Xbox Live sent a save list this tool can't read"))?;
            let blobs = p.get("blobs").and_then(|b| b.as_array()).ok_or_else(|| Error::other("Xbox Live sent a save list without saves"))?;
            for c in blobs {
                let name = c.get("fileName").and_then(|n| n.as_str()).filter(|n| !n.is_empty()).ok_or_else(|| Error::other("a cloud save without a name"))?;
                match names.get(name) {
                    Some(old) if old == c => continue,
                    Some(_) => return Err(Error::user(format!("Your Xbox cloud has two different saves named {}. Stopping so nothing is mixed up.", name))),
                    None => {
                        names.insert(name.to_string(), c.clone());
                        out.push(c.clone());
                    }
                }
            }
            token = p.get("pagingInfo").and_then(|i| i.get("continuationToken")).and_then(|t| t.as_str()).filter(|t| !t.is_empty()).map(String::from);
            match &token {
                None => return Ok(out),
                Some(t) if !seen.insert(t.clone()) => return Err(Error::other("the Xbox cloud's save list repeats itself")),
                _ => {}
            }
        }
        Err(Error::other("the Xbox cloud's save list never ends"))
    }

    /// A container's manifest and version (ETag).
    pub fn manifest(&mut self, file_name: &str) -> Result<(Value, String)> {
        let r = self.call("GET", &format!("/{}", quote(file_name, ",._-")), None, &[], false)?;
        let r = Self::expect(r, &[200], &format!("reading the cloud save {}", file_name))?;
        let etag = r.headers.get("etag").cloned().unwrap_or_default();
        let m: Value = serde_json::from_slice(&r.body).map_err(|_| Error::other(format!("Xbox Live sent a file list for {} this tool can't read", file_name)))?;
        manifest_atoms(&m)?;
        Ok((m, etag))
    }

    /// One blob's bytes.
    pub fn download(&mut self, atom: &str) -> Result<Vec<u8>> {
        let id = if atom.contains(',') { atom.to_string() } else { format!("{},binary", atom) };
        let r = self.call("GET", &format!("/{}", quote(&id, ",-")), None, &[], false)?;
        Ok(Self::expect(r, &[200], "downloading a cloud save file")?.body)
    }

    /// Every container with all its blobs.
    pub fn snapshot(&mut self, log: Log) -> Result<Vec<CloudFile>> {
        let entries = self.list()?;
        let mut out = Vec::new();
        for entry in entries {
            let file_name = entry.get("fileName").and_then(|n| n.as_str()).unwrap_or("").to_string();
            let display_name = entry.get("displayName").and_then(|n| n.as_str()).unwrap_or("").to_string();
            let (manifest, etag) = self.manifest(&file_name)?;
            let mut atoms = Vec::new();
            for (name, atom) in manifest_atoms(&manifest)? {
                let bytes = self.download(&atom)?;
                atoms.push((name, atom, bytes));
            }
            out.push(CloudFile { file_name, display_name, entry, manifest, etag, atoms });
        }
        log(&format!("  {} file(s) in GTA VI's cloud saves", out.len()));
        Ok(out)
    }

    /// The story saves' names and versions: something else here means that a save changed.
    pub fn versions(&mut self) -> Result<Vec<String>> {
        let mut v: Vec<String> = self.list()?.iter().filter(|e| story_slot(e["fileName"].as_str().unwrap_or("")).is_some()).map(|e| e.to_string()).collect();
        v.sort();
        Ok(v)
    }

    /// The story saves by slot, and the slots that are there but can't be read.
    pub fn stories(&mut self) -> Result<(BTreeMap<String, Vec<u8>>, std::collections::BTreeSet<String>)> {
        let (mut saves, mut broken) = (BTreeMap::new(), std::collections::BTreeSet::new());
        for entry in self.list()? {
            let file_name = entry["fileName"].as_str().unwrap_or("").to_string();
            let Some(slot) = story_slot(&file_name) else { continue };
            let (manifest, etag) = self.manifest(&file_name)?;
            let mut atoms = Vec::new();
            for (name, atom) in manifest_atoms(&manifest)? {
                if name == DATA || name == HEADER {
                    let bytes = self.download(&atom)?;
                    atoms.push((name, atom, bytes));
                }
            }
            let c = CloudFile { file_name, display_name: String::new(), entry, manifest, etag, atoms };
            match story(&c, &mut |_: &str| {}) {
                Some((s, data, _)) if s == slot => drop(saves.insert(slot, data)),
                _ => drop(broken.insert(slot)),
            }
        }
        broken.retain(|s| !saves.contains_key(s));
        Ok((saves, broken))
    }

    /// `send` for Auto Sync: nothing is asked, waited for or taken over, and nothing is said to the Convert page.
    /// `expect`: the saves the decision was made from. When the cloud has others by now, nothing is written.
    pub fn send_quietly(&mut self, slots: Vec<(String, Vec<u8>)>, expect: &BTreeMap<String, Vec<u8>>, backup_dir: &Path) -> Result<Quiet> {
        let _one = SENDING.lock().unwrap_or_else(|e| e.into_inner());
        let log: Log = &mut |_: &str| {};
        release_leftover(self, backup_dir, "", log);
        let (xuid, ext, gamertag) = (self.xuid(), b64(&random_bytes(16)), self.gamertag());
        remember_lock(backup_dir, &xuid, &ext, false);
        match self.try_lock(&ext, false) {
            Ok(Ok(())) => {}
            Ok(Err(_)) => {
                forget_lock(backup_dir, &ext);
                return Ok(Quiet::InUse);
            }
            Err(e) => {
                if self.unlock(false).is_ok() {
                    forget_lock(backup_dir, &ext);
                }
                return Err(e);
            }
        }
        // under the lock nothing else changes them
        let mut skipped = Vec::new();
        let result = match self.stories() {
            Err(e) => Err((e, false)),
            Ok((now, _)) if slots.iter().any(|(s, _)| !now.contains_key(s) || now.get(s) != expect.get(s)) => Ok(None),
            Ok(_) => send_locked(self, &slots, &mut skipped, backup_dir, SYNC, &gamertag, log).map(|(_, n)| Some(n)),
        };
        let uploaded = match &result {
            Ok(n) => n.is_some_and(|n| n > 0),
            Err((_, attempted)) => *attempted,
        };
        remember_lock(backup_dir, &xuid, &ext, uploaded);
        if self.unlock(uploaded).is_ok() {
            forget_lock(backup_dir, &ext);
        }
        match result {
            Ok(None) => Ok(Quiet::Changed),
            Ok(Some(_)) if skipped.is_empty() => Ok(Quiet::Sent),
            Ok(Some(_)) => Err(Error::other(format!("Not every save could be sent. Left out: {}", skipped.join(", ")))),
            Err((e, _)) => Err(e),
        }
    }

    /// Takes the cloud's lock for this account's GTA VI saves. Err(what it answered) while another device has it.
    /// `take_over`: also from the device that has it, the way Windows' own save service does when the player picks
    /// this device (XblGameSave: breakLock=true).
    fn try_lock(&mut self, ext: &str, take_over: bool) -> Result<std::result::Result<(), String>> {
        if !take_over {
            return self.lock_with(ext, "/lock?friendlyName=GTA6%20Save%20to%20Anything");
        }
        match self.lock_with(ext, "/lock?friendlyName=GTA6%20Save%20to%20Anything&breakLock=true")? {
            Ok(()) => Ok(Ok(())),
            // the form Windows' save service sends, with nothing else in it
            Err(_) => self.lock_with(ext, "/lock?breakLock=true"),
        }
    }

    fn lock_with(&mut self, ext: &str, suffix: &str) -> Result<std::result::Result<(), String>> {
        self.lock = Some(ext.to_string());
        let r = self.call("PUT", suffix, None, &[("x-xbl-lock-ver", "1")], false);
        match r {
            Ok(r) if r.status == 200 || r.status == 201 => Ok(Ok(())),
            Ok(r) if r.status == 409 || r.status == 423 => {
                self.lock = None;
                Ok(Err(in_use_reply(&r)))
            }
            Ok(r) => {
                self.lock = None;
                Err(Error::user(format!("Xbox Live refused to lock your cloud saves for the update ({}).", reply_text(&r))))
            }
            // no answer: the lock may be taken, so it stays set and is given back like any other
            Err(e) => Err(e),
        }
    }

    /// Gives the lock back (twice when the first answer doesn't come). `uploaded`: saves were written.
    /// Ok(false): there was no lock to give back.
    fn unlock(&mut self, uploaded: bool) -> Result<bool> {
        self.unlock_tries(uploaded, 2, true)
    }

    fn unlock_tries(&mut self, uploaded: bool, tries: usize, again: bool) -> Result<bool> {
        if self.lock.is_none() {
            return Ok(false);
        }
        let suffix = format!("/lock?newSavesUploaded={}", uploaded);
        let mut last = Error::other("lock not given back");
        for _ in 0..tries {
            match self.call("DELETE", &suffix, None, &[], again) {
                Ok(r) if r.status == 200 || r.status == 204 || r.status == 404 => {
                    self.lock = None;
                    return Ok(r.status != 404);
                }
                Ok(r) => last = Error::user(format!("Xbox Live didn't take the lock back ({})", reply_text(&r))),
                Err(e) => last = e,
            }
        }
        self.lock = None;
        Err(last)
    }

    /// Uploads `data` as a new blob; returns its atom id (an upper-case UUID).
    fn upload_atom(&mut self, data: &[u8]) -> Result<String> {
        let id = new_uuid();
        let r = self.call("POST", &format!("/atoms/{}", id), Some(&json!({"size": data.len()})), &[], false)?;
        let r = Self::expect(r, &[200, 201], "a new cloud save file")?;
        let p: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
        let uri = p.get("blobUri").or_else(|| p.get("BlobUri")).and_then(|u| u.as_str()).unwrap_or("").to_string();
        if !blob_url_ok(&uri) {
            return Err(Error::other("Xbox Live gave an upload address this tool doesn't trust; nothing was sent."));
        }
        let mut ids = Vec::new();
        for (i, chunk) in data.chunks(BLOCK).enumerate() {
            let block = b64(&(i as u32).to_le_bytes());
            let url = format!("{}{}comp=block&blockid={}", uri, if uri.contains('?') { "&" } else { "?" }, quote(&block, ""));
            let req = Req {
                method: "PUT".into(),
                url,
                headers: vec![("Content-Type".into(), "application/octet-stream".into()), ("x-ms-blob-type".into(), "BlockBlob".into())],
                body: chunk.to_vec(),
                sign: false,
                refresh: false,
                fresh: false,
            };
            let mut done = false;
            for attempt in 1..=3u64 {
                match self.t.send(&req) {
                    Ok(r) if r.status == 200 || r.status == 201 => {
                        done = true;
                        break;
                    }
                    Ok(r) if attempt == 3 => return Err(Error::user(format!("The upload of a save file failed ({}).", reply_text(&r)))),
                    Err(e) if attempt == 3 => return Err(Error::user(format!("The upload of a save file failed ({}).", e))),
                    _ => std::thread::sleep(std::time::Duration::from_secs(2 * attempt)),
                }
            }
            if !done {
                return Err(Error::user("The upload of a save file failed."));
            }
            ids.push(block);
        }
        let r = self.call("POST", &format!("/atoms/{}?commit=true", id), Some(&json!({"blockIds": ids, "size": data.len()})), &[], false)?;
        Self::expect(r, &[200, 201, 204], "finishing a new cloud save file")?;
        Ok(id)
    }

    /// Points a container at new blobs (every blob it has, by name), only if it is still at version `etag`.
    fn update(&mut self, file: &CloudFile, atoms: &[(String, String)], etag: &str) -> Result<()> {
        let lower = file.file_name.to_ascii_lowercase();
        let Some(base) = lower.strip_suffix(",savedgame").map(|_| &file.file_name[..file.file_name.len() - ",savedgame".len()]) else {
            return Err(Error::other(format!("{}: a cloud save of a kind this tool doesn't write", file.file_name)));
        };
        let when = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.6f+00:00").to_string();
        let display = if file.display_name.is_empty() { base.to_string() } else { file.display_name.clone() };
        let q = format!("/savedgames/{}?clientFileTime={}&displayName={}", quote(base, ""), quote(&when, ""), quote(&display, ""));
        let wire: Vec<Value> = atoms.iter().map(|(n, a)| json!({"name": n, "atom": atom_id(a).to_ascii_uppercase()})).collect();
        let r = self.call("PUT", &q, Some(&json!({"atoms": wire})), &[("If-Match", etag)], false)?;
        Self::expect(r, &[200, 201, 204], &format!("updating the cloud save {}", base))?;
        Ok(())
    }
}

/// An upload address the save service may give: https on an Azure storage account, nothing odd in it.
pub fn blob_url_ok(u: &str) -> bool {
    let Some(rest) = u.strip_prefix("https://") else { return false };
    if u.contains(['\\', '#', ' ', '\r', '\n', '\t', '@']) {
        return false;
    }
    let host = rest.split(['/', '?']).next().unwrap_or("");
    let path = rest[host.len()..].split('?').next().unwrap_or("");
    let lower = path.to_ascii_lowercase();
    if path.contains("..") || path.contains("//") || lower.contains("%2e") || lower.contains("%2f") || lower.contains("%5c") || lower.contains("%00") {
        return false;
    }
    let host = host.to_ascii_lowercase();
    match host.strip_suffix(BLOB_HOST_SUFFIX) {
        Some(acct) => (3..=24).contains(&acct.len()) && acct.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
        None => false,
    }
}

// ---------------------------------------------------------------------------------------------------------
// story saves, backups

/// A story save in a cloud container: (slot, save bytes, header), when it is one this tool can use.
fn story(c: &CloudFile, log: Log) -> Option<(String, Vec<u8>, asav::Header)> {
    let data = c.blob(DATA)?;
    let header = c.blob(HEADER)?;
    let hdr = asav::parse_header(data).ok()?;
    if !hdr.slot.starts_with("SARC") {
        return None;
    }
    if hdr.version != 2 || !hdr.checksum_ok || hdr.flags != 0x180 {
        log(&format!("  note: {} is in a format this tool doesn't know (version {}, flags 0x{:X}), left out", c.file_name, hdr.version, hdr.flags));
        return None;
    }
    if *header != build_header_file(data) {
        log(&format!("  note: {}'s Save Game Header doesn't match its save (a game update?); the save itself is used", c.file_name));
    }
    Some((hdr.slot.clone(), data.clone(), hdr))
}

/// "SARC0003" of "SARC0003,savedGame".
fn story_slot(file_name: &str) -> Option<String> {
    let (name, kind) = file_name.split_once(',')?;
    (kind.eq_ignore_ascii_case("savedGame") && name.len() == 8 && name.starts_with("SARC")).then(|| name.to_string())
}

/// How `send_quietly` ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quiet {
    Sent,
    /// the Xbox (or something else) uses the cloud saves now
    InUse,
    /// they aren't the ones the decision was made from
    Changed,
}

/// Where the saves came from, in a backup's name.
const SYNC: &str = "Auto Sync";
/// How the names of Auto Sync's backups start.
pub const SYNC_BACKUP: &str = "Xbox cloud saves before Auto Sync ";

/// One send at a time in this app: a second one would give back the first one's lock.
static SENDING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn safe_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let t = t.trim().trim_end_matches('.').to_string();
    if t.is_empty() { "_".into() } else { t }
}

/// Where Xbox backups go when no folder was chosen: Documents\GTA6 Save to Anything\Xbox backups.
pub fn default_backup_dir() -> PathBuf {
    crate::places::user_folder("Documents")
        .unwrap_or_else(|| PathBuf::from(".")).join("GTA6 Save to Anything").join("Xbox backups")
}

/// Writes a backup zip of every cloud container (each file as it came, its list entry, manifest and version),
/// plus the story saves in the emulators' layout (saves\<user>\<scid>\<slot>~<hash>\v1\{0,1,manifest}), so the
/// zip can be used as the saves of "another emulator" (and sent back to the Xbox to undo a send).
fn write_backup(files_: &[CloudFile], dir: &Path, name: &str, gamertag: &str, log: Log) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let out = free_name(&dir.join(name));
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut slots = Vec::new();
    for c in files_ {
        let base = format!("xbox-cloud/{}/", safe_name(&c.file_name));
        entries.push((format!("{}list-entry.json", base), serde_json::to_vec_pretty(&c.entry).unwrap_or_default()));
        entries.push((format!("{}manifest.json", base), serde_json::to_vec_pretty(&c.manifest).unwrap_or_default()));
        entries.push((format!("{}version.txt", base), c.etag.clone().into_bytes()));
        for (n, _, bytes) in &c.atoms {
            entries.push((format!("{}{}", base, safe_name(n)), bytes.clone()));
        }
        if let Some((slot, f0, _)) = story(c, &mut |_| {}) {
            let b = format!("saves/{}/{}/{}/v1/", VICTORY_USER, VICTORY_SCID, slot_folder(&slot));
            entries.push((format!("{}0", b), f0.clone()));
            entries.push((format!("{}1", b), build_header_file(&f0)));
            entries.push((format!("{}manifest", b), build_manifest(&slot)));
            slots.push(slot);
        }
    }
    let readme = format!(
        "GTA VI cloud saves of the Xbox account {}, downloaded {} by GTA 6 Save to Anything.\r\n\r\n\
         xbox-cloud\\  every file as it is in the Xbox cloud.\r\n\
         saves\\       the story saves ({}) the way the PC emulators keep them.\r\n\r\n\
         To put these saves back on the Xbox: in GTA 6 Save to Anything pick From \"Another emulator\",\r\n\
         choose this zip (the Zip... button, or drop it on the window), pick To \"Xbox\" and press Convert.\r\n",
        gamertag,
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        if slots.is_empty() { "none".to_string() } else { slots.join(", ") }
    );
    entries.push(("README.txt".into(), readme.into_bytes()));
    let when = files::zip_now();
    let list: Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> =
        entries.iter().map(|(n, d)| (n.clone(), false, zip::CompressionMethod::Deflated, when, d.as_slice())).collect();
    files::write_zip(&out, &list)?;
    log(&format!("Backed up your Xbox cloud saves to:\n  {}", out.to_string_lossy()));
    Ok(out)
}

/// What a download gives: the backup zip (which holds the story saves in the emulators' layout too) and the
/// story saves themselves ({slot: (description, save bytes)}).
pub struct Downloaded {
    pub zip: PathBuf,
    pub saves: BTreeMap<String, (String, Vec<u8>)>,
    pub gamertag: String,
}

fn when(ts: u64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(ts as i64, 0).single().map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

/// Downloads every GTA VI cloud save of the Xbox app's account into a backup zip in `backup_dir`.
/// Said at the start of every Xbox run.
const BETA_NOTE: &str = "BETA: Xbox support is experimental. Getting saves from an Xbox to a PC works in game;\nsending PC saves to a real Xbox worked for two testers so far.\nIt uses Xbox Live in a way Microsoft doesn't officially support. Use it at your own risk.\n";

pub fn download(how: SignIn, backup_dir: &Path, log: Log) -> Result<Downloaded> {
    log(BETA_NOTE);
    if how == SignIn::Code {
        log(crate::xbox_code::WARNING);
    }
    let mut cloud = Cloud::new(connect(how, log)?);
    let gamertag = cloud.gamertag();
    log(&format!("Signed in as {} ({}).", gamertag, how.whose()));
    log("Reading GTA VI's cloud saves...");
    let snap = cloud.snapshot(log)?;
    let mut saves = BTreeMap::new();
    for c in &snap {
        if let Some((slot, f0, hdr)) = story(c, log) {
            log(&format!("  {}  {}  {}", slot, when(hdr.timestamp), hdr.title));
            saves.insert(slot.clone(), (format!("Xbox cloud {}", c.file_name), f0));
        }
    }
    // nothing to bring over: stop before writing anything (a download never changes the cloud, so no backup is needed)
    if saves.is_empty() {
        return Err(Error::user(format!(
            "There are no GTA VI story saves in {}'s Xbox cloud saves.\n\nOn your Xbox: save in GTA VI, quit the game and wait a minute for the cloud sync,\nthen try again. (Is this the account you play GTA VI on? {})",
            gamertag,
            how.check()
        )));
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M-%S");
    let zip = write_backup(&snap, backup_dir, &format!("Xbox cloud saves {}.zip", stamp), &gamertag, log)?;
    Ok(Downloaded { zip, saves, gamertag })
}

fn lock_path(dir: &Path) -> PathBuf {
    dir.join(LOCK_FILE)
}

/// The locks sends may still hold (an answer never came, or the program stopped), the newest first. The newest one
/// is written like older versions of the app write it, any others under "older".
fn read_locks(dir: &Path) -> Vec<Value> {
    let Some(mut first) = std::fs::read_to_string(lock_path(dir)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Vec::new() };
    let older = first.as_object_mut().and_then(|o| o.remove("older"));
    let mut all = vec![first];
    if let Some(Value::Array(o)) = older {
        all.extend(o);
    }
    all.retain(|l| l["xuid"].is_string() && l["ext"].as_str().is_some_and(|e| !e.is_empty()));
    all
}

fn write_locks(dir: &Path, mut all: Vec<Value>) {
    if all.is_empty() {
        let _ = std::fs::remove_file(lock_path(dir));
        return;
    }
    all.truncate(10);
    let mut first = all.remove(0);
    if !all.is_empty() {
        first["older"] = Value::Array(all);
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(lock_path(dir), first.to_string());
}

fn remember_lock(dir: &Path, xuid: &str, ext: &str, uploaded: bool) {
    let mut all = read_locks(dir);
    all.retain(|l| l["ext"] != ext);
    all.insert(0, json!({"xuid": xuid, "ext": ext, "uploaded": uploaded}));
    write_locks(dir, all);
}

fn forget_lock(dir: &Path, ext: &str) {
    let mut all = read_locks(dir);
    all.retain(|l| l["ext"] != ext);
    write_locks(dir, all);
}

/// Gives back what earlier sends with this account may still hold. One that can't be given back stays remembered.
/// `but`: the lock this send is asking for.
fn release_leftover(cloud: &mut Cloud, dir: &Path, but: &str, log: Log) {
    for l in read_locks(dir) {
        let ext = l["ext"].as_str().unwrap_or("");
        if l["xuid"] != cloud.xuid() || ext == but {
            continue;
        }
        cloud.lock = Some(ext.to_string());
        // while waiting for the cloud, one quick try each time: the wait itself is the pause between tries
        let (tries, again) = if but.is_empty() { (2, true) } else { (1, false) };
        match cloud.unlock_tries(l["uploaded"].as_bool().unwrap_or(true), tries, again) {
            Ok(held) => {
                forget_lock(dir, ext);
                if held {
                    log("(gave back a cloud lock an earlier send left behind)");
                }
            }
            Err(e) => log(&format!("(an earlier send's cloud lock couldn't be given back yet: {})", e)),
        }
    }
}

/// The try (1 to 5) after which a send is waiting because the cloud saves are in use; 0: not waiting.
static IN_USE: AtomicUsize = AtomicUsize::new(0);

/// For the window: the try after which a send is waiting now, because something else uses the cloud saves.
pub fn waiting_for_cloud() -> Option<usize> {
    Some(IN_USE.load(Ordering::SeqCst)).filter(|n| *n > 0)
}

/// The last send gave up because the cloud saves stayed in use.
static STAYED_IN_USE: AtomicBool = AtomicBool::new(false);

/// For the window: whether taking the cloud saves over can be offered.
pub fn stayed_in_use() -> bool {
    STAYED_IN_USE.load(Ordering::SeqCst)
}

/// Ends the waiting for the window, however the wait ends.
struct InUse;

impl Drop for InUse {
    fn drop(&mut self) {
        IN_USE.store(0, Ordering::SeqCst);
    }
}

pub const QUIT_THE_GAME: &str = "On your Xbox: press the Xbox button, highlight GTA VI, press the Menu button and choose Quit.\nA restart may not be enough: Quick Resume can keep the game paused.\nAlso close it on any other Xbox or cloud gaming with the same account.";

/// An Xbox that was turned off or lost its connection in the game keeps the cloud's lock until the game ends there.
const STUCK: &str = "If the game isn't open anywhere, your Xbox probably never told Xbox Live that it was closed. To fix that:\nstart GTA VI on the Xbox while it's online, load your story, wait a minute, quit the game, and wait 2 more minutes.\n\nIf it still stays in use, pick \"Take over\" under \"Cloud saves in use\" and send again.";

/// The Xbox that lost the lock compares its own saves with the cloud's at the game's next start, and may ask.
const AFTER_TAKING_OVER: &str = "You took the cloud saves over, so your Xbox may ask which saves to keep when GTA VI starts.\nPick the ones from the CLOUD. The ones on the console are the old saves.\n";

const NO_STORY_TO_REPLACE: &str = "Your Xbox has no GTA VI story saves in the cloud yet, so there is nothing to replace.\n\nOn your Xbox: start GTA VI, make a manual save in each slot you want to bring over,\nquit the game and wait a minute, then press Convert again.";

/// Sends finished saves (name, Xbox save bytes) to the Xbox's cloud saves, replacing the same slots there.
/// `what` names where they came from ("PS5", "VODKA", ...), for the backup's name. `take_over`: when the cloud saves
/// are still in use at the second try, take them over from the device that holds them.
pub fn send(how: SignIn, take_over: bool, slots: Vec<(String, Vec<u8>)>, mut skipped: Vec<String>, backup_dir: &Path, what: &str, log: Log) -> Result<Outcome> {
    log(BETA_NOTE);
    if how == SignIn::Code {
        log(crate::xbox_code::WARNING);
    }
    let mut cloud = Cloud::new(connect(how, log)?);
    let _one = SENDING.lock().unwrap_or_else(|e| e.into_inner());
    let gamertag = cloud.gamertag();
    let xuid = cloud.xuid();
    log(&format!("Signed in as {} ({}).", gamertag, how.whose()));
    release_leftover(&mut cloud, backup_dir, "", log);

    // before touching anything: the Xbox must already have story saves (only existing slots are replaced)
    if !cloud.list()?.iter().any(|c| c.get("fileName").and_then(|n| n.as_str()).map(|n| n.len() >= 4 && n[..4].eq_ignore_ascii_case("SARC")).unwrap_or(false)) {
        return Err(Error::user(format!("{}\n(Is this the account you play GTA VI on? {})", NO_STORY_TO_REPLACE, how.check())));
    }

    // the cloud's lock: while another device (the Xbox running GTA VI) holds it, wait a little
    let ext = b64(&random_bytes(16));
    remember_lock(backup_dir, &xuid, &ext, false);
    let (mut got, mut took_over) = (false, false);
    // the tests' stand-in: no real waiting, or GTA6SAVE_FAKE_LOCK_SECONDS each time
    let fake = std::env::var_os(FAKE_ENV).map(|_| std::env::var("GTA6SAVE_FAKE_LOCK_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(0u64));
    let in_use = InUse;
    let mut answer = String::new();
    for (n, wait) in [0u64, 15, 30, 30, 45].into_iter().enumerate() {
        let take_over = take_over && n > 0;
        if take_over && n == 1 {
            log("\nYour cloud saves are still in use, so this send takes them over, as you chose.");
            log(&format!("(Xbox Live's answer: {})", answer));
        } else if n == 1 {
            log("\nSomething is still using your GTA VI cloud saves, most likely the game on your Xbox.");
            log(QUIT_THE_GAME);
            log("The app tries again by itself for about 2 minutes, so leave it open.");
            log(&format!("(Xbox Live's answer: {})", answer));
        }
        // taken over at once the first time; if Xbox Live says no even then, it's asked again after each wait
        if wait > 0 && !(take_over && n == 1) {
            log(&format!("  try {} of 5: still in use, waiting {} seconds...", n, wait));
            IN_USE.store(n, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_secs(fake.unwrap_or(wait)));
            release_leftover(&mut cloud, backup_dir, &ext, log);
        }
        match cloud.try_lock(&ext, take_over) {
            Ok(Ok(())) => {
                got = true;
                took_over = take_over;
                break;
            }
            Ok(Err(a)) => answer = a,
            Err(e) => {
                if cloud.unlock(false).is_ok() {
                    forget_lock(backup_dir, &ext);
                }
                if how == SignIn::Code {
                    let other = if cfg!(windows) { "\nUse the Xbox app's sign-in instead." } else { "" };
                    return Err(Error::user(format!("{}\n\nNothing on your Xbox was changed. Microsoft may not let the code sign-in send saves.{}", e, other)));
                }
                return Err(e);
            }
        }
    }
    drop(in_use);
    STAYED_IN_USE.store(!got, Ordering::SeqCst);
    if !got {
        forget_lock(backup_dir, &ext);
        log(&format!("(Xbox Live's last answer: {})", answer));
        return Err(Error::user(format!(
            "Your Xbox cloud saves are in use by another device. Nothing on your Xbox was changed.\n\n{}\nThen wait a few minutes and try again.\n\n{}",
            QUIT_THE_GAME, STUCK
        )));
    }
    let result = send_locked(&mut cloud, &slots, &mut skipped, backup_dir, what, &gamertag, log);
    let uploaded = match &result {
        Ok((_, n)) => *n > 0,
        Err((_, attempted)) => *attempted,
    };
    remember_lock(backup_dir, &xuid, &ext, uploaded);
    match cloud.unlock(uploaded) {
        Ok(_) => forget_lock(backup_dir, &ext),
        Err(e) => log(&format!("note: the cloud's lock wasn't given back ({}); the next send gives it back first.", e)),
    }
    match result {
        Ok((zip, n)) => {
            let extra = if skipped.is_empty() { String::new() } else { format!(", {} skipped: {}", skipped.len(), skipped.join(", ")) };
            log(&format!("\n{} save(s) sent to the Xbox{}.", n, extra));
            log(&format!(
                "\nDone! Your saves are in {}'s Xbox cloud saves now.\nOn your Xbox: start GTA VI (it gets the cloud saves first) and load your save.\n"
            , gamertag));
            if took_over {
                log(AFTER_TAKING_OVER);
            }
            log(&format!(
                "To undo: in this app pick From \"Another emulator\", choose the backup zip\n  {}\n(the Zip... button, or drop it on the window), pick To \"Xbox\" and press Convert.\n",
                zip.to_string_lossy()
            ));
            Ok(Outcome { zip, converted: n, skipped })
        }
        Err((e, _)) if how == SignIn::Code => {
            let other = if cfg!(windows) { "\nThe Xbox app's sign-in is the recommended way." } else { "" };
            Err(Error::user(format!("{}\n\nIf it keeps failing, Microsoft may not let the code sign-in send saves.{}", e, other)))
        }
        Err((e, _)) => Err(e),
    }
}

/// The send itself, under the lock. Ok: (backup zip, saves sent); Err: (the error, whether a container may
/// have been changed).
fn send_locked(
    cloud: &mut Cloud,
    slots: &[(String, Vec<u8>)],
    skipped: &mut Vec<String>,
    backup_dir: &Path,
    what: &str,
    gamertag: &str,
    log: Log,
) -> std::result::Result<(PathBuf, usize), (Error, bool)> {
    log("Reading GTA VI's cloud saves (a fresh backup first)...");
    let snap = cloud.snapshot(log).map_err(|e| (e, false))?;
    let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M-%S");
    let zip = write_backup(&snap, backup_dir, &format!("Xbox cloud saves before {} import {}.zip", what, stamp), gamertag, log).map_err(|e| (e, false))?;
    // the slot each story container holds
    let mut by_slot: BTreeMap<String, usize> = BTreeMap::new();
    for (i, c) in snap.iter().enumerate() {
        if let Some((slot, _, _)) = story(c, &mut |_| {}) {
            if c.file_name.to_ascii_lowercase().ends_with(",savedgame") {
                by_slot.insert(slot, i);
            }
        }
    }
    if by_slot.is_empty() {
        return Err((
            Error::user(NO_STORY_TO_REPLACE),
            false,
        ));
    }
    let have: Vec<String> = by_slot.keys().cloned().collect();
    log(&format!("  your Xbox has saves in: {}", have.join(", ")));
    let mut todo = Vec::new();
    for (name, f0) in slots {
        let hdr = match asav::parse_header(f0) {
            Ok(h) if h.version == 2 && h.checksum_ok && h.slot == *name => h,
            _ => {
                log(&format!("  {}  SKIPPED: the save doesn't say it is {}", name, name));
                skipped.push(name.clone());
                continue;
            }
        };
        match by_slot.get(name) {
            Some(i) => todo.push((name.clone(), f0.clone(), *i, hdr)),
            None => {
                log(&format!("  {}  SKIPPED: your Xbox has no save in this slot yet (save once in it on the Xbox)", name));
                skipped.push(name.clone());
            }
        }
    }
    if todo.is_empty() {
        return Err((
            Error::user(format!(
                "None of these saves has a slot on your Xbox to go into.\nYour Xbox has saves in: {}.\n\nOn your Xbox: make a manual save in the slots you want to bring over ({}),\nquit GTA VI and wait a minute, then press Convert again.",
                have.join(", "),
                slots.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(", ")
            )),
            false,
        ));
    }
    log("\nSending to the Xbox:");
    let mut sent = 0usize;
    let mut done_names: Vec<String> = Vec::new();
    for (name, f0, i, hdr) in todo {
        let c = &snap[i];
        let f1 = build_header_file(&f0);
        // `changed`: this slot's container may have been changed (its update was sent)
        let step = |e: Error, changed: bool, done: &[String]| -> (Error, bool) {
            let so_far = match (done.is_empty(), changed) {
                (true, false) => "No save was changed on the Xbox.".to_string(),
                (true, true) => format!("{} on the Xbox may have been changed.", name),
                (false, false) => format!("Already sent: {}.", done.join(", ")),
                (false, true) => format!("Already sent: {}; {} may have been changed too.", done.join(", "), name),
            };
            (Error::user(format!("{}: {}\n\n{}\nYour Xbox cloud saves from before are in the backup:\n  {}", name, e, so_far, zip.to_string_lossy())), changed || !done.is_empty())
        };
        // still the version backed up?
        let (now, etag) = cloud.manifest(&c.file_name).map_err(|e| step(e, false, &done_names))?;
        if now != c.manifest || (!c.etag.is_empty() && etag != c.etag) {
            return Err(step(Error::user("this cloud save changed while sending (is the Xbox playing?). Stopped."), false, &done_names));
        }
        let old = manifest_atoms(&c.manifest).map_err(|e| step(e, false, &done_names))?;
        if !old.iter().any(|(n, _)| n == DATA) || !old.iter().any(|(n, _)| n == HEADER) {
            return Err(step(Error::other("not a story save container"), false, &done_names));
        }
        let new_data = cloud.upload_atom(&f0).map_err(|e| step(e, false, &done_names))?;
        let new_header = cloud.upload_atom(&f1).map_err(|e| step(e, false, &done_names))?;
        let intended: Vec<(String, String)> = old
            .iter()
            .map(|(n, a)| {
                let a = if n == DATA { new_data.clone() } else if n == HEADER { new_header.clone() } else { a.clone() };
                (n.clone(), a)
            })
            .collect();
        let (again, etag2) = cloud.manifest(&c.file_name).map_err(|e| step(e, false, &done_names))?;
        if again != c.manifest || etag2 != etag {
            return Err(step(Error::user("this cloud save changed while sending (is the Xbox playing?). Stopped."), false, &done_names));
        }
        cloud.update(c, &intended, &etag).map_err(|e| step(e, true, &done_names))?;
        // read it back: the new files, and the same bytes
        let (back, _) = cloud.manifest(&c.file_name).map_err(|e| step(e, true, &done_names))?;
        let back_atoms = manifest_atoms(&back).map_err(|e| step(e, true, &done_names))?;
        let want: BTreeMap<String, String> = intended.iter().map(|(n, a)| (n.clone(), atom_id(a))).collect();
        let got: BTreeMap<String, String> = back_atoms.iter().map(|(n, a)| (n.clone(), atom_id(a))).collect();
        if want != got {
            return Err(step(Error::user("the Xbox cloud doesn't show the new files after the update."), true, &done_names));
        }
        for (n, a) in &back_atoms {
            let bytes = cloud.download(a).map_err(|e| step(e, true, &done_names))?;
            let expected: &[u8] = if n == DATA { &f0 } else if n == HEADER { &f1 } else { c.blob(n).map(|b| b.as_slice()).unwrap_or(&[]) };
            if bytes != expected {
                return Err(step(Error::user("the save read back from the Xbox cloud isn't the one sent."), true, &done_names));
            }
        }
        log(&format!("  {}  {}  {}  sent and checked", name, when(hdr.timestamp), crate::ps5_to_victory::pad(&hdr.title, 32)));
        done_names.push(name.clone());
        sent += 1;
    }
    Ok((zip, sent))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue 54: on an ARM PC the helper runs as the Xbox app's kind of program. (ARM itself can't be tried here.)
    #[cfg(windows)]
    #[test]
    fn the_helper_can_start_as_the_xbox_apps_kind_of_program() {
        assert_eq!(broker::package_machine("Microsoft.GamingApp_2701.1001.48.0_arm64__8wekyb3d8bbwe"), Some(0xAA64));
        assert_eq!(broker::package_machine("Microsoft.GamingApp_2701.1001.48.0_x64__8wekyb3d8bbwe"), Some(0x8664));
        assert_eq!(broker::package_machine("Microsoft.GamingApp_2701.1001.48.0_neutral_~_8wekyb3d8bbwe"), None);
        assert_eq!(broker::package_machine(""), None);
        let dir = std::env::temp_dir().join(format!("gta6save start as {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (script, out) = (dir.join("it runs.ps1"), dir.join("out.txt"));
        std::fs::write(&script, "param($PipeName)\n[IO.File]::WriteAllText(\"$PSScriptRoot\\out.txt\", $PipeName)").unwrap();
        let line = broker::helper_line(&script.to_string_lossy(), "the-pipe");
        assert!(broker::start_as(0x8664, &line));
        let start = std::time::Instant::now();
        while std::fs::read_to_string(&out).unwrap_or_default() != "the-pipe" {
            assert!(start.elapsed().as_secs() < 30, "the script didn't run");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(!broker::start_as(0xAA64, &line), "an x64 PC can't run ARM programs");
        std::thread::sleep(std::time::Duration::from_secs(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The whole write path with the code sign-in, over real HTTP to the fake cloud: lock, upload, update, read
    /// back, unlock.
    #[test]
    fn the_code_sign_in_can_replace_a_save() {
        let dir = std::env::temp_dir().join(format!("gta6save-code-send-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("atoms")).unwrap();
        let old = new_uuid();
        std::fs::write(dir.join("atoms").join(format!("{}.bin", old.to_lowercase())), b"old").unwrap();
        let state = json!({"xuid": "123", "gamertag": "T", "lock": null, "next_etag": 5, "pending": {},
            "containers": [{"fileName": "SARC0000,savedGame", "displayName": "SARC0000", "etag": "\"1\"", "atoms": [{"name": DATA, "atom": format!("{},binary", old)}]}]});
        std::fs::write(dir.join("state.json"), state.to_string()).unwrap();
        let mut c = Cloud::new(Box::new(crate::xbox_code::tests::signed_in(&dir)));
        let before = c.snapshot(&mut |_| {}).unwrap();
        assert_eq!(before[0].atoms[0].2, b"old");
        // without the lock nothing can be written
        assert!(c.upload_atom(b"x").is_err());
        c.try_lock("mine", false).unwrap().unwrap();
        let data: Vec<u8> = (0..BLOCK + 1000).map(|i| (i % 251) as u8).collect(); // two blocks
        let new = c.upload_atom(&data).unwrap();
        let atoms = [(DATA.to_string(), new)];
        assert!(c.update(&before[0], &atoms, "\"0\"").is_err(), "another version in the cloud must stop it");
        assert_eq!(c.snapshot(&mut |_| {}).unwrap()[0].atoms[0].2, b"old");
        c.update(&before[0], &atoms, &before[0].etag).unwrap();
        assert!(c.snapshot(&mut |_| {}).unwrap()[0].atoms[0].2 == data);
        c.unlock(true).unwrap();
        let end: Value = serde_json::from_slice(&std::fs::read(dir.join("state.json")).unwrap()).unwrap();
        assert!(end["lock"].is_null() && end["last_release_uploaded"] == true);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Reports are public: an "in use" answer is logged without its text, which could name a device or a person.
    #[test]
    fn an_in_use_answer_is_logged_without_its_text() {
        let mut headers = BTreeMap::new();
        headers.insert("retry-after".to_string(), "30".to_string());
        headers.insert("x-err".to_string(), "Sam's Xbox".to_string());
        let body = json!({"code": 2019, "description": "locked by Sam's Xbox", "friendlyName": "Sam's Xbox"}).to_string().into_bytes();
        let t = in_use_reply(&Resp { status: 409, headers, body });
        assert_eq!(t, "HTTP 409, try again after 30, code 2019, fields: code description friendlyName");
        assert_eq!(in_use_reply(&Resp { status: 423, headers: BTreeMap::new(), body: b"Sam".to_vec() }), "HTTP 423");
    }

    /// On the REAL service: takes the lock, takes it over from itself in both forms, and gives it back. No save is
    /// uploaded or changed. Stops at the start when something else has the lock.
    #[test]
    #[ignore = "needs GTA6SAVE_REAL_LOCK_TEST=1, the Xbox app signed in, and the account owner's OK"]
    fn a_real_lock_is_taken_over() {
        assert_eq!(std::env::var("GTA6SAVE_REAL_LOCK_TEST").as_deref(), Ok("1"));
        assert!(std::env::var_os(FAKE_ENV).is_none());
        allow_app_way();
        let mut c = Cloud::new(connect(SignIn::App, &mut |_: &str| {}).unwrap());
        let before = c.list().unwrap();
        println!("SAVES {}", before.len());
        let forms = ["/lock?friendlyName=GTA6%20Save%20to%20Anything&breakLock=true", "/lock?breakLock=true"];
        for form in forms {
            let (a, b) = (b64(&random_bytes(16)), b64(&random_bytes(16)));
            let give_back = |c: &mut Cloud, who: &str, ext: &str| {
                c.lock = Some(ext.to_string());
                println!("  {who} gives it back: {:?}", c.unlock(false).map_err(|e| e.to_string()));
            };
            match c.try_lock(&a, false) {
                Ok(Ok(())) => println!("FORM {form}\n  A locked"),
                other => {
                    println!("STOP: A didn't get it: {:?}", other.map_err(|e| e.to_string()));
                    if c.lock.is_some() {
                        give_back(&mut c, "A", &a);
                    }
                    return;
                }
            }
            println!("  B asks normally: {:?}", c.try_lock(&b, false).map_err(|e| e.to_string()));
            println!("  B takes over: {:?}", c.lock_with(&b, form).map_err(|e| e.to_string()));
            println!("  A asks normally: {:?}", c.try_lock(&a, false).map_err(|e| e.to_string()));
            give_back(&mut c, "B", &b);
            give_back(&mut c, "A", &a);
        }
        let z = b64(&random_bytes(16));
        println!("FREE AT THE END {:?}", c.try_lock(&z, false).map_err(|e| e.to_string()));
        c.lock = Some(z);
        println!("  {:?}", c.unlock(false).map_err(|e| e.to_string()));
        println!("LIST UNCHANGED {}", c.list().unwrap() == before);
    }

    /// The lock file older versions of the app wrote is read, and remembering a new lock keeps the old ones.
    #[test]
    fn older_locks_stay_remembered() {
        let dir = std::env::temp_dir().join(format!("gta6save-locks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(lock_path(&dir), r#"{"xuid":"1","ext":"old","uploaded":true}"#).unwrap();
        remember_lock(&dir, "1", "new", false);
        remember_lock(&dir, "1", "new", true); // the same lock again: changed, not added
        let ext = |d: &Path| read_locks(d).iter().map(|l| l["ext"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(ext(&dir), ["new", "old"]);
        assert_eq!(read_locks(&dir)[0]["uploaded"], true);
        forget_lock(&dir, "new");
        assert_eq!(ext(&dir), ["old"]);
        forget_lock(&dir, "old");
        assert!(!lock_path(&dir).exists());
        std::fs::write(lock_path(&dir), "not json").unwrap();
        assert!(read_locks(&dir).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
