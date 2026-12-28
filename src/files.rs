//! Reading inputs: a folder, a zip (also zips inside zips), or a single file.

use crate::{Error, Result};
use std::io::{Cursor, Read};
use std::path::Path;

pub fn is_zip(data: &[u8]) -> bool {
    zip::ZipArchive::new(Cursor::new(data)).is_ok()
}

/// One zip entry, with what is needed to write it again the same way.
pub struct ZipEntry {
    pub name: String,
    pub is_dir: bool,
    pub method: zip::CompressionMethod,
    pub modified: Option<zip::DateTime>,
    pub data: Vec<u8>,
}

/// Every entry of a zip, in order, **including entries that share a name**. Some PS5 save zips hold two
/// exports under the same names (e.g. a new and an old one); the zip crate keeps only one entry per name,
/// so the central directory is walked here instead. Stored and deflated entries, zip64 sizes, CRC checked.
pub fn read_zip(data: &[u8]) -> Result<Vec<ZipEntry>> {
    let bad = |m: &str| Error::user(format!("This zip file is damaged or uses a format this tool can't read ({}).", m));
    let u16_at = |p: usize| -> Option<u16> { data.get(p..p + 2).map(|b| u16::from_le_bytes([b[0], b[1]])) };
    let u32_at = |p: usize| -> Option<u32> { data.get(p..p + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) };
    let u64_at = |p: usize| -> Option<u64> { data.get(p..p + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap())) };
    // end of central directory: the last "PK\5\6" with a comment that ends the file
    let min = data.len().saturating_sub(22 + 0xFFFF);
    let eocd = (min..=data.len().saturating_sub(22))
        .rev()
        .find(|&p| u32_at(p) == Some(0x0605_4b50) && p + 22 + u16_at(p + 20).unwrap_or(0) as usize == data.len())
        .or_else(|| (min..=data.len().saturating_sub(22)).rev().find(|&p| u32_at(p) == Some(0x0605_4b50)))
        .ok_or_else(|| bad("no end record"))?;
    let mut count = u16_at(eocd + 10).ok_or_else(|| bad("end record"))? as u64;
    let mut cd = u32_at(eocd + 16).ok_or_else(|| bad("end record"))? as u64;
    if count == 0xFFFF || cd == 0xFFFF_FFFF {
        // zip64: the locator sits right before the end record
        let loc = eocd.checked_sub(20).filter(|&l| u32_at(l) == Some(0x0706_4b50)).ok_or_else(|| bad("zip64 locator"))?;
        let z64 = u64_at(loc + 8).ok_or_else(|| bad("zip64 locator"))? as usize;
        if u32_at(z64) != Some(0x0606_4b50) {
            return Err(bad("zip64 end record"));
        }
        count = u64_at(z64 + 32).ok_or_else(|| bad("zip64 end record"))?;
        cd = u64_at(z64 + 48).ok_or_else(|| bad("zip64 end record"))?;
    }
    let mut out = Vec::new();
    let mut p = cd as usize;
    for _ in 0..count {
        if u32_at(p) != Some(0x0201_4b50) {
            return Err(bad("file list"));
        }
        let flags = u16_at(p + 8).unwrap_or(0);
        let method = u16_at(p + 10).unwrap_or(0);
        let (time, date) = (u16_at(p + 12).unwrap_or(0), u16_at(p + 14).unwrap_or(0));
        let crc = u32_at(p + 16).unwrap_or(0);
        let mut csize = u32_at(p + 20).unwrap_or(0) as u64;
        let mut usize_ = u32_at(p + 24).unwrap_or(0) as u64;
        let (nlen, xlen, clen) = (u16_at(p + 28).unwrap_or(0) as usize, u16_at(p + 30).unwrap_or(0) as usize, u16_at(p + 32).unwrap_or(0) as usize);
        let mut local = u32_at(p + 42).unwrap_or(0) as u64;
        let name_raw = data.get(p + 46..p + 46 + nlen).ok_or_else(|| bad("file name"))?;
        let name = String::from_utf8_lossy(name_raw).replace('\\', "/");
        // zip64 extra field: the values that are 0xFFFFFFFF in the record, in this order
        let mut x = p + 46 + nlen;
        let xend = x + xlen;
        while x + 4 <= xend {
            let (id, len) = (u16_at(x).unwrap_or(0), u16_at(x + 2).unwrap_or(0) as usize);
            if id == 0x0001 {
                let mut q = x + 4;
                if usize_ == 0xFFFF_FFFF {
                    usize_ = u64_at(q).ok_or_else(|| bad("zip64 sizes"))?;
                    q += 8;
                }
                if csize == 0xFFFF_FFFF {
                    csize = u64_at(q).ok_or_else(|| bad("zip64 sizes"))?;
                    q += 8;
                }
                if local == 0xFFFF_FFFF {
                    local = u64_at(q).ok_or_else(|| bad("zip64 offset"))?;
                }
            }
            x += 4 + len;
        }
        p = xend + clen;
        let is_dir = name.ends_with('/');
        let modified = zip::DateTime::try_from_msdos(date, time).ok();
        let method_kind = match method {
            0 => zip::CompressionMethod::Stored,
            8 => zip::CompressionMethod::Deflated,
            m if !is_dir => return Err(bad(&format!("compression {} in {}", m, name))),
            _ => zip::CompressionMethod::Stored,
        };
        if flags & 1 != 0 {
            return Err(Error::user(format!("This zip is password-protected ({}). Use the zip as your save tool gave it.", name)));
        }
        let mut buf = Vec::new();
        if !is_dir {
            let l = local as usize;
            if u32_at(l) != Some(0x0403_4b50) {
                return Err(bad(&format!("entry {}", name)));
            }
            let start = l + 30 + u16_at(l + 26).unwrap_or(0) as usize + u16_at(l + 28).unwrap_or(0) as usize;
            let raw = data.get(start..start + csize as usize).ok_or_else(|| bad(&format!("entry {} is cut off", name)))?;
            if method == 0 {
                buf = raw.to_vec();
            } else {
                flate2::read::DeflateDecoder::new(raw).read_to_end(&mut buf).map_err(|_| bad(&format!("entry {}", name)))?;
            }
            let mut c = flate2::Crc::new();
            c.update(&buf);
            if buf.len() as u64 != usize_ || c.sum() != crc {
                return Err(bad(&format!("entry {} doesn't match its checksum", name)));
            }
        }
        out.push(ZipEntry { name, is_dir, method: method_kind, modified, data: buf });
    }
    Ok(out)
}

fn walk_zip(name: &str, data: &[u8], out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
    for e in read_zip(data)? {
        if e.is_dir {
            continue;
        }
        let inner_name = format!("{}!{}", name, e.name);
        if e.name.to_lowercase().ends_with(".zip") && is_zip(&e.data) {
            walk_zip(&inner_name, &e.data, out)?; // zip inside a zip
        } else {
            out.push((inner_name, e.data));
        }
    }
    Ok(())
}

fn walk(path: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
    if path.is_dir() {
        let mut files = Vec::new();
        let mut dirs = Vec::new();
        for e in std::fs::read_dir(path)? {
            let e = e?;
            if e.file_type()?.is_dir() {
                dirs.push(e.path());
            } else {
                files.push(e.path());
            }
        }
        files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        for f in files {
            walk(&f, out)?;
        }
        for d in dirs {
            walk(&d, out)?;
        }
    } else {
        let data = std::fs::read(path)?;
        let name = path.to_string_lossy().to_string();
        if name.to_lowercase().ends_with(".zip") && is_zip(&data) {
            walk_zip(&name, &data, out)?;
        } else {
            out.push((name, data));
        }
    }
    Ok(())
}

/// (name, bytes) for every file in a folder, zip (also zips inside zips), or single file.
pub fn iter_files(path: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    if !path.exists() {
        return Err(Error::user(format!("Not found: {}", path.to_string_lossy())));
    }
    let mut out = Vec::new();
    walk(path, &mut out)?;
    Ok(out)
}

/// The last part of an entry name ("…/sdimg_SAVEDATASARC0000/SARC0000" -> "SARC0000").
pub fn short_name(name: &str) -> String {
    let n = name.replace('\\', "/");
    let last = n.rsplit('/').next().unwrap_or(&n);
    last.rsplit('!').next().unwrap_or(last).to_string()
}

/// A free file name: "name.zip", else "name (2).zip", "name (3).zip", ...
pub fn free_name(path: &Path) -> std::path::PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = path.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    let dir = path.parent().unwrap_or(Path::new(""));
    let mut n = 2;
    loop {
        let p = dir.join(format!("{} ({}){}", stem, n, ext));
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

/// A Unix time in local time. In a browser there is no time zone to read, so the page gives the offset from
/// UTC in minutes as TZ_MINUTES.
fn local(ts: i64) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    use chrono::{Offset, TimeZone};
    #[cfg(target_family = "wasm")]
    let off = {
        let minutes = std::env::var("TZ_MINUTES").ok().and_then(|m| m.parse::<i32>().ok()).unwrap_or(0);
        chrono::FixedOffset::east_opt(minutes * 60).unwrap_or(chrono::Utc.fix())
    };
    #[cfg(not(target_family = "wasm"))]
    let off = chrono::Local.timestamp_opt(ts, 0).single()?.offset().fix();
    off.timestamp_opt(ts, 0).single()
}

/// "2026-05-30 21:14", local time, or "" for a time that can't be.
pub fn local_time(ts: u64) -> String {
    local(ts as i64).map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

/// "May 30, 2026", local time, or "" for a time that can't be.
pub fn local_day(ts: u64) -> String {
    local(ts as i64).map(|t| t.format("%B %-d, %Y").to_string()).unwrap_or_default()
}

/// The current time for zip entries (local time).
pub fn zip_now() -> zip::DateTime {
    use chrono::{Datelike, Timelike};
    let now = chrono::Utc::now();
    let t = local(now.timestamp()).unwrap_or_else(|| now.fixed_offset());
    zip::DateTime::from_date_and_time(t.year() as u16, t.month() as u8, t.day() as u8, t.hour() as u8, t.minute() as u8, t.second() as u8)
        .unwrap_or_default()
}

/// Writes `entries` (name, is_dir, method, modified, data) to `out` through a ".part" file, so no other
/// program ever sees a half-written zip.
pub fn write_zip(out: &Path, entries: &[(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])]) -> Result<()> {
    use std::io::Write;
    let part = std::path::PathBuf::from(format!("{}.part", out.to_string_lossy()));
    {
        let f = std::fs::File::create(&part)?;
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(f));
        for (name, is_dir, method, when, data) in entries {
            let opts = zip::write::SimpleFileOptions::default().compression_method(*method).last_modified_time(*when);
            if *is_dir {
                z.add_directory(name.trim_end_matches('/'), opts)?;
            } else {
                z.start_file(name.as_str(), opts)?;
                z.write_all(data)?;
            }
        }
        z.finish()?.flush()?;
    }
    std::fs::rename(&part, out)?;
    Ok(())
}
