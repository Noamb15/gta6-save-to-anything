//! The ASAV save container: header, checksum, integrity trailer, decryption and the checks.
//! A line-for-line port of alfizari's gta6_save_tool.py logic (the key values are in params.rs).

use crate::params::Params;
use crate::{Error, Result};
use aes::Aes256;
use ctr::cipher::{KeyIvInit, StreamCipher};

pub const HDR: usize = 0x170;
pub const TAG: usize = 32;
pub const JOAAT_SEED: u32 = 0x4BF6_72ED;
pub const ENCRYPTED: u32 = 0x80;
pub const INTEGRITY: u32 = 0x100;
const OFF_CHECKSUM: usize = 0x160;
const BODY_MAGIC: &[u8] = b"{\"CodeSaveBlocks\":[";

#[derive(Clone, Debug)]
pub struct Header {
    pub version: u32,
    pub kind: u32,
    pub mode: u32,
    pub flags: u32,
    pub clear: u32,
    pub decoded: u32,
    pub timestamp: u64,
    pub title: String,
    pub slot: String,
    pub checksum: u32,
    pub stored: u32,
    pub checksum_ok: bool,
}

pub fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn u32_at_checked(b: &[u8], at: usize) -> Result<u32> {
    if at + 4 > b.len() {
        return Err(Error::other("unpack requires a buffer of 4 bytes"));
    }
    Ok(u32_at(b, at))
}

pub fn put_u32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// Jenkins one-at-a-time over *signed* bytes.
pub fn joaat_signed(data: &[u8], seed: u32) -> u32 {
    let mut x = seed;
    for &c in data {
        x = x.wrapping_add(c as i8 as i32 as u32);
        x = x.wrapping_add(x << 10);
        x ^= x >> 6;
    }
    x = x.wrapping_add(x << 3);
    x ^= x >> 11;
    x.wrapping_add(x << 15)
}

/// The header checksum (at 0x160): Jenkins over the 0x170-byte header with the checksum zeroed.
pub fn header_checksum(hdr: &[u8]) -> u32 {
    let mut h = hdr[..HDR].to_vec();
    h[OFF_CHECKSUM..OFF_CHECKSUM + 4].fill(0);
    joaat_signed(&h, JOAAT_SEED)
}

fn utf16_title(b: &[u8]) -> String {
    let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let s: String = char::decode_utf16(units).map(|r| r.unwrap_or('\u{FFFD}')).collect();
    s.split('\0').next().unwrap_or("").to_string()
}

pub fn parse_header(raw: &[u8]) -> Result<Header> {
    if raw.len() < HDR || &raw[..4] != b"ASAV" {
        return Err(Error::other("not an ASAV/SARC save (bad magic)"));
    }
    let hdr_size = u32_at(raw, 0x14);
    if hdr_size as usize != HDR {
        return Err(Error::other(format!("unexpected ASAV header size 0x{:X}", hdr_size)));
    }
    let slot_raw = &raw[0x128..0x160];
    let slot_end = slot_raw.iter().position(|&b| b == 0).unwrap_or(slot_raw.len());
    let checksum = u32_at(raw, OFF_CHECKSUM);
    Ok(Header {
        version: u32_at(raw, 0x04),
        kind: u32_at(raw, 0x08),
        mode: u32_at(raw, 0x0C),
        flags: u32_at(raw, 0x10),
        clear: u32_at(raw, 0x18),
        decoded: u32_at(raw, 0x1C),
        timestamp: u64::from_le_bytes(raw[0x20..0x28].try_into().unwrap()),
        title: utf16_title(&raw[0x28..0x128]),
        slot: String::from_utf8_lossy(&slot_raw[..slot_end]).into_owned(),
        checksum,
        stored: u32_at(raw, 0x168),
        checksum_ok: checksum == header_checksum(raw),
    })
}

/// SHA-256 continued from a state that has already absorbed one 64-byte block.
pub fn sha256_resume(state: &[u32; 8], message: &[u8]) -> [u8; 32] {
    let mut st = *state;
    let total = 64u64 + message.len() as u64;
    let mut padded = message.to_vec();
    padded.push(0x80);
    let zeros = (56 + 64 - ((total + 1) % 64) as usize) % 64;
    padded.extend(std::iter::repeat(0u8).take(zeros));
    padded.extend_from_slice(&(total.wrapping_mul(8)).to_be_bytes());
    let blocks: Vec<[u8; 64]> = padded.chunks_exact(64).map(|c| c.try_into().unwrap()).collect();
    sha2::block_api::compress256(&mut st, &blocks);
    let mut out = [0u8; 32];
    for (i, w) in st.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
    }
    out
}

/// The 32-byte integrity trailer over (header + padded ciphertext).
pub fn save_tag(p: &Params, covered: &[u8]) -> [u8; 32] {
    let inner = sha256_resume(&p.inner, covered);
    sha256_resume(&p.outer, &inner)
}

fn ctr_crypt(p: &Params, data: &[u8]) -> Vec<u8> {
    let mut out = data.to_vec();
    let mut c = ctr::Ctr128BE::<Aes256>::new_from_slices(&p.key, &p.counter).expect("key/counter sizes");
    c.apply_keystream(&mut out);
    out
}

fn pkcs7_unpad(data: &[u8]) -> Option<&[u8]> {
    if data.is_empty() || data.len() % 16 != 0 {
        return None;
    }
    let n = *data.last().unwrap() as usize;
    if n == 0 || n > 16 || data[data.len() - n..].iter().any(|&b| b as usize != n) {
        return None;
    }
    Some(&data[..data.len() - n])
}

fn idx(s: &[u8], i: usize) -> Result<u8> {
    s.get(i).copied().ok_or_else(|| Error::other("index out of range"))
}

/// Raw LZ4 block decoder (same rules and errors as the Python one).
pub fn lz4_decompress(s: &[u8]) -> Result<Vec<u8>> {
    let mut o: Vec<u8> = Vec::with_capacity(s.len() * 4);
    let (mut i, n) = (0usize, s.len());
    while i < n {
        let t = s[i];
        i += 1;
        let mut l = (t >> 4) as usize;
        if l == 15 {
            loop {
                let b = idx(s, i)?;
                i += 1;
                l += b as usize;
                if b != 255 {
                    break;
                }
            }
        }
        let end = (i + l).min(n);
        if i < n {
            o.extend_from_slice(&s[i..end]);
        }
        i += l;
        if i >= n {
            break;
        }
        let off = idx(s, i)? as usize | ((idx(s, i + 1)? as usize) << 8);
        i += 2;
        let mut m = (t & 15) as usize;
        if m == 15 {
            loop {
                let b = idx(s, i)?;
                i += 1;
                m += b as usize;
                if b != 255 {
                    break;
                }
            }
        }
        m += 4;
        if off == 0 || off > o.len() {
            return Err(Error::other(format!("bad LZ4 offset {} at input 0x{:x}", off, i)));
        }
        let start = o.len() - off;
        if off >= m {
            o.extend_from_within(start..start + m);
        } else {
            for k in 0..m {
                let b = o[start + k];
                o.push(b);
            }
        }
    }
    if i != n {
        return Err(Error::other("LZ4 stream did not end cleanly"));
    }
    Ok(o)
}

/// Raw LZ4 block encoder (hash chains). Follows the format's end rules: the last match starts 12 or more bytes
/// before the end, and the last 5 bytes are literals.
pub fn lz4_compress(s: &[u8]) -> Vec<u8> {
    const MIN: usize = 4;
    const TRIES: usize = 256;
    fn length(o: &mut Vec<u8>, mut n: usize) {
        while n >= 255 {
            o.push(255);
            n -= 255;
        }
        o.push(n as u8);
    }
    fn sequence(o: &mut Vec<u8>, lit: &[u8], m: Option<(usize, usize)>) {
        let ml = m.map(|(_, len)| len - MIN).unwrap_or(0);
        o.push(((lit.len().min(15) << 4) | ml.min(15)) as u8);
        if lit.len() >= 15 {
            length(o, lit.len() - 15);
        }
        o.extend_from_slice(lit);
        if let Some((off, _)) = m {
            o.extend_from_slice(&(off as u16).to_le_bytes());
            if ml >= 15 {
                length(o, ml - 15);
            }
        }
    }
    let hash = |i: usize| (u32_at(s, i).wrapping_mul(2_654_435_761) >> 16) as usize;
    let none = usize::MAX;
    let (mut head, mut prev) = (vec![none; 1 << 16], vec![none; s.len()]);
    let mut o = Vec::with_capacity(s.len() / 4 + 16);
    let (last_start, last_end) = (s.len().saturating_sub(12), s.len().saturating_sub(5));
    let (mut i, mut lit) = (0usize, 0usize);
    while s.len() > 12 && i <= last_start {
        let (mut best, mut at) = ((0usize, 0usize), head[hash(i)]);
        for _ in 0..TRIES {
            if at == none || i - at > 0xFFFF {
                break;
            }
            let len = s[at..].iter().zip(&s[i..last_end]).take_while(|(a, b)| a == b).count();
            if len > best.1 {
                best = (i - at, len);
            }
            at = prev[at];
        }
        let step = if best.1 >= MIN { best.1 } else { 1 };
        if step > 1 {
            sequence(&mut o, &s[lit..i], Some(best));
        }
        for k in i..(i + step).min(last_start + 1) {
            let h = hash(k);
            prev[k] = head[h];
            head[h] = k;
        }
        i += step;
        if step > 1 {
            lit = i;
        }
    }
    sequence(&mut o, &s[lit..], None);
    o
}

/// A save with other game data in it: `raw`'s header with `jsav` packed and encrypted the way the game does it.
/// The result is decrypted again and must hold exactly `jsav`. A file with room after the save (memory.dat)
/// keeps its size.
pub fn rebuild(p: &Params, raw: &[u8], jsav: &[u8]) -> Result<Vec<u8>> {
    let hdr = parse_header(raw)?;
    if hdr.flags != 0x180 {
        return Err(Error::other(format!("unusual save flags 0x{:X}", hdr.flags)));
    }
    let mut body = lz4_compress(jsav);
    let clear = HDR + body.len();
    let pad = 16 - body.len() % 16;
    body.resize(body.len() + pad, pad as u8);
    let mut f = raw[..HDR].to_vec();
    put_u32(&mut f, 0x18, clear as u32);
    put_u32(&mut f, 0x1C, (HDR + jsav.len()) as u32);
    put_u32(&mut f, 0x168, (HDR + body.len() + TAG) as u32);
    let c = header_checksum(&f);
    put_u32(&mut f, OFF_CHECKSUM, c);
    f.extend_from_slice(&ctr_crypt(p, &body));
    let tag = save_tag(p, &f);
    f.extend_from_slice(&tag);
    let after = decrypt_save(p, &f)?;
    if !after.ok || after.jsav != jsav {
        return Err(Error::other("the changed data doesn't pass the save's checks"));
    }
    if raw.len() > hdr.stored as usize {
        if f.len() > raw.len() {
            return Err(Error::other("the changed data is too big for this file"));
        }
        f.extend_from_slice(&raw[f.len()..]);
    }
    Ok(f)
}

pub struct JsavInfo {
    pub code: u32,
    pub script: u32,
    pub index_bad: u32,
    pub body_code: usize,
    pub body_script: usize,
}

/// First key of a JSON value the way Python's next(iter(x)) sees it.
fn first_item(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::Object(m) => m.keys().next().cloned(),
        serde_json::Value::Array(a) => a.first().and_then(|x| x.as_str()).map(|s| s.to_string()),
        serde_json::Value::String(s) => s.chars().next().map(|c| c.to_string()),
        _ => None,
    }
}

pub fn parse_jsav(jsav: &[u8]) -> Result<JsavInfo> {
    if jsav.len() < 16 || &jsav[..4] != b"JSAV" {
        if jsav.len() < 16 {
            return Err(Error::other("unpack requires a buffer of 20 bytes"));
        }
        return Err(Error::other("decompressed data is not JSAV"));
    }
    let ver = u32_at(jsav, 4);
    if ver != 3 {
        return Err(Error::other(format!("unexpected JSAV version {}", ver)));
    }
    let (nc, ns) = (u32_at(jsav, 8), u32_at(jsav, 12));
    let mut bad = 0u32;
    for k in 0..(nc as usize + ns as usize) {
        let at = 16 + 20 * k;
        let h = u32_at_checked(jsav, at)?;
        let _ = u32_at_checked(jsav, at + 16)?;
        let off = u32_at(jsav, at + 12) as usize;
        let sz = u32_at(jsav, at + 16) as usize;
        let lo = off.min(jsav.len());
        let hi = off.saturating_add(sz).min(jsav.len());
        let good = serde_json::from_slice::<serde_json::Value>(&jsav[lo..hi.max(lo)])
            .ok()
            .and_then(|blk| match blk {
                serde_json::Value::Object(m) => m.values().next().cloned(),
                _ => None,
            })
            .and_then(|inner| first_item(&inner))
            .map(|key| key == format!("$0x{:08x}", h))
            .unwrap_or(false);
        if !good {
            bad += 1;
        }
    }
    let bs = jsav
        .windows(BODY_MAGIC.len())
        .position(|w| w == BODY_MAGIC)
        .ok_or_else(|| Error::other("JSON body not found in JSAV"))?;
    let mut body = &jsav[bs..];
    while let Some((&0, rest)) = body.split_last() {
        body = rest;
    }
    let doc: serde_json::Value = serde_json::from_slice(body).map_err(|e| Error::other(e.to_string()))?;
    let obj = doc.as_object().ok_or_else(|| Error::other("JSON body is not an object"))?;
    let count = |k: &str| obj.get(k).map(|v| v.as_array().map(|a| a.len()).unwrap_or(usize::MAX)).unwrap_or(0);
    Ok(JsavInfo { code: nc, script: ns, index_bad: bad, body_code: count("CodeSaveBlocks"), body_script: count("ScriptSaveBlocks") })
}

pub struct Report {
    pub ok: bool,
    pub header: Header,
    pub tag_ok: Option<bool>,
    pub jsav: Vec<u8>,
}

/// Header + integrity check + decrypt + unpad + LZ4 + JSAV check, like decrypt_save() in Python.
pub fn decrypt_save(p: &Params, raw: &[u8]) -> Result<Report> {
    let hdr = parse_header(raw)?;
    let flags = hdr.flags;
    let trailer = if flags & (ENCRYPTED | INTEGRITY) != 0 { TAG } else { 0 };
    let end = hdr.stored as usize;
    if end > raw.len() || end < HDR + trailer {
        return Err(Error::other(format!("stored length 0x{:X} does not fit the file (0x{:X} bytes)", end, raw.len())));
    }
    let ct = &raw[HDR..end - trailer];
    if flags & ENCRYPTED != 0 && (ct.is_empty() || ct.len() % 16 != 0) {
        return Err(Error::other(format!("encrypted payload length 0x{:X} is not a positive multiple of 16", ct.len())));
    }
    let tag_ok = if flags & INTEGRITY != 0 { Some(save_tag(p, &raw[..end - TAG])[..] == raw[end - TAG..end]) } else { None };
    let (comp, pad_ok) = if flags & ENCRYPTED != 0 {
        let plain = ctr_crypt(p, ct);
        match pkcs7_unpad(&plain) {
            Some(c) => (c.to_vec(), true),
            None => (plain, false),
        }
    } else {
        (ct.to_vec(), true)
    };
    let clear_ok = HDR + comp.len() == hdr.clear as usize;
    let jsav = lz4_decompress(&comp)?;
    let size_ok = jsav.len() + HDR == hdr.decoded as usize;
    let info = parse_jsav(&jsav)?;
    let ok = hdr.checksum_ok
        && pad_ok
        && tag_ok != Some(false)
        && clear_ok
        && size_ok
        && info.index_bad == 0
        && info.body_code == info.code as usize
        && info.body_script == info.script as usize;
    Ok(Report { ok, header: hdr, tag_ok, jsav })
}

/// Rebuilds a story save for the other platform: `from` -> `to` (1 = PS5, 2 = Xbox/Victory).
/// The encrypted data is copied unchanged; the result is decrypted again and must match exactly.
pub fn convert(p: &Params, raw: &[u8], from: u32, to: u32) -> Result<(Vec<u8>, Header)> {
    let what = if from == 1 { "PS5" } else { "Victory" };
    let hdr = parse_header(raw)?;
    if hdr.version != from || hdr.flags != 0x180 || !hdr.checksum_ok {
        return Err(Error::user(format!("{}: not a {} story save this tool understands", hdr.slot, what)));
    }
    let end = hdr.stored as usize;
    let before = decrypt_save(p, raw)?;
    if !before.ok {
        return Err(Error::user(format!("{}: the {} save failed its own integrity checks (damaged?)", hdr.slot, what)));
    }
    let mut h = raw[..HDR].to_vec();
    put_u32(&mut h, 0x04, to);
    let c = header_checksum(&h);
    put_u32(&mut h, OFF_CHECKSUM, c);
    let mut f = h;
    f.extend_from_slice(&raw[HDR..end - TAG]); // encrypted data, unchanged
    let tag = save_tag(p, &f);
    f.extend_from_slice(&tag); // new integrity trailer
    let after = decrypt_save(p, &f)?;
    if !(after.ok && after.tag_ok == Some(true) && after.header.version == to && after.jsav == before.jsav) {
        return Err(Error::other(format!("{}: converted save failed verification", hdr.slot)));
    }
    Ok((f, hdr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lz4_round_trip() {
        let mut x = 1u32;
        let mut noise = |n: usize, m: u32| -> Vec<u8> {
            (0..n).map(|_| { x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345); ((x >> 16) % m) as u8 }).collect()
        };
        for n in [0, 1, 4, 11, 12, 13, 14, 15, 16, 17, 19, 31, 255, 270, 271, 5000, 70_000, 200_000] {
            for data in [vec![7u8; n], noise(n, 256), noise(n, 3), (0..n).map(|i| (i % 251) as u8).collect()] {
                assert_eq!(lz4_decompress(&lz4_compress(&data)).unwrap(), data, "{n}");
            }
        }
        assert!(lz4_compress(&vec![7u8; 200_000]).len() < 1000);
    }
}
