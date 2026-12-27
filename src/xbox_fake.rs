//! A local stand-in for Xbox Live's cloud save service, for tests (GTA6SAVE_FAKE_XBOX_CLOUD=<folder>).
//!
//! It answers the same requests the real service gets (xbox.rs), from a folder:
//!   state.json   the account, the containers (name, version, blobs) and the lock
//!   atoms\       one file per blob (<uuid>.bin)
//!   blocks\      upload blocks not yet committed
//!   requests.log every request, one line each ("SIGNED|PLAIN METHOD path?query")
//! and it is strict where a mistake would matter: the contract version and package name on every request,
//! the lock on every write, If-Match on every update, signed requests to the service and unsigned ones to the
//! upload address. state.json can also say: "signed_in": false, "no_storage": true, "locked_by_other": true, "fail_update": true,
//! "fail_release": 3 (giving the lock back fails that many times),
//! "map_shape": true (manifests as a name -> atom map instead of a list), "page_size" (list paging).

use crate::xbox::{atom_id, unb64, Req, Resp, Transport, PFN, SCID, STORAGE};
use crate::{Error, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const BLOB_BASE: &str = "https://fakestore.blob.core.windows.net/up/";

pub struct FakeCloud {
    dir: PathBuf,
    xuid: String,
    gamertag: String,
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn query(q: &str) -> BTreeMap<String, String> {
    q.split('&').filter(|p| !p.is_empty()).map(|p| {
        let (k, v) = p.split_once('=').unwrap_or((p, ""));
        (pct_decode(k), pct_decode(v))
    }).collect()
}

fn resp(status: u16, body: Value) -> Resp {
    let mut h = BTreeMap::new();
    h.insert("content-type".to_string(), "application/json".to_string());
    Resp { status, headers: h, body: if body.is_null() { Vec::new() } else { body.to_string().into_bytes() } }
}

impl FakeCloud {
    pub fn open(dir: &Path) -> Result<FakeCloud> {
        let s = Self::load(dir)?;
        if s.get("signed_in").and_then(|v| v.as_bool()) == Some(false) {
            return Err(Error::user(
                "The Xbox app on this PC isn't signed in.\nOpen the Xbox app, sign in with the account you play GTA VI on (top left), then press Convert again.",
            ));
        }
        let xuid = s.get("xuid").and_then(|v| v.as_str()).unwrap_or("2814000000000001").to_string();
        let gamertag = s.get("gamertag").and_then(|v| v.as_str()).unwrap_or("FakeTester").to_string();
        Ok(FakeCloud { dir: dir.to_path_buf(), xuid, gamertag })
    }

    fn load(dir: &Path) -> Result<Value> {
        let text = std::fs::read_to_string(dir.join("state.json")).map_err(|e| Error::other(format!("fake Xbox cloud: no state.json ({})", e)))?;
        serde_json::from_str(&text).map_err(|e| Error::other(format!("fake Xbox cloud: bad state.json ({})", e)))
    }

    fn save(&self, s: &Value) {
        let _ = std::fs::write(self.dir.join("state.json"), serde_json::to_string_pretty(s).unwrap_or_default());
    }

    fn atom_path(&self, id: &str) -> PathBuf {
        self.dir.join("atoms").join(format!("{}.bin", atom_id(id)))
    }

    fn note(&self, line: &str) {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.dir.join("requests.log")) {
            let _ = writeln!(f, "{}", line);
        }
    }

    fn header<'a>(r: &'a Req, name: &str) -> Option<&'a str> {
        r.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn handle(&mut self, r: &Req) -> Resp {
        let mut s = match Self::load(&self.dir) {
            Ok(s) => s,
            Err(e) => return resp(500, json!({"fake": e.to_string()})),
        };
        // the upload address: unsigned PUTs of blocks only
        if let Some(rest) = r.url.strip_prefix(BLOB_BASE) {
            if r.sign || r.method != "PUT" || Self::header(r, "x-ms-blob-type") != Some("BlockBlob") {
                return resp(400, json!({"fake": "blob upload must be an unsigned PUT with x-ms-blob-type: BlockBlob"}));
            }
            let (id, q) = rest.split_once('?').unwrap_or((rest, ""));
            let q = query(q);
            let id = atom_id(id);
            if q.get("comp").map(|c| c.as_str()) != Some("block") || q.get("sig").is_none() {
                return resp(403, json!({"fake": "no SAS / comp=block"}));
            }
            let Some(block) = q.get("blockid") else { return resp(400, json!({"fake": "no blockid"})) };
            if s["pending"].get(&id).is_none() {
                return resp(404, json!({"fake": "no such upload"}));
            }
            let bid: String = unb64(block).unwrap_or_default().iter().map(|b| format!("{:02x}", b)).collect();
            let _ = std::fs::create_dir_all(self.dir.join("blocks"));
            let _ = std::fs::write(self.dir.join("blocks").join(format!("{}-{}.bin", id, bid)), &r.body);
            return resp(201, Value::Null);
        }
        let root = format!("{}/users/xuid({})/scids/{}", STORAGE, self.xuid, SCID);
        let Some(suffix) = r.url.strip_prefix(&root) else {
            return resp(403, json!({"fake": "not this account's GTA VI storage"}));
        };
        if !r.sign {
            return resp(401, json!({"fake": "unsigned request to the service"}));
        }
        if Self::header(r, "x-xbl-contract-version") != Some("107") || Self::header(r, "x-xbl-pfn") != Some(PFN) {
            return resp(400, json!({"fake": "missing contract version 107 or GTA VI's PFN"}));
        }
        let (path, q) = suffix.split_once('?').unwrap_or((suffix, ""));
        let q = query(q);
        let lock_ok = |s: &Value| -> bool { s["lock"].as_str().is_some() && s["lock"].as_str() == Self::header(r, "x-xbl-lock-ext") };
        let containers = s["containers"].as_array().cloned().unwrap_or_default();
        let find = |name: &str| containers.iter().position(|c| c["fileName"].as_str().map(|f| f.eq_ignore_ascii_case(name)).unwrap_or(false));

        // an account that never saved GTA VI on an Xbox: its storage doesn't exist (the real service's answer)
        if s["no_storage"].as_bool() == Some(true) {
            return resp(404, json!({"code": 2005, "source": "TitleStorage", "description": "The requested data was not found.", "traceInformation": null}));
        }
        match (r.method.as_str(), path) {
            ("GET", "") => {
                let page = s["page_size"].as_u64().unwrap_or(100).max(1) as usize;
                let start = q.get("continuationToken").and_then(|t| t.strip_prefix('p')).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
                let list: Vec<Value> = containers
                    .iter()
                    .skip(start)
                    .take(page)
                    .map(|c| json!({"fileName": c["fileName"], "displayName": c["displayName"], "clientFileTime": c["clientFileTime"], "etag": c["etag"], "size": 0}))
                    .collect();
                let mut body = json!({"blobs": list});
                if start + page < containers.len() {
                    body["pagingInfo"] = json!({"continuationToken": format!("p{}", start + page), "totalItems": containers.len()});
                } else {
                    body["pagingInfo"] = json!({"totalItems": containers.len()});
                }
                resp(200, body)
            }
            ("PUT", "/lock") => {
                // "bare_only": it takes over only for the form without a name; "stubborn": it refuses that many times first
                let bare = s["bare_only"].as_bool() == Some(true) && q.contains_key("friendlyName");
                let left = s["stubborn"].as_u64().unwrap_or(0);
                let asked = q.get("breakLock").map(|v| v == "true").unwrap_or(false);
                if asked && left > 0 {
                    s["stubborn"] = json!(left - 1);
                    self.save(&s);
                } else if asked && !bare {
                    s["locked_by_other"] = json!(false);
                    s["lock"] = Value::Null;
                }
                if s["locked_by_other"].as_bool() == Some(true) {
                    return resp(409, json!({"code": 2019, "description": "locked by another client"}));
                }
                let Some(ext) = Self::header(r, "x-xbl-lock-ext") else { return resp(400, json!({"fake": "no lock id"})) };
                if Self::header(r, "x-xbl-lock-ver") != Some("1") {
                    return resp(400, json!({"fake": "no lock version"}));
                }
                if let Some(held) = s["lock"].as_str() {
                    if held != ext {
                        return resp(409, json!({"code": 2019}));
                    }
                }
                s["lock"] = json!(ext);
                self.save(&s);
                resp(200, json!({"lockExpiry": "2099-01-01T00:00:00Z"}))
            }
            ("DELETE", "/lock") => {
                // "fail_release": how many times giving the lock back fails first
                if let Some(n) = s["fail_release"].as_u64().filter(|n| *n > 0) {
                    s["fail_release"] = json!(n - 1);
                    self.save(&s);
                    return resp(500, Value::Null);
                }
                match s["lock"].as_str() {
                    None => resp(404, Value::Null),
                    Some(_) if !lock_ok(&s) => resp(409, Value::Null),
                    Some(_) => {
                        s["lock"] = Value::Null;
                        s["last_release_uploaded"] = json!(q.get("newSavesUploaded").map(|v| v == "true").unwrap_or(false));
                        self.save(&s);
                        resp(200, Value::Null)
                    }
                }
            }
            ("POST", p) if p.starts_with("/atoms/") => {
                if !lock_ok(&s) {
                    return resp(403, json!({"fake": "write without the lock"}));
                }
                let id = atom_id(&p["/atoms/".len()..]);
                let body: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
                if q.get("commit").map(|c| c.as_str()) == Some("true") {
                    let Some(size) = s["pending"].get(&id).and_then(|p| p["size"].as_u64()) else { return resp(404, json!({"fake": "no such upload"})) };
                    let mut data = Vec::new();
                    for b in body["blockIds"].as_array().cloned().unwrap_or_default() {
                        let bid: String = unb64(b.as_str().unwrap_or("")).unwrap_or_default().iter().map(|x| format!("{:02x}", x)).collect();
                        match std::fs::read(self.dir.join("blocks").join(format!("{}-{}.bin", id, bid))) {
                            Ok(d) => data.extend(d),
                            Err(_) => return resp(400, json!({"fake": "a block that was never uploaded"})),
                        }
                    }
                    if data.len() as u64 != size || body["size"].as_u64() != Some(size) {
                        return resp(400, json!({"fake": "size mismatch"}));
                    }
                    let _ = std::fs::create_dir_all(self.dir.join("atoms"));
                    let _ = std::fs::write(self.atom_path(&id), &data);
                    if let Some(p) = s["pending"].as_object_mut() {
                        p.remove(&id);
                    }
                    self.save(&s);
                    resp(201, Value::Null)
                } else {
                    let Some(size) = body["size"].as_u64() else { return resp(400, json!({"fake": "no size"})) };
                    if self.atom_path(&id).exists() {
                        return resp(409, json!({"fake": "atom id already used"}));
                    }
                    s["pending"][&id] = json!({"size": size});
                    self.save(&s);
                    resp(201, json!({"blobUri": format!("{}{}?sv=2021-08-06&sr=b&sig=fake%2Bsig%3D", BLOB_BASE, id.to_ascii_uppercase())}))
                }
            }
            ("PUT", p) if p.starts_with("/savedgames/") => {
                if !lock_ok(&s) {
                    return resp(403, json!({"fake": "write without the lock"}));
                }
                let name = pct_decode(&p["/savedgames/".len()..]);
                let Some(i) = find(&format!("{},savedGame", name)) else { return resp(404, json!({"fake": "no such container"})) };
                if Self::header(r, "If-Match") != containers[i]["etag"].as_str() {
                    return resp(412, json!({"fake": "version changed"}));
                }
                if s["fail_update"].as_bool() == Some(true) {
                    return resp(500, json!({"fake": "fail_update"}));
                }
                let body: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
                let new: Vec<(String, String)> = body["atoms"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|a| (a["name"].as_str().unwrap_or("").to_string(), a["atom"].as_str().unwrap_or("").to_string()))
                    .collect();
                let old: Vec<String> = containers[i]["atoms"].as_array().cloned().unwrap_or_default().iter().map(|a| a["name"].as_str().unwrap_or("").to_string()).collect();
                let mut a: Vec<&String> = new.iter().map(|x| &x.0).collect();
                let mut b: Vec<&String> = old.iter().collect();
                a.sort();
                b.sort();
                if a != b || new.iter().any(|(_, id)| id.contains(',') || !self.atom_path(id).exists()) {
                    return resp(400, json!({"fake": "bad atom list"}));
                }
                let atoms: Vec<Value> = new
                    .iter()
                    .map(|(n, id)| {
                        let size = std::fs::metadata(self.atom_path(id)).map(|m| m.len()).unwrap_or(0);
                        json!({"name": n, "atom": format!("{},binary", id.to_ascii_uppercase()), "size": size})
                    })
                    .collect();
                let n = s["next_etag"].as_u64().unwrap_or(100);
                s["next_etag"] = json!(n + 1);
                let c = &mut s["containers"][i];
                c["atoms"] = json!(atoms);
                c["etag"] = json!(format!("\"{}\"", n));
                c["clientFileTime"] = json!(q.get("clientFileTime").cloned().unwrap_or_default());
                c["displayName"] = json!(q.get("displayName").cloned().unwrap_or_default());
                self.save(&s);
                resp(200, Value::Null)
            }
            ("GET", p) if p.len() > 1 => {
                let name = pct_decode(&p[1..]);
                if let Some(i) = find(&name) {
                    let c = &containers[i];
                    let atoms = c["atoms"].as_array().cloned().unwrap_or_default();
                    let body = if s["map_shape"].as_bool() == Some(true) {
                        let mut m = serde_json::Map::new();
                        for a in &atoms {
                            m.insert(a["name"].as_str().unwrap_or("").to_string(), a["atom"].clone());
                        }
                        json!({"atoms": m})
                    } else {
                        json!({"atoms": atoms})
                    };
                    let mut out = resp(200, body);
                    out.headers.insert("etag".into(), c["etag"].as_str().unwrap_or("").to_string());
                    return out;
                }
                if name.to_ascii_lowercase().ends_with(",binary") {
                    return match std::fs::read(self.atom_path(&name)) {
                        Ok(d) => Resp { status: 200, headers: BTreeMap::new(), body: d },
                        Err(_) => resp(404, Value::Null),
                    };
                }
                resp(404, Value::Null)
            }
            _ => resp(405, json!({"fake": "not a request the service takes"})),
        }
    }
}

impl Transport for FakeCloud {
    fn send(&mut self, r: &Req) -> std::result::Result<Resp, String> {
        let shown = r.url.replace(&format!("/users/xuid({})/scids/{}", self.xuid, SCID), "");
        let shown = shown.split("&sig=").next().unwrap_or(&shown).to_string();
        let a = self.handle(r);
        self.note(&format!("{} {} {} -> {}", if r.sign { "SIGNED" } else { "PLAIN" }, r.method, shown, a.status));
        Ok(a)
    }
    fn xuid(&self) -> &str {
        &self.xuid
    }
    fn gamertag(&self) -> &str {
        &self.gamertag
    }
}
