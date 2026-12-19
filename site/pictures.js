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
    garlicEncrypt: () => svg("garlicsaves.com: open Encrypt, pick your profile, choose one zip and press Encrypt",
      win(8, 8, 344, 194, "garlicsaves.com/encrypt", text(22, 56, "Decrypt", { fill: "#778" }) + text(22, 82, "Encrypt", { fill: "#a9b4ff", bold: 1 }) + `<path d="M96 33v168" stroke="#2b2f4a"/>` +
        box(116, 42, 218, 30, "#211d4d", { line: "#6a6cf0" }) + text(225, 62, "Your PS5 profile", { fill: "#fff", at: "middle", bold: 1 }) + box(116, 82, 218, 62, "#171b29", { line: "#4b4f73", dash: "5 4" }) + text(225, 118, "One zip here", { fill: "#dde", at: "middle", bold: 1 }) + button(116, 156, 218, "Encrypt", { h: 32, size: 14 }), { dark: 1 }) + ring(15, 65, 72, 26) + num(87, 66, 1) + num(118, 42, 2) + num(118, 82, 3) + num(118, 156, 4)),
  };
})();
