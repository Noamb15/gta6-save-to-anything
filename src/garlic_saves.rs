//! garlicsaves.com for a normal PS5: the keys for a Data Transfer, and unlocking the saves that came over.
//!
//! The person approves this app once on the website (`Site::ask`). The site then gives a key that only works for this
//! app on this PC and that can be taken back there. It uses the requests the site documents for other apps
//! (garlicsaves.com/api/docs); the key goes to that site and nowhere else.

use crate::consoles::{Fix, Trouble};
use crate::{files, places, xbox};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const SITE: &str = "https://garlicsaves.com";
/// What the website calls this app where the person approves it.
const NAME: &str = "GTA 6 Save to Anything";
const MAX_REPLY: u64 = 2 * 1024 * 1024 * 1024;
/// More than this is sent in parts.
const PART: usize = 10 * 1024 * 1024;
/// How long to wait for the keys: the PS5 waits meanwhile.
const KEYS_WAIT: Duration = Duration::from_secs(9 * 60);
const UNLOCK_WAIT: Duration = Duration::from_secs(60 * 60);

type Res<T> = std::result::Result<T, Trouble>;

/// What a long request is told and asked while it goes on.
pub struct Going<'a> {
    pub say: &'a (dyn Fn(String) + Sync),
    pub stopped: &'a (dyn Fn() -> bool + Sync),
}

impl Going<'_> {
    fn rest(&self, d: Duration) -> Res<()> {
        let end = Instant::now() + d;
        while Instant::now() < end {
            if (self.stopped)() {
                return Err(stopped());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }
}

pub fn stopped() -> Trouble {
    trouble("Stopped", &["Nothing on your PS5 or this PC was changed."], Fix::Sync)
}

fn trouble(title: &str, steps: &[&str], fix: Fix) -> Trouble {
    Trouble { title: title.into(), steps: steps.iter().map(|s| s.to_string()).collect(), detail: String::new(), fix }
}

fn said(mut t: Trouble, what: &str) -> Trouble {
    t.detail = format!("GarlicSaves said: {}", what.chars().filter(|c| !c.is_control()).take(300).collect::<String>());
    t
}

fn no_internet(e: &str) -> Trouble {
    let mut t = trouble("garlicsaves.com isn't answering", &["Check your internet connection.", "Open garlicsaves.com in your browser. If it doesn't open there either, it's down: try again later."], Fix::TryAgain);
    t.detail = e.chars().take(200).collect();
    t
}

fn not_connected() -> Trouble {
    trouble("GarlicSaves needs your OK again", &["The approval is gone or was taken back.", "Press Connect GarlicSaves and approve this app once more."], Fix::Connect)
}

fn too_busy(e: &str) -> Trouble {
    said(trouble("GarlicSaves can't take more saves right now", &["It's a free service, and volunteers' consoles do the work. Try again later."], Fix::TryAgain), e)
}

/// The approval, kept beside the app's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Login {
    key: String,
    installation: String,
    pub name: String,
}

fn login_file() -> PathBuf {
    places::settings_base().join("gta6-ps5-to-victory").join("garlicsaves.json")
}

impl Login {
    pub fn load() -> Option<Login> {
        let v: Value = serde_json::from_slice(&std::fs::read(login_file()).ok()?).ok()?;
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        Some(Login { key: s("key"), installation: s("installation"), name: s("name") }).filter(|l| !l.key.is_empty())
    }
    fn save(&self) -> Res<()> {
        let f = login_file();
        let write = || -> std::io::Result<()> {
            if let Some(d) = f.parent() {
                std::fs::create_dir_all(d)?;
            }
            let mut o = std::fs::OpenOptions::new();
            o.create(true).truncate(true).write(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600); // only for this user
            std::io::Write::write_all(&mut o.open(&f)?, json!({"key": self.key, "installation": self.installation, "name": self.name}).to_string().as_bytes())
        };
        write().map_err(|e| Trouble::pc(e.into()))
    }
    pub fn forget() {
        let _ = std::fs::remove_file(login_file());
    }
}

/// The code on screen while the person approves the app on the website.
#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub code: String,
    pub url: String,
    device: String,
    every: Duration,
    pub until: Instant,
}

pub struct Site {
    base: String,
    http: ureq::Agent,
    login: Option<Login>,
}

struct Answer {
    status: u16,
    /// what "Retry-After" says
    later: Option<u64>,
    body: Vec<u8>,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
    fn error(&self) -> String {
        match self.json()["error"].as_str() {
            Some(e) if !e.is_empty() => e.to_string(),
            _ => format!("HTTP {}", self.status),
        }
    }
}

/// A page of the site itself, so nothing else is ever opened from its answer.
fn own_page(base: &str, url: &str) -> bool {
    url.strip_prefix(base).is_some_and(|r| r.is_empty() || r.starts_with(['/', '?'])) && url.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\'' | b'<' | b'>' | b'\\'))
}

impl Site {
    pub fn new(login: Option<Login>) -> Site {
        // GTA6SAVE_FAKE_GARLICSAVES: tests and pictures use a stand-in on this PC
        let base = std::env::var("GTA6SAVE_FAKE_GARLICSAVES").ok().filter(|f| f.starts_with("http://127.0.0.1:")).unwrap_or_else(|| SITE.into());
        let http = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0) // the key must not go anywhere else
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_global(Some(Duration::from_secs(300)))
            .build()
            .into();
        Site { base, http, login }
    }

    fn call(&self, method: &str, path: &str, token: &str, once: &str, kind: &str, body: &[u8]) -> std::result::Result<Answer, String> {
        let mut b = ureq::http::Request::builder().method(method).uri(format!("{}{path}", self.base)).header("User-Agent", "gta6-save-to-anything");
        if let Some(l) = &self.login {
            b = b.header("X-Worker-Key", &l.key).header("X-Installation-Id", &l.installation);
        }
        for (name, v) in [("X-Job-Token", token), ("Idempotency-Key", once), ("Content-Type", kind)] {
            if !v.is_empty() {
                b = b.header(name, v);
            }
        }
        let bad = |e: ureq::http::Error| e.to_string();
        let r = if method == "GET" { self.http.run(b.body(()).map_err(bad)?) } else { self.http.run(b.body(body).map_err(bad)?) };
        let mut r = r.map_err(|e| e.to_string())?;
        let later = r.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse().ok());
        Ok(Answer { status: r.status().as_u16(), later, body: r.body_mut().with_config().limit(MAX_REPLY).read_to_vec().map_err(|e| e.to_string())? })
    }

    /// Asks again when the internet or the site was away for a moment.
    fn steady(&self, g: &Going, method: &str, path: &str, token: &str, kind: &str, body: &[u8]) -> Res<Answer> {
        for n in 0.. {
            if (g.stopped)() {
                return Err(stopped());
            }
            let last = n == 4;
            match self.call(method, path, token, "", kind, body) {
                Ok(a) if a.status == 429 && !last => g.rest(Duration::from_secs(a.later.unwrap_or(10).clamp(3, 120)))?,
                Ok(a) if a.status >= 500 && !last => g.rest(Duration::from_secs(2 << n))?,
                Ok(a) if matches!(a.status, 401 | 403) => {
                    return Err(said(not_connected(), &a.error()));
                }
                Ok(a) if a.status >= 400 => return Err(refused(&a.error())),
                Ok(a) => return Ok(a),
                Err(e) if last => return Err(no_internet(&e)),
                Err(_) => g.rest(Duration::from_secs(2 << n))?,
            }
        }
        unreachable!()
    }

    // -- the approval -------------------------------------------------------------------------
    pub fn ask(&self) -> Res<Code> {
        let a = self.call("POST", "/api/v1/device/code", "", "", "application/json", json!({"name": NAME}).to_string().as_bytes()).map_err(|e| no_internet(&e))?;
        let v = a.json();
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let (code, device) = (s("user_code"), s("device_code"));
        if a.status >= 400 || code.is_empty() || device.is_empty() {
            return Err(refused(&a.error()));
        }
        let url = Some(s("verification_uri_complete")).filter(|u| own_page(&self.base, u)).unwrap_or_else(|| s("verification_uri"));
        if !own_page(&self.base, &url) {
            return Err(refused("the page to approve this app isn't on garlicsaves.com"));
        }
        Ok(Code {
            code,
            url,
            device,
            every: Duration::from_secs(v["interval"].as_u64().unwrap_or(3).clamp(3, 30)),
            until: Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(600).clamp(60, 3600)),
        })
    }

    /// Waits until the person approved it, and keeps the approval.
    pub fn wait(&mut self, c: &Code, g: &Going) -> Res<()> {
        let mut lost = 0;
        while Instant::now() < c.until {
            g.rest(c.every)?;
            let a = match self.call("POST", "/api/v1/device/token", "", "", "application/json", json!({"device_code": c.device}).to_string().as_bytes()) {
                Ok(a) => a,
                Err(e) if lost > 5 => return Err(no_internet(&e)),
                Err(_) => {
                    lost += 1;
                    continue;
                }
            };
            lost = 0;
            match a.status {
                200 => {
                    let v = a.json();
                    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
                    let l = Login { key: s("worker_key"), installation: s("installation_id"), name: s("username") };
                    if l.key.is_empty() {
                        return Err(refused("no key came with the approval"));
                    }
                    l.save()?;
                    self.login = Some(l);
                    return Ok(());
                }
                202 => {}
                429 | 500.. => g.rest(Duration::from_secs(a.later.unwrap_or(5).clamp(3, 60)))?,
                403 => return Err(trouble("You didn't approve this app on GarlicSaves", &["To use it, press Connect GarlicSaves and approve it there."], Fix::Connect)),
                _ => break,
            }
        }
        Err(trouble("The code is too old now", &["Press Connect GarlicSaves for a new one."], Fix::Connect))
    }

    // -- the jobs -----------------------------------------------------------------------------
    /// Sends a job and waits for it. Gives back what it made.
    fn job(&self, what: &str, fields: &[(&str, &str)], attached: &[(String, Vec<u8>)], limit: Duration, g: &Going) -> Res<Vec<u8>> {
        let end = Instant::now() + limit;
        let (kind, body) = form(fields, attached);
        let once = xbox::new_uuid(); // so an answer that got lost doesn't make a second job
        let mut lost = 0;
        let v = loop {
            if (g.stopped)() {
                return Err(stopped());
            }
            let pause = match self.call("POST", "/api/v1/jobs", "", &once, &kind, &body) {
                Ok(a) if a.status < 300 => break a.json(),
                Ok(a) if matches!(a.status, 401 | 403) => return Err(said(not_connected(), &a.error())),
                Ok(a) if a.status == 429 && a.error().to_lowercase().contains("daily") => return Err(too_busy(&a.error())),
                Ok(a) if a.status == 429 || a.status >= 500 => {
                    let pause = Duration::from_secs(a.later.unwrap_or(20).clamp(3, 120));
                    if Instant::now() + pause >= end {
                        return Err(too_busy(&a.error()));
                    }
                    (g.say)("GarlicSaves is full right now. Waiting for a free place…".into());
                    pause
                }
                Ok(a) => return Err(refused(&a.error())),
                Err(e) if lost > 3 => return Err(no_internet(&e)),
                Err(_) => {
                    lost += 1;
                    Duration::from_secs(2 << lost)
                }
            };
            g.rest(pause)?;
        };
        let (id, token) = (v["job_id"].as_str().unwrap_or(""), v["job_token"].as_str().unwrap_or(""));
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
            return Err(refused("the job has no number"));
        }
        loop {
            let a = self.steady(g, "GET", &format!("/api/v1/jobs/{id}"), token, "", &[])?;
            let v = a.json();
            match v["status"].as_str().unwrap_or("") {
                "done" => break,
                "failed" => return Err(refused(v["error"].as_str().unwrap_or("it failed"))),
                "queued" => (g.say)(match (v["queue_position"].as_u64(), v["queue_total"].as_u64()) {
                    (Some(n @ 1..), Some(all)) if all >= n => format!("{what} In line at GarlicSaves: {n} of {all}."),
                    (Some(n @ 1..), _) => format!("{what} In line at GarlicSaves: number {n}."),
                    _ => format!("{what} In line at GarlicSaves."),
                }),
                _ => (g.say)(what.to_string()),
            }
            if Instant::now() > end {
                return Err(too_busy("no answer in time"));
            }
            g.rest(Duration::from_secs(if cfg!(test) { 1 } else { 2 }))?;
        }
        Ok(self.steady(g, "GET", &format!("/api/v1/jobs/{id}/result"), token, "", &[])?.body)
    }

    /// The keys of one connection to the PS5, from what both sides said at its start (16 bytes each).
    pub fn keys(&self, said_by_both: &[u8; 32], g: &Going) -> Res<[u8; 40]> {
        let (a, b) = (hex(&said_by_both[..16]), hex(&said_by_both[16..]));
        let r = self.job("Getting the key for your PS5.", &[("operation", "ppr_derive"), ("client_value", &a), ("server_value", &b)], &[], KEYS_WAIT, g)?;
        let v: Value = serde_json::from_slice(&r).unwrap_or(Value::Null);
        let mut out = Vec::new();
        for (name, size) in [("key1", 16), ("key2", 16), ("nonce1", 4), ("nonce2", 4)] {
            out.extend(v[name].as_str().and_then(unhex).filter(|k| k.len() == size).ok_or_else(|| refused(&format!("{name} is missing")))?);
        }
        out.try_into().map_err(|_| refused("the keys have a wrong size"))
    }

    /// Unlocks PS5 saves. Gives back a zip.
    pub fn unlock(&self, saves: Vec<(String, Vec<u8>)>, g: &Going) -> Res<Vec<u8>> {
        let all: usize = saves.iter().map(|s| s.1.len()).sum();
        let mut fields = vec![("operation", "decrypt".to_string()), ("include_sce_sys", "true".into()), ("platform", "ps5".into())];
        let mut direct = Vec::new();
        if all <= PART {
            direct = saves;
        } else {
            let (mut ids, mut sent) = (Vec::new(), 0);
            for (name, data) in &saves {
                let start = json!({"filename": name, "total_size": data.len(), "chunk_size": PART}).to_string();
                let v = self.steady(g, "POST", "/api/upload/init", "", "application/json", start.as_bytes())?.json();
                let id = v["upload_id"].as_str().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))).ok_or_else(|| refused("the upload has no number"))?.to_string();
                for (n, part) in data.chunks(PART).enumerate() {
                    (g.say)(format!("Sending your saves to GarlicSaves: {} of {} MB.", sent >> 20, all.div_ceil(1 << 20)));
                    self.steady(g, "POST", &format!("/api/upload/{id}/chunk/{n}"), "", "application/octet-stream", part)?;
                    sent += part.len();
                }
                self.steady(g, "POST", &format!("/api/upload/{id}/complete"), "", "", &[])?;
                ids.push(id);
            }
            fields.push(("upload_ids", json!(ids).to_string()));
        }
        let fields: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let zip = self.job("Unlocking your saves.", &fields, &direct, UNLOCK_WAIT, g)?;
        if !files::is_zip(&zip) {
            return Err(refused("the answer isn't a zip"));
        }
        Ok(zip)
    }
}

fn refused(e: &str) -> Trouble {
    let low = e.to_lowercase();
    if ["queue", "busy", "too many", "suspended", "limit"].iter().any(|w| low.contains(w)) {
        return too_busy(e);
    }
    said(trouble("GarlicSaves couldn't do it", &["Press Try again.", "If it happens again, tell me on GitHub, with the line below."], Fix::TryAgain), e)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// A web form with files.
fn form(fields: &[(&str, &str)], attached: &[(String, Vec<u8>)]) -> (String, Vec<u8>) {
    let mark = format!("----gta6save{}", hex(&xbox::random_bytes(16)));
    let mut b = Vec::new();
    for (k, v) in fields {
        b.extend(format!("--{mark}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").bytes());
    }
    for (name, data) in attached {
        let name: String = name.chars().filter(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\\')).collect();
        b.extend(format!("--{mark}\r\nContent-Disposition: form-data; name=\"files\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").bytes());
        b.extend(data);
        b.extend(b"\r\n");
    }
    b.extend(format!("--{mark}--\r\n").bytes());
    (format!("multipart/form-data; boundary={mark}"), b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_sites_own_pages_are_opened() {
        for ok in ["https://garlicsaves.com/device", "https://garlicsaves.com/device?code=AB-12", "https://garlicsaves.com"] {
            assert!(own_page(SITE, ok), "{ok}");
        }
        for bad in ["https://garlicsaves.com.evil.com/", "https://garlicsaves.com@evil.com/", "http://garlicsaves.com/device", "", "https://garlicsaves.com/a\" & calc", "file:///c:/x.exe"] {
            assert!(!own_page(SITE, bad), "{bad}");
        }
    }

    #[test]
    fn keys_and_forms() {
        assert_eq!(unhex("00ff10"), Some(vec![0, 255, 16]));
        assert!(unhex("0").is_none() && unhex("zz").is_none() && unhex("éé").is_none());
        assert_eq!(hex(&[0, 255, 16]), "00ff10");
        let (kind, b) = form(&[("operation", "decrypt")], &[("sdimg_A\"\r\n".into(), b"\x00\x01".to_vec())]);
        let mark = kind.split("boundary=").nth(1).unwrap();
        let text = String::from_utf8_lossy(&b).to_string();
        assert!(text.contains("name=\"operation\"\r\n\r\ndecrypt\r\n") && text.contains("filename=\"sdimg_A\"\r\n") && text.contains("\r\n\r\n\0\x01\r\n"));
        assert!(text.ends_with(&format!("--{mark}--\r\n")));
    }

    #[test]
    fn a_full_site_is_not_a_mistake() {
        assert_eq!(refused("Queue is closed").title, too_busy("").title);
        assert_ne!(refused("Bad file").title, too_busy("").title);
        assert_eq!(refused("Bad\nfile").detail, "GarlicSaves said: Badfile");
    }
}
