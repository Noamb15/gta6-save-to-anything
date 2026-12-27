//! Garlic SaveMgr on a jailbroken PS5, over the home network (its web page's own requests, port 8082).
//!
//! Reading: every GTA VI save of one player, decrypted. Writing: one save folder at a time, with the same requests
//! in the same order as Garlic's IMPORT page sends for a zip. Garlic builds a new save file next to the old one and
//! only then swaps them, so a stopped import leaves the old save where it was.
//!
//! It only talks to the address the person typed, which has to be in the home network.

use crate::consoles::{Fix, Trouble};
use crate::files::{self, ZipEntry};
use crate::victory_to_ps5::{sfo_number, sfo_string, Edition};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

pub const PORT: u16 = 8082;
/// The oldest Garlic SaveMgr whose requests were read for this.
pub const GARLIC: &str = "Garlic SaveMgr 2.0.8";
/// No save zip is bigger.
const MAX_REPLY: u64 = 2 * 1024 * 1024 * 1024;

type Res<T> = std::result::Result<T, Trouble>;

// ---------------------------------------------------------------------------------------------
// What can go wrong, and what helps
// ---------------------------------------------------------------------------------------------
fn trouble(title: &str, steps: &[&str], fix: Fix) -> Trouble {
    Trouble { title: title.into(), steps: steps.iter().map(|s| s.to_string()).collect(), detail: String::new(), fix }
}

const OPEN_GARLIC: &str = "Open Garlic SaveMgr on your PS5 first. It has to be opened again after every restart of the PS5.";

pub fn no_address() -> Trouble {
    trouble("Type your PS5's address", &["On the PS5, open Settings, Network, Connection Status, View Connection Status.", "Copy the \"IPv4 Address\" from there. It looks like 192.168.1.20."], Fix::Address)
}

fn bad_address(why: &str) -> Trouble {
    trouble(
        why,
        &["On the PS5, open Settings, Network, Connection Status, View Connection Status.", "Type the \"IPv4 Address\" exactly as it is there. It's four numbers with dots, like 192.168.1.20."],
        Fix::Address,
    )
}

/// The PS5 is there, but nothing listens.
fn not_open() -> Trouble {
    trouble(
        "Garlic SaveMgr isn't open on your PS5",
        &[OPEN_GARLIC, "Wait until the PS5 shows the message \"Garlic SaveMgr: port 8082\".", "Come back here. The app finds it by itself."],
        Fix::TryAgain,
    )
}

fn no_answer() -> Trouble {
    trouble(
        "Your PS5 isn't answering",
        &[
            OPEN_GARLIC,
            "Check that the PS5 is on and not in rest mode.",
            "Check that the PS5 and this PC are on the same home network. If this PC uses a VPN, turn it off.",
            "Check the address: the PS5 can get a new one. It's in Settings, Network, Connection Status, View Connection Status.",
        ],
        Fix::TryAgain,
    )
}

fn cut_off() -> Trouble {
    trouble(
        "The connection to your PS5 was cut off",
        &["Check that the PS5 is still on and Garlic SaveMgr is still open.", "If it happens again, connect the PS5 with a cable or move it closer to the Wi-Fi."],
        Fix::TryAgain,
    )
}

fn not_garlic() -> Trouble {
    trouble(
        "Something answered, but it isn't Garlic SaveMgr",
        &["Check the address: it may belong to another device.", "Close other PS5 tools that use port 8082.", OPEN_GARLIC],
        Fix::TryAgain,
    )
}

fn too_old() -> Trouble {
    trouble("Your Garlic SaveMgr is too old for this", &[&format!("Get {GARLIC} or newer on the PS5."), "Restart the PS5, open the new Garlic SaveMgr, and come back here."], Fix::TryAgain)
}

fn busy() -> Trouble {
    trouble(
        "Garlic SaveMgr is busy with something else",
        &["Is Garlic's page open in a browser? Let it finish there, or press Cancel there.", "If nothing is running, close Garlic SaveMgr on the PS5 and open it again."],
        Fix::TryAgain,
    )
}

/// `backups`: the person uses Garlic's own backups.
fn watcher_off(backups: bool) -> Trouble {
    let mut t = trouble(
        "One switch in Garlic is still off",
        &["Garlic SaveMgr can tell this app when you quit GTA VI, but its \"auto backup\" switch is off.", "Press the button below, and this app turns it on for you."],
        Fix::TurnOnWatcher,
    );
    if backups {
        t.steps.push("Garlic will then also make its own backups after each game, in the places you chose in it.".into());
    }
    t
}

fn no_saves() -> Trouble {
    trouble(
        "No GTA VI save on this PS5 yet",
        &["Start GTA VI on the PS5 and make a save in the game.", "Quit the game, then press Try again."],
        Fix::TryAgain,
    )
}

fn damaged_zip() -> Trouble {
    trouble("The saves didn't arrive in one piece", &["Press Try again.", "If it happens again, restart Garlic SaveMgr on the PS5."], Fix::TryAgain)
}

fn mixed_players() -> Trouble {
    trouble(
        "Garlic mixed up the saves of two players",
        &["More than one player on this PS5 has GTA VI saves, and this Garlic SaveMgr doesn't say whose is whose. Nothing was changed.", "Get the newest Garlic SaveMgr, or take the USB drive with GTA VI saves out of the PS5, and try again."],
        Fix::TryAgain,
    )
}

/// Garlic answered with an error of its own.
fn garlic_said(e: &str) -> Trouble {
    let low = e.to_ascii_lowercase();
    if low.contains("encrypt/decrypt") {
        return busy();
    }
    if low.contains("no saves found") {
        return no_saves();
    }
    let mut t = if low.contains("errno=28") || low.contains("no space") || low.contains("allocat") {
        trouble("Your PS5 has no room for the save", &["Free some space on the PS5's own storage (a few GB).", "Restart Garlic SaveMgr on the PS5, then press Try again."], Fix::TryAgain)
    } else if low.contains("shutting down") {
        not_open()
    } else {
        trouble("Garlic SaveMgr couldn't do it", &["Restart the PS5, open Garlic SaveMgr again, then press Try again.", "If it happens again, tell me on GitHub, with the line below."], Fix::TryAgain)
    };
    t.detail = format!("Garlic said: {}", e.chars().filter(|c| !c.is_control()).take(300).collect::<String>());
    t
}

// ---------------------------------------------------------------------------------------------
// The address
// ---------------------------------------------------------------------------------------------
/// "192.168.1.20:8082" from what the person typed or pasted ("http://192.168.1.20:8082/", " 192.168.1.20 ").
pub fn address(text: &str) -> Res<String> {
    let t = text.trim().to_ascii_lowercase();
    let t = t.strip_prefix("http://").or_else(|| t.strip_prefix("https://")).unwrap_or(&t);
    let t = t.split(['/', '?', '#']).next().unwrap_or("").replace([',', ' '], if t.contains(',') { "." } else { "" });
    if t.is_empty() {
        return Err(no_address());
    }
    let (host, port) = match t.split_once(':') {
        None => (t.as_str(), PORT),
        Some((h, p)) => (h, p.parse().ok().filter(|p| *p > 0).ok_or_else(|| bad_address("The number after the : isn't right"))?),
    };
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        let o = ip.octets();
        // 100.64.0.0/10: what home VPNs like Tailscale give
        let home = ip.is_private() || ip.is_loopback() || ip.is_link_local() || (o[0] == 100 && (64..128).contains(&o[1]));
        if !home || (o[3] == 0 || o[3] == 255) {
            return Err(bad_address("That address isn't in your home network"));
        }
        return Ok(format!("{ip}:{port}"));
    }
    if host.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return Err(bad_address("That address isn't complete"));
    }
    // a name the router gives, like "ps5" or "ps5.local"
    let name = host.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    let local = !host.contains('.') || [".local", ".lan", ".home", ".localdomain", ".home.arpa"].iter().any(|e| host.ends_with(e));
    if name && local {
        return Ok(format!("{host}:{port}"));
    }
    Err(bad_address("That isn't a PS5's address"))
}

// ---------------------------------------------------------------------------------------------
// The requests
// ---------------------------------------------------------------------------------------------
/// One player with GTA VI saves on the PS5, in one edition of the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player {
    /// the PS5's number for the player, as in its folder names
    pub uid: String,
    pub name: String,
    pub title: String,
}

impl Player {
    /// "Tommy (US / Europe)"
    pub fn label(&self) -> String {
        let place = Edition::from_id(&self.title).map(|e| e.place()).unwrap_or("");
        format!("{} ({place})", self.name)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// Garlic looks which game runs, so `running` can be trusted
    pub watching: bool,
    /// the game that runs now, or nothing
    pub running: String,
    /// changes when a game was started or closed
    pub event: i64,
    /// the person set up backups in Garlic
    pub backups: bool,
    /// a game was closed just now, and Garlic waits until its save is written
    pub settling: bool,
}

impl Status {
    pub fn plays_gta(&self) -> bool {
        Edition::from_id(&self.running).is_some()
    }
    /// An error while Garlic doesn't look which game runs: then nobody can say whether it's safe.
    pub fn sure(self) -> Res<Status> {
        if self.watching { Ok(self) } else { Err(watcher_off(self.backups)) }
    }
}

/// One line of Garlic's list of saves.
#[derive(Clone, Debug)]
struct Listed {
    title: String,
    name: String,
    uid: String,
    usb: bool,
    ps5: bool,
}

pub struct Garlic {
    base: String,
    quick: ureq::Agent,
    slow: ureq::Agent,
}

fn agent(answer: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None) // the PS5 is in the home network
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(answer)))
        .build()
        .into()
}

/// What a failed request means.
fn lost(e: ureq::Error) -> Trouble {
    use std::io::ErrorKind::*;
    match e {
        ureq::Error::Io(e) => match e.kind() {
            ConnectionRefused => not_open(),
            ConnectionReset | ConnectionAborted | BrokenPipe | UnexpectedEof => cut_off(),
            _ => no_answer(),
        },
        ureq::Error::Timeout(ureq::Timeout::Connect | ureq::Timeout::Resolve) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => no_answer(),
        ureq::Error::Timeout(_) => cut_off(),
        // it talks, but not like a web server
        ureq::Error::Protocol(_) | ureq::Error::Http(_) => not_garlic(),
        _ => cut_off(),
    }
}

fn part(s: &str) -> String {
    crate::xbox::quote(s, "")
}

impl Garlic {
    pub fn new(typed: &str) -> Res<Garlic> {
        let to = address(typed)?;
        // GTA6SAVE_FAKE_PS5: tests and pictures use a stand-in on this PC, whatever address is typed
        let to = std::env::var("GTA6SAVE_FAKE_PS5").ok().filter(|f| f.starts_with("127.0.0.1:")).unwrap_or(to);
        Ok(Garlic { base: format!("http://{to}"), quick: agent(20), slow: agent(600) })
    }

    fn ask(&self, a: &ureq::Agent, method: &str, path: &str, job: Option<&str>, body: Option<(&str, &[u8])>) -> Res<(u16, Vec<u8>)> {
        let mut b = ureq::http::Request::builder().method(method).uri(format!("{}{path}", self.base));
        if let Some(id) = job {
            b = b.header("X-Garlic-Transfer", id);
        }
        let sent = match body {
            Some((kind, data)) => a.run(b.header("Content-Type", kind).body(data).map_err(|_| not_garlic())?),
            None if method == "POST" => a.run(b.body(&[][..]).map_err(|_| not_garlic())?),
            None => a.run(b.body(()).map_err(|_| not_garlic())?),
        };
        let mut r = sent.map_err(lost)?;
        let status = r.status().as_u16();
        Ok((status, r.body_mut().with_config().limit(MAX_REPLY).read_to_vec().map_err(lost)?))
    }

    /// An answer in JSON. Garlic says "error" in it when something went wrong.
    fn json(&self, a: &ureq::Agent, method: &str, path: &str, job: Option<&str>, body: Option<(&str, &[u8])>) -> Res<Value> {
        let (status, b) = self.ask(a, method, path, job, body)?;
        let v: Value = serde_json::from_slice(&b).map_err(|_| not_garlic())?;
        if let Some(e) = v["error"].as_str().filter(|e| !e.is_empty()) {
            return Err(if e == "Not found" { too_old() } else { garlic_said(e) });
        }
        if status != 200 {
            return Err(not_garlic());
        }
        Ok(v)
    }

    pub fn status(&self) -> Res<Status> {
        let v = self.json(&self.quick, "GET", "/api/cloud/auto_status", None, None)?;
        let (Some(on), Some(auto), Some(running)) = (v["cloud_enabled"].as_bool(), v["auto_enabled"].as_bool(), v["current_title"].as_str()) else { return Err(not_garlic()) };
        Ok(Status {
            watching: on && auto && v["watcher_running"].as_bool() == Some(true),
            backups: on,
            running: running.to_string(),
            event: v["last_event"].as_i64().unwrap_or(0),
            settling: v["last_result"].as_str().is_some_and(|r| r.starts_with("Detected title close")),
        })
    }

    /// Turns on Garlic's look at the running game. Everything else in its settings stays, and where there were no
    /// settings yet, every place for backups stays off.
    pub fn watch_games(&self) -> Res<()> {
        let v = self.json(&self.quick, "GET", "/api/settings/cloud", None, None)?;
        let had = v["exists"].as_bool().unwrap_or(false);
        let wrong = v["config_error"].as_str().filter(|e| !e.is_empty() && !e.starts_with("Cannot read"));
        if let Some(e) = wrong {
            let mut t = trouble(
                "Garlic's backup settings have a mistake",
                &["Open Garlic's page in a browser: http:// and your PS5's address, then :8082", "Go to Settings, fix or turn off the backup that is wrong, and press Save.", "Come back here and press Try again."],
                Fix::TryAgain,
            );
            t.detail = garlic_said(e).detail;
            return Err(t);
        }
        let mut c = if had && v["config"].is_object() {
            v["config"].clone()
        } else {
            json!({"provider": "ftp", "watch_titles": [], "auto_backup": {"poll_seconds": 5, "settle_seconds": 15},
                   "backup_targets": {"local": {"enabled": false}, "usb": {"enabled": false}, "ftp": {"enabled": false}, "google_drive": {"enabled": false}}})
        };
        // a cloud backup that was off stays without a place to go to
        if had && c["enabled"] != true {
            for t in ["local", "usb", "ftp", "google_drive"] {
                c["backup_targets"][t]["enabled"] = json!(false);
            }
        }
        c["enabled"] = json!(true);
        c["auto_backup"]["enabled"] = json!(true);
        c["auto_backup"]["auto_enabled"] = json!(true);
        self.json(&self.quick, "POST", "/api/settings/cloud", None, Some(("application/json", c.to_string().as_bytes())))?;
        // it looks at its settings every 5 seconds
        for _ in 0..8 {
            if self.status()?.watching {
                return Ok(());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        let mut t = garlic_said("the switch stayed off");
        t.steps[0] = "Open Garlic's page in a browser, go to Settings, turn on Cloud backup and Auto backup, and press Save.".into();
        Err(t)
    }

    fn list(&self) -> Res<Vec<Listed>> {
        let v = self.json(&self.slow, "GET", "/api/saves", None, None)?;
        let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
        let all = v["saves"].as_array().ok_or_else(not_garlic)?;
        Ok(all.iter().map(|x| Listed { title: s(x, "title_id"), name: s(x, "save_name"), uid: s(x, "uid"), usb: x["usb"] == true, ps5: x["type"] == "ps5" }).collect())
    }

    /// The players with GTA VI saves on this PS5.
    pub fn players(&self) -> Res<Vec<Player>> {
        let mut out: Vec<Player> = Vec::new();
        for l in self.list()? {
            if l.ps5 && !l.usb && !l.uid.is_empty() && Edition::from_id(&l.title).is_some() && !out.iter().any(|p| p.uid == l.uid && p.title == l.title) {
                out.push(Player { uid: l.uid, name: String::new(), title: l.title });
            }
        }
        if out.is_empty() {
            return Err(no_saves());
        }
        // a name with a quote in it breaks Garlic's answer: then they are numbered
        let names = self.json(&self.quick, "GET", "/api/users", None, None).unwrap_or(Value::Null);
        for (i, p) in out.iter_mut().enumerate() {
            let name = names["users"].as_array().into_iter().flatten().find(|u| u["id"] == p.uid.as_str()).and_then(|u| u["name"].as_str());
            p.name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Player {}", i + 1));
        }
        Ok(out)
    }

    /// Writes the player's saves, decrypted, into a zip like Garlic's own "Export All Decrypted". Gives back the
    /// save folders that are on the PS5 but couldn't be read.
    pub fn export(&self, who: &Player, to: &Path) -> Res<BTreeSet<String>> {
        let listed: Vec<Listed> = self.list()?.into_iter().filter(|l| l.title == who.title).collect();
        if !listed.iter().any(|l| l.uid == who.uid && !l.usb) {
            return Err(no_saves());
        }
        let (status, b) = self.ask(&self.slow, "GET", &format!("/api/export_title_dec?id={}&uid={}", part(&who.title), part(&who.uid)), None, None)?;
        if !files::is_zip(&b) {
            let e = serde_json::from_slice::<Value>(&b).ok().and_then(|v| v["error"].as_str().map(String::from));
            return Err(match e {
                Some(e) => garlic_said(&e),
                None if status == 200 && b.is_empty() => cut_off(),
                None => not_garlic(),
            });
        }
        let folders = folders(files::read_zip(&b).map_err(|_| damaged_zip())?);
        let mine = match whose(folders, &listed, &who.uid) {
            Whose::Sure(f) => f,
            // a newer Garlic sends one player's saves: asked for a player that doesn't exist, it has none
            Whose::IfNewer(f) if self.sends_one_player(&who.title)? => f,
            _ => return Err(mixed_players()),
        };
        let missing = listed.iter().filter(|l| l.uid == who.uid && !l.usb && !mine.iter().any(|f| f.name == l.name)).map(|l| l.name.clone()).collect();
        let now = files::zip_now();
        let mut out: Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> = Vec::new();
        for f in &mine {
            for (path, data) in &f.files {
                out.push((format!("{}/{}/{path}", who.title, f.name), false, zip::CompressionMethod::Deflated, now, data));
            }
        }
        files::write_zip(to, &out).map_err(Trouble::pc)?;
        Ok(missing)
    }

    /// Whether this Garlic knows the "uid" of an export (the ones up to 2.0.8 send everybody's saves).
    fn sends_one_player(&self, title: &str) -> Res<bool> {
        let (_, b) = self.ask(&self.slow, "GET", &format!("/api/export_title_dec?id={}&uid=nobody", part(title)), None, None)?;
        Ok(serde_json::from_slice::<Value>(&b).is_ok_and(|v| v["error"].as_str().is_some_and(|e| e.starts_with("No saves found"))))
    }

    /// Puts one decrypted save folder into the PS5, the way Garlic's IMPORT does. `go`: asked right before the old
    /// save is replaced; an error from it stops the import.
    pub fn import(&self, who: &Player, f: &Folder, go: &dyn Fn() -> Res<()>) -> Res<()> {
        let sfo = f.files.iter().find(|(n, _)| n.eq_ignore_ascii_case("sce_sys/param.sfo")).map(|(_, d)| d.as_slice()).unwrap_or(&[]);
        let blocks = (sfo_number(sfo, "SAVEDATA_BLOCKS"), sfo_number(sfo, "SYSTEM_BLOCKS").unwrap_or(0));
        let ours = sfo_string(sfo, "TITLE_ID").is_some_and(|t| t == who.title) && sfo_string(sfo, "SAVEDATA_DIRECTORY").is_some_and(|d| format!("sdimg_{d}") == f.name);
        let (Some(save @ 1..), system, true) = (blocks.0, blocks.1, ours) else {
            return Err(garlic_said("the save's own description (param.sfo) doesn't fit it"));
        };
        // the size of the PS5's save file, as Garlic's page works it out
        let all = save + system;
        let shape = json!({"schema_version": 1, "platform": "PS5", "title_id": who.title, "original_image_size_bytes": all * 65536,
            "pfs": {"version": 2, "block_size_bytes": 65536, "block_count": all, "mode_raw": 13, "backup_header_count": 1, "fs_ext": system}});
        let parts: Vec<&(String, Vec<u8>)> = f.files.iter().filter(|(n, _)| !matches!(n.to_ascii_lowercase().as_str(), "chives.json" | "chives.dat" | "ps5image" | "ps5key" | "ps5param" | "ps5param_size")).collect();
        let size: usize = parts.iter().map(|(_, d)| d.len()).sum();

        let v = self.json(&self.quick, "POST", "/api/transfer_begin", None, None)?;
        let id = v["id"].as_str().filter(|i| i.len() == 16 && i.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(too_old)?.to_string();
        let job = Some(id.as_str());
        let done = (|| {
            self.json(&self.slow, "POST", &format!("/api/create_pfs?size={size}"), job, Some(("application/json", shape.to_string().as_bytes())))?;
            for (name, data) in &parts {
                let r = self.json(&self.slow, "POST", &format!("/api/upload_file?name={}", part(name)), job, Some(("application/octet-stream", data)))?;
                if r["ok"] != true || r["size"].as_u64() != Some(data.len() as u64) {
                    return Err(cut_off());
                }
            }
            // only a save that is there is replaced
            let c = self.json(&self.quick, "GET", &format!("/api/import_check?uid={}", part(&who.uid)), job, None)?;
            if c["exists"] != true || c["title_id"] != who.title.as_str() || c["dir_name"].as_str().map(|d| format!("sdimg_{d}")).as_ref() != Some(&f.name) {
                return Err(trouble("That save isn't on your PS5 any more", &["Save once in that slot on the PS5, then quit the game."], Fix::TryAgain));
            }
            go()?;
            let r = self.json(&self.slow, "GET", &format!("/api/import_finish?uid={}", part(&who.uid)), job, None)?;
            if r["ok"] != true {
                return Err(garlic_said("the import didn't finish"));
            }
            Ok(())
        })();
        // closes the job: after an error Garlic throws its half-made save file away
        let end = if done.is_ok() { "/api/transfer_end" } else { "/api/transfer_cancel" };
        let closed = self.json(&self.slow, "POST", end, job, None);
        done.and(closed.map(|_| ()))
    }
}

// ---------------------------------------------------------------------------------------------
// The exported zip
// ---------------------------------------------------------------------------------------------
/// One save folder of the PS5 ("sdimg_SAVEDATASARC0000") with its files (paths inside it).
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub name: String,
    pub files: Vec<(String, Vec<u8>)>,
}

/// The save folders in a zip, in its order. Two players' saves have the same names, one after the other: a new
/// folder starts when the name changes or a file comes again.
pub fn folders(entries: Vec<ZipEntry>) -> Vec<Folder> {
    let mut out: Vec<Folder> = Vec::new();
    for e in entries.into_iter().filter(|e| !e.is_dir) {
        let mut parts = e.name.split('/');
        let Some(name) = parts.find(|p| p.starts_with("sdimg_")) else { continue };
        let path = parts.collect::<Vec<_>>().join("/");
        if path.is_empty() {
            continue;
        }
        let name = name.to_string();
        match out.last_mut() {
            Some(f) if f.name == name && !f.files.iter().any(|(p, _)| *p == path) => f.files.push((path, e.data)),
            _ => out.push(Folder { name, files: vec![(path, e.data)] }),
        }
    }
    out
}

#[derive(Debug, PartialEq)]
enum Whose {
    Sure(Vec<Folder>),
    /// right only when this Garlic sends one player's saves
    IfNewer(Vec<Folder>),
    Unknown,
}

/// The folders that belong to `uid`. Newer Garlic versions send only those; older ones send everybody's, in the
/// order of the list.
fn whose(all: Vec<Folder>, listed: &[Listed], uid: &str) -> Whose {
    let is = |l: &Listed| l.uid == uid && !l.usb;
    let same = |l: &[&Listed]| all.iter().map(|f| &f.name).eq(l.iter().map(|l| &l.name));
    if same(&listed.iter().collect::<Vec<_>>()) {
        return Whose::Sure(all.into_iter().zip(listed).filter(|(_, l)| is(l)).map(|(f, _)| f).collect());
    }
    // some couldn't be opened: fine for names that only this player has
    let others: BTreeSet<&String> = listed.iter().filter(|l| !is(l)).map(|l| &l.name).collect();
    let mine: Vec<&Listed> = listed.iter().filter(|l| is(l)).collect();
    let own: BTreeSet<&String> = mine.iter().map(|l| &l.name).collect();
    if own.is_disjoint(&others) {
        return Whose::Sure(all.iter().filter(|f| own.contains(&f.name)).cloned().collect());
    }
    let names: BTreeSet<&String> = all.iter().map(|f| &f.name).collect();
    if names.len() == all.len() && names.is_subset(&own) {
        return Whose::IfNewer(all);
    }
    Whose::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_addresses() {
        for (typed, want) in [
            ("192.168.1.20", "192.168.1.20:8082"),
            (" http://192.168.1.20:8082/ ", "192.168.1.20:8082"),
            ("10.0.0.7:9000", "10.0.0.7:9000"),
            ("192,168,1,20", "192.168.1.20:8082"),
            ("PS5.local", "ps5.local:8082"),
            ("ps5", "ps5:8082"),
        ] {
            assert_eq!(address(typed).unwrap(), want, "{typed}");
        }
        for (typed, title) in [
            ("", "Type your PS5's address"),
            ("192.168.1", "That address isn't complete"),
            ("192.168.1.300", "That address isn't complete"),
            ("8.8.8.8", "That address isn't in your home network"),
            ("192.168.1.255", "That address isn't in your home network"),
            ("192.168.1.20:ps5", "The number after the : isn't right"),
            ("example.com", "That isn't a PS5's address"),
        ] {
            assert_eq!(address(typed).unwrap_err().title, title, "{typed}");
        }
    }

    fn entry(name: &str, n: u8) -> ZipEntry {
        ZipEntry { name: name.into(), is_dir: false, method: zip::CompressionMethod::Stored, modified: None, data: vec![n] }
    }
    fn listed(name: &str, uid: &str) -> Listed {
        Listed { title: "PPSA01547".into(), name: name.into(), uid: uid.into(), usb: uid.is_empty(), ps5: true }
    }

    #[test]
    fn players_are_never_mixed_up() {
        let old = || folders(vec![entry("P/sdimg_A/chives.json", 1), entry("P/sdimg_A/x", 1), entry("P/sdimg_A/chives.json", 2), entry("P/sdimg_A/x", 2), entry("P/sdimg_B/x", 2)]);
        assert_eq!(old().len(), 3);
        let l = [listed("sdimg_A", "u1"), listed("sdimg_A", "u2"), listed("sdimg_B", "u2")];
        let sure = |v: Whose| match v {
            Whose::Sure(v) => v.iter().map(|f| format!("{}{}", f.name, f.files[0].1[0])).collect::<Vec<_>>().join(" "),
            Whose::IfNewer(_) => "if newer".into(),
            Whose::Unknown => "unknown".into(),
        };
        assert_eq!(sure(whose(old(), &l, "u1")), "sdimg_A1");
        assert_eq!(sure(whose(old(), &l, "u2")), "sdimg_A2 sdimg_B2");
        // two folders for three saves: an old Garlic that couldn't open one, or a new one that sends u2's
        let short = folders(vec![entry("P/sdimg_A/x", 9), entry("P/sdimg_B/x", 2)]);
        assert_eq!(sure(whose(short.clone(), &l, "u1")), "unknown");
        assert_eq!(sure(whose(short, &l, "u2")), "if newer");
        // alone on the PS5, one save can't be opened
        let l = [listed("sdimg_A", "u1"), listed("sdimg_B", "u1")];
        assert_eq!(sure(whose(folders(vec![entry("P/sdimg_B/x", 5)]), &l, "u1")), "sdimg_B5");
    }
}
