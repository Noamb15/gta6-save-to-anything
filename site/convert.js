// The converter: runs the app's own code (convert.wasm, built from src/web.rs) on files in this browser's memory.
// The page starts it as a worker, so the page stays responsive. No save ever leaves this computer: the only two
// downloads are convert.wasm (from this site) and the key file below (from GitHub, checked by its SHA-256 in the code).

// Just enough of WASI preview 1 for Rust's std::fs, over a tree of Maps. files: {"/in/a.zip": Uint8Array}.
// Returns { code, log, err, files } with what's in /out afterwards.
async function run(module, args, files, env) {
  const ok = 0, BADF = 8, EXIST = 20, INVAL = 28, ISDIR = 31, NOENT = 44, NOTDIR = 54, NOTSUP = 58;
  const DIR = 3, FILE = 4;
  const root = new Map();                                   // a folder is a Map, a file is { data, size }
  const isDir = (n) => n instanceof Map;
  const parts = (p) => p.split("/").filter((s) => s && s !== ".");
  const find = (base, p) => parts(p).reduce((n, s) => (isDir(n) ? n.get(s) : undefined), base);
  const split = (base, p) => { const a = parts(p), name = a.pop(); return [find(base, a.join("/")), name]; };
  for (const d of ["in", "ps5", "keep", "out", "data"]) root.set(d, new Map());
  for (const [path, data] of Object.entries(files)) {
    const a = parts(path), name = a.pop();
    let d = root;
    for (const s of a) { if (!isDir(d.get(s))) d.set(s, new Map()); d = d.get(s); }
    d.set(name, { data, size: data.length });
  }

  const enc = new TextEncoder(), dec = new TextDecoder();
  const fds = [null, { text: [] }, { text: [] }, { node: root, pre: "/" }];
  let memory;
  const view = () => new DataView(memory.buffer);
  const bytes = (p, n) => new Uint8Array(memory.buffer, p, n);
  const str = (p, n) => dec.decode(bytes(p, n));
  const u32 = (p, v) => view().setUint32(p, v, true);
  const u64 = (p, v) => view().setBigUint64(p, BigInt(v), true);
  const list = (items, ptrs, buf) => {
    for (const s of items) { const b = enc.encode(s + "\0"); u32(ptrs, buf); bytes(buf, b.length).set(b); ptrs += 4; buf += b.length; }
    return ok;
  };
  const sizes = (items, n, len) => { u32(n, items.length); u32(len, items.reduce((t, s) => t + enc.encode(s).length + 1, 0)); return ok; };
  const vars = Object.entries(env).map(([k, v]) => `${k}=${v}`);
  const argv = ["gta6save", ...args];
  const stat = (node, p) => {
    bytes(p, 64).fill(0);
    view().setUint8(p + 16, isDir(node) ? DIR : FILE);
    u64(p + 24, 1); u64(p + 32, isDir(node) ? 0 : node.size);
    return ok;
  };
  const grow = (f, size) => {
    if (size > f.data.length) { const b = new Uint8Array(Math.max(size, f.data.length * 2, 65536)); b.set(f.data.subarray(0, f.size)); f.data = b; }
    if (size > f.size) f.size = size;
  };

  const wasi = {
    args_sizes_get: (n, len) => sizes(argv, n, len),
    args_get: (ptrs, buf) => list(argv, ptrs, buf),
    environ_sizes_get: (n, len) => sizes(vars, n, len),
    environ_get: (ptrs, buf) => list(vars, ptrs, buf),
    random_get: (p, n) => { for (let i = 0; i < n; i += 65536) crypto.getRandomValues(bytes(p + i, Math.min(65536, n - i))); return ok; },
    clock_time_get: (id, _precision, p) => { u64(p, id === 0 ? BigInt(Date.now()) * 1000000n : BigInt(Math.round(performance.now() * 1e6))); return ok; },
    poll_oneoff: (subs, events, n, p) => {
      if (!n) return INVAL;
      let done = 0;
      for (let i = 0; i < n; i++) {
        const sub = subs + 48 * i, type = view().getUint8(sub + 8);
        if (type !== 0) continue;
        const event = events + 32 * done++;
        const userdata = view().getBigUint64(sub, true);
        bytes(event, 32).fill(0);
        u64(event, userdata);
      }
      if (!done) return NOTSUP;
      u32(p, done);
      return ok;
    },
    proc_exit: (code) => { throw { exit: code }; },
    fd_prestat_get: (fd, p) => { if (!fds[fd]?.pre) return BADF; u32(p, 0); u32(p + 4, fds[fd].pre.length); return ok; },
    fd_prestat_dir_name: (fd, p, n) => { if (!fds[fd]?.pre) return BADF; bytes(p, n).set(enc.encode(fds[fd].pre).subarray(0, n)); return ok; },
    fd_fdstat_get: (fd, p) => {
      const f = fds[fd];
      if (!f && fd !== 0) return BADF;
      bytes(p, 24).fill(0);
      view().setUint8(p, !f || f.text ? 2 : isDir(f.node) ? DIR : FILE);
      u64(p + 8, 0x1fffffffn); u64(p + 16, 0x1fffffffn);
      return ok;
    },
    fd_filestat_get: (fd, p) => (fds[fd]?.node ? stat(fds[fd].node, p) : BADF),
    fd_close: (fd) => { if (!fds[fd]) return BADF; fds[fd] = undefined; return ok; },
    fd_seek: (fd, off, whence, p) => {
      const f = fds[fd];
      if (!f?.node || isDir(f.node)) return BADF;
      const to = Number(off) + [0, f.pos, f.node.size][whence];
      if (!(to >= 0)) return INVAL;
      f.pos = to; u64(p, to);
      return ok;
    },
    fd_read: (fd, iovs, n, p) => {
      const f = fds[fd];
      if (fd === 0) { u32(p, 0); return ok; }
      if (!f?.node) return BADF;
      if (isDir(f.node)) return ISDIR;
      let total = 0;
      for (let i = 0; i < n; i++) {
        const at = view().getUint32(iovs + 8 * i, true), len = view().getUint32(iovs + 8 * i + 4, true);
        const got = f.node.data.subarray(Math.min(f.pos, f.node.size), Math.min(f.pos + len, f.node.size));
        bytes(at, got.length).set(got);
        f.pos += got.length; total += got.length;
        if (got.length < len) break;
      }
      u32(p, total);
      return ok;
    },
    fd_write: (fd, iovs, n, p) => {
      const f = fds[fd];
      if (!f || (!f.text && isDir(f.node))) return BADF;
      let total = 0;
      for (let i = 0; i < n; i++) {
        const b = bytes(view().getUint32(iovs + 8 * i, true), view().getUint32(iovs + 8 * i + 4, true));
        if (f.text) f.text.push(b.slice());
        else { if (f.append) f.pos = f.node.size; grow(f.node, f.pos + b.length); f.node.data.set(b, f.pos); f.pos += b.length; }
        total += b.length;
      }
      u32(p, total);
      return ok;
    },
    fd_readdir: (fd, buf, len, cookie, p) => {
      const f = fds[fd];
      if (!f?.node) return BADF;
      if (!isDir(f.node)) return NOTDIR;
      const names = [...f.node.keys()];
      let used = 0;
      for (let i = Number(cookie); i < names.length && used < len; i++) {
        const name = enc.encode(names[i]), e = new Uint8Array(24 + name.length), v = new DataView(e.buffer);
        v.setBigUint64(0, BigInt(i + 1), true); v.setUint32(16, name.length, true);
        v.setUint8(20, isDir(f.node.get(names[i])) ? DIR : FILE);
        e.set(name, 24);
        const part = e.subarray(0, len - used);             // a cut-off last entry means "ask again from here"
        bytes(buf + used, part.length).set(part);
        used += part.length;
      }
      u32(p, used);
      return ok;
    },
    path_create_directory: (fd, p, n) => {
      const [d, name] = split(fds[fd].node, str(p, n));
      if (!isDir(d)) return NOENT;
      if (!name || d.has(name)) return EXIST;
      d.set(name, new Map());
      return ok;
    },
    path_filestat_get: (fd, _flags, p, n, out) => { const node = find(fds[fd].node, str(p, n)); return node ? stat(node, out) : NOENT; },
    path_open: (fd, _dirflags, p, n, oflags, _rights, _inherit, fdflags, out) => {
      const path = str(p, n), [d, name] = split(fds[fd].node, path);
      let node = find(fds[fd].node, path);
      if (node && (oflags & 5) === 5) return EXIST;
      if (!node) {
        if (!(oflags & 1)) return NOENT;
        if (!isDir(d)) return NOENT;
        d.set(name, node = { data: new Uint8Array(0), size: 0 });
      }
      if ((oflags & 2) && !isDir(node)) return NOTDIR;
      if ((oflags & 8) && !isDir(node)) { node.data = new Uint8Array(0); node.size = 0; }
      fds.push({ node, pos: 0, append: !!(fdflags & 1) });
      u32(out, fds.length - 1);
      return ok;
    },
    path_rename: (fd, p, n, fd2, p2, n2) => {
      const [a, from] = split(fds[fd].node, str(p, n)), [b, to] = split(fds[fd2].node, str(p2, n2));
      if (!isDir(a) || !isDir(b) || !a.has(from)) return NOENT;
      const node = a.get(from);
      a.delete(from); b.set(to, node);
      return ok;
    },
  };

  const instance = await WebAssembly.instantiate(module, { wasi_snapshot_preview1: wasi });
  memory = instance.exports.memory;
  let code = 0;
  try { instance.exports._start(); } catch (e) { if (e?.exit === undefined) { fds[2].text.push(enc.encode(String(e))); code = -1; } else code = e.exit; }
  const text = (f) => { const d = new TextDecoder(); return f.text.map((b) => d.decode(b, { stream: true })).join("") + d.decode(); };
  const out = {};
  for (const [name, f] of root.get("out")) if (!isDir(f)) out[name] = f.data.subarray(0, f.size);
  return { code, log: text(fds[1]), err: text(fds[2]), files: out };
}

if (typeof importScripts === "function") {
  let module;
  const get = async (url, what) => {
    try {
      const r = await fetch(url);
      if (!r.ok) throw new Error(r.status);
      return await r.arrayBuffer();
    } catch { throw new Error(`This page could not load ${what}. Check your internet connection (or your ad blocker) and try again.`); }
  };
  onmessage = async ({ data: { id, args, files } }) => {
    try {
      module ??= await WebAssembly.compile(await get("convert.wasm", "the converter"));
      const r = await run(module, args, files, { LOCALAPPDATA: "/data", TZ_MINUTES: -new Date().getTimezoneOffset() });
      if (!r.files["result.json"]) throw new Error(`The converter stopped (${(r.err || r.code).toString().trim().slice(0, 300)}). Please report it on GitHub.`);
      const result = JSON.parse(new TextDecoder().decode(r.files["result.json"]));
      if (result.file) result.zip = new Blob([r.files[result.file]], { type: "application/zip" });
      postMessage({ id, result, log: r.log });
    } catch (e) {
      postMessage({ id, result: { error: e.message || String(e) }, log: "" });
    }
  };
} else if (typeof module !== "undefined") module.exports = { run };
