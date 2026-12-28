//! A normal PS5 (no jailbreak) in Auto Sync: its GTA VI saves come to this PC with one press on the PS5's power button.
//!
//! The PS5 hands them over itself, with its Data Transfer (ps5_link.rs). garlicsaves.com gives the keys for that and
//! unlocks the saves (garlic_saves.rs). It only happens when the person presses "Sync my PS5", because the PS5 restarts
//! at the end.
//!
//! Nothing is ever written to the PS5. Saves that couldn't be unlocked yet stay on this PC, so the person doesn't have
//! to press the PS5's button again for them.

use crate::consoles::{self, Fix, Job, Me, Next, Snap, State, Trouble, Voice, Work};
use crate::garlic::{self, Player};
use crate::garlic_saves::{stopped, Going, Login, Site};
use crate::ps5_link::{Entry, Fault, Ps5Link, User};
use crate::victory_to_ps5::Edition;
use crate::{files, places};
use serde_json::{json, Value};
use std::net::{Ipv4Addr, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Where a PS5 says whether it is on (the port Remote Play uses for it).
const ASK_PORT: u16 = 9302;
/// How long the PS5 is kept waiting while the person says whose saves they want.
const PICK: Duration = Duration::from_secs(4 * 60);
/// The names of the zips in Documents start with this.
const START: &str = "PS5 saves ";

type Res<T> = std::result::Result<T, Trouble>;

/// What the person typed on the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Set {
    /// empty: the app looks for the PS5
    pub address: String,
    pub account: String,
    pub player: Option<(String, String)>,
}

fn trouble(title: &str, steps: &[&str], fix: Fix) -> Trouble {
    Trouble { title: title.into(), steps: steps.iter().map(|s| s.to_string()).collect(), detail: String::new(), fix }
}

fn pc(e: std::io::Error) -> Trouble {
    Trouble::pc(e.into())
}

// ---------------------------------------------------------------------------------------------
// The PS5 in the home network
// ---------------------------------------------------------------------------------------------
#[derive(Clone, Debug, PartialEq)]
struct Found {
    address: String,
    name: String,
    /// false: in rest mode
    on: bool,
}

fn read_answer(text: &str, from: &str) -> Option<Found> {
    let on = match text.lines().next()?.split(' ').nth(1)? {
        "200" => true,
        "620" => false,
        _ => return None,
    };
    let field = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')).map(|v| v.trim().chars().filter(|c| !c.is_control()).take(40).collect::<String>());
    (field("host-type")? == "PS5").then(|| Found { address: from.to_string(), name: field("host-name").unwrap_or_else(|| "PS5".into()), on })
}

/// Asks everybody in the home network.
fn ask_network(stop: &dyn Fn() -> bool) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let Ok(s) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else { return out };
    let _ = (s.set_broadcast(true), s.set_read_timeout(Some(Duration::from_millis(200))));
    let end = Instant::now() + Duration::from_secs(4);
    let mut again = Instant::now();
    let mut b = [0u8; 2048];
    while Instant::now() < end && !stop() {
        if Instant::now() >= again {
            let _ = s.send_to(b"SRCH * HTTP/1.1\ndevice-discovery-protocol-version:00030010\n", (Ipv4Addr::BROADCAST, ASK_PORT));
            again = Instant::now() + Duration::from_secs(1); // one can get lost
        }
        let Ok((n, from)) = s.recv_from(&mut b) else { continue };
        if let Some(f) = read_answer(&String::from_utf8_lossy(&b[..n]), &from.ip().to_string()) {
            if !out.iter().any(|o| o.address == f.address) {
                out.push(f);
            }
        }
    }
    out
}

fn sleeping() -> Trouble {
    trouble("Your PS5 is in rest mode", &["Turn it on, and wait for its home screen.", "Then press Try again."], Fix::TryAgain)
}

/// The PS5's address: the typed one, or the only PS5 in the home network.
fn address(typed: &str, stop: &dyn Fn() -> bool) -> Res<Ipv4Addr> {
    let not_v4 = || trouble("I can't find a PS5 with that name", &["Type its address in numbers in step 3. On the PS5: Settings, Network, Connection Status, View Connection Status, \"IPv4 Address\"."], Fix::Address);
    if typed.trim().is_empty() {
        let v = ask_network(stop);
        return match &v[..] {
            [one] if one.on => one.address.parse().map_err(|_| not_v4()),
            [_] => Err(sleeping()),
            [] => Err(trouble(
                "I can't find your PS5 by myself",
                &["Check that the PS5 is on, and on the same home network as this PC. If this PC uses a VPN, turn it off.", "Or type its address in step 3. On the PS5: Settings, Network, Connection Status, View Connection Status, \"IPv4 Address\"."],
                Fix::Address,
            )),
            all => {
                let names = all.iter().map(|f| format!("{} is {}", f.name, f.address)).collect::<Vec<_>>().join(", ");
                Err(trouble("There is more than one PS5 here", &[&format!("Type the address of yours in step 3: {names}.")], Fix::Address))
            }
        };
    }
    let a = garlic::address(typed)?;
    let ip = |s: std::net::SocketAddr| if let std::net::IpAddr::V4(v) = s.ip() { Some(v) } else { None };
    a.to_socket_addrs().ok().and_then(|mut v| v.find_map(ip)).ok_or_else(not_v4)
}

/// The numbers the typed PSN account ID can stand for. Written with 16 letters and digits it is read from the front
/// first; some tools write it from the back.
fn accounts(text: &str) -> Vec<u64> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    let t = t.strip_prefix("0x").unwrap_or(&t);
    let v: Vec<u64> = if t.len() == 16 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
        u64::from_str_radix(t, 16).map(|n| vec![n, n.swap_bytes()]).unwrap_or_default()
    } else if (17..=20).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()) {
        t.parse().map(|n| vec![n]).unwrap_or_default()
    } else {
        Vec::new()
    };
    v.into_iter().filter(|n| *n != 0).collect()
}

/// The typed text can be a PSN account ID.
pub fn is_account(text: &str) -> bool {
    !accounts(text).is_empty()
}

fn no_account() -> Trouble {
    trouble("Type your PSN account ID", &["It's the account ID of your profile on garlicsaves.com: 16 letters and digits. It isn't your online name.", "You only do this once."], Fix::Address)
}

fn no_saves() -> Trouble {
    trouble("No GTA VI save on this PS5 yet", &["Start GTA VI on the PS5 and make a save in the game.", "Quit the game, then press Sync my PS5 again."], Fix::Sync)
}

/// What went wrong on the way to the PS5.
fn meaning(f: Fault) -> Trouble {
    let detail = match &f {
        Fault::Refused(n) => format!("The PS5 said: {n:#x}"),
        Fault::Odd(e) | Fault::Pc(e) => e.chars().filter(|c| !c.is_control()).take(300).collect(),
        _ => String::new(),
    };
    let mut t = match f {
        Fault::Stopped => return stopped(),
        Fault::Asleep => sleeping(),
        Fault::NotPressed => trouble("The power button wasn't pressed in time", &["Press Try again, and stay near the PS5.", "When this app says so, press the PS5's power button once, until it beeps."], Fix::TryAgain),
        Fault::Refused(0x11) => trouble("Your PS5 doesn't know this account", &["Check the PSN account ID in step 2. It has to be the account you play GTA VI with.", "That account has to be on this PS5."], Fix::Address),
        Fault::Refused(0x6) => trouble("Your PS5 refused", &["Sign in to PSN on the PS5, with the account you play GTA VI with. It may ask for a system update first.", "Then press Try again."], Fix::TryAgain),
        Fault::NoAnswer => trouble(
            "Your PS5 isn't answering",
            &["Check that the PS5 is on and shows its home screen, without a game open.", "Check that the PS5 and this PC are on the same home network. If this PC uses a VPN, turn it off.", "If you typed an address in step 3, check it: the PS5 can get a new one."],
            Fix::TryAgain,
        ),
        Fault::CutOff => trouble("The connection to your PS5 was cut off", &["If the PS5 still shows Data Transfer, turn it off and on again.", "If it happens again, connect the PS5 with a cable or move it closer to the Wi-Fi."], Fix::TryAgain),
        Fault::Pc(_) => trouble("This PC couldn't save a file it needs", &["Check that this PC has free space.", "Then press Try again."], Fix::TryAgain),
        Fault::Refused(_) | Fault::Keys | Fault::Odd(_) => trouble("The PS5 couldn't send its saves", &["If the PS5 still shows Data Transfer, turn it off and on again.", "Install the newest system software on the PS5, then press Try again.", "If it happens again, tell me on GitHub, with the line below."], Fix::TryAgain),
    };
    t.detail = detail;
    t
}

/// The players with GTA VI saves on the PS5, with the number of their entry.
fn players(entries: &[Entry], users: &[User]) -> Vec<(Player, u32)> {
    let mut out: Vec<(Player, u32)> = Vec::new();
    for e in entries.iter().filter(|e| e.kind == 3 && e.size > 0) {
        let parts: Vec<&str> = e.path.trim_matches('/').split('/').collect();
        let ["user", "home", uid, "savedata_prospero", title] = parts[..] else { continue };
        let (Ok(n), 8, true) = (u32::from_str_radix(uid, 16), uid.len(), Edition::from_id(title).is_some()) else { continue };
        let name = users.iter().find(|u| u.id == n).map(|u| u.name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Player {}", out.len() + 1));
        out.push((Player { uid: uid.into(), name, title: title.into() }, e.id));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// What stays on this PC
// ---------------------------------------------------------------------------------------------
fn own_folder() -> PathBuf {
    places::settings_base().join("gta6-ps5-to-victory")
}

/// Saves that came from the PS5 and are still locked.
#[derive(Clone, Debug, PartialEq)]
struct Copy {
    who: Player,
}

fn who_from(v: &Value) -> Option<Player> {
    let s = |k: &str| v[k].as_str().map(String::from);
    Some(Player { uid: s("uid")?, name: s("name")?, title: s("title")? })
}

impl Copy {
    fn dir() -> PathBuf {
        own_folder().join("ps5-copy")
    }
    fn waiting() -> Option<Copy> {
        let v: Value = serde_json::from_slice(&std::fs::read(Copy::dir().join("copy.json")).ok()?).ok()?;
        Some(Copy { who: who_from(&v)? })
    }
    fn files() -> Res<Vec<(String, Vec<u8>)>> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(Copy::dir()).map_err(pc)?.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if consoles::slot_of(&n).is_some() {
                out.push((n, std::fs::read(e.path()).map_err(pc)?));
            }
        }
        out.sort();
        Ok(out)
    }
    fn done() {
        let _ = std::fs::remove_dir_all(Copy::dir());
    }
    /// The description is written last, so half a copy never counts.
    fn keep(who: &Player, from: &Path, names: &[String]) -> Res<()> {
        Copy::done();
        let to = Copy::dir();
        std::fs::create_dir_all(&to).map_err(pc)?;
        for n in names {
            std::fs::copy(from.join(n), to.join(n)).map_err(pc)?;
        }
        std::fs::write(to.join("copy.json"), json!({"uid": who.uid, "name": who.name, "title": who.title}).to_string()).map_err(pc)
    }
}

pub fn saves_folder() -> PathBuf {
    places::user_folder("Documents").unwrap_or_else(|| PathBuf::from(".")).join("GTA6 Save to Anything").join("PS5 saves")
}

fn key(who: &Player) -> String {
    format!("ps5n:{}:{}", who.title, who.uid).to_lowercase()
}

/// The last saves that came, so an emulator that was busy then still gets them after the app was closed.
fn last() -> Option<(Snap, chrono::DateTime<chrono::Local>)> {
    let v: Value = serde_json::from_slice(&std::fs::read(own_folder().join("ps5-last.json")).ok()?).ok()?;
    let who = who_from(&v)?;
    let zip = saves_folder().join(Path::new(v["zip"].as_str()?).file_name()?);
    let (saves, broken) = consoles::read_ps5_saves(&zip).ok()?;
    let time = chrono::DateTime::from_timestamp(v["time"].as_i64()?, 0)?.with_timezone(&chrono::Local);
    Some((Snap { key: key(&who), who: who.name, saves, broken }, time))
}

// ---------------------------------------------------------------------------------------------
// The thread
// ---------------------------------------------------------------------------------------------
struct Side {
    me: Me,
    voice: Voice,
    set: Set,
    login: Option<Login>,
    had: bool,
}

pub(crate) fn run(me: Me, set: Set) {
    let voice = me.voice();
    let mut s = Side { voice, me, set, login: Login::load(), had: false };
    s.tell();
    if let Some((snap, time)) = last() {
        s.had = true;
        s.me.read_at(snap, time);
    }
    s.rest();
    if Copy::waiting().is_some() && s.login.is_some() {
        let r = s.unlock();
        s.over(r);
    }
    loop {
        let r = match s.me.wait(Duration::from_secs(3600)) {
            Next::Stop => return,
            Next::Job(Job::Fix(Fix::Sync)) => s.sync(),
            Next::Job(Job::Fix(Fix::TryAgain)) => if Copy::waiting().is_some() { s.unlock() } else { s.sync() },
            Next::Job(Job::Fix(Fix::Connect)) => s.connect(),
            Next::Job(Job::Fix(Fix::Disconnect)) => {
                Login::forget();
                s.login = None;
                Ok(())
            }
            _ => continue,
        };
        s.over(r);
    }
}

impl Side {
    /// What the card shows beside the state.
    fn tell(&self) {
        self.voice.garlic(self.login.as_ref().map(|l| l.name.clone()), Copy::waiting().is_some());
    }
    /// Nothing goes on.
    fn rest(&self) {
        self.voice.say(if self.had { State::Ready } else { State::Idle });
    }
    fn over(&mut self, r: Res<()>) {
        self.tell();
        self.me.forget_jobs(); // pressed twice is meant once
        match r {
            Err(t) if t != stopped() => self.voice.say(State::Trouble(t)),
            _ => self.rest(),
        }
    }

    fn connect(&mut self) -> Res<()> {
        self.voice.fresh();
        self.voice.say(State::Busy("Asking GarlicSaves for a code…".into(), String::new()));
        let mut site = Site::new(None);
        let code = site.ask()?;
        self.voice.say(State::Code(code.clone()));
        let v = self.voice.clone();
        site.wait(&code, &Going { say: &|_| {}, stopped: &|| v.stopped() })?;
        self.login = Login::load();
        if Copy::waiting().is_some() { self.unlock() } else { Ok(()) }
    }

    fn login(&self) -> Res<Login> {
        self.login.clone().ok_or_else(|| trouble("First connect GarlicSaves", &["Press Connect GarlicSaves and approve this app there. You only do this once."], Fix::Connect))
    }

    fn sync(&mut self) -> Res<()> {
        self.voice.fresh();
        self.copy()?;
        self.tell();
        self.unlock()
    }

    /// The saves come from the PS5 to this PC, still locked.
    fn copy(&mut self) -> Res<()> {
        let v = self.voice.clone();
        let busy = |a: &str, b: &str| v.say(State::Busy(a.into(), b.into()));
        let site = Site::new(Some(self.login()?));
        let ids = accounts(&self.set.account);
        if ids.is_empty() {
            return Err(no_account());
        }
        busy("Looking for your PS5…", "Leave the PS5 on its home screen.");
        let stop = || v.stopped();
        let host = address(&self.set.address, &stop)?;
        if stop() {
            return Err(stopped());
        }
        const CONNECTING: &str = "Connecting to your PS5…";
        busy(CONNECTING, "Leave the PS5 on its home screen.");
        let why = Mutex::new(None::<Trouble>);
        let keys = |q: &[u8; 32]| match site.keys(q, &Going { say: &|t| busy(CONNECTING, &t), stopped: &stop }) {
            Ok(k) => Some(k),
            Err(t) => {
                if let Ok(mut w) = why.lock() {
                    *w = Some(t);
                }
                None
            }
        };
        let failed = |f: Fault| match f {
            Fault::Keys => why.lock().ok().and_then(|mut w| w.take()).unwrap_or_else(|| meaning(Fault::Keys)),
            f => meaning(f),
        };
        let mut link = None;
        for (n, id) in ids.iter().enumerate() {
            match Ps5Link::open(host, *id, &keys, &|| v.say(State::Press), &stop) {
                Ok(l) => {
                    link = Some(l);
                    break;
                }
                Err(Fault::Refused(0x11)) if n + 1 < ids.len() => {}
                Err(f) => return Err(failed(f)),
            }
        }
        let mut link = link.ok_or_else(|| meaning(Fault::Refused(0x11)))?;
        busy("Your PS5 is connected", "It makes a list of its saves. This can take a few minutes.");
        let (entries, users) = link.list().map_err(failed)?;
        let all = players(&entries, &users);
        let picked = self.set.player.as_ref().and_then(|(u, t)| all.iter().find(|p| p.0.uid == *u && p.0.title == *t));
        let one = match (&all[..], picked) {
            (_, Some(p)) => Some(p.clone()),
            ([one], _) => Some(one.clone()),
            ([], _) => None,
            _ => {
                v.say(State::Pick(all.iter().map(|p| p.0.clone()).collect()));
                let p = self.picked()?;
                self.set.player = Some((p.uid.clone(), p.title.clone()));
                all.iter().find(|a| a.0 == p).cloned()
            }
        };
        let Some((who, entry)) = one else {
            let _ = link.finish();
            return Err(no_saves());
        };
        let work = Work::new("ps5n")?;
        let mut told = Instant::now();
        busy("Copying your saves…", "Leave the PS5 on.");
        // only the saves the game loads: the PS5 also keeps an older copy of each
        let names = link
            .fetch(entry, &work.0, &|n| consoles::slot_of(n).is_some(), &mut |n, so_far, size| {
                if told.elapsed() > Duration::from_millis(200) {
                    told = Instant::now();
                    let slot = consoles::slot_of(n).map(|s| crate::auto_sync::slot_name(&s, "")).unwrap_or_default();
                    busy("Copying your saves…", &format!("{slot}: {} of {} MB. Leave the PS5 on.", so_far >> 20, size.div_ceil(1 << 20)));
                }
            })
            .map_err(failed)?;
        if !names.is_empty() {
            Copy::keep(&who, &work.0, &names)?;
        }
        busy("Your saves are on this PC", "The PS5 restarts now.");
        let _ = link.finish(); // they are here, however it says goodbye
        if names.is_empty() { Err(no_saves()) } else { Ok(()) }
    }

    fn picked(&self) -> Res<Player> {
        let end = Instant::now() + PICK;
        while Instant::now() < end {
            match self.me.wait(Duration::from_millis(200)) {
                Next::Stop => return Err(stopped()),
                Next::Job(Job::Player(p)) => return Ok(p),
                _ if self.voice.stopped() => return Err(stopped()),
                _ => {}
            }
        }
        Err(trouble("You didn't say whose saves to sync", &["Press Try again, and pick your name when I ask."], Fix::TryAgain))
    }

    /// garlicsaves.com unlocks what came, and Auto Sync gets it.
    fn unlock(&mut self) -> Res<()> {
        self.voice.fresh();
        let Some(c) = Copy::waiting() else { return Err(no_saves()) };
        let v = self.voice.clone();
        let say = |t: String| v.say(State::Busy("GarlicSaves unlocks your saves…".into(), format!("{t} You can use your PS5 again.")));
        say("Sending them.".into());
        let locked = Copy::files()?;
        let sent: Vec<String> = locked.iter().filter_map(|f| consoles::slot_of(&f.0)).collect();
        let zip = Site::new(Some(self.login()?)).unlock(locked, &Going { say: &say, stopped: &|| v.stopped() })?;

        let (dir, now) = (saves_folder(), chrono::Local::now());
        std::fs::create_dir_all(&dir).map_err(pc)?;
        let file = files::free_name(&dir.join(format!("{START}{}.zip", now.format("%Y-%m-%d %H-%M-%S"))));
        std::fs::write(&file, &zip).map_err(pc)?;
        let (saves, mut broken) = consoles::read_ps5_saves(&file)?;
        broken.extend(sent);
        broken.retain(|s| !saves.contains_key(s));
        consoles::tidy(&dir, START);
        let w = &c.who;
        let about = json!({"uid": w.uid, "name": w.name, "title": w.title, "time": now.timestamp(), "zip": file.file_name().unwrap_or_default().to_string_lossy()});
        std::fs::write(own_folder().join("ps5-last.json"), about.to_string()).map_err(pc)?;
        Copy::done();
        self.had = true;
        self.me.read_pressed(Snap { key: key(w), who: w.name.clone(), saves, broken });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_ids() {
        assert_eq!(accounts("0123456789abcdef"), [0x0123456789abcdef, 0xefcdab8967452301]);
        assert_eq!(accounts(" 0x0123 4567 89AB CDEF ")[0], 0x0123456789abcdef);
        assert_eq!(accounts("1234567890123456789"), [1234567890123456789]);
        for bad in ["", "Tommy", "0000000000000000", "12345", "99999999999999999999", "0123456789abcdeg"] {
            assert!(!is_account(bad), "{bad}");
        }
    }

    #[test]
    fn what_a_ps5_says() {
        let on = "HTTP/1.1 200 Ok\nhost-id:AABBCCDDEEFF\nhost-type:PS5\nhost-name:Living room\nhost-request-port:997\n";
        assert_eq!(read_answer(on, "192.168.1.20"), Some(Found { address: "192.168.1.20".into(), name: "Living room".into(), on: true }));
        assert!(!read_answer("HTTP/1.1 620 Server Standby\nhost-type:PS5\n", "a").unwrap().on);
        assert_eq!(read_answer("HTTP/1.1 200 Ok\nhost-type:PS4\n", "a"), None);
        assert_eq!(read_answer("hello", "a"), None);
    }

    #[test]
    fn whose_saves() {
        let e = |id, path: &str, kind, size| Entry { id, path: path.into(), kind, size };
        let v = players(
            &[
                e(3, "/user/home/1a2b3c4d/savedata_prospero/PPSA01547/", 3, 9),
                e(4, "/user/home/1a2b3c4d/savedata_prospero/PPSA00001/", 3, 9),
                e(5, "/user/app/PPSA01547/", 1, 9),
                e(6, "/user/home/../savedata_prospero/PPSA38500/", 3, 9),
                e(7, "/user/home/00000002/savedata_prospero/PPSA38500", 3, 9),
                e(8, "/user/home/00000003/savedata_prospero/PPSA38500/", 3, 0),
            ],
            &[User { id: 0x1a2b3c4d, name: "Tommy".into() }],
        );
        assert_eq!(v.iter().map(|(p, id)| (p.name.as_str(), *id)).collect::<Vec<_>>(), [("Tommy", 3), ("Player 2", 7)]);
    }

    #[test]
    fn every_fault_says_what_helps() {
        for f in [Fault::NoAnswer, Fault::Asleep, Fault::NotPressed, Fault::Refused(0x11), Fault::Refused(6), Fault::Refused(9), Fault::CutOff, Fault::Keys, Fault::Pc("x".into()), Fault::Odd("y".into())] {
            assert!(!meaning(f).steps.is_empty());
        }
        assert_eq!(meaning(Fault::Stopped), stopped());
        assert_eq!(meaning(Fault::Refused(9)).detail, "The PS5 said: 0x9");
    }
}
