//! Reads what is inside GTA VI story saves, for the app's save viewer: the name the game shows, the
//! completion percentage, when it was saved, its picture, and the results of every integrity check.
//!
//! Works on anything the converter reads: a decrypted PS5 save (zip or folder), a PC emulator's data or
//! save folder, a Victory / Mandy save zip, or an Xbox backup zip. Nothing is ever written.
//!
//! Where each part comes from:
//!   - name:       the ASAV header's title (UTF-16 at 0x28), e.g. "Building a Life"; on the PS5 the
//!                 SUBTITLE in sce_sys/param.sfo is used when the header has none
//!   - percentage: what the game's load menu shows, "Building a Life (17%)": 7 bits of the "list" number at
//!                 0x154 of the header (see `progress_of`); without that number, the exact 4-byte float at 0x158
//!   - picture:    the PS5 save's sce_sys/icon0.png; for other saves, a picture stored inside the
//!                 decrypted save data (JPEG / PNG, raw or base64) when there is one
//!   - saved at:   the header's timestamp (0x20, Unix seconds)

use crate::asav::{self, Header, HDR};
use crate::params;
use crate::{files, ps5_to_victory, victory_to_ps5, Error, Result};
use std::collections::BTreeMap;
use std::path::Path;

/// Which console's format a save is in (the header's version).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform {
    Ps5,
    /// Xbox Series and every PC emulator
    Xbox,
    Unknown(u32),
}

impl Platform {
    pub fn label(self) -> String {
        match self {
            Platform::Ps5 => "PS5".into(),
            Platform::Xbox => "Xbox / PC".into(),
            Platform::Unknown(v) => format!("format v{}", v),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImageKind {
    Png,
    Jpeg,
}

/// A save's picture, still encoded.
#[derive(Clone, Debug)]
pub struct SaveImage {
    pub bytes: Vec<u8>,
    pub kind: ImageKind,
    /// where it came from, e.g. "sce_sys/icon0.png"
    pub origin: String,
}

/// What decrypting the save showed.
#[derive(Clone, Debug)]
pub struct Check {
    /// every check passed (header checksum, integrity trailer, padding, sizes, JSAV index)
    pub ok: bool,
    pub tag_ok: Option<bool>,
    pub decoded_size: usize,
    pub code_blocks: u32,
    pub script_blocks: u32,
}

#[derive(Clone, Debug)]
pub struct SaveInfo {
    /// the game's slot name: SARC0000, SARC0001, ... (the autosave has its own)
    pub slot: String,
    /// the name the game's load menu shows
    pub title: String,
    pub percent: Option<f32>,
    /// Unix seconds
    pub timestamp: u64,
    pub platform: Platform,
    pub autosave: bool,
    /// the file it was read from (inside zips: "file.zip!path/in/zip")
    pub source: String,
    pub size: usize,
    pub image: Option<SaveImage>,
    pub header: Header,
    /// None when the save couldn't be decrypted (the crypto values couldn't be loaded)
    pub check: Option<Check>,
    /// other copies of this slot that were found and not shown (PS5 backup copies, older versions)
    pub other_copies: usize,
}

impl SaveInfo {
    /// "2026-05-30 21:14", local time.
    pub fn saved_at(&self) -> String {
        files::local_time(self.timestamp)
    }

    /// The title without a leading "(Autosave) " the game adds in its own language.
    pub fn clean_title(&self) -> String {
        let t = self.title.trim();
        if t.starts_with('(') {
            if let Some(end) = t.find(") ") {
                if self.autosave {
                    return t[end + 2..].trim().to_string();
                }
            }
        }
        t.to_string()
    }
}

/// Everything found: the saves (newest first) and notes about files that couldn't be used.
pub struct Inspection {
    pub saves: Vec<SaveInfo>,
    pub notes: Vec<String>,
}

/// The story progress of a save, 0 to 100, as the game's load menu knows it. The menu doesn't use the exact float
/// at 0x158 (32.67 is "32%" there, 53.46 is "54%"): it uses the save's "list" number at 0x154, where bits 18 to 24
/// are the progress in 127ths. The float is used when a save has no list number.
pub fn progress_of(save: &[u8]) -> Option<f32> {
    let four = |at: usize| -> Option<[u8; 4]> { save.get(at..at + 4)?.try_into().ok() };
    let exact = f32::from_le_bytes(four(0x158)?);
    match u32::from_le_bytes(four(0x154)?) {
        0 => (0.0..=100.0).contains(&exact).then_some(exact),
        list => Some(((list >> 18) & 0x7F) as f32 * 100.0 / 127.0),
    }
}

/// The whole number GTA VI's load menu shows for a progress value.
pub fn menu_percent(p: f32) -> u32 {
    p.round() as u32
}

/// A "(17%)" or "17%" in the save's name, if the game put one there.
fn percent_in_title(title: &str) -> Option<f32> {
    let i = title.rfind('%')?;
    let head = &title[..i];
    let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).map(|p| p + 1).unwrap_or(0);
    let n: f32 = head[start..].replace(',', ".").parse().ok()?;
    (0.0..=100.0).contains(&n).then_some(n)
}

/// The folder a file is in, inside or outside zips ("a.zip!X/sdimg_Y/SARC0000" -> "a.zip!X/sdimg_Y").
fn folder_of(name: &str) -> String {
    let n = name.replace('\\', "/");
    n.rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default()
}

/// The "v<N>" folder number of an emulator save (".../SARC0000~hash/v3/0" -> 3), or 0.
fn version_of(name: &str) -> u64 {
    let n = name.replace('\\', "/");
    let parts: Vec<&str> = n.split(['/', '!']).collect();
    parts
        .iter()
        .rev()
        .skip(1)
        .take(1)
        .filter_map(|p| p.strip_prefix('v').filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| d.parse().ok()))
        .next()
        .unwrap_or(0)
}

/// Reads every story save at `path` (nothing is written). `decrypt`: also decrypt and
/// check each save.
pub fn inspect(path: &Path, decrypt: bool) -> Result<Inspection> {
    let all = files::iter_files(path)?;
    let mut notes = Vec::new();
    let params = decrypt.then_some(&params::SAVE);

    // PS5 side files, by the folder they belong to: icon0.png and param.sfo
    let mut icons: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut sfos: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (name, data) in &all {
        let n = name.replace('\\', "/");
        let lower = n.to_ascii_lowercase();
        if let Some(base) = lower.strip_suffix("/sce_sys/icon0.png") {
            icons.insert(n[..base.len()].to_string(), data.clone());
        } else if let Some(base) = lower.strip_suffix("/sce_sys/param.sfo") {
            sfos.insert(n[..base.len()].to_string(), data.clone());
        }
    }

    // every story save, grouped by slot: (rank, info)
    type Rank = (bool, bool, u64, u64);
    let mut slots: BTreeMap<String, Vec<(Rank, SaveInfo)>> = BTreeMap::new();
    let mut inside: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    for w in ps5_to_victory::wrapped_saves(&all.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect::<Vec<_>>()) {
        match w.save {
            Ok(save) => drop(inside.insert(w.sidecar, save)),
            Err(e) => notes.push(e.to_string()),
        }
    }
    for (i, (name, data)) in all.iter().enumerate() {
        let data = inside.remove(&i).unwrap_or_else(|| data.clone());
        if !data.starts_with(b"ASAV") || data.len() < HDR {
            continue;
        }
        let Ok(header) = asav::parse_header(&data) else {
            notes.push(format!("{}: looks like a GTA VI save but its header can't be read", files::short_name(name)));
            continue;
        };
        if !header.slot.starts_with("SARC") {
            continue; // the profile and settings: no story progress in them
        }
        let folder = folder_of(name);
        let is_backup = name.replace('\\', "/").contains("sdimg_sce_bu_");
        let autosave = name.to_ascii_lowercase().contains("sce_sdmemory") || header.title.trim_start().starts_with('(');
        let check = params.and_then(|p| asav::decrypt_save(p, &data).ok().map(|r| (r, p)));
        let (check, inner_image) = match check {
            Some((r, _)) => {
                let info = asav::parse_jsav(&r.jsav).ok();
                let img = find_embedded_image(&r.jsav);
                (
                    Some(Check {
                        ok: r.ok,
                        tag_ok: r.tag_ok,
                        decoded_size: r.jsav.len(),
                        code_blocks: info.as_ref().map(|i| i.code).unwrap_or(0),
                        script_blocks: info.as_ref().map(|i| i.script).unwrap_or(0),
                    }),
                    img,
                )
            }
            None => (None, None),
        };
        // the PS5 folder's sce_sys sits next to the save file, or one folder up (memory.dat)
        let sfo = sfos.get(&folder).or_else(|| sfos.get(&folder_of(&folder)));
        let mut title = header.title.trim().to_string();
        if title.is_empty() {
            if let Some(s) = sfo.and_then(|s| victory_to_ps5::sfo_string(s, "SUBTITLE")) {
                title = s;
            }
        }
        let percent = progress_of(&data).or_else(|| percent_in_title(&title));
        let image = icons
            .get(&folder)
            .or_else(|| icons.get(&folder_of(&folder)))
            .map(|b| SaveImage { bytes: b.clone(), kind: ImageKind::Png, origin: "sce_sys/icon0.png (the PS5's save icon)".into() })
            .or(inner_image);
        let platform = match header.version {
            1 => Platform::Ps5,
            2 => Platform::Xbox,
            v => Platform::Unknown(v),
        };
        let good = check.as_ref().map(|c| c.ok).unwrap_or(header.checksum_ok);
        let rank: Rank = (good, !is_backup, version_of(name), header.timestamp);
        let info = SaveInfo {
            slot: header.slot.clone(),
            title,
            percent,
            timestamp: header.timestamp,
            platform,
            autosave,
            source: name.clone(),
            size: data.len(),
            image,
            header,
            check,
            other_copies: 0,
        };
        slots.entry(info.slot.clone()).or_default().push((rank, info));
    }

    let mut saves: Vec<SaveInfo> = slots
        .into_values()
        .filter_map(|mut v| {
            v.sort_by(|a, b| b.0.cmp(&a.0));
            let n = v.len();
            let mut best = v.into_iter().next()?.1;
            best.other_copies = n - 1;
            Some(best)
        })
        .collect();
    saves.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then(a.slot.cmp(&b.slot)));
    notes.sort();
    notes.dedup();
    if saves.is_empty() {
        return Err(Error::user(format!(
            "No GTA VI story saves were found in:\n  {}\n\nChoose a decrypted PS5 save (PPSA38500_saves_dec.zip from Garlic Save Manager), an emulator's data or save folder, or a save zip.",
            path.to_string_lossy()
        )));
    }
    Ok(Inspection { saves, notes })
}

const MIN_IMAGE: usize = 1024;

/// A picture stored inside the decrypted save data: raw JPEG / PNG bytes, or base64 text of one.
/// The biggest one wins (a screenshot over a tiny icon).
pub fn find_embedded_image(data: &[u8]) -> Option<SaveImage> {
    let mut best: Option<SaveImage> = None;
    let mut keep = |img: SaveImage| {
        if img.bytes.len() >= MIN_IMAGE && best.as_ref().map(|b| img.bytes.len() > b.bytes.len()).unwrap_or(true) {
            best = Some(img);
        }
    };
    // raw JPEG: FF D8 FF ... FF D9
    let mut i = 0;
    while let Some(p) = find(&data[i..], &[0xFF, 0xD8, 0xFF]).map(|p| p + i) {
        if let Some(end) = find(&data[p + 3..], &[0xFF, 0xD9]).map(|e| e + p + 3 + 2) {
            keep(SaveImage { bytes: data[p..end].to_vec(), kind: ImageKind::Jpeg, origin: "picture inside the save data".into() });
            i = end;
        } else {
            break;
        }
    }
    // raw PNG: signature ... IEND chunk
    let mut i = 0;
    while let Some(p) = find(&data[i..], b"\x89PNG\r\n\x1a\n").map(|p| p + i) {
        if let Some(end) = find(&data[p..], b"IEND").map(|e| e + p + 8) {
            let end = end.min(data.len());
            keep(SaveImage { bytes: data[p..end].to_vec(), kind: ImageKind::Png, origin: "picture inside the save data".into() });
            i = end;
        } else {
            break;
        }
    }
    // base64 in the JSON body
    for (prefix, kind) in [(&b"/9j/"[..], ImageKind::Jpeg), (&b"iVBORw0KGgo"[..], ImageKind::Png)] {
        let mut i = 0;
        while let Some(p) = find(&data[i..], prefix).map(|p| p + i) {
            let len = data[p..].iter().take_while(|&&c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/' || c == b'=').count();
            if let Some(bytes) = base64_decode(&data[p..p + len]) {
                keep(SaveImage { bytes, kind, origin: "picture inside the save data".into() });
            }
            i = p + len.max(1);
        }
    }
    best
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn base64_decode(s: &[u8]) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let body: Vec<u8> = s.iter().copied().filter(|&c| c != b'=').collect();
    if body.len() < 8 {
        return None;
    }
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for chunk in body.chunks(4) {
        let mut n = 0u32;
        for (k, &c) in chunk.iter().enumerate() {
            n |= val(c)? << (18 - 6 * k);
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..chunk.len().saturating_sub(1)]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A GTA VI story save: an ASAV header, then `payload` as the (fake or real) encrypted data.
    pub(crate) fn fake_header(version: u32, slot: &str, title: &str, ts: u64, list: u32, body_len: usize) -> Vec<u8> {
        let mut h = vec![0u8; HDR];
        h[..4].copy_from_slice(b"ASAV");
        asav::put_u32(&mut h, 0x04, version);
        asav::put_u32(&mut h, 0x08, 1);
        asav::put_u32(&mut h, 0x0C, 3);
        asav::put_u32(&mut h, 0x10, 0x180);
        asav::put_u32(&mut h, 0x14, HDR as u32);
        h[0x20..0x28].copy_from_slice(&ts.to_le_bytes());
        for (k, u) in title.encode_utf16().take(127).enumerate() {
            h[0x28 + 2 * k..0x2A + 2 * k].copy_from_slice(&u.to_le_bytes());
        }
        h[0x128..0x128 + slot.len()].copy_from_slice(slot.as_bytes());
        h[0x158..0x15C].copy_from_slice(&(list as f32).to_le_bytes());
        asav::put_u32(&mut h, 0x168, (HDR + body_len) as u32);
        let c = asav::header_checksum(&h);
        asav::put_u32(&mut h, 0x160, c);
        h
    }

    fn tiny_png() -> Vec<u8> {
        let mut out = Vec::new();
        let img = image::RgbaImage::from_fn(32, 18, |x, y| image::Rgba([(x * 8) as u8, (y * 14) as u8, 160, 255]));
        image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn reads_ps5_folder_without_decrypting() {
        let dir = std::env::temp_dir().join(format!("gta6-inspect-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mk = |sub: &str, slot: &str, title: &str, ts: u64, list: u32| {
            let d = dir.join("PPSA38500").join(sub);
            std::fs::create_dir_all(d.join("sce_sys")).unwrap();
            let mut f = fake_header(1, slot, title, ts, list, 64);
            f.extend(std::iter::repeat(0xAB).take(64));
            std::fs::write(d.join(slot), f).unwrap();
            std::fs::write(d.join("sce_sys").join("icon0.png"), tiny_png()).unwrap();
        };
        mk("sdimg_SAVEDATASARC0000", "SARC0000", "Building a Life", 1_780_000_000, 17);
        mk("sdimg_SAVEDATASARC0001", "SARC0001", "Ride or Die", 1_780_100_000, 42);
        mk("sdimg_sce_bu_SAVEDATASARC0001", "SARC0001", "Ride or Die (old)", 1_770_000_000, 40);
        let r = inspect(&dir, false).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(r.saves.len(), 2);
        assert_eq!(r.saves[0].title, "Ride or Die"); // newest first; the main copy beats the backup copy
        assert_eq!(r.saves[0].percent, Some(42.0));
        assert_eq!(r.saves[0].other_copies, 1);
        assert_eq!(r.saves[1].slot, "SARC0000");
        assert_eq!(r.saves[1].percent, Some(17.0));
        assert_eq!(r.saves[1].platform, Platform::Ps5);
        assert!(r.saves.iter().all(|s| s.image.as_ref().map(|i| i.kind == ImageKind::Png).unwrap_or(false)));
        assert!(r.saves.iter().all(|s| s.check.is_none()));
    }

    /// Writes real, encrypted sample saves for trying the Saves page : cargo test --lib make_samples -- --ignored, with
    /// GTA6SAVE_SAMPLES set to an empty folder.
    #[test]
    #[ignore]
    fn make_samples() {
        use aes::Aes256;
        use ctr::cipher::{KeyIvInit, StreamCipher};
        let out = std::path::PathBuf::from(std::env::var("GTA6SAVE_SAMPLES").expect("set GTA6SAVE_SAMPLES"));
        let p = &params::SAVE;
        let save = |version: u32, slot: &str, title: &str, ts: u64, list: u32, picture: Option<&[u8]>| -> Vec<u8> {
            let block = br#"{"b":{"$0x12345678":1}}"#;
            let mut body = br#"{"CodeSaveBlocks":["#.to_vec();
            let block_at = body.len();
            body.extend_from_slice(block);
            body.extend_from_slice(br#"],"ScriptSaveBlocks":[]"#);
            if let Some(pic) = picture {
                body.extend_from_slice(br#","Photo":""#);
                const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
                for c in pic.chunks(3) {
                    let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
                    for k in 0..4 {
                        body.push(if k <= c.len() { T[(n >> (18 - 6 * k) & 63) as usize] } else { b'=' });
                    }
                }
                body.push(b'"');
            }
            body.push(b'}');
            let head = 16 + 20;
            let mut jsav = b"JSAV".to_vec();
            jsav.extend_from_slice(&3u32.to_le_bytes());
            jsav.extend_from_slice(&1u32.to_le_bytes());
            jsav.extend_from_slice(&0u32.to_le_bytes());
            jsav.extend_from_slice(&0x12345678u32.to_le_bytes());
            jsav.extend_from_slice(&[0u8; 8]);
            jsav.extend_from_slice(&((head + block_at) as u32).to_le_bytes());
            jsav.extend_from_slice(&(block.len() as u32).to_le_bytes());
            jsav.extend_from_slice(&body);
            // LZ4 with literals only
            let mut comp = Vec::new();
            let n = jsav.len();
            comp.push(0xF0);
            let mut rest = n - 15;
            while rest >= 255 {
                comp.push(255);
                rest -= 255;
            }
            comp.push(rest as u8);
            comp.extend_from_slice(&jsav);
            let pad = 16 - comp.len() % 16;
            let mut plain = comp.clone();
            plain.extend(std::iter::repeat(pad as u8).take(pad));
            let mut c = ctr::Ctr128BE::<Aes256>::new_from_slices(&p.key, &p.counter).unwrap();
            c.apply_keystream(&mut plain);
            let mut h = fake_header(version, slot, title, ts, list, plain.len() + asav::TAG);
            asav::put_u32(&mut h, 0x18, (HDR + comp.len()) as u32);
            asav::put_u32(&mut h, 0x1C, (HDR + jsav.len()) as u32);
            let ck = asav::header_checksum(&h);
            asav::put_u32(&mut h, 0x160, ck);
            h.extend_from_slice(&plain);
            let tag = asav::save_tag(&p, &h);
            h.extend_from_slice(&tag);
            let r = asav::decrypt_save(&p, &h).unwrap();
            assert!(r.ok, "the sample save must pass every check");
            h
        };
        let picture = |w: u32, h: u32, a: [u8; 3], b: [u8; 3], kind: image::ImageFormat| -> Vec<u8> {
            let img = image::RgbImage::from_fn(w, h, |x, y| {
                let t = (x as f32 / w as f32 * 0.7 + y as f32 / h as f32 * 0.3).min(1.0);
                let sun = ((x as f32 - w as f32 * 0.7).powi(2) + (y as f32 - h as f32 * 0.55).powi(2)).sqrt() < h as f32 * 0.18;
                let ground = y as f32 > h as f32 * (0.72 + 0.04 * ((x as f32 / 23.0).sin()));
                if ground {
                    image::Rgb([20, 12, 30])
                } else if sun {
                    image::Rgb([255, 214, 120])
                } else {
                    image::Rgb([0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8))
                }
            });
            let mut out = Vec::new();
            image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut out), kind).unwrap();
            out
        };
        // a decrypted PS5 save, as Garlic Save Manager exports it (folders, with icon0.png)
        let ps5 = out.join("PPSA38500_saves_dec").join("PPSA38500");
        let slots = [
            ("sdimg_SAVEDATASARC0000", "SARC0000", "Building a Life", 1_780_400_000u64, 17u32, [255, 94, 160], [255, 170, 90]),
            ("sdimg_SAVEDATASARC0001", "SARC0001", "Leonida Nights", 1_781_300_000, 46, [40, 30, 120], [220, 60, 160]),
            ("sdimg_SAVEDATASARC0002", "SARC0002", "Port Gellhorn Heist", 1_779_000_000, 63, [20, 120, 160], [250, 200, 120]),
            ("sdimg_sce_sdmemory", "SARC0010", "(Autosave) Ride or Die", 1_781_900_000, 48, [90, 20, 80], [255, 120, 60]),
        ];
        for (folder, slot, title, ts, pc, a, b) in slots {
            let d = ps5.join(folder);
            std::fs::create_dir_all(d.join("sce_sys")).unwrap();
            let file = if folder.contains("sdmemory") { "memory.dat".to_string() } else { slot.to_string() };
            std::fs::write(d.join(file), save(1, slot, title, ts, pc, None)).unwrap();
            std::fs::write(d.join("sce_sys").join("icon0.png"), picture(480, 270, a, b, image::ImageFormat::Png)).unwrap();
        }
        // an emulator's save folder (Xbox layout), with a picture inside the save data
        let pc = out.join("emulator-data").join("7952987A").join("saves").join("0009000000000001").join("00000000-0000-0000-0000-00007952987a");
        for (slot, title, ts, pcnt, pic) in [
            ("SARC0000", "Building a Life", 1_780_400_000u64, 17u32, true),
            ("SARC0003", "Vice Beach Run", 1_782_000_000, 71, false),
        ] {
            let d = pc.join(crate::victory::slot_folder(slot)).join("v2");
            std::fs::create_dir_all(&d).unwrap();
            let jpg = picture(640, 360, [255, 80, 150], [90, 40, 200], image::ImageFormat::Jpeg);
            let f0 = save(2, slot, title, ts, pcnt, pic.then_some(&jpg[..]));
            std::fs::write(d.join("1"), crate::victory::build_header_file(&f0)).unwrap();
            std::fs::write(d.join("manifest"), crate::victory::build_manifest(slot)).unwrap();
            std::fs::write(d.join("0"), f0).unwrap();
        }
        let r = inspect(&out.join("PPSA38500_saves_dec"), true).unwrap();
        assert_eq!(r.saves.len(), 4);
        assert!(r.saves.iter().all(|s| s.check.as_ref().map(|c| c.ok).unwrap_or(false) && s.image.is_some()));
        let r = inspect(&out.join("emulator-data"), true).unwrap();
        assert_eq!(r.saves.len(), 2);
        assert!(r.saves.iter().any(|s| s.image.as_ref().map(|i| i.kind == ImageKind::Jpeg).unwrap_or(false)));
    }

    #[test]
    fn percent_values() {
        let mut h = vec![0u8; HDR];
        h[0x158..0x15C].copy_from_slice(&[0xd7, 0xa3, 0x86, 0x41]); // from a real "Building a Life (17%)" save
        assert_eq!(progress_of(&h).map(menu_percent), Some(17));
        h[0x158..0x15C].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(progress_of(&h), None);
        assert_eq!(progress_of(&h[..0x150]), None);
        // list numbers of real saves, and what the game's load menu showed for them
        for (list, shown) in [
            (0x0a240600u32, 7), (0x18508e00, 16), (0x1c548100, 17), (0x1e5c0f00, 18), (0x2a8c1600, 28), (0x2e9c1a00, 31), (0x32a41c00, 32),
            (0x36b01e00, 35), (0x3ac02100, 38), (0x4ef82e00, 49), (0x5d102600, 54), (0x65243d00, 57), (0x692c3a00, 59),
        ] {
            h[0x154..0x158].copy_from_slice(&list.to_le_bytes());
            assert_eq!(progress_of(&h).map(menu_percent), Some(shown), "{list:#x}");
        }
        assert_eq!(percent_in_title("Building a Life (17%)"), Some(17.0));
        assert_eq!(percent_in_title("Building a Life"), None);
    }

    #[test]
    fn base64_roundtrip() {
        assert_eq!(base64_decode(b"aGVsbG8gd29ybGQ=").as_deref(), Some(&b"hello world"[..]));
    }

    #[test]
    fn finds_raw_jpeg() {
        let mut d = b"{\"x\":1}".to_vec();
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpg.extend(std::iter::repeat(7u8).take(2000));
        jpg.extend_from_slice(&[0xFF, 0xD9]);
        d.extend_from_slice(&jpg);
        let img = find_embedded_image(&d).unwrap();
        assert_eq!(img.kind, ImageKind::Jpeg);
        assert_eq!(img.bytes, jpg);
    }

    #[test]
    fn version_folder() {
        assert_eq!(version_of("C:/d/SARC0000~abc/v12/0"), 12);
        assert_eq!(version_of("x.zip!PPSA/sdimg_SAVEDATASARC0000/SARC0000"), 0);
    }
}
