//! The PS5's own "Data Transfer" screen, over the home network: how a PS5 hands its saves to another device.
//!
//! A search over UDP finds the console, a "command" connection asks for the approval (the person presses the PS5's
//! power button), and a "data" connection brings the list of what is there and the files of the entries asked for.
//! Everything after the first 64 bytes of a connection is encrypted; the keys come from outside this module.
//!
//! Written from a description of the protocol, without any other program's code. Nothing that comes from the network
//! is trusted: every size, count and index is checked before it is used.

use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_128_GCM};
use ring::rand::{SecureRandom, SystemRandom};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    /// nothing at that address, or it can't be connected
    NoAnswer,
    /// rest mode
    Asleep,
    /// the button wasn't pressed in time
    NotPressed,
    /// the approval's result code
    Refused(u32),
    /// the connection ended, or the PS5 went silent for longer than it ever should
    CutOff,
    /// the `keys` function gave none (it keeps its own reason)
    Keys,
    /// `stop` said so
    Stopped,
    /// this PC couldn't write a file
    Pc(String),
    /// anything the protocol doesn't allow
    Odd(String),
}

type Res<T> = Result<T, Fault>;

/// One thing the PS5 can hand over. `kind` 3 = the saves of one game of one user.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: u32,
    pub path: String,
    pub kind: i64,
    /// its size on the PS5, 0 when the PS5 doesn't say
    pub size: u64,
}

/// `name` is empty when the PS5 has no name that may be shown.
#[derive(Debug, Clone, PartialEq)]
pub struct User {
    pub id: u32,
    pub name: String,
}

/// pc_value || ps5_value -> the 40 bytes. None: Fault::Keys. Can take minutes. `stop` can't interrupt it from
/// outside, so it has to look at the same signal itself.
pub type Keys<'a> = &'a (dyn Fn(&[u8; 32]) -> Option<[u8; 40]> + Sync);
type Stop<'a> = &'a (dyn Fn() -> bool + Sync);

/// How long one wait lasts before `stop` is asked again.
const TICK: Duration = Duration::from_millis(200);
/// The longest time without a byte on a connection.
const QUIET: Duration = Duration::from_secs(310);
/// For the button. The PS5 itself gives up after about 5 minutes. (The tests don't wait as long.)
const PRESS: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 310 });
/// For the PS5 to put its list together.
const PREPARE: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 600 });
/// The data port opens this long after the approval at the latest. Until then it may also take a connection and drop it.
const DATA_PORT: Duration = Duration::from_secs(if cfg!(test) { 15 } else { 120 });
/// For the command port to open again after a wrong hardware number.
const COMMAND_AGAIN: Duration = Duration::from_secs(10);
const CONNECT: Duration = Duration::from_secs(5);
const CONNECT_AGAIN: Duration = Duration::from_secs(2);
/// A request is tiny: when it doesn't leave in this time, nobody takes it.
const SEND: Duration = Duration::from_secs(30);
/// A PS5 that restarts may be gone without closing the connection.
const GOODBYE: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 30 });

/// The largest encrypted part of a record.
const MAX_RECORD: u64 = 0x40_0000;
const MAX_SENT: usize = 0x20_0000;
const MAX_LIST: u64 = 256 << 20;
const MAX_FILE: u64 = 1 << 30;
const MAX_FILES: usize = 4096;
/// An answer that only says yes or no.
const MAX_SMALL: u64 = 1 << 20;

const APPROVE: u8 = 0x91;
const END: u8 = 0x94;
const PREPARE_LIST: u8 = 0xA0;
const GET: u8 = 0xB2;

fn odd<T>(what: impl Into<String>) -> Res<T> {
    Err(Fault::Odd(what.into()))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

fn pause(time: Duration, stop: Stop) -> Res<()> {
    let end = Instant::now() + time;
    loop {
        if stop() {
            return Err(Fault::Stopped);
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        std::thread::sleep(left.min(TICK));
    }
}

// ---------------------------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------------------------
/// What the approval needs to know about the PS5.
#[derive(Debug, PartialEq)]
struct Console {
    host_id: [u8; 6],
    firmware: u32,
}

impl Console {
    /// 0x14230000 -> 0x140
    fn version(&self) -> u16 {
        ((self.firmware >> 24) << 4) as u16
    }
}

/// The PS5's answer to a search: a status, then `name:value` lines.
struct Reply {
    status: u32,
    lines: Vec<(String, String)>,
}

impl Reply {
    fn read(b: &[u8]) -> Option<Reply> {
        let text = String::from_utf8_lossy(b);
        let mut lines = text.lines();
        let mut first = lines.next()?.split_whitespace();
        first.next().filter(|w| w.starts_with("HTTP/"))?;
        let status = first.next()?.parse().ok()?;
        let lines = lines.filter_map(|l| l.split_once(':')).map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
        Some(Reply { status, lines })
    }
    fn get(&self, name: &str) -> Option<&str> {
        self.lines.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
    /// The value as one number, when it is exactly `digits` hex digits.
    fn hex(&self, name: &str, digits: usize) -> Option<u128> {
        let v = self.get(name).filter(|v| v.len() == digits && v.bytes().all(|b| b.is_ascii_hexdigit()))?;
        u128::from_str_radix(v, 16).ok()
    }
    fn console(&self) -> Option<Console> {
        let id = self.hex("host-id", 12)?.to_be_bytes();
        Some(Console { host_id: id[10..].try_into().ok()?, firmware: self.hex("system-version", 8)? as u32 })
    }
}

/// Sends one search word up to `tries` times, 2 s apart, until an answer comes that `take` wants. None: 5 s went by
/// after the first or 2 s after the last. Anything from another address is ignored.
fn search(udp: &UdpSocket, to: (Ipv4Addr, u16), word: &str, tries: u32, stop: Stop, take: &mut dyn FnMut(&Reply) -> bool) -> Res<(Option<Reply>, u32)> {
    let text = format!("{word} * HTTP/1.1\ndevice-discovery-protocol-version:00030000\n");
    let begin = Instant::now();
    let end = begin + Duration::from_secs(5).max(Duration::from_secs(2) * tries);
    let (mut sent, mut buf) = (0, [0u8; 4096]);
    while Instant::now() < end {
        if stop() {
            return Err(Fault::Stopped);
        }
        if sent < tries && begin.elapsed() >= Duration::from_secs(2) * sent {
            udp.send_to(text.as_bytes(), to).map_err(|_| Fault::NoAnswer)?;
            sent += 1;
        }
        match udp.recv_from(&mut buf) {
            Ok((n, from)) if from.ip() == IpAddr::V4(to.0) => match Reply::read(&buf[..n]) {
                Some(r) if take(&r) => return Ok((Some(r), sent)),
                Some(_) => {}
                None => return odd(format!("the answer to {word} has no status ({n} bytes)")),
            },
            Ok(_) => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            // Windows says here that nothing listens yet; the PS5 may still come
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    Ok((None, sent))
}

fn discover(host: Ipv4Addr, port: u16, stop: Stop) -> Res<(Console, Vec<SocketAddr>)> {
    let udp = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|_| Fault::NoAnswer)?;
    udp.set_read_timeout(Some(TICK)).map_err(|_| Fault::NoAnswer)?;
    let awake = |r: &Reply, word: &str| match r.status {
        200 => Ok(()),
        620 => Err(Fault::Asleep),
        s => odd(format!("{word} was answered with status {s}")),
    };
    let (found, sent) = search(&udp, (host, port), "SRCH", 3, stop, &mut |_| true)?;
    let found = found.ok_or(Fault::NoAnswer)?;
    awake(&found, "SRCH")?;
    let Some(console) = found.console() else { return odd("the PS5 didn't give its host-id and system-version in the known form") };
    // an answer to an earlier SRCH can still come in: it looks the same, but without the address
    let mut late = sent.saturating_sub(1);
    let (launched, _) = search(&udp, (host, port), "LAUNCH4", 1, stop, &mut |r| {
        let old = late > 0 && r.status == 200 && r.get("host-address").is_none();
        late -= old as u32;
        !old
    })?;
    let mut v6 = None;
    if let Some(r) = launched {
        awake(&r, "LAUNCH4")?;
        v6 = r.hex("host-address", 32).map(Ipv6Addr::from_bits);
    }
    Ok((console, addresses(host, v6, &|| interface_to(host))))
}

/// Where to connect, in this order. The ports are filled in later.
fn addresses(host: Ipv4Addr, v6: Option<Ipv6Addr>, interface: &dyn Fn() -> Option<u32>) -> Vec<SocketAddr> {
    let real = v6.filter(|a| a.to_ipv4_mapped().is_none() && !a.is_unspecified() && !a.is_loopback() && !a.is_multicast());
    let v6 = real.and_then(|a| {
        let scope = if a.is_unicast_link_local() { interface()? } else { 0 };
        Some(SocketAddr::V6(SocketAddrV6::new(a, 0, 0, scope)))
    });
    v6.into_iter().chain([SocketAddr::from((host, 0))]).collect()
}

/// The number of the network interface that leads to `host`.
#[cfg(windows)]
fn interface_to(host: Ipv4Addr) -> Option<u32> {
    let mut index = 0;
    // SAFETY: the address goes in by value, and `index` is a u32 that outlives the call.
    let error = unsafe { windows_sys::Win32::NetworkManagement::IpHelper::GetBestInterface(u32::from_ne_bytes(host.octets()), &mut index) };
    (error == 0 && index != 0).then_some(index)
}

#[cfg(target_os = "linux")]
fn interface_to(host: Ipv4Addr) -> Option<u32> {
    let name = route(&std::fs::read_to_string("/proc/net/route").ok()?, host)?;
    std::fs::read_to_string(format!("/sys/class/net/{name}/ifindex")).ok()?.trim().parse().ok()
}

#[cfg(not(any(windows, target_os = "linux")))]
fn interface_to(_: Ipv4Addr) -> Option<u32> {
    None
}

/// The interface in Linux's route table: the most exact route wins, then the smallest metric.
#[cfg(any(target_os = "linux", test))]
fn route(table: &str, host: Ipv4Addr) -> Option<String> {
    let host = u32::from_ne_bytes(host.octets());
    let mut best: Option<((u32, std::cmp::Reverse<u32>), &str)> = None;
    for line in table.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        let hex = |i: usize| f.get(i).and_then(|v| u32::from_str_radix(v, 16).ok());
        let (Some(to), Some(flags), Some(mask)) = (hex(1), hex(3), hex(7)) else { continue };
        // up, and not a "reject" route
        if flags & 0x201 != 1 || host & mask != to {
            continue;
        }
        let rank = (mask.count_ones(), std::cmp::Reverse(f[6].parse().unwrap_or(u32::MAX)));
        if best.as_ref().is_none_or(|(r, _)| rank > *r) {
            best = Some((rank, f[0]));
        }
    }
    best.map(|(_, name)| name.to_string()).filter(|n| !n.contains('/') && !n.starts_with('.'))
}

// ---------------------------------------------------------------------------------------------
// One connection
// ---------------------------------------------------------------------------------------------
/// Tries every address, again and again until `keep_trying` is over (once when it is zero).
fn connect(to: &[SocketAddr], port: u16, keep_trying: Duration, stop: Stop) -> Res<TcpStream> {
    let begin = Instant::now();
    loop {
        let round = Instant::now();
        for a in to {
            let mut a = *a;
            a.set_port(port);
            // on a thread of its own, because a connect can't be interrupted; one that comes too late closes itself
            let (tx, rx) = mpsc::channel();
            let started = std::thread::Builder::new().spawn(move || drop(tx.send(TcpStream::connect_timeout(&a, CONNECT))));
            while started.is_ok() {
                if stop() {
                    return Err(Fault::Stopped);
                }
                match rx.recv_timeout(TICK) {
                    Ok(Ok(s)) => return Ok(s),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    _ => break,
                }
            }
        }
        if begin.elapsed() + CONNECT_AGAIN > keep_trying {
            return Err(Fault::NoAnswer);
        }
        pause(CONNECT_AGAIN.saturating_sub(round.elapsed()), stop)?;
    }
}

enum Wait {
    /// as long as bytes keep coming
    Quiet,
    /// until then, and what it means when nothing came
    Until(Instant, Fault),
}

impl Wait {
    fn at_most(time: Duration, late: Fault) -> Wait {
        Wait::Until(Instant::now() + time, late)
    }
}

/// One direction: its key, the 4 bytes its nonces start with, and the number of the next record.
struct Side {
    key: LessSafeKey,
    prefix: [u8; 4],
    count: u64,
}

impl Side {
    fn new(key: &[u8], prefix: &[u8]) -> Res<Side> {
        match (UnboundKey::new(&AES_128_GCM, key), prefix.try_into()) {
            (Ok(k), Ok(prefix)) => Ok(Side { key: LessSafeKey::new(k), prefix, count: 0 }),
            _ => Err(Fault::Keys),
        }
    }
    /// The nonce of the next record. No number comes twice: `count` only goes up.
    fn nonce(&mut self) -> Nonce {
        let mut n = [0; 12];
        n[..4].copy_from_slice(&self.prefix);
        n[4..].copy_from_slice(&self.count.to_le_bytes());
        self.count += 1;
        Nonce::assume_unique_for_key(n)
    }
}

struct Conn<'a> {
    sock: TcpStream,
    tx: Side,
    rx: Side,
    /// the record that is being read, and how much of it is there
    buf: Vec<u8>,
    have: usize,
    version: u16,
    /// the last request's number
    number: u8,
    /// None: while saying goodbye, when stopping is just what goes on
    stop: Option<Stop<'a>>,
}

impl<'a> Conn<'a> {
    fn open(sock: TcpStream, version: u16, keys: Keys, stop: Stop<'a>) -> Res<Self> {
        let set = sock.set_nodelay(true).and(sock.set_read_timeout(Some(TICK))).and(sock.set_write_timeout(Some(TICK)));
        set.map_err(|_| Fault::CutOff)?;
        // until the real keys are here nothing is encrypted
        let mut c = Conn { sock, tx: Side::new(&[0; 16], &[0; 4])?, rx: Side::new(&[0; 16], &[0; 4])?, buf: Vec::new(), have: 0, version, number: 0, stop: Some(stop) };
        let mut hello = [0u8; 64];
        if SystemRandom::new().fill(&mut hello[..16]).is_err() {
            return odd("this PC gave no random numbers");
        }
        c.write(&hello, &Wait::at_most(SEND, Fault::CutOff))?;
        c.fill(64, &Wait::Quiet)?;
        c.have = 0;
        let mut values = [0; 32];
        values[..16].copy_from_slice(&hello[..16]);
        values[16..].copy_from_slice(&c.buf[..16]);
        let k = keys(&values);
        c.look()?;
        let k = k.ok_or(Fault::Keys)?;
        c.tx = Side::new(&k[..16], &k[32..36])?;
        c.rx = Side::new(&k[16..32], &k[36..])?;
        c.send(&[], &Wait::at_most(SEND, Fault::CutOff))?;
        Ok(c)
    }

    /// The first record can be sent into a connection the PS5 has already closed (while `keys` took its time): that only
    /// shows a moment later. The PS5 says nothing before it is asked, so silence is good.
    fn still_there(self) -> Res<Self> {
        self.look()?;
        match self.sock.peek(&mut [0]) {
            Ok(n) if n > 0 => Ok(self),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => Ok(self),
            _ => Err(Fault::CutOff),
        }
    }

    fn look(&self) -> Res<()> {
        if self.stop.is_some_and(|s| s()) { Err(Fault::Stopped) } else { Ok(()) }
    }

    fn write(&mut self, mut b: &[u8], wait: &Wait) -> Res<()> {
        while !b.is_empty() {
            self.look()?;
            if let Wait::Until(end, late) = wait && Instant::now() >= *end {
                return Err(late.clone());
            }
            match self.sock.write(b) {
                Ok(0) => return Err(Fault::CutOff),
                Ok(n) => b = &b[n..],
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                Err(_) => return Err(Fault::CutOff),
            }
        }
        Ok(())
    }

    /// Reads until `need` bytes of the record are there. What came before an error stays.
    fn fill(&mut self, need: usize, wait: &Wait) -> Res<()> {
        if self.buf.len() < need {
            self.buf.resize(need, 0);
        }
        let mut last = Instant::now();
        while self.have < need {
            self.look()?;
            match wait {
                Wait::Until(end, late) if Instant::now() >= *end => return Err(late.clone()),
                Wait::Quiet if last.elapsed() >= QUIET => return Err(Fault::CutOff),
                _ => {}
            }
            match self.sock.read(&mut self.buf[self.have..need]) {
                Ok(0) => return Err(Fault::CutOff),
                Ok(n) => {
                    self.have += n;
                    last = Instant::now();
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                Err(_) => return Err(Fault::CutOff),
            }
        }
        Ok(())
    }

    fn send(&mut self, body: &[u8], wait: &Wait) -> Res<()> {
        let pad = 16 - body.len() % 16;
        let size = body.len() + pad;
        let mut r = Vec::with_capacity(24 + size + 16);
        r.extend(8u64.to_le_bytes());
        r.extend(self.tx.count.to_le_bytes());
        r.extend((size as u64).to_le_bytes());
        r.extend(body);
        r.resize(24 + size - 1, 0);
        r.push(pad as u8);
        let nonce = self.tx.nonce();
        let (head, text) = r.split_at_mut(24);
        let Ok(tag) = self.tx.key.seal_in_place_separate_tag(nonce, Aad::from(&*head), text) else { return odd("a record couldn't be encrypted") };
        r.extend(tag.as_ref());
        self.write(&r, wait)
    }

    /// The next record's contents.
    fn record(&mut self, wait: &Wait) -> Res<&[u8]> {
        self.fill(24, wait)?;
        let number = |at| u64_at(&self.buf, at).unwrap_or(0);
        let (kind, count, size) = (number(0), number(8), number(16));
        let want = self.rx.count;
        if kind != 8 || count != want {
            return odd(format!("record {want} starts with {kind} and number {count}"));
        }
        if !(16..=MAX_RECORD).contains(&size) || size % 16 != 0 {
            return odd(format!("record {want} has {size} bytes"));
        }
        let end = 24 + size as usize + 16;
        self.fill(end, wait)?;
        self.have = 0;
        let nonce = self.rx.nonce();
        let (head, text) = self.buf[..end].split_at_mut(24);
        let Ok(plain) = self.rx.key.open_in_place(nonce, Aad::from(&*head), text) else { return odd(format!("record {want} is damaged ({size} bytes)")) };
        let pad = plain.last().map_or(0, |n| *n as usize);
        match plain.len().checked_sub(pad) {
            Some(n) if (1..=16).contains(&pad) && plain[n..plain.len() - 1].iter().all(|b| *b == 0) => Ok(&plain[..n]),
            _ => odd(format!("record {want} ends with a wrong padding of {pad}")),
        }
    }

    fn request(&mut self, command: u8, body: &[u8], wait: &Wait) -> Res<()> {
        self.number = self.number.wrapping_add(1);
        let mut head = [0u8; 16];
        head[0] = command;
        head[1] = self.number;
        head[2..4].copy_from_slice(&self.version.to_le_bytes());
        head[8..].copy_from_slice(&(body.len() as u64).to_le_bytes());
        self.send(&head, wait)?;
        body.chunks(MAX_SENT).try_for_each(|part| self.send(part, wait))
    }

    /// The next answer to the last request: its result and the size of its body, which is still to be read. Its
    /// version isn't compared: nothing here depends on it.
    fn answer(&mut self, command: u8, wait: &Wait) -> Res<(u32, u64)> {
        let number = self.number;
        let r = self.record(wait)?;
        let (16, Some(result), Some(size)) = (r.len(), u32_at(r, 4), u64_at(r, 8)) else { return odd(format!("the answer to {command:#x} has {} bytes, not 16", r.len())) };
        if (r[0], r[1]) != (command, number) {
            return odd(format!("asked {command:#x} number {number}, the answer is for {:#x} number {}", r[0], r[1]));
        }
        Ok((result, size))
    }

    /// The body of an answer. What the last record has too much is ignored, as with files.
    fn body(&mut self, size: u64, most: u64, wait: &Wait) -> Res<Vec<u8>> {
        if size > most {
            return odd(format!("an answer of {size} bytes, more than {most}"));
        }
        let mut all = Vec::new();
        while (all.len() as u64) < size {
            let left = size - all.len() as u64;
            let part = self.record(wait)?;
            all.extend(&part[..part.len().min(left as usize)]);
        }
        Ok(all)
    }

    /// The result of an answer whose body doesn't matter.
    fn result(&mut self, command: u8, wait: &Wait) -> Res<u32> {
        let (result, size) = self.answer(command, wait)?;
        self.body(size, MAX_SMALL, wait)?;
        Ok(result)
    }
}

/// The data connection. While the PS5 prepares, one that ends before it is set up is the same as a closed port.
fn open_data<'a>(to: &[SocketAddr], port: u16, version: u16, keys: Keys, stop: Stop<'a>) -> Res<Conn<'a>> {
    let begin = Instant::now();
    loop {
        let sock = connect(to, port, DATA_PORT.saturating_sub(begin.elapsed()), stop)?;
        match Conn::open(sock, version, keys, stop).and_then(Conn::still_there) {
            Err(Fault::CutOff) if begin.elapsed() + CONNECT_AGAIN <= DATA_PORT => {}
            Err(Fault::CutOff) => return Err(Fault::NoAnswer),
            r => return r,
        }
        // counted from the end of the last try, so `keys` isn't asked more often either
        pause(CONNECT_AGAIN, stop)?;
    }
}

// ---------------------------------------------------------------------------------------------
// The approval and the end
// ---------------------------------------------------------------------------------------------
/// The command connection. Once the PS5 has approved, it is let go in any case, also when something fails later:
/// otherwise it can stay on its Data Transfer screen.
struct Command<'a> {
    conn: Conn<'a>,
    approved: bool,
}

impl Command<'_> {
    fn approve(&mut self, account: u64, ps5: &Console, hardware: u32, press: &dyn Fn()) -> Res<()> {
        let mut b = [0u8; 88];
        b[..32].copy_from_slice(&Sha256::digest(account.to_be_bytes()));
        b[32..38].copy_from_slice(&ps5.host_id);
        let kind = if ps5.firmware >= 0x1422_0000 { 0x284 } else { 0x282 };
        for (at, n) in [(40, 300), (44, hardware), (48, kind), (52, 1), (76, ps5.firmware), (80, 1), (84, ps5.firmware)] {
            b[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        b[56..58].copy_from_slice(b"np");
        self.conn.request(APPROVE, &b, &Wait::at_most(SEND, Fault::CutOff))?;
        let (mut wait, mut asked) = (Wait::Quiet, false);
        loop {
            match self.conn.result(APPROVE, &wait)? {
                0 => {
                    self.approved = true;
                    return Ok(());
                }
                // said once more: it still waits, but not longer than the first time
                0x21 if asked => {}
                0x21 => {
                    asked = true;
                    press();
                    wait = Wait::at_most(PRESS, Fault::NotPressed);
                }
                r @ (0x6 | 0x11 | 0x17) => return Err(Fault::Refused(r)),
                // the description has no code for "not in time"
                _ if asked => return Err(Fault::NotPressed),
                r => return Err(Fault::Refused(r)),
            }
        }
    }

    /// Sends the last request, and waits up to `time` for what the PS5 says. `stop` counts only while waiting.
    fn end(&mut self, time: Duration) -> Res<()> {
        self.approved = false;
        let stop = self.conn.stop.take();
        let wait = Wait::at_most(time, Fault::CutOff);
        self.conn.request(END, &[0; 8], &wait)?;
        self.conn.stop = stop;
        // a PS5 that is gone doesn't always close the connection, so silence is fine as well
        match self.conn.result(END, &wait) {
            Ok(0) | Err(Fault::CutOff) => Ok(()),
            Ok(r) => odd(format!("the PS5 answered the end with result {r:#x}")),
            Err(f) => Err(f),
        }
    }
}

impl Drop for Command<'_> {
    fn drop(&mut self) {
        if self.approved {
            self.conn.stop = None;
            let _ = self.end(Duration::from_millis(1500));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The link
// ---------------------------------------------------------------------------------------------
/// Both connections to a PS5 that has approved.
pub struct Ps5Link<'a> {
    // first, so the PS5 hears the end before the data connection closes
    command: Command<'a>,
    data: Conn<'a>,
    /// the PS5 has put its list together
    prepared: bool,
    /// the data connection stands between two requests
    in_step: bool,
    /// why the data connection can't be used any more
    failed: Option<Fault>,
}

impl<'a> Ps5Link<'a> {
    /// Discovery, approval, data connection. `press` is called when the button is wanted.
    pub fn open(host: Ipv4Addr, account: u64, keys: Keys<'a>, press: &dyn Fn(), stop: &'a (dyn Fn() -> bool + Sync)) -> Result<Self, Fault> {
        Self::open_at(host, [1006, 1004, 1005], account, keys, press, stop)
    }

    /// `ports`: discovery, command, data. For the tests.
    #[doc(hidden)]
    pub fn open_at(host: Ipv4Addr, ports: [u16; 3], account: u64, keys: Keys<'a>, press: &dyn Fn(), stop: &'a (dyn Fn() -> bool + Sync)) -> Result<Self, Fault> {
        let (ps5, to) = discover(host, ports[0], stop)?;
        let mut approved = Err(Fault::NoAnswer);
        for (hardware, keep_trying) in [(3, Duration::ZERO), (1, COMMAND_AGAIN), (2, COMMAND_AGAIN)] {
            let sock = connect(&to, ports[1], keep_trying, stop)?;
            let mut command = Command { conn: Conn::open(sock, ps5.version(), keys, stop)?, approved: false };
            approved = command.approve(account, &ps5, hardware, press).map(|()| command);
            if !matches!(approved, Err(Fault::Refused(0x17))) {
                break;
            }
        }
        let command = approved?;
        let data = open_data(&to, ports[2], ps5.version(), keys, stop)?;
        Ok(Ps5Link { command, data, prepared: false, in_step: true, failed: None })
    }

    pub fn list(&mut self) -> Result<(Vec<Entry>, Vec<User>), Fault> {
        self.job(|me| {
            me.prepare()?;
            let size = me.get(1, 1)?;
            let db = me.data.body(size, MAX_LIST, &Wait::Quiet)?;
            me.in_step = true;
            sqlite::list(&db).map_err(|e| Fault::Odd(format!("the PS5's list can't be read: {e} ({} bytes)", db.len())))
        })
    }

    /// Writes the entry's files for which `want(file name)` is true into `dir`, each complete or not at all.
    /// `progress(file name, bytes so far, size)`. Gives back the names written. Files that were complete before an
    /// error stay in `dir`.
    pub fn fetch(&mut self, entry: u32, dir: &Path, want: &dyn Fn(&str) -> bool, progress: &mut dyn FnMut(&str, u64, u64)) -> Result<Vec<String>, Fault> {
        self.job(|me| {
            me.prepare()?;
            // usually empty, and nothing in it is needed: the files say themselves how long they are and which is the last
            let size = me.get(2, entry)?;
            me.data.body(size, MAX_SMALL, &Wait::Quiet)?;
            let mut names: Vec<String> = Vec::new();
            let mut count = 0;
            loop {
                let Some(f) = FileHead::read(me.data.record(&Wait::Quiet)?, entry)? else {
                    me.in_step = true;
                    return Ok(names);
                };
                count += 1;
                if count > MAX_FILES {
                    return odd(format!("entry {entry} has more than {MAX_FILES} files"));
                }
                let name = f.name.filter(|n| want(n));
                if let Some(n) = &name && names.iter().any(|o| o.eq_ignore_ascii_case(n)) {
                    return odd(format!("entry {entry} has two files with the name {n}"));
                }
                let mut out = name.as_deref().map(|n| Half::new(dir, n)).transpose()?;
                let mut tell = |so_far| name.iter().for_each(|n| progress(n, so_far, f.size));
                tell(0);
                let mut done = 0;
                while done < f.size {
                    let part = me.data.record(&Wait::Quiet)?;
                    let part = &part[..(part.len() as u64).min(f.size - done) as usize];
                    if let Some(o) = &mut out {
                        o.write(part)?;
                    }
                    done += part.len() as u64;
                    tell(done);
                }
                if let Some(o) = out {
                    o.finish(f.changed)?;
                }
                names.extend(name);
            }
        })
    }

    /// Lets the PS5 go. It restarts.
    pub fn finish(mut self) -> Result<(), Fault> {
        self.command.end(GOODBYE)
    }

    /// After an error in the middle of something, whatever comes next on the connection belongs to that: it can't be
    /// used for another request.
    fn job<T>(&mut self, work: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        if let Some(f) = &self.failed {
            return Err(f.clone());
        }
        self.in_step = false;
        let r = work(self);
        if let Err(f) = &r && !self.in_step {
            self.failed = Some(f.clone());
        }
        r
    }

    /// Once for each connection, before anything else is asked.
    fn prepare(&mut self) -> Res<()> {
        if self.prepared {
            return Ok(());
        }
        let wait = Wait::at_most(PREPARE, Fault::Odd(format!("the PS5 was still preparing after {} s", PREPARE.as_secs())));
        self.data.request(PREPARE_LIST, &11u64.to_le_bytes(), &wait)?;
        loop {
            match self.data.result(PREPARE_LIST, &wait)? {
                0 => break,
                0x23 => {}
                r => {
                    self.in_step = true;
                    return odd(format!("the PS5 couldn't prepare its list: result {r:#x}"));
                }
            }
        }
        self.prepared = true;
        Ok(())
    }

    /// Asks for the list (1, 1) or an entry's files (2, id). Gives back the size in the answer.
    fn get(&mut self, what: u32, id: u32) -> Res<u64> {
        let mut b = what.to_le_bytes().to_vec();
        b.extend(id.to_le_bytes());
        self.data.request(GET, &b, &Wait::at_most(SEND, Fault::CutOff))?;
        let (result, size) = self.data.answer(GET, &Wait::Quiet)?;
        if result != 0 {
            self.data.body(size, MAX_SMALL, &Wait::Quiet)?;
            self.in_step = true;
            return odd(format!("the PS5 answered {what}, {id} with result {result:#x}"));
        }
        Ok(size)
    }
}

// ---------------------------------------------------------------------------------------------
// The files
// ---------------------------------------------------------------------------------------------
/// The record before each file. `name`: None when it can't be used on a PC.
#[derive(Debug, PartialEq)]
struct FileHead {
    name: Option<String>,
    size: u64,
    changed: u64,
}

impl FileHead {
    /// None: that was the last file.
    fn read(r: &[u8], entry: u32) -> Res<Option<FileHead>> {
        let (1304, true, Some(id), Some(changed), Some(size)) = (r.len(), r.starts_with(b"GFP5"), u32_at(r, 4), u64_at(r, 0xD0), u64_at(r, 0xF0)) else {
            return odd(format!("a file's first record was expected, but {} other bytes came", r.len()));
        };
        if r[0x112] != 0 {
            return Ok(None);
        }
        if id != entry {
            return odd(format!("a file of entry {id} came, not of {entry}"));
        }
        if size > MAX_FILE {
            return odd(format!("a file of {size} bytes, more than {MAX_FILE}"));
        }
        let path = &r[0x114..];
        let Some(end) = path.iter().position(|b| *b == 0).filter(|n| *n <= 1024) else { return odd("a file's path doesn't end") };
        Ok(Some(FileHead { name: usable_name(&String::from_utf8_lossy(&path[..end])), size, changed }))
    }
}

/// The last part of the PS5's path, if it is a harmless file name on every system.
fn usable_name(path: &str) -> Option<String> {
    let n = path.rsplit('/').next()?;
    let plain = !n.is_empty() && n.len() <= 100 && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b));
    // on Windows "con.txt" is the console, and "a." is the same file as "a"
    let stem = n.split('.').next().unwrap_or("").to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    (plain && !n.starts_with('.') && !n.ends_with('.') && !device).then(|| n.to_string())
}

/// A file that is still being written, under a name no file of the PS5 can have. It only gets its own name when it is
/// complete, and disappears if that never happens.
struct Half {
    file: Option<File>,
    path: PathBuf,
    to: PathBuf,
}

fn pc(e: std::io::Error) -> Fault {
    Fault::Pc(e.to_string())
}

impl Half {
    fn new(dir: &Path, name: &str) -> Res<Half> {
        let path = dir.join(format!(".{name}.part"));
        Ok(Half { file: Some(File::create(&path).map_err(pc)?), path, to: dir.join(name) })
    }
    fn write(&mut self, b: &[u8]) -> Res<()> {
        self.file.as_mut().map_or(Ok(()), |f| f.write_all(b)).map_err(pc)
    }
    fn finish(mut self, changed: u64) -> Res<()> {
        if let Some(f) = &self.file {
            f.sync_all().map_err(pc)?;
            // the time is only nice to have
            if let Some(t) = UNIX_EPOCH.checked_add(Duration::from_secs(changed)).filter(|_| changed != 0) {
                let _ = f.set_modified(t);
            }
        }
        self.file = None;
        std::fs::rename(&self.path, &self.to).map_err(pc)
    }
}

impl Drop for Half {
    fn drop(&mut self) {
        // Windows doesn't delete an open file; after a rename there is nothing to delete
        self.file = None;
        let _ = std::fs::remove_file(&self.path);
    }
}

// ---------------------------------------------------------------------------------------------
// The list: an SQLite 3 database
// ---------------------------------------------------------------------------------------------
/// Just enough of SQLite's file format to read two tables from beginning to end.
mod sqlite {
    use super::{Entry, User};

    type Res<T> = Result<T, String>;

    #[derive(Debug, PartialEq)]
    enum Val<'b> {
        Null,
        Int(i64),
        Text(&'b [u8]),
        /// a blob or a number with a fraction: no column that is used here has one
        Other,
    }

    impl Val<'_> {
        fn text(&self) -> String {
            if let Val::Text(t) = self { String::from_utf8_lossy(t).into_owned() } else { String::new() }
        }
        fn int(&self) -> Res<Option<i64>> {
            match self {
                Val::Int(i) => Ok(Some(*i)),
                Val::Null => Ok(None),
                _ => Err("a number was expected".into()),
            }
        }
    }

    /// Entries and users. The columns are found by their position.
    pub fn list(bytes: &[u8]) -> Res<(Vec<Entry>, Vec<User>)> {
        let db = Db::new(bytes)?;
        let (mut entries, mut users) = (Vec::new(), Vec::new());
        db.table("dir_entry_info_tbl", &mut |row, v| {
            // an id that is the row's own number is stored as NULL
            let id = col(v, 0).int()?.unwrap_or(row);
            entries.push(Entry {
                id: u32::try_from(id).map_err(|_| format!("entry id {id}"))?,
                path: col(v, 1).text(),
                kind: col(v, 3).int()?.unwrap_or(0),
                size: col(v, 7).int()?.and_then(|s| u64::try_from(s).ok()).unwrap_or(0),
            });
            Ok(())
        })?;
        db.table("user_info_tbl", &mut |row, v| {
            let id = col(v, 0).int()?.unwrap_or(row);
            // SQLite has no unsigned numbers, so a large id may be stored as a negative one
            let id = u32::try_from(id).or_else(|_| i32::try_from(id).map(|i| i as u32)).map_err(|_| format!("user id {id}"))?;
            // never column 4: that is the e-mail address
            let name = [1, 5].iter().map(|c| col(v, *c).text()).find(|n| !n.trim().is_empty()).unwrap_or_default();
            users.push(User { id, name });
            Ok(())
        })?;
        Ok((entries, users))
    }

    /// Columns that were added to a table later are missing in its older rows.
    fn col<'v, 'b>(v: &'v [Val<'b>], i: usize) -> &'v Val<'b> {
        v.get(i).unwrap_or(&Val::Null)
    }

    struct Db<'b> {
        bytes: &'b [u8],
        page: usize,
        /// the part of each page SQLite uses
        usable: usize,
    }

    type Each<'e> = &'e mut dyn FnMut(i64, &[Val]) -> Res<()>;

    impl<'b> Db<'b> {
        fn new(bytes: &'b [u8]) -> Res<Self> {
            if bytes.len() < 100 || !bytes.starts_with(b"SQLite format 3\0") {
                return Err("it isn't an SQLite database".into());
            }
            let page = match be(bytes, 16, 2)? {
                1 => 65536,
                p => p,
            };
            let usable = page.saturating_sub(bytes[20] as usize);
            if !page.is_power_of_two() || page < 512 || usable < 480 {
                return Err(format!("page size {page}, {} reserved", bytes[20]));
            }
            let text = be(bytes, 56, 4)?;
            if text > 1 {
                return Err(format!("text encoding {text}, not UTF-8"));
            }
            Ok(Db { bytes, page, usable })
        }

        /// A page may be used once in a table: a second time means its links go in a circle.
        fn page(&self, n: usize, used: &mut [bool]) -> Res<&'b [u8]> {
            match used.get_mut(n) {
                Some(u) if n > 0 && !*u => *u = true,
                Some(_) if n > 0 => return Err(format!("page {n} is used twice")),
                _ => return Err(format!("page {n} isn't there")),
            }
            let start = (n - 1) * self.page;
            self.bytes.get(start..start + self.usable).ok_or_else(|| format!("page {n} isn't complete"))
        }

        fn table(&self, name: &str, each: Each) -> Res<()> {
            let mut root = None;
            self.rows(1, &mut |_, v| {
                if col(v, 0).text() == "table" && col(v, 1).text().eq_ignore_ascii_case(name) {
                    root = col(v, 3).int()?;
                }
                Ok(())
            })?;
            let root = root.and_then(|r| usize::try_from(r).ok()).ok_or_else(|| format!("no table {name}"))?;
            self.rows(root, each).map_err(|e| format!("{name}: {e}"))
        }

        /// All rows of the table that starts at page `root`, in their order.
        fn rows(&self, root: usize, each: Each) -> Res<()> {
            let mut used = vec![false; self.bytes.len() / self.page + 1];
            let mut todo = vec![root];
            while let Some(n) = todo.pop() {
                let p = self.page(n, &mut used)?;
                // the first page begins with the file's header
                let h = if n == 1 { 100 } else { 0 };
                let cells = be(p, h + 3, 2)?;
                match p[h] {
                    // more tables
                    5 => {
                        todo.push(be(p, h + 8, 4)?);
                        for i in (0..cells).rev() {
                            todo.push(be(p, be(p, h + 12 + 2 * i, 2)?, 4)?);
                        }
                    }
                    // rows. Together they can't be larger than the page, or they overlap
                    13 => {
                        let mut room = self.usable;
                        for i in 0..cells {
                            self.row(p, be(p, h + 8 + 2 * i, 2)?, &mut room, &mut used, each)?;
                        }
                    }
                    k => return Err(format!("page {n} has kind {k}")),
                }
            }
            Ok(())
        }

        fn row(&self, p: &[u8], at: usize, room: &mut usize, used: &mut [bool], each: Each) -> Res<()> {
            let (size, at) = varint(p, at)?;
            let (id, at) = varint(p, at)?;
            let size = usize::try_from(size).ok().filter(|s| *s <= self.bytes.len()).ok_or_else(|| format!("a row of {size} bytes"))?;
            // how much of a long row is in the page itself: SQLite's own formula
            let most = self.usable - 35;
            let least = (self.usable - 12) * 32 / 255 - 23;
            let here = match least + size.saturating_sub(least) % (self.usable - 4) {
                _ if size <= most => size,
                k if k <= most => k,
                _ => least,
            };
            *room = room.checked_sub(here).ok_or("the rows of a page overlap")?;
            let first = part(p, at, here)?;
            if here == size {
                return each(id as i64, &record(first)?);
            }
            let mut all = first.to_vec();
            let mut next = be(p, at + here, 4)?;
            while all.len() < size {
                let q = self.page(next, used)?;
                all.extend(&q[4..4 + (size - all.len()).min(self.usable - 4)]);
                next = be(q, 0, 4)?;
            }
            each(id as i64, &record(&all)?)
        }
    }

    fn part(b: &[u8], at: usize, len: usize) -> Res<&[u8]> {
        at.checked_add(len).and_then(|end| b.get(at..end)).ok_or_else(|| format!("{len} bytes at {at} are outside of {}", b.len()))
    }

    /// A big-endian number of 1 to 4 bytes.
    fn be(b: &[u8], at: usize, len: usize) -> Res<usize> {
        Ok(part(b, at, len)?.iter().fold(0, |v, b| v << 8 | *b as usize))
    }

    /// SQLite's number of 1 to 9 bytes, and where it ends.
    fn varint(b: &[u8], at: usize) -> Res<(u64, usize)> {
        let mut v = 0u64;
        for (i, c) in b.iter().skip(at).take(9).enumerate() {
            if i == 8 {
                return Ok((v << 8 | *c as u64, at + 9));
            }
            v = v << 7 | (*c & 0x7F) as u64;
            if *c < 0x80 {
                return Ok((v, at + i + 1));
            }
        }
        Err(format!("a number at {at} doesn't end"))
    }

    /// The values of one row: first all their types, then the values.
    fn record(b: &[u8]) -> Res<Vec<Val<'_>>> {
        let (head, mut at) = varint(b, 0)?;
        let types = usize::try_from(head).ok().and_then(|h| b.get(..h)).ok_or_else(|| format!("a row's header of {head} bytes"))?;
        let mut body = types.len();
        let mut out = Vec::new();
        while at < types.len() {
            let (t, next) = varint(types, at)?;
            at = next;
            let len = match t {
                0 | 8 | 9 => 0,
                1..=4 => t as usize,
                5 => 6,
                6 | 7 => 8,
                10 | 11 => return Err(format!("a value of type {t}")),
                _ => usize::try_from((t - 12) / 2).map_err(|_| format!("a value of type {t}"))?,
            };
            let v = part(b, body, len)?;
            body += len;
            out.push(match t {
                0 => Val::Null,
                1..=6 => Val::Int(v.iter().fold(if v[0] < 0x80 { 0 } else { -1 }, |n, b| n << 8 | *b as i64)),
                8 => Val::Int(0),
                9 => Val::Int(1),
                13.. if t % 2 == 1 => Val::Text(v),
                _ => Val::Other,
            });
        }
        Ok(out)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn numbers_in_every_width() {
            assert_eq!(varint(&[0x7F], 0), Ok((127, 1)));
            assert_eq!(varint(&[9, 0x81, 0x00], 1), Ok((128, 3)));
            assert_eq!(varint(&[0xFF; 9], 0), Ok((u64::MAX, 9)));
            assert!(varint(&[0xFF; 8], 0).is_err() && varint(&[], 0).is_err() && varint(&[1], 7).is_err());
            // types 0..=9, then a blob and a text of 1 byte
            let mut b = vec![13, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 14, 15];
            for n in [1, 2, 3, 4, 6, 8, 8] {
                b.extend(std::iter::repeat_n(0xFF, n - 1).chain([0xFE]));
            }
            b.extend(b"BT");
            let two = || Val::Int(-2);
            assert_eq!(record(&b).unwrap(), [Val::Null, two(), two(), two(), two(), two(), two(), Val::Other, Val::Int(0), Val::Int(1), Val::Other, Val::Text(b"T")]);
            assert_eq!(record(&[3, 2, 1, 0x01, 0x00, 0x7F]).unwrap(), [Val::Int(256), Val::Int(127)]);
            assert!(record(&[2, 10]).is_err() && record(&[2, 1]).is_err() && record(&[9, 1]).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    // Two databases made with Python's sqlite3, packed with zlib. 4096-byte pages: 60 entries, the 5th with a path of
    // 9009 bytes, the last with id 70000. 512-byte pages: 12 entries, the same way.
    const DB_4096: &str = "78daed9bcf6f1b4514c7676dc75e3bb6b73f28a640c9d2429394b4de9f8edd22d1d05a4d5a93a6898bda93b575b68dc1f6baeb35243dd1aa2a15027145ad9050ff0384e0540971e100370408090127a40a3870af84d8597bf26c22043b9590a8de474af2f5ecfa65de665e66e62bcfca994ac3b3e58b8edbb23c5927db882090a3b24c0889f95f2201a283368640fe99183974633a43df9cf982485f66dff47f200882200882200882200fc4d5c3d1446e7252b8a67bd685a6ddebda6eadd1bee8d4bc0bcd9117b163cbe5b96a59aecebd5829cb2397e4a9fecb557961b15a3e515e9ee95f6f5b2d5bae96cf556764cf753a6b1bb5ee46bb0e3759f5bad36b7b236f6c3a971a6ddad27f9fd36e36da36bcb6d73dd762774f5f9b8b2472aa2a5c3f18747eb5e1d6ecb6e76e6cf66c6b4b74248dadd7e529e88dbc78ba2a2f9ead5466e48ee5ad0dbad0b15cafe1359c3674dab3dc4bb657f3363af696c66eefc25fda1b5e7328a3bad3f6ecfe43e8375875af67356bddc695e137b956bb7bd17fa6a3cdae7db9d770edd5bf6bbee2f80f6ff4dad2f2c24b73cbe7e553e5f37eaad3d3ba10cfe572c289e0093ade9aed06df2223cf29689a82074ff7e6fea61f4110044110044110044190879831ff4b90ee53294af7b35f8f6f8c1f4cfd947a37f542f2b7e49de4b9645afc4c7c5d3c90f821f14ee2f9f82ff10fe267e3a9b14fc7bcb1a9d8f7b1b76287a3f7a2ef4757a262e46ec48dec17be136e0a45f233b9fdc05d9b9f4e9396981427882808429e1a51f935a765e75555d374dd30f25deb357bd5f2ac5ac775ba1ddb75f24b4b2b738aa2180aa8442271668a4612fc48f1b091f4523eba29994fe2875c9ca421453fe458e8904550c266bcfd2cd9f0f1664111f286ff37f5e3559e65294743c72b40ca852b3b68ef4e3ec3b28d848e6682ead13fc6fc3e9629091dcb00457bb597e528848ea4438efa7d3fd6c2d32cc3f0b13450ab34419925980c1d4a05453b35c1120c5d01ba0209d2a7bef414cb2f7409682550c315b0877bc46a45509b1570fa49966cf878b39bc96a5002a79e6029872e01ad006a50018fb36c43578066820a2a606137cb3474056806644a4b60e131ee61abe9a0820ac8b10cc387d240d10a5878942518ba02341512a42530bf8b2518ba04340514ad8047587ea12b402d811aaa80d33bb947ac5adc4c531d9a0476704f2aea2c28a880ed2ce5d015a01640f52be0d436966de80a504dc8763009482cd3d025a01aa0e858cb720f5b5507452be064867b3e5135c8b03f09a45982a14b405541d148e3dccb20550145974129ee659002cb2065641248728f58a5080a2a40e49e54945950b00c4a702f83145806296c1288732f8314135450019f57c6b2e4eadb976125d474da97f2eb08827043b7b42763dcffc715d81728fd5551947b81a568a0822921c2bd2f505450b45302f7be40817d01fd8fdbff6cbe748b48df4a1ffa3f1004411004411004411004f94fd91515939964729288eb47ed75abd569da87ea4e6b5f448c916432bf5bbc75f7c7df9bbd7ac31abe5ca10dc7a60431960b6edabe573f5e755aad0d8f7e1bbe33687dd9ff4571748d10044110044110044110e4a1ffbc04c1a780200882200882200882200f1779bbbdca8e02d0e373f4f3ffd3e436913e965e95643cff8fe7fff1fc3f9effc7f3ff78fe1fcfffe3f97f3cff8fe7fff1fc3f9eff4790ff0778feff5f9fff5794c1fe7f67ea38913e915e9126b2df646f668f647ecddccacca7ff487f945e4bef19ff6afcc67829752ff59e7f1b8220088220088290a5eb773adceeb25902356c2c1ce13602cc222870970f737b7526b8cbe690b756e27697cd02a881b150e476974d1354df5d9ee576974d7097cdc05b2b706f7e4c1d54b08f32b96d3a530315b8cb06b7bb6c82bb6c06de9aceed2e9b0a28ea2e6bdceeb2510235ec2eabdc23d60077d918f2d6146eafce9805051590e776978d02a881bb7c88db5d36c05d3606eef2416e77d93040d1b136c33d6c0d1d54e02e3fc7ed4a18e02e1b7d2be100b7bb6ca8a0fc487f02f2049031";
    const DB_512: &str = "78daed5acf4f1341149ed96dbbbb401150ac9018377aa04d90a514513c51b101b45628d5c8a959da01366e77cb766a28178510bdf81770f43fd0c49b89372f5e8d47ff064f5eb838b3ed7669919835f157665edaddb76fa7dfcefbbef7667b98d595ac8191ba613b151dab29200008c19caa020042e43b0a7c135b31cf20f8b985c0c4f344980e8647f43ad23cb52d2246dcf37e5a9062c9243cb88af57513950da7882cec348a86b56117f1ba793222cee733e942462da46f6533eac9fb6adc28ab4bb9426621935773f70b6aee41363bae5675bca516328f0ad475b0810ddbf2868dab587736112ee246159d08d6eaeb5d71039ba8489ed2842bd9162653f0037a09d775b35833768fffc8d1adda0672bac20edaae1b0e2a9f16deb52dd4756f39bf742f9d5f53ef66d648aa89440a4662b1185c7019b4f11672dc83d0c1931b8aeb1485d01e16a2947d017063d4686f0af01b7547e151d3f9dfed4ea80f5464285f22ab0e845abd861c6dcbae202d999c9a4aa5a6a7b59afe049575ac17ab8e5dab9246d1969757d393c4529ad8768f24495a122996fc4b5853be5726508b028552089412182ae97b7452d04b500e8c34491324248dd085f74288f6bf080f01fc0c5f9313b77fc6864559892aca189077e6d08e5ea99a68a26457ae087208288a36221fbefbf2d5ac970cfdf8ed2c0dccc7a11c8ab983062fa76e17ec4aa581e9e1f84837fa30ea2eff2f00fc480e4f7fffbbf99464f9fbffcfbfff294a22eafe379b07e4c3edd76cefa628c5c6c6e07eca659eaec6ed22ecb8087528d1714b8d372fcbbebc6ec0d22ba8554dd8b1ab5b8d62ad6195fc417aa964d79b35d78e99f6a661f955685ba6611d2b53b4434ab0ad3f99bfbcc38d5923fa2b9c05a6f5efe12c30ad7f2f678169fdfb380b4ceb1fe52c30ad7f3f678169fdcf701698d67f80b3c0b4fe839c05a6f51fe22c30adff59ce02d3fa9fe32c30adff30678169fdcf731698d63fc659605a7fc05960c7346495bdad80d3922445dd4dda9f007c0b1f4395387cff2703fb3f5b6e4b7f015c04c0a0876e22235ef242e0e75cf3bd3a7dd0876cb81fecbddc7609a0646aa66d6d6abc23ffeadaefea1f010900dfc0753804de833a48fcb0a9160f5e55bd6a085cbfc9a4efd14ee8f53a2170fd26277d8f20adf4789d10095ca1b37e27cc0eb4b2249039c54b331c18f286efc1369eec251b1cefbaef01f00c8030c1cb4a5eca6260bc193fe599dd213abbefff952b9e";

    fn db(hex: &str) -> Vec<u8> {
        let packed: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&packed[..]).read_to_end(&mut out).unwrap();
        out
    }

    const ACCOUNT: u64 = 0x0123_4567_89AB_CDEF;
    const BIG: usize = 5 * 1024 * 1024 + 123;

    fn big() -> Vec<u8> {
        (0..BIG as u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect()
    }

    /// send_key, recv_key, send_prefix, recv_prefix, as the PC sees them.
    fn made_up_keys(values: &[u8; 32]) -> [u8; 40] {
        let mut k = [0; 40];
        k[..32].copy_from_slice(&Sha256::digest(values));
        let more = Sha256::digest(&k[..32]);
        k[32..].copy_from_slice(&more[..8]);
        k
    }

    /// How the stand-in PS5 behaves.
    #[derive(Clone)]
    struct Plan {
        status: u32,
        hardware: u32,
        /// the results after "press the button". Empty: it never answers
        pressed: Option<Vec<u32>>,
        /// how often it says "still preparing"; usize::MAX: forever
        preparing: usize,
        db: Vec<u8>,
        files: Vec<(&'static str, Vec<u8>, u64)>,
        /// closes the connection in the middle of the last file's second record
        cut: bool,
        /// changes one byte in the last file's second record
        damage: bool,
        /// a record comes in two parts, this far apart
        slow: Duration,
        data_late: Duration,
        /// so many data connections are dropped while they are set up: at once, after the PC's 64 bytes, or after its own
        drops: usize,
        /// the body of the answer before the files
        before_files: Vec<u8>,
        /// the answer to 0x94
        end: Option<u32>,
    }

    impl Default for Plan {
        fn default() -> Self {
            let files = vec![
                ("/user/home/11223344/savedata_prospero/PPSA01289/sce_sdmemory", vec![7; 100], 0),
                ("/user/home/11223344/savedata_prospero/PPSA01289/SAVE-1.dat", b"a small save".to_vec(), 1_700_000_000),
                ("/user/home/11223344/savedata_prospero/PPSA01289/empty", vec![], 0),
                ("/user/home/11223344/savedata_prospero/PPSA01289/SAVE_2", big(), 0),
            ];
            Plan { status: 200, hardware: 3, pressed: Some(vec![0]), preparing: 2, db: db(DB_512), files, cut: false, damage: false, slow: Duration::ZERO, data_late: Duration::ZERO, drops: 0, before_files: vec![], end: Some(0) }
        }
    }

    /// One connection as the PS5 sees it, written on its own so the two sides check each other.
    struct Peer {
        s: TcpStream,
        k: [u8; 40],
        sent: u64,
        got: u64,
        slow: Duration,
    }

    impl Peer {
        fn new(mut s: TcpStream, slow: Duration) -> Option<Peer> {
            let mut hello = [0; 64];
            s.read_exact(&mut hello).ok()?;
            assert_eq!(hello[16..], [0; 48]);
            let mut mine = [0xEE; 64];
            SystemRandom::new().fill(&mut mine[..16]).unwrap();
            s.write_all(&mine).ok()?;
            let mut values = [0; 32];
            values[..16].copy_from_slice(&hello[..16]);
            values[16..].copy_from_slice(&mine[..16]);
            let mut p = Peer { s, k: made_up_keys(&values), sent: 0, got: 0, slow };
            assert_eq!(p.recv()?, b"");
            Some(p)
        }
        fn nonce(prefix: &[u8], n: u64) -> Nonce {
            Nonce::try_assume_unique_for_key(&[prefix, &n.to_le_bytes()].concat()).unwrap()
        }
        fn key(&self, at: usize) -> LessSafeKey {
            LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &self.k[at..at + 16]).unwrap())
        }
        fn recv(&mut self) -> Option<Vec<u8>> {
            let mut head = [0; 24];
            self.s.read_exact(&mut head).ok()?;
            assert_eq!(head[..16], [8u64.to_le_bytes(), self.got.to_le_bytes()].concat());
            let mut b = vec![0; u64::from_le_bytes(head[16..].try_into().unwrap()) as usize + 16];
            self.s.read_exact(&mut b).ok()?;
            let n = self.key(0).open_in_place(Self::nonce(&self.k[32..36], self.got), Aad::from(head), &mut b).unwrap().len();
            self.got += 1;
            assert_eq!(n % 16, 0);
            b.truncate(n - b[n - 1] as usize);
            Some(b)
        }
        fn seal(&mut self, body: &[u8]) -> Vec<u8> {
            let mut b = body.to_vec();
            b.resize(body.len() / 16 * 16 + 15, 0);
            b.push((b.len() + 1 - body.len()) as u8);
            let head = [8, self.sent, b.len() as u64].map(u64::to_le_bytes).concat();
            self.key(16).seal_in_place_append_tag(Self::nonce(&self.k[36..], self.sent), Aad::from(&head), &mut b).unwrap();
            self.sent += 1;
            [head, b].concat()
        }
        fn send(&mut self, body: &[u8]) {
            let r = self.seal(body);
            if self.slow.is_zero() {
                let _ = self.s.write_all(&r);
                return;
            }
            // once in the header, once in the rest
            for part in [&r[..10], &r[10..30], &r[30..]] {
                let _ = self.s.write_all(part);
                std::thread::sleep(self.slow);
            }
        }
        /// command, number, body
        fn request(&mut self) -> Option<(u8, u8, Vec<u8>)> {
            let h = self.recv()?;
            assert_eq!((h.len(), &h[2..8]), (16, &[0x40, 1, 0, 0, 0, 0][..]));
            let size = u64::from_le_bytes(h[8..].try_into().unwrap()) as usize;
            let mut body = Vec::new();
            while body.len() < size {
                body.extend(self.recv()?);
            }
            Some((h[0], h[1], body))
        }
        fn answer(&mut self, command: u8, number: u8, result: u32, body: &[u8]) {
            let mut h = vec![command, number, 0x40, 1];
            h.extend(result.to_le_bytes());
            h.extend((body.len() as u64).to_le_bytes());
            self.send(&h);
            body.chunks(5000).for_each(|c| self.send(c));
        }
    }

    struct Fake {
        ports: [u16; 3],
        log: Arc<Mutex<Vec<String>>>,
    }

    impl Fake {
        fn new(plan: Plan) -> Fake {
            let log = Arc::<Mutex<Vec<String>>>::default();
            let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
            let command = TcpListener::bind("127.0.0.1:0").unwrap();
            let data = TcpListener::bind("127.0.0.1:0").unwrap();
            let ports = [udp.local_addr().unwrap().port(), command.local_addr().unwrap().port(), data.local_addr().unwrap().port()];
            let (p, l) = (plan.clone(), log.clone());
            std::thread::spawn(move || {
                let mut b = [0; 500];
                while let Ok((n, from)) = udp.recv_from(&mut b) {
                    let text = String::from_utf8_lossy(&b[..n]).into_owned();
                    l.lock().unwrap().push(text.split(' ').next().unwrap().into());
                    assert!(text.ends_with(" * HTTP/1.1\ndevice-discovery-protocol-version:00030000\n"), "{text}");
                    let status = p.status;
                    let _ = udp.send_to(format!("HTTP/1.1 {status} Ok\nhost-id:0A1B2C3D4E5F\nhost-type:PS5\nsystem-version:14230000\n").as_bytes(), from);
                }
            });
            let (p, l) = (plan.clone(), log.clone());
            std::thread::spawn(move || {
                for s in command.incoming() {
                    Self::command(&p, &l, s.unwrap());
                }
            });
            let l = log.clone();
            // the port only opens later: until then it is taken, but nothing listens on it
            let data = if plan.data_late.is_zero() { Some(data) } else { None };
            std::thread::spawn(move || {
                let data = data.unwrap_or_else(|| {
                    std::thread::sleep(plan.data_late);
                    TcpListener::bind(("127.0.0.1", ports[2])).unwrap()
                });
                for (i, s) in data.incoming().enumerate() {
                    let mut s = s.unwrap();
                    if i < plan.drops {
                        l.lock().unwrap().push("dropped".into());
                        if i % 3 > 0 {
                            let _ = s.read_exact(&mut [0; 64]);
                        }
                        if i % 3 > 1 {
                            let _ = s.write_all(&[0xEE; 64]);
                        }
                        continue;
                    }
                    Self::data(&plan, &l, s);
                }
            });
            Fake { ports, log }
        }

        fn command(p: &Plan, log: &Mutex<Vec<String>>, s: TcpStream) -> Option<()> {
            let mut c = Peer::new(s, p.slow)?;
            while let Some((command, number, b)) = c.request() {
                log.lock().unwrap().push(format!("{command:x} {number}"));
                if command == END {
                    assert_eq!(b, [0; 8]);
                    if let Some(r) = p.end {
                        c.answer(END, number, r, b"");
                    }
                    continue;
                }
                assert_eq!((command, b.len()), (APPROVE, 88));
                let n = |at| u32_at(&b, at).unwrap();
                assert_eq!(b[32..40], [0x0A, 0x1B, 0x2C, 0x3D, 0x4E, 0x5F, 0, 0]);
                assert_eq!([n(40), n(48), n(52), n(60), n(64), n(68), n(72), n(76), n(80), n(84)], [300, 0x284, 1, 0, 0, 0, 0, 0x14230000, 1, 0x14230000]);
                assert_eq!(&b[56..60], b"np\0\0");
                if b[..32] != Sha256::digest([0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF])[..] {
                    c.answer(APPROVE, number, 0x11, b"");
                } else if n(44) != p.hardware {
                    c.answer(APPROVE, number, 0x17, b"");
                } else {
                    let Some(after) = &p.pressed else {
                        c.answer(APPROVE, number, 0, b"");
                        continue;
                    };
                    c.answer(APPROVE, number, 0x21, b"press");
                    std::thread::sleep(Duration::from_millis(500));
                    after.iter().for_each(|r| c.answer(APPROVE, number, *r, b""));
                }
            }
            log.lock().unwrap().push("gone".into());
            Some(())
        }

        fn data(p: &Plan, log: &Mutex<Vec<String>>, s: TcpStream) -> Option<()> {
            let mut c = Peer::new(s, p.slow)?;
            while let Some((command, number, b)) = c.request() {
                log.lock().unwrap().push(format!("{command:x} {number} {}", b[0]));
                match (command, &b[..]) {
                    (PREPARE_LIST, [11, 0, 0, 0, 0, 0, 0, 0]) => {
                        for _ in 0..p.preparing.min(20) {
                            c.answer(command, number, 0x23, b"");
                            std::thread::sleep(Duration::from_millis(250));
                        }
                        if p.preparing <= 20 {
                            c.answer(command, number, 0, b"");
                        }
                    }
                    (GET, [1, 0, 0, 0, 1, 0, 0, 0]) => c.answer(command, number, 0, &p.db),
                    (GET, [2, 0, 0, 0, 5, 0, 0, 0]) => {
                        c.answer(command, number, 0, &p.before_files);
                        for (i, (path, bytes, time)) in p.files.iter().enumerate() {
                            c.send(&head(path, bytes.len() as u64, *time, 0));
                            let last = i + 1 == p.files.len();
                            let parts = bytes.chunks(0x20_0000).count();
                            for (j, part) in bytes.chunks(0x20_0000).enumerate() {
                                let mut part = part.to_vec();
                                if j + 1 == parts {
                                    part.extend([0xAA; 50]); // more than are left
                                }
                                if last && j == 1 && (p.cut || p.damage) {
                                    let mut r = c.seal(&part);
                                    r[100] ^= p.damage as u8;
                                    let _ = c.s.write_all(&r[..if p.cut { r.len() / 2 } else { r.len() }]);
                                    if p.cut {
                                        return None;
                                    }
                                } else {
                                    c.send(&part);
                                }
                            }
                        }
                        c.send(&head("", 0, 0, 1));
                    }
                    (GET, _) => c.answer(command, number, 0x99, b"no such entry"),
                    _ => panic!("{command:x} {b:?}"),
                }
            }
            Some(())
        }

        fn open<'a>(&self, press: &dyn Fn(), stop: &'a (dyn Fn() -> bool + Sync)) -> Res<Ps5Link<'a>> {
            Ps5Link::open_at(Ipv4Addr::LOCALHOST, self.ports, ACCOUNT, &|v| Some(made_up_keys(v)), press, stop)
        }
        fn log(&self) -> String {
            self.log.lock().unwrap().join(", ")
        }
    }

    fn head(path: &str, size: u64, time: u64, end: u8) -> Vec<u8> {
        let mut h = vec![0; 1304];
        h[..4].copy_from_slice(b"GFP5");
        h[4] = 5;
        h[0xD0..0xD8].copy_from_slice(&time.to_le_bytes());
        h[0xF0..0xF8].copy_from_slice(&size.to_le_bytes());
        h[0x112] = end;
        h[0x114..0x114 + path.len()].copy_from_slice(path.as_bytes());
        h
    }

    /// A new folder that goes away again.
    struct Dir(PathBuf);
    impl Dir {
        fn new() -> Dir {
            static N: AtomicUsize = AtomicUsize::new(0);
            let d = std::env::temp_dir().join(format!("ps5-link-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
            std::fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
        fn names(&self) -> Vec<String> {
            let mut n: Vec<String> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            n.sort();
            n
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const GO_ON: &(dyn Fn() -> bool + Sync) = &|| false;
    fn no_progress(_: &str, _: u64, _: u64) {}

    #[test]
    fn everything_from_search_to_end() {
        let ps5 = Fake::new(Plan::default());
        let presses = AtomicUsize::new(0);
        let mut link = ps5.open(&|| { presses.fetch_add(1, Ordering::SeqCst); }, GO_ON).unwrap();
        assert_eq!(presses.load(Ordering::SeqCst), 1);
        let (entries, users) = link.list().unwrap();
        assert_eq!((entries.len(), users.len()), (12, 3));

        let dir = Dir::new();
        std::fs::write(dir.0.join("SAVE_2"), "an older one").unwrap();
        let mut seen: HashMap<String, Vec<(u64, u64)>> = HashMap::new();
        let names = link.fetch(5, &dir.0, &|n| n != "sce_sdmemory", &mut |n, so_far, size| seen.entry(n.into()).or_default().push((so_far, size))).unwrap();
        assert_eq!(names, ["SAVE-1.dat", "empty", "SAVE_2"]);
        assert_eq!(dir.names(), ["SAVE-1.dat", "SAVE_2", "empty"]);
        assert_eq!(std::fs::read(dir.0.join("SAVE-1.dat")).unwrap(), b"a small save");
        assert!(std::fs::read(dir.0.join("SAVE_2")).unwrap() == big());
        assert_eq!(std::fs::metadata(dir.0.join("empty")).unwrap().len(), 0);
        let time = std::fs::metadata(dir.0.join("SAVE-1.dat")).unwrap().modified().unwrap();
        assert_eq!(time.duration_since(UNIX_EPOCH).unwrap().as_secs(), 1_700_000_000);
        let size = BIG as u64;
        assert_eq!(seen["SAVE_2"], [(0, size), (0x20_0000, size), (0x40_0000, size), (size, size)]);
        assert_eq!((seen.len(), &seen["empty"]), (3, &vec![(0, 0)]));

        // an entry that isn't there is refused, and the same connection goes on
        assert_eq!(link.fetch(6, &dir.0, &|_| true, &mut no_progress), odd("the PS5 answered 2, 6 with result 0x99"));
        assert_eq!(link.fetch(5, &dir.0, &|n| n == "empty", &mut no_progress).unwrap(), ["empty"]);
        assert_eq!(link.list().unwrap().0, entries);
        assert_eq!(link.finish(), Ok(()));
        assert!(ps5.log().starts_with("SRCH, LAUNCH4, 91 1, a0 1 11, b2 2 1, b2 3 2, b2 4 2, b2 5 2, b2 6 1, 94 2"), "{}", ps5.log());
    }

    #[test]
    fn records_in_pieces_and_a_late_data_port() {
        let small = vec![("/a/SAVE-1.dat", b"a small save".to_vec(), 0)];
        let ps5 = Fake::new(Plan { slow: Duration::from_millis(300), data_late: Duration::from_secs(3), db: db(DB_512)[..512].to_vec(), files: small, pressed: None, ..Plan::default() });
        let mut link = ps5.open(&|| panic!("no button here"), GO_ON).unwrap();
        let dir = Dir::new();
        // without a list before it
        assert_eq!(link.fetch(5, &dir.0, &|_| true, &mut no_progress).unwrap(), ["SAVE-1.dat"]);
        assert_eq!(std::fs::read(dir.0.join("SAVE-1.dat")).unwrap(), b"a small save");
        // a broken list is no reason to give up the connection
        assert!(matches!(link.list(), Err(Fault::Odd(e)) if e.contains("the PS5's list can't be read")));
        assert_eq!(link.fetch(5, &dir.0, &|_| false, &mut no_progress).unwrap(), [""; 0]);
    }

    #[test]
    fn stop_is_noticed_at_once() {
        // while the button is waited for, and while the list is prepared
        for button in [true, false] {
            let ps5 = Fake::new(Plan { pressed: button.then(Vec::new), preparing: usize::MAX, ..Plan::default() });
            let stopped = AtomicBool::new(false);
            let stop = || stopped.load(Ordering::SeqCst);
            std::thread::scope(|s| {
                let later = |after| {
                    let stopped = &stopped;
                    s.spawn(move || {
                        std::thread::sleep(Duration::from_millis(after));
                        stopped.store(true, Ordering::SeqCst);
                        Instant::now()
                    })
                };
                let when = if button {
                    let when = Mutex::new(None);
                    assert_eq!(ps5.open(&|| *when.lock().unwrap() = Some(later(300)), &stop).err(), Some(Fault::Stopped));
                    when.into_inner().unwrap().unwrap()
                } else {
                    let mut link = ps5.open(&|| {}, &stop).unwrap();
                    let when = later(700);
                    assert_eq!(link.list(), Err(Fault::Stopped));
                    // half a list may still come: nothing else can be asked for
                    assert_eq!(link.list(), Err(Fault::Stopped));
                    when
                };
                assert!(when.join().unwrap().elapsed() < Duration::from_millis(600));
            });
        }
        // nobody answers the search
        let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
        let begin = Instant::now();
        let r = Ps5Link::open_at(Ipv4Addr::LOCALHOST, [silent.local_addr().unwrap().port(), 1, 1], 1, &|_| None, &|| {}, &|| false);
        assert_eq!(r.err(), Some(Fault::NoAnswer));
        assert!(begin.elapsed() >= Duration::from_secs(5));
    }

    #[test]
    fn what_the_approval_says() {
        let fault = |plan: Plan, account| {
            let ps5 = Fake::new(plan);
            let r = Ps5Link::open_at(Ipv4Addr::LOCALHOST, ps5.ports, account, &|v| Some(made_up_keys(v)), &|| {}, GO_ON);
            (r.err(), ps5.log())
        };
        let plan = Plan::default;
        assert_eq!(fault(plan(), ACCOUNT + 1).0, Some(Fault::Refused(0x11)));
        assert_eq!(fault(Plan { status: 620, ..plan() }, ACCOUNT), (Some(Fault::Asleep), "SRCH".into()));
        assert_eq!(fault(Plan { pressed: Some(vec![0x55]), ..plan() }, ACCOUNT).0, Some(Fault::NotPressed));
        assert_eq!(fault(Plan { pressed: Some(vec![0x21]), ..plan() }, ACCOUNT).0, Some(Fault::NotPressed));
        // the second number is right
        let (ok, log) = fault(Plan { hardware: 1, ..plan() }, ACCOUNT);
        assert_eq!((ok, log.matches("91 1").count()), (None, 2), "{log}");
        // none is
        let (no, log) = fault(Plan { hardware: 9, ..plan() }, ACCOUNT);
        assert_eq!((no, log.matches("91 1").count(), log.contains("94")), (Some(Fault::Refused(0x17)), 3, false), "{log}");
        // no keys
        let ps5 = Fake::new(plan());
        assert_eq!(Ps5Link::open_at(Ipv4Addr::LOCALHOST, ps5.ports, 1, &|_| None, &|| {}, GO_ON).err(), Some(Fault::Keys));
    }

    #[test]
    fn a_dropped_link_lets_the_ps5_go() {
        // also when the PS5 doesn't answer, and when it already said stop
        for end in [Some(0), None] {
            let ps5 = Fake::new(Plan { end, ..Plan::default() });
            let stopped = AtomicBool::new(false);
            let stop = || stopped.load(Ordering::SeqCst);
            let link = ps5.open(&|| {}, &stop).unwrap();
            stopped.store(true, Ordering::SeqCst);
            let begin = Instant::now();
            drop(link);
            assert!(begin.elapsed() < Duration::from_secs(2), "{:?}", begin.elapsed());
            std::thread::sleep(Duration::from_millis(300));
            assert!(ps5.log().contains("94 2, gone"), "{}", ps5.log());
        }
        // approved, but the keys for the data connection don't come
        let ps5 = Fake::new(Plan::default());
        let asked = AtomicUsize::new(0);
        let once = |v: &[u8; 32]| (asked.fetch_add(1, Ordering::SeqCst) == 0).then(|| made_up_keys(v));
        assert_eq!(Ps5Link::open_at(Ipv4Addr::LOCALHOST, ps5.ports, ACCOUNT, &once, &|| {}, GO_ON).err(), Some(Fault::Keys));
        std::thread::sleep(Duration::from_millis(300));
        assert!(ps5.log().contains("94 2"), "{}", ps5.log());
        // silence after the end is fine, another result isn't
        for (end, want) in [(None, Ok(())), (Some(7), odd("the PS5 answered the end with result 0x7"))] {
            assert_eq!(Fake::new(Plan { end, ..Plan::default() }).open(&|| {}, GO_ON).unwrap().finish(), want);
        }
    }

    #[test]
    fn no_half_files() {
        for cut in [true, false] {
            let ps5 = Fake::new(Plan { cut, damage: !cut, preparing: 0, ..Plan::default() });
            let mut link = ps5.open(&|| {}, GO_ON).unwrap();
            let dir = Dir::new();
            std::fs::write(dir.0.join("SAVE_2"), "an older one").unwrap();
            let mut last = 0;
            let fault = link.fetch(5, &dir.0, &|n| n.starts_with("SAVE"), &mut |_, n, _| last = n).unwrap_err();
            assert_eq!(last, 0x20_0000);
            assert!(if cut { fault == Fault::CutOff } else { matches!(&fault, Fault::Odd(e) if e.contains("is damaged")) }, "{fault:?}");
            assert_eq!(dir.names(), ["SAVE-1.dat", "SAVE_2"]);
            assert_eq!(std::fs::read(dir.0.join("SAVE_2")).unwrap(), b"an older one");
            assert_eq!(link.list(), Err(fault));
        }
        // a folder that isn't there
        let ps5 = Fake::new(Plan { preparing: 0, ..Plan::default() });
        let mut link = ps5.open(&|| {}, GO_ON).unwrap();
        assert!(matches!(link.fetch(5, Path::new("/no/such/folder"), &|_| true, &mut no_progress), Err(Fault::Pc(_))));
    }

    #[test]
    fn two_files_with_one_name() {
        let ps5 = Fake::new(Plan { preparing: 0, files: vec![("/a/SAVE", vec![1], 0), ("/b/save", vec![2], 0)], ..Plan::default() });
        let mut link = ps5.open(&|| {}, GO_ON).unwrap();
        let dir = Dir::new();
        assert_eq!(link.fetch(5, &dir.0, &|_| true, &mut no_progress), odd("entry 5 has two files with the name save"));
        assert_eq!(std::fs::read(dir.0.join("SAVE")).unwrap(), [1]);
    }

    #[test]
    fn a_body_before_the_files() {
        // longer than one record of the stand-in, and it looks like a file's first record
        let before_files = head("/a/no", 1, 0, 0).repeat(5);
        let ps5 = Fake::new(Plan { preparing: 0, before_files, files: vec![("/a/SAVE", vec![1, 2], 0)], ..Plan::default() });
        let mut link = ps5.open(&|| {}, GO_ON).unwrap();
        let dir = Dir::new();
        for _ in 0..2 {
            assert_eq!(link.fetch(5, &dir.0, &|_| true, &mut no_progress).unwrap(), ["SAVE"]);
        }
        assert_eq!((dir.names(), std::fs::read(dir.0.join("SAVE")).unwrap()), (vec!["SAVE".to_string()], vec![1, 2]));
        // more than an answer like this may have
        let ps5 = Fake::new(Plan { preparing: 0, before_files: vec![0; MAX_SMALL as usize + 1], ..Plan::default() });
        assert!(matches!(ps5.open(&|| {}, GO_ON).unwrap().fetch(5, &dir.0, &|_| true, &mut no_progress), Err(Fault::Odd(_))));
    }

    #[test]
    fn a_data_connection_dropped_while_it_is_set_up() {
        let ps5 = Fake::new(Plan { drops: 6, preparing: 0, ..Plan::default() });
        let asked = Mutex::new(Vec::new());
        let keys = |v: &[u8; 32]| {
            asked.lock().unwrap().push(Instant::now());
            // long enough for the PS5 to be gone by then
            std::thread::sleep(Duration::from_millis(100));
            Some(made_up_keys(v))
        };
        let mut link = Ps5Link::open_at(Ipv4Addr::LOCALHOST, ps5.ports, ACCOUNT, &keys, &|| {}, GO_ON).unwrap();
        assert_eq!(link.list().unwrap().0.len(), 12);
        assert_eq!(ps5.log().matches("dropped").count(), 6);
        // for the command connection, for the two that got as far as that, and for the good one
        let asked = asked.lock().unwrap();
        assert_eq!(asked.len(), 4);
        assert!(asked[1..].windows(2).all(|w| w[1] - w[0] >= CONNECT_AGAIN));

        // for ever: the time runs out, or the person stops. Either way the PS5 is let go
        for stops in [false, true] {
            let ps5 = Fake::new(Plan { drops: usize::MAX, ..Plan::default() });
            let pressed = Mutex::new(None);
            let stop = || stops && pressed.lock().unwrap().is_some_and(|p: Instant| p.elapsed() > Duration::from_millis(3000));
            let begin = Instant::now();
            let fault = ps5.open(&|| *pressed.lock().unwrap() = Some(Instant::now()), &stop).err();
            let took = begin.elapsed();
            if stops {
                assert_eq!(fault, Some(Fault::Stopped));
                assert!(pressed.lock().unwrap().unwrap().elapsed() < Duration::from_millis(3000 + 2000));
            } else {
                assert_eq!(fault, Some(Fault::NoAnswer));
                assert!(took > DATA_PORT - CONNECT_AGAIN * 2, "{took:?}");
            }
            std::thread::sleep(Duration::from_millis(300));
            assert!(ps5.log().contains("94 2"), "{}", ps5.log());
        }
    }

    #[test]
    fn preparing_forever() {
        let ps5 = Fake::new(Plan { preparing: usize::MAX, ..Plan::default() });
        assert_eq!(ps5.open(&|| {}, GO_ON).unwrap().list(), odd("the PS5 was still preparing after 3 s"));
    }

    /// The first record a raw PS5 sends, and what comes of it.
    #[test]
    fn records_that_are_not_allowed() {
        let first = |make: &(dyn Fn(&mut Peer) -> Vec<u8> + Sync)| {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let s = TcpStream::connect(l.local_addr().unwrap()).unwrap();
            std::thread::scope(|t| {
                t.spawn(|| {
                    let mut p = Peer::new(l.accept().unwrap().0, Duration::ZERO).unwrap();
                    let r = make(&mut p);
                    p.s.write_all(&r).unwrap();
                });
                let mut c = Conn::open(s, 0x140, &|v| Some(made_up_keys(v)), GO_ON).ok().unwrap();
                c.record(&Wait::Quiet).map(<[u8]>::to_vec)
            })
        };
        let with = |at: usize, n: u64| {
            move |p: &mut Peer| {
                let mut r = p.seal(b"hello");
                r[at..at + 8].copy_from_slice(&n.to_le_bytes());
                r
            }
        };
        assert_eq!(first(&|p| p.seal(b"hello")).unwrap(), b"hello");
        assert_eq!(first(&|p| p.seal(&[1; 16])).unwrap(), [1; 16]);
        assert_eq!(first(&with(0, 9)), odd("record 0 starts with 9 and number 0"));
        assert_eq!(first(&with(8, 1)), odd("record 0 starts with 8 and number 1"));
        assert_eq!(first(&with(16, 0)), odd("record 0 has 0 bytes"));
        assert_eq!(first(&with(16, 17)), odd("record 0 has 17 bytes"));
        assert_eq!(first(&with(16, 0x40_0010)), odd("record 0 has 4194320 bytes"));
        assert_eq!(first(&with(16, u64::MAX)), odd("record 0 has 18446744073709551615 bytes"));
        assert_eq!(first(&with(24, 0)), odd("record 0 is damaged (16 bytes)"));
        // right encryption, wrong padding
        for end in [[0, 0], [0, 17], [1, 3]] {
            let r = first(&|p| {
                let mut b = [&[0; 14][..], &end].concat();
                let h = [8, 0, 16].map(u64::to_le_bytes).concat();
                p.key(16).seal_in_place_append_tag(Peer::nonce(&p.k[36..], 0), Aad::from(&h), &mut b).unwrap();
                [h, b].concat()
            });
            assert_eq!(r, odd(format!("record 0 ends with a wrong padding of {}", end[1])));
        }
    }

    #[test]
    fn file_heads_and_names() {
        let read = |h: &[u8]| FileHead::read(h, 5);
        assert_eq!(read(&head("/x/a.b", 9, 3, 0)), Ok(Some(FileHead { name: Some("a.b".into()), size: 9, changed: 3 })));
        assert_eq!(read(&head("/x/a.b", 9, 3, 2)), Ok(None));
        assert!(read(&head("/x/a.b", MAX_FILE, 3, 0)).is_ok() && read(&head("/x/a.b", MAX_FILE + 1, 3, 0)).is_err());
        assert!(read(&head("", 1, 0, 0)[..1303]).is_err() && read(&[0; 1304]).is_err() && read(b"").is_err());
        assert!(FileHead::read(&head("a", 1, 0, 0), 6).is_err());
        assert!(read(&head(&"x".repeat(1024), 1, 0, 0)).is_ok() && read(&head(&"x".repeat(1025), 1, 0, 0)).is_err());
        let long = "x".repeat(100);
        for good in ["SAVE_1", "a-b.c", "..x/y", "console", "COM", long.as_str()] {
            assert_eq!(usable_name(&format!("/u/{good}")).as_deref(), good.rsplit('/').next(), "{good}");
        }
        for bad in ["", ".", "..", ".hidden", "a b", "a\\b", "a:b", "\u{e9}", "a.", "nul", "Con.txt", "com1", "lpt9.x", &format!("{long}x")] {
            assert_eq!(usable_name(&format!("/u/{bad}")), None, "{bad}");
        }
    }

    #[test]
    fn where_to_connect() {
        let host = Ipv4Addr::new(192, 168, 1, 20);
        let list = |v6: &str, scope: Option<u32>| addresses(host, v6.parse().ok(), &|| scope).iter().map(|a| a.to_string()).collect::<Vec<_>>().join(" ");
        assert_eq!(list("", Some(7)), "192.168.1.20:0");
        assert_eq!(list("fe80::1", Some(7)), "[fe80::1%7]:0 192.168.1.20:0");
        assert_eq!(list("fe80::1", None), "192.168.1.20:0");
        assert_eq!(list("fd00::1", None), "[fd00::1]:0 192.168.1.20:0");
        for no in ["::ffff:192.168.1.20", "::", "::1", "ff02::1"] {
            assert_eq!(list(no, Some(7)), "192.168.1.20:0", "{no}");
        }
        // the first address can't be connected, the second can
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let to = [SocketAddr::from(([127, 0, 0, 2], 0)), SocketAddr::from(([127, 0, 0, 1], 0))];
        assert_eq!(connect(&to, port, Duration::ZERO, GO_ON).unwrap().peer_addr().unwrap().to_string(), format!("127.0.0.1:{port}"));
        #[cfg(windows)]
        assert!(interface_to(Ipv4Addr::LOCALHOST).is_some());
        let table = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n\
            wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
            wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n\
            eth0\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\nbroken\n";
        assert_eq!(route(table, host).as_deref(), Some("eth0"));
        assert_eq!(route(table, Ipv4Addr::new(10, 0, 0, 1)).as_deref(), Some("wlan0"));
        assert_eq!(route("", host), None);
    }

    #[test]
    fn search_answers() {
        let r = Reply::read(b"HTTP/1.1 200 Ok\r\nHost-ID: 0a1b2c3d4e5f\r\nsystem-version:13600000\r\nhost-address:FE800000000000000000000000000001\r\n").unwrap();
        let c = r.console().unwrap();
        assert_eq!((c.host_id, c.firmware, c.version()), ([10, 27, 44, 61, 78, 95], 0x1360_0000, 0x130));
        assert_eq!(r.hex("host-address", 32).map(Ipv6Addr::from_bits), Some("fe80::1".parse().unwrap()));
        for bad in ["", "HTTP/1.1", "HTTP/1.1 ok", "hello 200", "\n"] {
            assert!(Reply::read(bad.as_bytes()).is_none(), "{bad}");
        }
        for bad in ["host-id:0a1b2c3d4e5f", "host-id:0a1b2c3d4e5f\nsystem-version:+4230000", "host-id:0a1b\nsystem-version:14230000"] {
            assert!(Reply::read(format!("HTTP/1.1 200 Ok\n{bad}").as_bytes()).unwrap().console().is_none(), "{bad}");
        }
    }

    #[test]
    fn a_real_list() {
        for (hex, n) in [(DB_4096, 60), (DB_512, 12)] {
            let (entries, users) = sqlite::list(&db(hex)).unwrap();
            assert_eq!(entries.len(), n);
            for (i, e) in entries.iter().enumerate() {
                let path = if i == 4 { format!("/long/{}/end", "x".repeat(9000)) } else { format!("/user/home/11223344/savedata_prospero/PPSA{i:05}/") };
                let size = [0, 1, 100, 0, 0, 30000, 8000000, (1 << 31) + 5, 1 << 40, 1 << 60][i % 10];
                let id = if i == n - 1 { 70000 } else { i as u32 + 1 };
                assert_eq!(*e, Entry { id, path, kind: [3, 1, 0][i % 3], size });
            }
            let names: Vec<(u32, &str)> = users.iter().map(|u| (u.id, u.name.as_str())).collect();
            assert_eq!(names, [(0x11223344, "Tommy"), (0x9ABCDEF0, "LuciaC"), (1, "")]);
        }
    }

    #[test]
    fn broken_lists_give_an_error_and_never_panic() {
        let whole = db(DB_512);
        assert!(sqlite::list(b"").is_err() && sqlite::list(&vec![0; 5000]).is_err());
        for n in (0..whole.len()).step_by(37) {
            assert!(sqlite::list(&whole[..n]).is_err(), "{n}");
        }
        // a table whose first page leads back to itself
        let mut circle = whole.clone();
        let inner = (1..whole.len() / 512).find(|p| whole[p * 512] == 5).unwrap();
        circle[inner * 512 + 8..inner * 512 + 12].copy_from_slice(&(inner as u32 + 1).to_be_bytes());
        assert!(sqlite::list(&circle).unwrap_err().contains("is used twice"));
        // all rows of a page at the same place
        let mut same = whole.clone();
        let leaf = (1..whole.len() / 512).find(|p| whole[p * 512] == 13 && whole[p * 512 + 4] >= 2).unwrap() * 512;
        let (first, count) = ([same[leaf + 8], same[leaf + 9]], 200);
        same[leaf + 3..leaf + 5].copy_from_slice(&(count as u16).to_be_bytes());
        (0..count).for_each(|i| same[leaf + 8 + 2 * i..leaf + 10 + 2 * i].copy_from_slice(&first));
        assert!(sqlite::list(&same).is_err());
        // damage everywhere: any answer is fine, as long as there is one
        let mut n = 1u64;
        let mut random = |below: usize| {
            n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (n >> 33) as usize % below
        };
        for db in [whole, db(DB_4096)] {
            for _ in 0..20_000 {
                let mut b = db.clone();
                for _ in 0..=random(6) {
                    let width = [40, 512][random(2)];
                    let near = random(b.len() / 512) * 512 + random(width);
                    b[near] = [0, 1, 0x7F, 0x80, 0xFF, random(256) as u8][random(6)];
                }
                let _ = sqlite::list(&b);
            }
        }
    }
}
