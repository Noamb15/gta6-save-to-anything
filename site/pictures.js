// The step pictures: simple drawings of what's on the screen, with arrows. Each one is a function that gives an SVG.
const PIC = (() => {
  const W = 360, H = 210, INK = "#241238", GREY = "#7b6a8c", PINK = "#ff2d9b", SUN = "#ffd35c", GOOD = "#0f8a55", BAD = "#d12c4b";
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  const svg = (alt, body) => `<svg class="pic" viewBox="0 0 ${W} ${H}" role="img" aria-label="${esc(alt)}">${body}</svg>`;
  const text = (x, y, s, o = {}) => `<text x="${x}" y="${y}" font-size="${o.size || 13}" font-weight="${o.bold ? 700 : 500}" fill="${o.fill || INK}" text-anchor="${o.at || "start"}"${o.mono ? ' font-family="Consolas,monospace"' : ""}${o.fit ? ` textLength="${o.fit}" lengthAdjust="spacingAndGlyphs"` : ""}>${esc(s)}</text>`;
  const box = (x, y, w, h, fill, o = {}) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${o.r ?? 6}" fill="${fill}"${o.line ? ` stroke="${o.line}" stroke-width="${o.lw || 1.5}"` : ""}${o.dash ? ` stroke-dasharray="${o.dash}"` : ""}/>`;
  const win = (x, y, w, h, title, body = "", o = {}) =>
    box(x, y, w, h, o.dark ? "#11131f" : "#fbf8ff", { r: 8, line: o.dark ? "#4b4f73" : "#b9a8cb" }) +
    `<path d="M${x} ${y + 24}v-16a8 8 0 0 1 8-8h${w - 16}a8 8 0 0 1 8 8v16z" fill="${o.dark ? "#23263b" : "#e3d8ef"}"/>` +
    text(x + 10, y + 17, title, { size: 12, bold: 1, fill: o.dark ? "#fff" : INK }) +
    `<path d="M${x + w - 19} ${y + 8}l8 8m0-8l-8 8" stroke="${o.dark ? "#aab" : GREY}" stroke-width="1.6"/>` + body;
  const folder = (x, y, name, o = {}) => {
    const s = o.s || 1;
    return (o.sel ? box(x - 8, y - 6, 46 * s + 16, 36 * s + 30, "#d3e6ff", { r: 5, line: "#6aa5ee" }) : "") +
      `<path d="M${x} ${y + 4}a4 4 0 0 1 4-4h${13 * s}l${5 * s} ${5 * s}h${20 * s}a4 4 0 0 1 4 4v${23 * s}a4 4 0 0 1-4 4h-${38 * s}a4 4 0 0 1-4-4z" fill="#f2b632"/>` +
      `<path d="M${x} ${y + 11 * s}h${46 * s}v${21 * s}a4 4 0 0 1-4 4h-${46 * s - 8}a4 4 0 0 1-4-4z" fill="#ffd76a"/>` +
      text(x + 23 * s, y + 36 * s + 15, name, { size: 12, bold: 1, at: "middle", fill: o.fill });
  };
  const zip = (x, y, name, o = {}) => folder(x, y, name, o) + `<path d="M${x + 23 * (o.s || 1)} ${y + 5}v${28 * (o.s || 1)}" stroke="#5c4a1c" stroke-width="5" stroke-dasharray="3 2.5"/>`;
  const button = (x, y, w, s, o = {}) => box(x, y, w, o.h || 26, o.fill || "#6a4bd8", { r: 6 }) + text(x + w / 2, y + (o.h || 26) / 2 + 4.5, s, { size: o.size || 12.5, bold: 1, at: "middle", fill: o.ink || "#fff" });
  const key = (x, y, s, w = 40) => box(x, y + 4, w, 36, "#8f7ea2", { r: 8 }) + box(x, y, w, 36, "#fff", { r: 8, line: "#8f7ea2" }) + text(x + w / 2, y + 23, s, { size: 14, bold: 1, at: "middle" });
  // a fat arrow along a curve, from (x1,y1) to (x2,y2); bend moves its middle
  const arrow = (x1, y1, x2, y2, bend = [0, 0]) => {
    const cx = (x1 + x2) / 2 + bend[0], cy = (y1 + y2) / 2 + bend[1], a = Math.atan2(y2 - cy, x2 - cx), c = Math.cos(a), s = Math.sin(a);
    const p = (l, w) => `${(x2 - l * c - w * s).toFixed(1)} ${(y2 - l * s + w * c).toFixed(1)}`;
    const d = `M${x1} ${y1}Q${cx} ${cy} ${p(12, 0)}`, head = `M${x2} ${y2}L${p(17, 10)}L${p(17, -10)}Z`;
    return `<g fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="${d}" stroke="${INK}" stroke-width="10"/><path d="${head}" fill="${INK}" stroke="${INK}" stroke-width="6"/><path d="${d}" stroke="${SUN}" stroke-width="5.5"/><path d="${head}" fill="${SUN}" stroke="${SUN}" stroke-width="1.5"/></g>`;
  };
  const num = (x, y, n) => `<circle cx="${x}" cy="${y}" r="11.5" fill="${PINK}" stroke="#fff" stroke-width="2"/>` + text(x, y + 5, n, { size: 14, bold: 1, at: "middle", fill: "#fff" });
  const ring = (x, y, w, h) => box(x, y, w, h, "none", { r: 8, line: PINK, lw: 3 });
  const tick = (x, y) => `<circle cx="${x}" cy="${y}" r="10" fill="${GOOD}"/><path d="M${x - 4.5} ${y}l3.2 3.6 6-7" fill="none" stroke="#fff" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>`;
  const cross = (x, y) => `<circle cx="${x}" cy="${y}" r="10" fill="${BAD}"/><path d="M${x - 4} ${y - 4}l8 8m0-8l-8 8" stroke="#fff" stroke-width="2.6" stroke-linecap="round"/>`;
  const drop = (x, y, w, h, s = "Drop it here") => box(x, y, w, h, "#2e1249", { r: 10, line: "#ff9cc9", lw: 2, dash: "7 5" }) +
    `<path d="M${x + w / 2} ${y + h / 2 + 2}v-22m-9 8l9-9 9 9" fill="none" stroke="#ff9cc9" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"/>` + text(x + w / 2, y + h / 2 + 24, s, { size: 13, bold: 1, at: "middle", fill: "#fff" });
  const transferMenu = (on) => ["Console", "Download", "Library", "Settings"].map((s, i) => text(22, 60 + i * 30, s, s === on ? { fill: "#fff", bold: 1 } : { fill: "#99a" })).join("") + `<path d="M100 33v168" stroke="#2b2f4a"/>`;
  const short = (s, n) => (s.length > n ? s.slice(0, n - 1) + "…" : s);

  // the app's own window, its pages on the left
  // the app's own look: a Vice City sunset behind everything on the page
  const sunset = `<defs><linearGradient id="vice" x2="1" y2="1"><stop stop-color="#2c1050"/><stop offset="1" stop-color="#4d1636"/></linearGradient></defs><path d="M111 33h240v160a8 8 0 0 1-8 8h-232z" fill="url(#vice)"/><path d="M250 201a40 40 0 0 1 80 0z" fill="#ff8a5c" opacity=".16"/><path d="M250 186h80m-80 6h80m-80 6h80" stroke="#43163f" stroke-width="2"/>`;
  const app = (on, body) => win(8, 8, 344, 194, "GTA VI Save to Anything", ["Convert", "Saves", "Time Machine", "Auto Sync"].map((s, i) => (s === on ? box(14, 45 + i * 36, 90, 25, "#6e2f5e", { r: 12 }) : "") + text(59, 62 + i * 36, s, { size: 12, at: "middle", ...(s === on ? { fill: "#fff", bold: 1 } : { fill: "#c3aecd" }) })).join("") + `<path d="M110 33v168" stroke="#43264f"/>` + sunset + body, { dark: 1 });
  const seg = (x, y, names, on, w = 46) => { const k = Array.isArray(w) ? w : names.map(() => w); let at = x; return names.map((n, i) => { const r = box(at, y, k[i], 26, i === on ? "#8a3a75" : "#1a0d24", { r: 5, line: "#ad8fb3", lw: 1 }) + text(at + k[i] / 2, y + 17.5, n, { size: 12, bold: 1, at: "middle", fill: i === on ? "#fff" : "#dccbe4" }); at += k[i]; return r; }).join(""); };
  const say = (x, y, w, h, color, a, b) => box(x, y, w, h, color, { r: 8 }) + text(x + 12, y + 19, a, { size: 12.5, bold: 1, fill: "#fff" }) + (b ? text(x + 12, y + 36, b, { size: 11.5, fill: "#fff" }) : "");
  const tv = (x, y, w, h, body) => box(x, y, w, h, "#0b0d18", { r: 8, line: "#b9a8cb", lw: 3 }) + `<path d="M${x + w / 2 - 34} ${y + h + 11}h68M${x + w / 2} ${y + h + 1}v9" stroke="#b9a8cb" stroke-width="5" stroke-linecap="round"/>` + body;
  const ps5 = (x, y, o = {}) => `<path d="M${x} ${y}q17-8 16 12v62q0 9-10 9h-6z" fill="#f4f1fa" stroke="#b9a8cb" stroke-width="1.5"/><path d="M${x + 46} ${y}q-17-8-16 12v62q0 9 10 9h6z" fill="#f4f1fa" stroke="#b9a8cb" stroke-width="1.5"/>` + box(x + 15, y + 8, 16, 74, "#1c2033", { r: 3 }) + `<path d="M${x + 15} ${y + 12}v62m16-62v62" stroke="#5aa9ff" stroke-width="2"/>` + text(x + 23, y + 103, o.name || "PS5", { size: 13, bold: 1, at: "middle", fill: "#fff" });
  const xbox = (x, y) => box(x, y, 46, 83, "#1b1e1b", { r: 5, line: "#6b776b" }) + `<circle cx="${x + 11}" cy="${y + 12}" r="4.5" fill="#6be06b"/>` + `<path d="M${x + 8} ${y + 28}h30m-30 8h30" stroke="#3b463b" stroke-width="3" stroke-dasharray="3 3"/>` + text(x + 23, y + 103, "Xbox", { size: 13, bold: 1, at: "middle", fill: "#fff" });
  const pc = (x, y) => box(x, y, 106, 70, "#11131f", { r: 6, line: "#b9a8cb", lw: 3 }) + `<path d="M${x + 53} ${y + 71}v11m-24 1h48" stroke="#b9a8cb" stroke-width="5" stroke-linecap="round"/>` + text(x + 53, y + 103, "Your PC", { size: 13, bold: 1, at: "middle", fill: "#fff" });
  const disk = (x, y, s = 1) => `<g transform="translate(${x} ${y}) scale(${s})"><path d="M0 4a4 4 0 0 1 4-4h22l8 8v22a4 4 0 0 1-4 4H4a4 4 0 0 1-4-4z" fill="${PINK}" stroke="#fff" stroke-width="2"/><rect x="8" y="1" width="15" height="10" rx="1.5" fill="#fff"/><rect x="7" y="18" width="20" height="14" rx="1.5" fill="#fff"/></g>`;
  const cloud = (x, y) => `<path d="M${x + 20} ${y + 48}a18 18 0 0 1-2-36a25 25 0 0 1 47-5a21 21 0 0 1 7 41z" fill="#cfe6ff" stroke="#7fb2ea" stroke-width="2"/>`;
  const saveRow = (x, y, w, name, right, on) => box(x, y, w, 28, on ? "#8a3a75" : "#2a1236", { r: 6, line: on ? "#ffb0c8" : "#8f4a83" }) + text(x + 10, y + 18.5, name, { size: 12, bold: 1, fill: "#fff" }) + text(x + w - 10, y + 18.5, right, { size: 11.5, at: "end", fill: on ? "#fff" : "#d2bfdb" });

  return {
    garlicExport: () => svg("Garlic Save Manager: open BROWSE, press the three dots next to Grand Theft Auto VI, then press Export All Decrypted",
      win(8, 8, 344, 194, "Garlic Save Manager",
        button(22, 42, 78, "BROWSE") + text(124, 59, "IMPORT", { fill: "#9aa", bold: 1, size: 12.5 }) +
        box(22, 78, 316, 36, "#1c2033", { line: "#3b4063" }) + text(34, 101, "Grand Theft Auto VI", { fill: "#fff", bold: 1 }) + text(318, 102, "⋮", { fill: "#fff", bold: 1, size: 20, at: "middle" }) +
        box(150, 122, 172, 68, "#fff", { line: "#b9a8cb" }) + text(162, 144, "Export All Saves", { fill: "#8b8296" }) + text(162, 175, "Export All Decrypted", { bold: 1 }), { dark: 1 }) +
      cross(306, 140) + ring(153, 157, 166, 28) + tick(306, 171) + arrow(88, 146, 148, 171, [-12, 14]) + ring(19, 39, 84, 32) + num(104, 40, 1) + `<circle cx="318" cy="96" r="15" fill="none" stroke="${PINK}" stroke-width="3"/>` + num(292, 96, 2) + num(84, 142, 3)),
    transferGet: () => svg("GarlicTransfer: open Download, tick your GTA VI saves and press Download selected",
      win(8, 8, 344, 194, "GarlicTransfer", transferMenu("Download") +
        box(116, 46, 222, 34, "#1c2033", { line: "#3b4063" }) + box(126, 55, 16, 16, GOOD, { r: 3 }) + `<path d="M129.5 63l3.2 3.6 6-7" fill="none" stroke="#fff" stroke-width="2.4"/>` + text(152, 68, "Grand Theft Auto VI", { fill: "#fff", bold: 1 }) +
        box(116, 86, 222, 34, "#1c2033", { line: "#3b4063" }) + box(126, 95, 16, 16, "none", { r: 3, line: "#778" }) + text(152, 108, "Another game", { fill: "#99a" }) + button(116, 148, 222, "Download selected", { h: 34, size: 14 }), { dark: 1 }) +
      ring(15, 75, 76, 24) + num(95, 71, 1) + ring(121, 50, 26, 26) + num(116, 46, 2) + arrow(62, 176, 111, 166, [0, 8]) + num(50, 176, 3)),
    transferUnlock: () => svg("GarlicTransfer: open Library, pick the save, press More, then Decrypt and export",
      win(8, 8, 344, 194, "GarlicTransfer", transferMenu("Library") +
        text(116, 62, "Grand Theft Auto VI", { fill: "#fff", bold: 1 }) + button(252, 76, 84, "More ▾", { fill: "#343952" }) +
        box(160, 110, 176, 82, "#fff", { line: "#b9a8cb" }) + text(172, 134, "Decrypt and export", { bold: 1 }) + text(172, 160, "Export", { fill: GREY }) + text(172, 183, "Replace", { fill: GREY }), { dark: 1 }) +
      ring(15, 105, 76, 24) + num(91, 105, 1) + ring(248, 72, 92, 34) + num(248, 72, 2) + ring(164, 117, 168, 26) + num(164, 117, 3)),
    garlicZip: () => svg("The right file is PPSA38500_saves_dec.zip, with dec in its name",
      win(8, 8, 344, 194, "Downloads", zip(52, 62, "PPSA38500_saves_dec", { s: 1.25, sel: 0 }) + zip(236, 62, "PPSA38500_saves", { s: 1.25, fill: GREY }) +
        text(81, 148, "has “dec” in it", { at: "middle", bold: 1, fill: GOOD }) + text(265, 148, "still locked", { at: "middle", bold: 1, fill: BAD }) + text(180, 184, "Don't unzip it.", { at: "middle", fill: GREY })) + tick(122, 64) + cross(306, 64)),
    victoryExport: () => svg("In the game press F1, then EXPORT SAVE",
      key(26, 76, "F1", 62) + arrow(98, 96, 150, 96) + win(156, 22, 190, 166, "Victory", button(174, 64, 154, "EXPORT SAVE", { h: 36, size: 14 }) + button(174, 116, 154, "IMPORT SAVE", { h: 36, size: 14, fill: "#343952", ink: "#9aa" }), { dark: 1 }) + ring(170, 60, 162, 44) + num(36, 70, 1) + num(170, 60, 2)),
    victoryImport: () => svg("In the game press F1, then IMPORT SAVE, and pick the new zip",
      key(26, 76, "F1", 62) + arrow(98, 96, 150, 96) + win(156, 22, 190, 166, "Victory", button(174, 64, 154, "EXPORT SAVE", { h: 36, size: 14, fill: "#343952", ink: "#9aa" }) + button(174, 116, 154, "IMPORT SAVE", { h: 36, size: 14 }), { dark: 1 }) + ring(170, 112, 162, 44) + num(36, 70, 1) + num(170, 112, 2)),
    victoryFolder: (file) => svg("Drag the new zip from Downloads into the Saves folder next to your game",
      win(8, 20, 152, 170, "Downloads", zip(58, 72, "", { s: 1.2 }) + text(84, 138, short(file, 22), { size: 10.5, bold: 1, at: "middle" })) +
      win(196, 20, 156, 170, "Your game folder", folder(246, 72, "Saves", { s: 1.2, sel: 1 })) + arrow(120, 92, 236, 92, [0, -34])),
    mandyBackup: () => svg("Leonida launcher: open Saves, then press Back up",
      win(8, 8, 344, 194, "Leonida launcher", text(24, 60, "Play", { fill: "#99a" }) + text(24, 90, "Saves", { fill: "#fff", bold: 1, size: 15 }) + `<path d="M104 33v168" stroke="#2b2f4a"/>` +
        button(134, 78, 96, "Back up", { h: 36, size: 14 }) + button(242, 78, 96, "Restore", { h: 36, size: 14, fill: "#343952", ink: "#9aa" }), { dark: 1 }) + ring(17, 72, 60, 28) + num(80, 72, 1) + ring(130, 74, 104, 44) + num(130, 74, 2) + arrow(182, 178, 182, 122)),
    mandyRestore: () => svg("Leonida launcher: open Saves, then press Restore and pick the new zip",
      win(8, 8, 344, 194, "Leonida launcher", text(24, 60, "Play", { fill: "#99a" }) + text(24, 90, "Saves", { fill: "#fff", bold: 1, size: 15 }) + `<path d="M104 33v168" stroke="#2b2f4a"/>` +
        button(134, 78, 96, "Back up", { h: 36, size: 14, fill: "#343952", ink: "#9aa" }) + button(242, 78, 96, "Restore", { h: 36, size: 14 }), { dark: 1 }) + ring(17, 72, 60, 28) + num(80, 72, 1) + ring(238, 74, 104, 44) + num(238, 74, 2) + arrow(290, 178, 290, 122)),
    close: (name) => svg(`Close ${name} and the game`,
      win(60, 26, 240, 158, short(name, 24), `<circle cx="180" cy="118" r="34" fill="none" stroke="#4b4f73" stroke-width="3"/><path d="M170 100l26 18-26 18z" fill="#4b4f73"/>`, { dark: 1 }) + `<circle cx="285" cy="38" r="15" fill="none" stroke="${PINK}" stroke-width="3"/>` + arrow(216, 92, 271, 51, [-4, -12])),
    run: (path) => svg("Hold the Windows key and press R. Paste the folder into the box and press OK",
      `<g>${key(14, 34, "", 46)}<path d="M27 43h9v8h-9zm11 0h9v8h-9zm-11 10h9v8h-9zm11 0h9v8h-9z" fill="#1377d4"/></g>` + text(70, 58, "+", { size: 18, bold: 1, fill: "#fff", at: "middle" }) + key(80, 34, "R", 42) + arrow(68, 88, 100, 122, [-14, 10]) + num(16, 32, 1) +
      win(106, 84, 246, 118, "Run", text(118, 138, "Open:", { size: 12 }) + box(158, 122, 182, 25, "#fff", { r: 3, line: "#6aa5ee", lw: 2 }) + text(163, 139, short(path, 30), { size: 11, mono: 1, ...(path.length > 27 ? { fit: 172 } : {}) }) + button(262, 162, 78, "OK", { fill: "#1377d4" })) + num(158, 121, 2) + ring(258, 158, 86, 34) + num(258, 160, 3)),
    dragIn: () => svg("Drag the folder named 7952987A onto the box on this page",
      win(8, 20, 146, 170, "data", folder(54, 76, "7952987A", { s: 1.1, sel: 1 })) + win(192, 20, 160, 170, "This page", drop(206, 60, 132, 112)) + arrow(112, 98, 236, 106, [0, -44])),
    zipIn: (file) => svg("Drag the zip onto the box on this page",
      win(8, 20, 146, 170, "Your files", zip(54, 76, short(file, 21), { s: 1.1, sel: 0 })) + win(192, 20, 160, 170, "This page", drop(206, 60, 132, 112)) + arrow(112, 98, 236, 106, [0, -44])),
    backup: () => svg("Click the folder 7952987A, press Ctrl and C. Go to your desktop, press Ctrl and V",
      win(8, 14, 146, 122, "data", folder(54, 52, "7952987A", { s: 1.1, sel: 1 })) + box(206, 14, 146, 122, "#3b7fc4", { r: 8, line: "#a9cdf2" }) + text(279, 33, "Desktop", { at: "middle", bold: 1, fill: "#fff" }) + folder(254, 52, "7952987A", { s: 1.1, fill: "#fff" }) +
      arrow(150, 76, 212, 76) + key(22, 154, "Ctrl", 52) + text(84, 178, "+", { bold: 1, fill: "#fff", at: "middle", size: 16 }) + key(94, 154, "C") + key(220, 154, "Ctrl", 52) + text(282, 178, "+", { bold: 1, fill: "#fff", at: "middle", size: 16 }) + key(292, 154, "V") + num(20, 152, 1) + num(218, 152, 2)),
    copyIn: (file) => svg("Open the new zip and drag the folder 7952987A from it into the data window",
      win(8, 20, 152, 170, short(file, 18), folder(56, 72, "7952987A", { s: 1.1, sel: 1 }) + text(84, 172, "the new zip", { at: "middle", fill: GREY, size: 12 })) +
      win(200, 20, 152, 170, "data", folder(220, 72, "7952987A", { s: 1.1 }) + text(276, 172, "drop it in the empty part", { at: "middle", fill: GREY, size: 11.5 }) + box(288, 66, 54, 72, "none", { r: 8, line: GREY, dash: "5 4" })) + arrow(114, 92, 312, 100, [0, -74])),
    play: (title = "Load game") => svg("Start the game and load your save",
      win(40, 16, 280, 178, "GTA VI", text(62, 68, title, { size: 16, bold: 1, fill: "#fff" }) + [0, 1, 2].map((i) => box(62, 82 + i * 34, 236, 27, i ? "#23263b" : PINK, { r: 5 }) + text(74, 100 + i * 34, ["Your save from before", "Story save 2", "Autosave"][i], { fill: i ? "#99a" : "#fff", bold: !i })).join(""), { dark: 1 }) + tick(280, 95) + arrow(14, 130, 60, 98, [-4, -6])),
    unzip: (file) => svg("Right-click the new zip and press Extract All",
      win(8, 14, 344, 182, "Downloads", zip(54, 62, short(file, 22), { s: 1.2, sel: 0 }) + box(178, 64, 156, 92, "#fff", { line: "#b9a8cb" }) + text(192, 87, "Open", { fill: GREY }) + text(192, 115, "Extract All…", { bold: 1 }) + text(192, 143, "Cut", { fill: GREY })) + arrow(118, 82, 174, 108, [0, -14]) + ring(181, 98, 150, 26) + num(54, 62, 1) + num(334, 98, 2)),
    garlicImport: (top = "PPSA38500") => svg(`Open the ${top} folder, select everything in it with Ctrl and A, and drag it all onto the IMPORT tab of Garlic Save Manager`,
      win(8, 10, 160, 150, top, folder(26, 46, "sdimg_…", { s: 0.9, sel: 1 }) + folder(102, 46, "sdimg_…", { s: 0.9, sel: 1 }) + text(88, 140, "all of them", { at: "middle", bold: 1, size: 12 })) + key(14, 168, "Ctrl", 52) + text(76, 192, "+", { bold: 1, fill: "#fff", at: "middle", size: 16 }) + key(86, 168, "A") +
      win(204, 10, 148, 192, "Garlic", text(216, 56, "BROWSE", { fill: "#889", bold: 1, size: 11.5 }) + button(272, 40, 68, "IMPORT", { size: 12 }) + drop(216, 84, 124, 100), { dark: 1 }) + ring(269, 37, 74, 32) + num(146, 184, 1) + arrow(140, 92, 236, 128, [0, -34]) + num(268, 72, 2)),
    // Auto Sync
    syncIdea: () => svg("One new save goes from your PC to your other emulators, your PS5 and your Xbox",
      pc(127, 48) + disk(163, 66, 1) + ps5(20, 48) + xbox(294, 48) + arrow(122, 84, 74, 84, [0, -12]) + arrow(238, 84, 286, 84, [0, -12]) + text(180, 26, "One new save. Everyone gets it.", { size: 15, bold: 1, at: "middle", fill: "#fff" })),
    syncOpen: () => svg("In the app, press Auto Sync on the left",
      app("Auto Sync", text(218, 63, "Sync my saves", { bold: 1, fill: "#fff", size: 13, at: "end" }) + seg(232, 45, ["Off", "On"], 0, 50) + box(122, 84, 218, 50, "#1a0d24", { line: "#8f4a83" }) + text(134, 113, "Which emulators", { fill: "#e6dbe5", size: 12 })) + ring(11, 150, 96, 31) + arrow(168, 178, 111, 167, [0, 10]) + num(182, 180, 1)),
    syncOn: () => svg("Next to Sync my saves, press On",
      app("Auto Sync", text(218, 63, "Sync my saves", { bold: 1, fill: "#fff", size: 13, at: "end" }) + seg(232, 45, ["Off", "On"], 1, 50) + box(122, 88, 218, 100, "#1a0d24", { line: "#8f4a83" }) + text(134, 112, "Which emulators", { fill: "#e6dbe5", size: 12 })) + ring(279, 41, 56, 34) + arrow(250, 150, 305, 79, [14, 10]) + tick(333, 43)),
    syncWhich: () => svg("Choose all emulators, or only the ones you pick",
      app("Auto Sync", text(122, 60, "Which emulators", { bold: 1, fill: "#fff" }) + seg(122, 72, ["All of them", "Only the ones I pick"], 1, [82, 134]) + [["VODKA", 1], ["Victory", 1], ["Mandy", 0]].map(([n, on], i) => box(122 + i * 74, 116, 68, 28, on ? "#8a3a75" : "#1a0d24", { r: 8, line: "#ad8fb3" }) + text(156 + i * 74, 134.5, (on ? "✓ " : "") + n, { size: 12, bold: 1, at: "middle", fill: on ? "#fff" : "#dccbe4" })).join("") + text(122, 178, "Pick the one you play in, too.", { size: 12, fill: "#cbbfca" })) + ring(118, 68, 224, 34) + num(338, 66, 1) + ring(118, 112, 146, 36) + num(191, 156, 2)),
    syncWhen: () => svg("Under When I stop playing, choose Ask me or Sync by itself",
      app("Auto Sync", text(122, 62, "When I stop playing", { bold: 1, fill: "#fff" }) + seg(122, 74, ["Off", "Ask me", "Sync by itself"], 1, [44, 66, 106]) + text(122, 132, "Ask me: a small window asks first.", { size: 11.5, fill: "#e6dbe5" }) + text(122, 154, "By itself: it just does it.", { size: 11.5, fill: "#e6dbe5" }) + text(122, 176, "Off: only while this app is open.", { size: 11.5, fill: "#e6dbe5" })) + ring(163, 70, 72, 34) + num(236, 106, 1)),
    syncClose: () => svg("Save in the game, then close the game",
      win(50, 26, 260, 158, "GTA VI", saveRow(74, 74, 150, "Save game", "Slot 1", 1) + text(180, 136, "Saved!", { size: 16, bold: 1, at: "middle", fill: "#7be0a8" }), { dark: 1 }) + num(76, 74, 1) + `<circle cx="295" cy="38" r="15" fill="none" stroke="${PINK}" stroke-width="3"/>` + arrow(250, 116, 284, 53, [6, 0]) + num(318, 20, 2)),
    syncAsk: () => svg("A small window asks. Press Sync",
      box(44, 22, 272, 166, "#241c22", { r: 8, line: "#b9a8cb" }) + text(62, 54, "New save in VODKA", { size: 17, bold: 1, fill: "#fff" }) + saveRow(62, 68, 236, "Building a Life", "Slot 1 · 17%", 0) + text(62, 118, "Put this save into Victory and your PS5 too?", { size: 11.5, fill: "#dccfd9" }) + button(62, 136, 84, "Sync", { fill: "#ffb0c8", ink: "#4a1226", h: 32, size: 14 }) + text(172, 157, "Not now", { bold: 1, fill: "#ffb0c8" }) + ring(58, 132, 92, 40) + arrow(26, 202, 74, 174, [0, 6])),
    syncChoose: () => svg("Two different saves in one slot: press the one you want to keep, then Keep these",
      app("Auto Sync", text(122, 56, "Which save do you want to keep?", { size: 12.5, bold: 1, fill: "#ffd35c" }) + text(122, 78, "Slot 1", { size: 12, bold: 1, fill: "#fff" }) + saveRow(122, 86, 216, "your PS5", "62% · today", 1) + saveRow(122, 120, 216, "VODKA", "17% · last week", 0) + button(122, 162, 100, "Keep these", { fill: "#ffb0c8", ink: "#4a1226", h: 28 })) + ring(118, 82, 224, 36) + num(338, 80, 1) + ring(118, 158, 108, 36) + num(230, 160, 2)),
    // Auto Sync with a PS5
    ps5Garlic: () => svg("Open Garlic SaveMgr on the PS5. It shows a message with port 8082",
      tv(92, 16, 252, 150, box(108, 32, 190, 42, "#2b2f4a", { r: 8, line: "#6a7bd0" }) + disk(116, 38, 0.8) + text(152, 50, "Garlic SaveMgr", { size: 12.5, bold: 1, fill: "#fff" }) + text(152, 66, "port 8082", { size: 12, fill: "#cdd3ff" }) + text(218, 124, "It's open now", { size: 14, bold: 1, at: "middle", fill: "#7be0a8" })) + ps5(22, 62) + ring(104, 28, 198, 50) + num(104, 28, 1) + tick(304, 74)),
    ps5Address: () => svg("On the PS5: Settings, Network, Connection Status, View Connection Status. Look at IPv4 Address",
      tv(14, 10, 332, 172, ["Settings", "Network", "Connection Status", "View Connection Status"].map((n, i) => text(28 + (i % 2) * 118, 36 + (i >> 1) * 24, n + (i < 3 ? "  ›" : ""), { size: 12, bold: 1, fill: "#cdd3ff" })).join("") + `<path d="M26 74h308" stroke="#2b2f4a"/>` + [["Connection", "Wi-Fi"], ["IPv4 Address", "192.168.1.20"], ["Subnet Mask", "255.255.255.0"]].map(([a, b], i) => text(30, 100 + i * 28, a, { size: 13, fill: i === 1 ? "#fff" : "#8f96b8", bold: i === 1 }) + text(328, 100 + i * 28, b, { size: i === 1 ? 15 : 13, bold: i === 1, at: "end", fill: i === 1 ? "#ffd35c" : "#8f96b8" })).join("")) + ring(24, 111, 312, 26)),
    ps5Type: () => svg("In the app, turn on PS5, type the address and press Connect",
      app("Auto Sync", text(122, 62, "PS5 (jailbroken)", { bold: 1, fill: "#fff", size: 12.5 }) + seg(244, 46, ["Off", "On"], 1, 46) + box(122, 92, 128, 34, "#2c2430", { r: 7, line: "#6d5d6c" }) + text(134, 114, "192.168.1.20", { size: 14, bold: 1, fill: "#fff" }) + button(258, 94, 80, "Connect", { fill: "#ffb0c8", ink: "#4a1226", h: 30 }) + text(122, 158, "The number from your TV goes here.", { size: 11.5, fill: "#cbbfca" })) + ring(287, 42, 52, 34) + num(284, 44, 1) + ring(118, 88, 136, 42) + num(120, 90, 2) + ring(254, 90, 88, 38) + num(342, 92, 3)),
    ps5Green: () => svg("A green box says Connected. If a yellow box asks for one switch, press Turn it on for me",
      app("Auto Sync", say(120, 46, 220, 46, "#07593a", "✓  Connected: you", "9 saves. Leave Garlic open.") + text(230, 112, "or, the first time:", { size: 11.5, at: "middle", fill: "#cbbfca" }) + say(120, 120, 220, 28, "#6a5100", "One switch in Garlic is still off") + button(120, 158, 136, "Turn it on for me", { fill: "#8a3a75", h: 30 })) + tick(334, 48) + ring(116, 154, 144, 38) + arrow(318, 188, 265, 174, [0, 8])),
    ps5ToPc: () => svg("Save on the PS5 and quit the game. The save goes to your PC by itself",
      ps5(34, 46) + pc(216, 46) + arrow(94, 88, 208, 88, [0, -52]) + disk(134, 26, 1) + text(180, 190, "Save  ·  quit the game  ·  wait a moment", { size: 13, bold: 1, at: "middle", fill: "#fff" })),
    pcToPs5: () => svg("Save on the PC and close the emulator. The save goes to your PS5. Don't start the game there until it's done",
      pc(38, 40) + ps5(276, 40) + arrow(152, 84, 268, 84, [0, -52]) + disk(192, 20, 1) + say(46, 164, 268, 30, "#7d1226", "Wait. Don't start GTA VI on the PS5 yet.")),
    // Auto Sync with an Xbox
    xboxQuit: () => svg("On the Xbox: press the Xbox button, go to GTA VI, press the Menu button and choose Quit",
      tv(14, 10, 332, 160, box(28, 26, 140, 128, "#15241a", { r: 6, line: "#2f4a37" }) + text(42, 50, "Home", { fill: "#9db3a3" }) + box(34, 62, 128, 30, "#1f7a3d", { r: 5 }) + text(44, 82, "GTA VI", { bold: 1, fill: "#fff" }) + text(42, 114, "My games", { fill: "#9db3a3" }) + box(192, 52, 138, 74, "#fff", { r: 6 }) + text(206, 76, "Manage game", { fill: GREY }) + text(206, 107, "Quit", { bold: 1, size: 15 })) + arrow(150, 124, 194, 106, [0, 8]) + ring(196, 88, 130, 30) + num(38, 62, 1) + num(328, 88, 2)),
    xboxApp: () => svg("On the PC, open the Xbox app and sign in with the account you play GTA VI on",
      win(30, 16, 300, 178, "Xbox", `<circle cx="72" cy="76" r="20" fill="#1f7a3d"/><circle cx="72" cy="70" r="7" fill="#fff"/><path d="M59 88q13-15 26 0" fill="#fff"/>` + text(104, 72, "The account you", { size: 14, bold: 1, fill: "#fff" }) + text(104, 91, "play GTA VI on", { size: 14, bold: 1, fill: "#fff" }) + button(56, 126, 248, "Signed in", { fill: "#1f7a3d", h: 36, size: 14 }), { dark: 1 }) + ring(46, 50, 180, 54) + tick(222, 52) + tick(300, 128)),
    normalCode: () => svg("The app shows a code. The GarlicSaves page shows the same code. Approve it",
      app("Auto Sync", text(122, 56, "Your GarlicSaves code", { bold: 1, fill: "#fff", size: 12.5 }) + text(122, 88, "WXYZ-1234", { bold: 1, fill: "#ffb0c8", size: 24 })) + win(150, 104, 200, 98, "garlicsaves.com", text(162, 146, "WXYZ-1234", { bold: 1, size: 14 }) + button(162, 160, 90, "Approve", { fill: GOOD })) + ring(158, 156, 98, 34) + tick(262, 141) + arrow(272, 78, 302, 128, [22, -6])),
    normalId: () => svg("Type your PSN account ID, 16 letters and digits, in the app",
      app("Auto Sync", text(122, 58, "PS5 (no jailbreak, experimental)", { bold: 1, fill: "#fff", size: 11.5 }) + text(122, 86, "Your PSN account ID:", { size: 12, fill: "#cbbfca" }) + box(122, 96, 214, 34, "#2c2430", { r: 7, line: "#6d5d6c" }) + text(134, 118, "0123456789abcdef", { size: 14, bold: 1, fill: "#fff", mono: 1 }) + text(122, 156, "Not your online name.", { size: 11.5, fill: "#cbbfca" })) + ring(118, 92, 222, 42)),
    normalReady: () => svg("The PS5 is on, GTA VI is closed, and it is in the same home network as the PC",
      ps5(34, 46) + pc(216, 46) + `<g fill="none" stroke="${SUN}" stroke-width="5" stroke-linecap="round"><path d="M112 72q35-34 70 0m-56 14q21-20 42 0"/></g><circle cx="147" cy="101" r="5" fill="${SUN}"/>` + text(147, 128, "same Wi-Fi", { size: 12, bold: 1, at: "middle", fill: "#fff" }) + text(180, 190, "PS5 on  ·  game closed  ·  home screen", { size: 13, bold: 1, at: "middle", fill: "#fff" })),
    normalPress: () => svg("Press Sync my PS5 in the app, then press the power button on the PS5 once",
      win(10, 30, 200, 116, "GTA VI Save to Anything", button(30, 70, 160, "Sync my PS5", { fill: "#ffb0c8", ink: "#4a1226", h: 32 }) + text(110, 128, "Press the power button now", { size: 11.5, at: "middle", fill: "#ffd35c" }), { dark: 1 }) + ring(26, 66, 168, 40) + num(26, 66, 1) + ps5(272, 46) + `<circle cx="295" cy="116" r="5" fill="#fff" stroke="${PINK}" stroke-width="3"/>` + arrow(226, 160, 285, 117, [-4, -14]) + num(224, 164, 2) + text(180, 200, "One short press, until it beeps", { size: 13, bold: 1, at: "middle", fill: "#fff" })),
    normalDone: () => svg("The PS5 restarts, and a green box in the app says Synced",
      app("Auto Sync", text(122, 58, "PS5 (no jailbreak, experimental)", { bold: 1, fill: "#fff", size: 11.5 }) + say(120, 74, 220, 46, "#07593a", "✓  Synced: you", "9 saves came from your PS5.") + text(230, 150, "The PS5 restarts. Play again!", { size: 12, at: "middle", fill: "#cbbfca" })) + tick(334, 76)),
    xboxOn: () => svg("In the app, turn on Xbox. Wait until the green box says Connected",
      app("Auto Sync", text(122, 66, "Xbox (BETA)", { bold: 1, fill: "#fff", size: 12.5 }) + seg(244, 50, ["Off", "On"], 1, 46) + say(120, 104, 220, 46, "#07593a", "✓  Connected: you", "10 saves.")) + ring(287, 46, 52, 34) + num(284, 48, 1) + arrow(312, 86, 288, 108, [10, 4]) + num(122, 104, 2)),
    xboxCloud: () => svg("The save goes from the Xbox to the cloud, and from there to your PC. It works the other way too",
      xbox(22, 66) + cloud(134, 14) + disk(164, 24, 0.95) + pc(240, 66) + arrow(74, 92, 134, 52, [-10, -16]) + arrow(226, 52, 286, 60, [18, -20]) + text(180, 104, "about", { at: "middle", fill: "#fff" }) + text(180, 122, "1 minute", { at: "middle", bold: 1, fill: "#fff", size: 15 })),
    // more of the app
    seeSaves: () => svg("In the app, press Saves on the left. You see the name, slot and progress of every save",
      app("Saves", text(126, 62, "Saves", { size: 17, bold: 1, fill: "#fff" }) + saveRow(122, 78, 216, "Building a Life", "Slot 1 · 17%", 0) + saveRow(122, 112, 216, "Island Dreams", "Slot 2 · 62%", 0) + saveRow(122, 146, 216, "Autosave", "62%", 0)) + ring(11, 78, 96, 31) + num(107, 78, 1)),
    pickSaves: () => svg("On the Convert page, under Which saves, press Only the ones I pick and tick the saves you want",
      app("Convert", text(122, 58, "Which saves", { bold: 1, fill: "#fff" }) + seg(122, 68, ["All of them", "Only the ones I pick"], 1, [82, 134]) + [["Building a Life", "Slot 1", 1], ["Island Dreams", "Slot 2", 0]].map(([n, r, on], i) => saveRow(122, 110 + i * 36, 216, "", r, on) + box(131, 117 + i * 36, 14, 14, on ? "#ffb0c8" : "none", { r: 3, line: "#ffb0c8" }) + text(152, 128.5 + i * 36, n, { size: 12, bold: 1, fill: "#fff" }) + (on ? `<path d="M134 ${124 + i * 36}l3 3.4 5-6" fill="none" stroke="#4a1226" stroke-width="2.4"/>` : "")).join("")) + ring(202, 64, 138, 34) + num(338, 62, 1) + ring(118, 106, 224, 36) + num(118, 124, 2)),
    kytyPick: () => svg("On the Convert page, choose where the save is under From, and KytyPS5 under To. Then press Convert",
      app("Convert", text(122, 56, "From", { size: 12, bold: 1, fill: "#cbbfca" }) + saveRow(122, 64, 216, "VODKA", "▾", 0) + text(122, 109, "To", { size: 12, bold: 1, fill: "#cbbfca" }) + saveRow(122, 117, 216, "KytyPS5", "▾", 1) + button(122, 160, 100, "Convert", { fill: "#ffb0c8", ink: "#4a1226", h: 30 })) + ring(118, 60, 224, 36) + num(338, 58, 1) + ring(118, 113, 224, 36) + num(338, 111, 2) + ring(118, 156, 108, 38) + num(230, 158, 3)),
    takeOver: () => svg("On the Convert page, under Cloud saves in use, choose Take over. Then press Send to Xbox",
      app("Convert", text(122, 56, "Cloud saves in use", { bold: 1, fill: "#fff" }) + saveRow(122, 66, 216, "Wait for the Xbox", "try first", 0) + saveRow(122, 104, 216, "Take over", "only if stuck", 1) + button(122, 154, 124, "Send to Xbox", { fill: "#ffb0c8", ink: "#4a1226", h: 32 })) + ring(118, 100, 224, 36) + num(338, 98, 1) + ring(118, 150, 132, 40) + num(254, 152, 2)),
    copyReport: () => svg("Press Show details, then Copy report, then Report a problem",
      app("Convert", say(120, 42, 220, 28, "#7d1226", "Something went wrong") + text(134, 98, "Show details", { bold: 1, fill: "#ffb0c8" }) + button(122, 114, 112, "Copy report", { fill: "#8a3a75", h: 32 }) + text(134, 178, "Report a problem", { bold: 1, fill: "#ffb0c8" })) + ring(118, 80, 108, 28) + num(230, 82, 1) + ring(118, 110, 120, 40) + num(242, 112, 2) + ring(118, 160, 138, 28) + num(260, 162, 3)),
    pasteReport: () => svg("On GitHub, click the Log / report box and press Ctrl and V",
      win(8, 8, 344, 140, "GitHub: Save problem", text(24, 58, "Log / report", { bold: 1 }) + box(24, 68, 312, 66, "#fff", { r: 5, line: "#6aa5ee", lw: 2 }) + text(34, 90, "Your report goes here", { size: 12.5, fill: GREY })) + ring(20, 64, 320, 74) + key(120, 160, "Ctrl", 52) + text(182, 184, "+", { bold: 1, fill: "#fff", at: "middle", size: 16 }) + key(192, 160, "V") + arrow(246, 180, 290, 142, [14, 4])),
    // the Time Machine
    timeOpen: () => svg("In the app, press Time Machine on the left",
      app("Time Machine", text(126, 64, "Time Machine", { size: 17, bold: 1, fill: "#fff" }) + `<path d="M134 84v104" stroke="#ffb0c8" stroke-width="3"/>` + [0, 1, 2].map((i) => `<circle cx="134" cy="${94 + i * 38}" r="6" fill="#ffb0c8"/>` + box(150, 80 + i * 38, 188, 28, "#2a1236", { r: 6, line: "#8f4a83" }) + text(162, 98.5 + i * 38, ["Today", "Yesterday", "Last week"][i], { size: 12, fill: "#e6dbe5" })).join("")) + ring(11, 114, 96, 31) + arrow(168, 160, 111, 134, [0, 12])),
    timeCopy: () => svg("Before a big mission press Save a copy now",
      app("Time Machine", text(122, 62, "A big mission is coming?", { size: 13, bold: 1, fill: "#fff" }) + button(122, 82, 172, "Save a copy now", { fill: "#ffb0c8", ink: "#4a1226", h: 38, size: 14.5 }) + disk(306, 84, 1)) + ring(118, 78, 180, 46) + arrow(208, 184, 208, 130, [16, 0])),
    timeName: () => svg("Give the copy a name you will remember",
      app("Time Machine", box(122, 60, 216, 92, "#2a1236", { r: 8, line: "#8f4a83" }) + text(134, 88, "Before the bank", { size: 16, bold: 1, fill: "#fff" }) + `<path d="M134 97h132" stroke="#ffb0c8" stroke-width="2"/><path d="M${134 + 130} 74v18" stroke="#ffb0c8" stroke-width="2"/>` + text(134, 130, "Today, 18:20", { size: 12, fill: "#d2bfdb" })) + ring(128, 68, 146, 36) + arrow(300, 178, 279, 94, [16, 0])),
    timeBack: () => svg("Something went wrong? Close the game and press Put all back",
      app("Time Machine", box(122, 50, 216, 102, "#2a1236", { r: 8, line: "#8f4a83" }) + text(134, 76, "Before the bank", { size: 15, bold: 1, fill: "#fff" }) + text(134, 95, "Today, 18:20", { size: 12, fill: "#d2bfdb" }) + button(134, 108, 124, "Put all back", { fill: "#8a3a75", h: 32, size: 13.5 })) + ring(130, 104, 132, 40) + arrow(196, 192, 196, 148, [16, 0]) + num(262, 104, 2) + win(270, 146, 72, 50, "Game", "", { dark: 1 }) + `<circle cx="331" cy="158" r="12" fill="none" stroke="${PINK}" stroke-width="3"/>` + num(272, 146, 1)),
    timeUndo: () => svg("It kept a copy of now, too, so you can always go forward again",
      `<path d="M40 112h280" stroke="#ffb0c8" stroke-width="5" stroke-linecap="round"/>` + [[62, "Before the bank"], [180, "After the bank"], [298, "Now"]].map(([x, n], i) => `<circle cx="${x}" cy="112" r="11" fill="${i ? "#ffb0c8" : PINK}" stroke="#fff" stroke-width="3"/>` + text(x, 146, n, { size: 13, bold: 1, at: "middle", fill: "#fff" })).join("") + arrow(290, 94, 76, 94, [0, -78]) + arrow(84, 158, 296, 156, [0, 40]) + text(180, 34, "Go back", { size: 14, bold: 1, at: "middle", fill: "#fff" }) + text(180, 204, "and forward again", { size: 13, bold: 1, at: "middle", fill: "#fff" })),
    garlicEncrypt: () => svg("garlicsaves.com: open Encrypt, pick your profile, choose one zip and press Encrypt",
      win(8, 8, 344, 194, "garlicsaves.com/encrypt", text(22, 56, "Decrypt", { fill: "#778" }) + text(22, 82, "Encrypt", { fill: "#a9b4ff", bold: 1 }) + `<path d="M96 33v168" stroke="#2b2f4a"/>` +
        box(116, 42, 218, 30, "#211d4d", { line: "#6a6cf0" }) + text(225, 62, "Your PS5 profile", { fill: "#fff", at: "middle", bold: 1 }) + box(116, 82, 218, 62, "#171b29", { line: "#4b4f73", dash: "5 4" }) + text(225, 118, "One zip here", { fill: "#dde", at: "middle", bold: 1 }) + button(116, 156, 218, "Encrypt", { h: 32, size: 14 }), { dark: 1 }) + ring(15, 65, 72, 26) + num(87, 66, 1) + num(118, 42, 2) + num(118, 82, 3) + num(118, 156, 4)),
  };
})();

// the guides in the FAQ
document.querySelectorAll("[data-pic]").forEach((e) => { e.innerHTML = PIC[e.dataset.pic](); });
