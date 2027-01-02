// The home page: the route picker, the converter in the browser (convert.js does the work), and the steps for both.
// Nothing a person chooses here is sent anywhere.
(() => {
  const EMU = {
    victory: ["Victory", "zip"], mandy: ["Mandy (Leonida launcher)", "zip"], vodka: ["VODKA"], vodkacontinued: ["vodka-continued"], larpcity: ["LarpCity"], minixs: ["MiniXS"],
    larpamd: ["larp-amd"], bogdy: ["victory-bogdy"], justcity: ["JustCity"], xmem: ["VIctory-xmem"], darner: ["Darner"], revictory: ["ReVIctory"],
    rdna3: ["ReVictory-RDNA3"], kestrel: ["kestrel-next"], rx580: ["victory-rx580"], leila: ["Leila"], revive: ["ReVive"],
    vodkardna: ["vodka-rdna"], darlinglucia: ["DarlingLucia"], gimmzy: ["Gimmzy"], kelvaroq: ["Kelvaroq"], yotikz: ["yotikz"], clancy: ["clancy-larp"],
    pengvin: ["PengVIn"], wingvin: ["WingVIn"], lmb: ["larp-more-better"], palmline: ["Palmline"], tequila: ["TEQUILA"], suspect: ["Suspect"], coroq: ["coroq"], vcrr: ["vcrr"], shadder: ["SHADDER"], kytyps5: ["KytyPS5"], other: ["another emulator"],
  };
  const PLAYED = ["victory", "mandy", "vodka", "justcity"];
  const $ = (id) => document.getElementById(id);
  const from = $("from"), to = $("to");
  const name = (k) => k === "ps5" ? "PS5" : k === "xbox" ? "Xbox" : EMU[k][0];
  const choice = (k) => k === "xbox" ? "Xbox Series X|S" : k === "other" ? "Another emulator" : name(k);   // as the app calls it
  const guide = (p) => p.page.includes(".") ? p.page : p.page + ".html";
  const EDITIONS = [["PPSA01547", "US / Europe"], ["PPSA38500", "Australia / NZ"], ["PPSA29660", "Japan"]];
  const another = (f, t) => f === "ps5" && t === "ps5";      // the same saves for another edition of the game
  const open = (f, t) => `Open the app and pick <b>From: ${choice(f)}</b> and <b>To: ${choice(t)}</b>.`;

  function into(t) {
    if (t === "victory") return "In the game press <b>F1</b>, then <b>IMPORT SAVE</b>, and pick the new zip. Restart the game and load your save.";
    if (t === "mandy") return "Close the game. In the Leonida launcher open <b>Saves</b>, press <b>Restore</b>, and pick the new zip.";
    return `Start the game in ${name(t)} and load your save. The saves that were there are backed up first.`;
  }
  function take(f) {
    return f === "other" ? "Choose its save zip or its <code>data</code> folder." : `Your ${name(f)} saves on this PC are found by themselves.`;
  }
  const close = (t) => `Close ${name(t)} and the game, then press <b>Convert</b>.`;

  const SIGNIN = `Choose how to sign in. <b>Xbox app (recommended):</b> sign in to it on this PC. <b>Code from Microsoft (riskier, the only way on Linux):</b> the app shows a code to type at microsoft.com/link. Microsoft will show "Minecraft for Android". This isn't official and your account could be at risk, but we found no reports of anyone getting banned for it so far.`;
  function plan(f, t) {
    if (another(f, t)) return { page: "faq.html#editions", steps: [
      "This turns saves from one edition of the game into saves for another, for example <b>PPSA38500</b> (Australia / NZ) to <b>PPSA01547</b> (US / Europe).",
      "Export the saves of the game you had <b>decrypted</b> with Garlic Save Manager or garlicsaves.com.",
      `Get the <a href="https://github.com/Noamb15/gta6-save-to-anything/releases/latest">app</a> (v3.8.0 or newer): older versions don't have this. ${open(f, t)} Choose the game you have now and that zip, then press <b>Convert</b>.`,
      "Import the result with Garlic Save Manager, or encrypt it on garlicsaves.com for a normal PS5."],
      ok: "<b>Works in the game:</b> a tester moved an Australia / NZ save to a European PS5. Only the game's ID changes. Keep your original zip." };
    if (f === "ps5" && t === "xbox") return { page: "xbox", steps: [
      "Export your PS5 save <b>decrypted</b> with Garlic Save Manager or garlicsaves.com.",
      "On your Xbox, quit GTA VI. It needs a save in each slot you bring over.",
      SIGNIN + " Sending with a code is the riskiest way, because it changes saves on your Xbox.",
      `${open(f, t)} Choose the PS5 zip and press <b>Send to Xbox</b>.`],
      warn: "<b>BETA.</b> PC saves worked on a real Xbox; PS5 saves are sent the same way, but nobody has tried that yet. Sending replaces saves there. All your Xbox cloud saves are backed up first: keep that zip." };
    if (t === "xbox") return { page: "xbox", steps: [
      "On your Xbox, quit GTA VI. It needs a save in each slot you bring over.",
      SIGNIN + " Sending with a code is the riskiest way, because it changes saves on your Xbox.",
      `${open(f, t)} ${take(f)}`,
      "Press <b>Send to Xbox</b>, then start GTA VI on the Xbox and load your save."],
      warn: "<b>BETA, but it works.</b> A tester sent a PC save to a real Xbox and played it. Sending replaces saves there. All your Xbox cloud saves are backed up first: keep that zip." };
    if (f === "xbox" && t === "ps5") return { page: "xbox", steps: [
      "On your Xbox, save in GTA VI, quit the game and wait a minute.",
      "Export your PS5 save <b>decrypted</b>. The app uses it as the template.",
      SIGNIN,
      `${open(f, t)} Choose the PS5 zip, convert, and import the result on your PS5.`],
      warn: "<b>BETA.</b> The files convert correctly, but nobody has loaded one on a real PS5 yet. It only reads your Xbox saves." };
    if (f === "xbox") return { page: "xbox", steps: [
      "On your Xbox, save in GTA VI, quit the game and wait a minute.",
      SIGNIN,
      `${open(f, t)} ${close(t)}`,
      into(t)],
      warn: t === "vodka" ? "<b>BETA, but it works.</b> 10 real Xbox saves were moved to VODKA and one was played. It only reads your Xbox saves."
        : "<b>BETA.</b> Moving real Xbox saves was played in VODKA, which uses the same files. It only reads your Xbox saves." };
    if (f === "ps5") return { page: "ps5-to-pc", steps: [
      "Export your PS5 save <b>decrypted</b> with Garlic Save Manager or garlicsaves.com.",
      `${open(f, t)} Choose that zip. ${t === "victory" || t === "mandy" ? "Press <b>Convert</b>." : close(t)}`,
      into(t)], ok: state(t) };
    if (t === "ps5") return { page: "pc-to-ps5", steps: [
      "Export a fresh <b>decrypted</b> save from your PS5. The app uses it as the template.",
      `${open(f, t)} ${take(f)} Choose the PS5 zip and press <b>Convert to PS5</b>.`,
      "Import the result with Garlic Save Manager, or encrypt it on garlicsaves.com for a normal PS5."],
      ok: "<b>Tested on a real PS5.</b> Saves made by this app were loaded and played there with Garlic Save Manager." };
    return { page: "emulator-to-emulator", steps: [
      `${open(f, t)} ${take(f)}`,
      t === "victory" || t === "mandy" ? "Press <b>Convert</b>." : close(t),
      into(t)], ok: state(t) };
  }
  function state(t) {
    if (PLAYED.includes(t)) return `<b>Loaded in the game.</b> Converted saves were loaded in ${name(t)}.`;
    if (t === "kytyps5") return "<b>BETA.</b> One player loaded a VODKA autosave in the game on KytyPS5-Native (Linux on a BC-250). The other slots were checked with KytyPS5's own save code. In the regular KytyPS5 the game still crashes while loading.";
    if (t === "other") return "The app only writes there if the saves already in that folder use the same layout.";
    if (t === "darner") return "<b>Checked through JustCity</b>, a Darner build. Not loaded in the game on Darner yet.";
    return `<b>Checked against ${name(t)}'s own save code.</b> Not loaded in the game there yet.`;
  }

  // --- here in the browser ---
  // where each emulator keeps its data folder; own: it can also be in the folder the emulator itself is in
  const DATA = {
    vodka: ["%APPDATA%\\app.skuza.vodka\\data"], vodkacontinued: ["%APPDATA%\\app.skuza.vodka\\data"], larpcity: ["%LOCALAPPDATA%\\larp\\data", "own"], minixs: ["%LOCALAPPDATA%\\larp\\data", "own"], larpamd: ["%LOCALAPPDATA%\\larp\\data", "own"],
    bogdy: ["%LOCALAPPDATA%\\VIctoryBogdy\\data"], justcity: ["%LOCALAPPDATA%\\JustCity\\data"], xmem: ["%LOCALAPPDATA%\\victory\\data"], darner: ["%LOCALAPPDATA%\\darner\\data"],
    revictory: ["%LOCALAPPDATA%\\revictory\\data"], rdna3: ["%LOCALAPPDATA%\\larp\\data", "own"], kestrel: ["", "own", "start-kestrel-next.cmd"], rx580: ["%LOCALAPPDATA%\\victory\\data"],
    leila: ["%LOCALAPPDATA%\\Leila\\data", "own"], revive: ["%LOCALAPPDATA%\\VictoryX\\game\\data"],
    vodkardna: ["%APPDATA%\\app.vglalala.vodka-rdna\\data"], darlinglucia: ["%LOCALAPPDATA%\\DarlingLucia\\data"], gimmzy: ["%LOCALAPPDATA%\\larp\\data", "own"],
    kelvaroq: ["%LOCALAPPDATA%\\Kelvaroq\\data"], yotikz: ["", "own", "Yotikz.exe"], clancy: ["", "own", "Clancy Launcher.exe"],   // "": only beside its .exe
    pengvin: ["~/.local/share/PengVIn/saves"], wingvin: ["", "own", "WingVIn.exe"], lmb: ["", "own", "larp-launcher.exe"], palmline: ["%LOCALAPPDATA%\\palmline\\data"],
    tequila: ["%APPDATA%\\app.tequila.launcher\\data", "own"], suspect: ["%LOCALAPPDATA%\\Suspect\\data"], coroq: ["%LOCALAPPDATA%\\Coroq\\data"], vcrr: ["", "own", "vcrr-launcher.exe"], shadder: ["", "own", "Shadder.exe"],
  };
  const FOLDER = (k) => k === "pengvin" || k === "wingvin" ? "saves" : "data";   // what the folder with 7952987A in it is called
  const DRAG = "<code>7952987A</code>";
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  const isPs5 = (k) => k === "ps5";
  const imports = (k) => k === "victory" || k === "mandy";
  const onlyApp = (f, t) => f === "xbox" || t === "xbox" ? "Xbox works only in the app, because Microsoft blocks websites from the Xbox sign-in and saves."
    : f === "kytyps5" || t === "kytyps5" ? "KytyPS5 works only in the app, because its saves are PS5 files inside a folder it already has."
    : t === "other" ? "This one works only in the app, because it first checks how your emulator keeps its saves." : "";
  const chosen = {};                          // box id -> { paths: {"/in/...": File}, root, saves }
  let jail = true, edition = EDITIONS[0][0], done = null;

  let worker, calls = new Map(), nextId = 0;
  function ask(args, files) {
    if (!worker) {
      worker = new Worker("convert.js");
      worker.onmessage = ({ data }) => { calls.get(data.id)?.(data); calls.delete(data.id); };
      worker.onerror = () => { for (const f of calls.values()) f({ result: { error: "Your browser could not start the converter. Update your browser, or use the app." }, log: "" }); calls.clear(); worker = null; };
    }
    return new Promise((ok) => { const id = ++nextId; calls.set(id, ok); worker.postMessage({ id, args, files }); });
  }

  // the steps that get a save out of its console or emulator, ending with the box it goes into
  function pathSteps(k) {
    const [path, own, exe] = DATA[k];
    if (k === "pengvin") return { h: "Open PengVIn's <code>saves</code> folder", p: ["On your Linux PC, open the file manager and press <kbd>Ctrl</kbd> + <kbd>L</kbd>.", `Copy this and paste it there:<span class="path"><code>${esc(path)}</code><button type="button" class="small" data-copy="${esc(path)}">Copy</button></span>`, "Press <kbd>Enter</kbd>. The folder opens.", `<span class="soft">It isn't there? Start the game in PengVIn once, then try again.</span>`] };
    // its Native engine (the default since 0.40.0) has saves of its own
    if (k === "kestrel") return { h: `Open kestrel-next's <code>data</code> folder`, p: [`Open the folder kestrel-next is in (the one with <code>${exe}</code>).`, "Open <code>native</code> there, then <code>data</code>.", `<span class="soft">You play Classic, or there is no <code>native</code> folder? Open <code>data</code> next to it instead. No <code>data</code> folder at all? Start the game in kestrel-next once, then look again.</span>`] };
    if (!path) return { h: `Open ${name(k)}'s <code>${FOLDER(k)}</code> folder`, p: [`Open the folder ${name(k)} is in (the one with <code>${exe}</code>).`, `Open <code>${FOLDER(k)}</code> there.`, `<span class="soft">No <code>${FOLDER(k)}</code> folder? Start the game in ${name(k)} once, then look again.</span>`] };
    const lost = k === "tequila" ? "Windows can't find it? Start the game in TEQUILA once, then try again. You chose another data folder in TEQUILA's launcher? Open that one. A portable TEQUILA keeps <code>data</code> in its own folder."
      : k === "suspect" ? "You play Suspect Native? Go back to the Suspect folder and open <code>native</code>, <code>home</code>, then <code>data</code>. Windows can't find it? Start the game in Suspect once, then try again."
      : own ? `Windows can't find it? Open the folder ${name(k)} is in, then open <code>data</code> there.` : `Windows can't find it? Start the game in ${name(k)} once, then try again.`;
    return { h: `Open ${name(k)}'s <code>data</code> folder`, p: [`Hold the <kbd>Windows</kbd> key and press <kbd>R</kbd>. A small window opens.`, `Copy this and paste it there:<span class="path"><code>${esc(path)}</code><button type="button" class="small" data-copy="${esc(path)}">Copy</button></span>`, "Press <b>OK</b>. A folder opens.", `<span class="soft">${lost}</span>`], pic: PIC.run(path) };
  }
  function getPs5(box, hint) {
    const ask = { h: "Is your PS5 jailbroken?", p: [`<span class="choice" role="group" aria-label="Is your PS5 jailbroken?"><button type="button" data-jail="1" aria-pressed="${jail}">Yes</button><button type="button" data-jail="0" aria-pressed="${!jail}">No, or I don't know</button></span>`] };
    const get = jail
      ? [{ h: "Get your save from the PS5", p: ["Open <b>Garlic Save Manager</b> and press <b>BROWSE</b>.", "Find <b>Grand Theft Auto VI</b> and press the <b>⋮</b> next to it.", "Press <b>Export All Decrypted</b>, then <b>Download</b>."], pic: PIC.garlicExport() }]
      : [{ h: "Copy your save to your PC", p: ['Install <a href="https://github.com/earthonion/GarlicTransfer/releases/latest" target="_blank" rel="noopener">GarlicTransfer</a>. In <b>Settings</b>, press <b>Authorize this installation</b>.', "In <b>Console</b>, press <b>Find PlayStations</b> and choose your PS5.", "In <b>Download</b>, press <b>Browse Console Saves</b>. Tick your GTA VI saves and press <b>Download selected</b>.", '<span class="soft">It\'s free but experimental. You need the latest PS5 firmware, a garlicsaves.com account, and your PS5 and PC on the same network.</span>'], pic: PIC.transferGet() },
        { h: "Unlock your PS5 save", p: ["In GarlicTransfer, open <b>Library</b> and pick the save.", "Press <b>More ▾</b>, then <b>Decrypt and export</b>. You get a zip.", '<span class="soft">Already have the locked save on your PC? You can also unlock it on <a href="https://garlicsaves.com/decrypt" target="_blank" rel="noopener">garlicsaves.com</a>.</span>'], pic: PIC.transferUnlock() }];
    return [ask, ...get, { h: hint || "Put the zip in this box", p: [jail ? "The right zip has <b>dec</b> in its name. Don't unzip it." : "Use the zip you just downloaded. Don't unzip it."], box, pic: jail ? PIC.garlicZip() : PIC.zipIn("your save.zip") }];
  }
  function getEmu(k, box) {
    if (k === "victory") return [{ h: "Get your saves from Victory", p: ["In the game press <kbd>F1</kbd>.", "Press <b>EXPORT SAVE</b>. Victory puts a zip in the <code>Saves</code> folder next to your game."], pic: PIC.victoryExport() },
      { h: "Put that zip in this box", p: [], box, pic: PIC.zipIn("Victory save.zip") }];
    if (k === "mandy") return [{ h: "Get your saves from Mandy", p: ["Open the Leonida launcher and press <b>Saves</b>.", "Press <b>Back up</b>. You get a zip."], pic: PIC.mandyBackup() },
      { h: "Put that zip in this box", p: [], box, pic: PIC.zipIn("Mandy backup.zip") }];
    if (k === "other") return [{ h: "Find your emulator's <code>data</code> folder", p: [`It's the folder with ${DRAG} in it.`] }, { h: `Drag ${DRAG} into this box`, p: ["You only copy it here. Nothing in the folder changes."], box, pic: PIC.dragIn() }];
    return [pathSteps(k), { h: `Drag ${DRAG} into this box`, p: ["You only copy it here. Nothing in the folder changes."], box, pic: PIC.dragIn() }];
  }
  function putIn(f, t, file) {
    const top = done?.top || (another(f, t) ? edition : "PPSA38500");
    const load = { h: "Play!", p: [`Start the game${t === "ps5" ? " on your PS5" : ` in ${name(t)}`} and load your save.`], pic: PIC.play() };
    if (t === "victory") return [{ h: "Move the zip to your game", p: ["Open the folder your game is in.", "Drag the new zip into the <code>Saves</code> folder there."], pic: PIC.victoryFolder(file) },
      { h: "Import it", p: ["In the game press <kbd>F1</kbd>.", "Press <b>IMPORT SAVE</b> and pick the new zip.", "The new saves replace the ones in Victory. It makes a zip of your old ones first."], pic: PIC.victoryImport() }, { ...load, p: ["Close the game, start it again and load your save."] }];
    if (t === "mandy") return [{ h: "Close the game", p: [], pic: PIC.close("GTA VI") },
      { h: "Put the saves in", p: ["Open the Leonida launcher and press <b>Saves</b>.", "Press <b>Restore</b> and pick the new zip.", "Mandy backs up your old saves first."], pic: PIC.mandyRestore() }, load];
    if (t === "ps5") return jail ? [
      { h: "Unzip it", p: ["Right-click the new zip and press <b>Extract All</b>.", `Open the new folder, then open <code>${top}</code>.`], pic: PIC.unzip(file) },
      { h: "Send it to your PS5", p: ["Press <kbd>Ctrl</kbd> + <kbd>A</kbd> to pick every folder in there.", "Open <b>IMPORT</b> in Garlic Save Manager and drag them all onto it.", `Don't drag the <code>${top}</code> folder itself.`], pic: PIC.garlicImport(top) }, load] : [
      { h: "Unzip it", p: ["Right-click the new zip and press <b>Extract All</b>.", "Inside is one small zip for each save. Leave those zipped."], pic: PIC.unzip(file) },
      { h: "Lock each save for your PS5", p: ['Open <a href="https://garlicsaves.com/encrypt" target="_blank" rel="noopener">garlicsaves.com</a> and press <b>Encrypt</b>.', "Pick your own PS5 profile.", "Put in <b>one</b> small zip.", "Press <b>Encrypt</b> and download it. Do the same for each small zip."], pic: PIC.garlicEncrypt() },
      { ...load, p: ["Put the saves on your PS5 the way garlicsaves.com shows you.", "Start the game and load your save."] }];
    return [{ h: `Close ${name(t)} and the game`, p: [], pic: PIC.close(name(t)) }, pathSteps(t),
      { h: "Make a safety copy first", p: [`Click ${DRAG} once and press <kbd>Ctrl</kbd> + <kbd>C</kbd>.`, "Click your desktop and press <kbd>Ctrl</kbd> + <kbd>V</kbd>.", `<b>Went wrong later?</b> Delete ${DRAG} in <code>${FOLDER(t)}</code> and put this copy back.`], pic: PIC.backup() },
      { h: "Put the new saves in", p: ["Double-click the zip you downloaded.", `Drag the ${DRAG} in it to the empty part of the <code>${FOLDER(t)}</code> folder.`, t === "pengvin" ? "If it asks, choose to merge the folders and replace the files. Your old saves and the new ones go together." : "If Windows asks, press <b>Yes</b>. Your old saves and the new ones go together."], pic: PIC.copyIn(file) }, load];
  }

  const when = (t) => new Date(t * 1000).toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
  function boxHtml(id) {
    const c = chosen[id];
    const pick = `<button type="button" class="small" data-pick="${id}">${c ? "Choose another" : "Choose a zip"}</button><button type="button" class="small" data-pickdir="${id}">Choose a folder</button>`;
    if (!c) return `<div class="drop" data-box="${id}"><b>Drop it here</b><span>${pick}</span></div>`;
    if (c.busy) return `<div class="drop" data-box="${id}"><b>Reading ${esc(c.root)}…</b></div>`;
    if (c.error) return `<div class="drop bad" data-box="${id}"><b>That one doesn't work</b><p>${esc(c.error)}</p><span>${pick}</span></div>`;
    const n = c.saves.length;
    return `<div class="drop good" data-box="${id}"><b>${n} save${n === 1 ? "" : "s"} found</b><ul class="saves">${c.saves.map((s) => `<li><b>${esc(s.title || s.slot)}${s.autosave ? " (autosave)" : ""}</b><span>${s.percent == null ? "" : s.percent + "% · "}${esc(when(s.time))}</span></li>`).join("")}</ul><span>${pick}</span></div>`;
  }
  const stepHtml = (s) => `<li${s.id ? ` id="${s.id}"` : ""}><div class="say"><h3>${s.h}</h3>${s.p.length ? `<ul>${s.p.map((x) => `<li>${x}</li>`).join("")}</ul>` : ""}${s.box ? `<div data-slot="${s.box}">${boxHtml(s.box)}</div>` : ""}${s.html || ""}</div>${s.pic || ""}</li>`;

  function web() {
    const [f, t] = last, file = done?.file || `${f === "ps5" ? "PS5" : name(f).replace(/ \(.*/, "")} save.zip`;
    const list = isPs5(f) ? getPs5("in") : getEmu(f, "in");
    if (another(f, t)) {
      list.push({ h: "Which game do you have now?", p: [`<span class="choice" role="group" aria-label="Which game do you have now?">${EDITIONS.map(([id, place]) => `<button type="button" data-edition="${id}" aria-pressed="${id === edition}">${place}<br><small>${id}</small></button>`).join("")}</span>`, "Pick the new game, the one the saves go to. Its ID is in Garlic Save Manager, next to GTA VI.", `<span class="soft">The new game doesn't need a save first.</span>`] });
    } else if (isPs5(t)) {
      const [q, get, ...rest] = getPs5("ps5", "Put your PS5 zip in this box"), put = rest[rest.length - 1];
      put.p.push("<b>Keep this zip.</b> If something goes wrong, it's your way back.");
      list.push(q, { ...get, h: "Now get a fresh save from your PS5", p: [...get.p, `<span class="soft">Why? It has files only your PS5 can make. The new saves go inside them.</span>`] }, ...rest);
    }
    const keep = imports(t) ? `<details class="keep"${chosen.keep ? " open" : ""}><summary>Keep your ${name(t).replace(/ \(.*/, "")} profile (you can skip this)</summary><p>${t === "victory" ? "In the game press <b>F1</b>, then <b>EXPORT SAVE</b>," : "In the Leonida launcher press <b>Saves</b>, then <b>Back up</b>,"} and drop that zip here. If you skip this, the game makes a new profile. The story saves you convert are the same either way.</p><div data-slot="keep">${boxHtml("keep")}</div></details>` : "";
    list.push({ id: "go", h: "Convert!", p: [], html: `${keep}<div id="goslot"></div>` }, ...putIn(f, t, file));
    const same = DATA[f]?.[0] && DATA[f][0] === DATA[t]?.[0] ? `<p class="only">${name(f)} and ${name(t)} can use the same folder. Start the game in ${name(t)} first: your saves may already be there.</p>` : "";
    const what = another(f, t) ? `<div class="tip"><b>What this does:</b> it moves your saves to another edition of the game.<br>Example: you played <code>PPSA38500</code> (Australia / NZ) and now have <code>PPSA01547</code> (US / Europe). It takes your <code>PPSA38500</code> saves and makes them <code>PPSA01547</code> saves, so the new game can see them. Your story progress stays the same.</div>` : "";
    const beta = another(f, t) ? `<div class="tip"><b>Works in the game:</b> a tester moved an Australia / NZ save (<code>PPSA38500</code>) to a European PS5 (<code>PPSA01547</code>). Keep your original zip anyway.</div>` : "";
    $("web").innerHTML = `<p class="safe">Your saves stay on this computer. This page never uploads them.</p>${what}${beta}${same}<ol class="steps big">${list.map(stepHtml).join("")}</ol>
      <p class="state">${beta ? "Only the game's ID changes. Your story progress stays the same, byte for byte." : DATA[t] ? "<b>Same save files as the app.</b> Every save is checked before you download it." : plan(f, t).ok} <a href="${guide(plan(f, t))}">Full guide</a></p>`;
    go();
  }
  const template = () => isPs5(last[1]) && !another(...last);   // going to the PS5 from elsewhere needs a save from it
  const ready = () => ["in", ...(template() ? ["ps5"] : [])].every((id) => chosen[id]?.saves) && !(imports(last[1]) && chosen.keep && !chosen.keep.saves);
  function go() {
    const el = $("goslot");
    if (!el) return;
    if (!done) {
      const missing = !chosen.in?.saves ? "First put your save in the box above." : template() && !chosen.ps5?.saves ? "First put your PS5 zip in the box above." : !ready() ? "Choose another profile zip, or wait until it's read." : "";
      el.innerHTML = `<button type="button" class="btn" data-go ${ready() ? "" : "disabled"}>Convert to ${name(last[1]).replace(/ \(.*/, "")}</button>${missing ? `<p class="soft">${missing}</p>` : ""}`;
    } else if (done.busy) el.innerHTML = `<button type="button" class="btn" disabled>Converting…</button>`;
    else {
      const log = done.log ? `<details><summary>Show details</summary><pre>${esc(done.log)}</pre></details>` : "";
      if (done.error) el.innerHTML = `<div class="drop bad"><b>It didn't work</b><p>${esc(done.error)}</p></div><p><button type="button" class="btn" data-go>Try again</button></p>${log}`;
      else {
        const why = [...done.log.matchAll(/^ {2}(\S+) {2}SKIPPED: (.*(?:\n {10,}.*)*)/gm)].map((m) => [m[1], m[2].replace(/\s+/g, " ")])
          .concat([...done.log.matchAll(/^ {2}note: (\S+) could not be read cleanly/gm)].map((m) => [m[1], "this save is damaged, or the game was saving just then. Close the game and try again."]));
        el.innerHTML = `<div class="drop good"><b>Done! ${done.converted} save${done.converted === 1 ? " is" : "s are"} ready.</b><a class="btn" href="${done.url}" download="${esc(done.file)}" data-zip>Download the zip</a><span class="soft">${esc(done.file)}</span></div>${why.length ? `<div class="warnbox"><strong>${why.length} skipped</strong><ul class="plain">${why.map(([s, m]) => `<li><b>${esc(s)}</b>: ${esc(m)}</li>`).join("")}</ul></div>` : ""}${log}`;
      }
    }
  }
  function reset() { if (done?.url) URL.revokeObjectURL(done.url); done = null; }
  async function convert() {
    const [f, t] = last, mine = done = { busy: true };
    go();
    const files = { ...chosen.in.paths, ...(template() ? chosen.ps5.paths : {}), ...(imports(t) && chosen.keep ? chosen.keep.paths : {}) };
    const key = (k) => (k === "larpamd" ? "larp-amd" : k);
    const args = ["convert", key(f), key(t), chosen.in.root, ...(template() ? ["--ps5", chosen.ps5.root] : []), ...(another(f, t) ? ["--edition", edition] : []), ...(imports(t) && chosen.keep ? ["--keep", chosen.keep.root] : []), ...(isPs5(t) && !jail ? ["--normal-ps5"] : [])];
    const { result, log } = await ask(args, files);
    if (done !== mine) return;                // another route was picked meanwhile
    done = { ...result, log: log.trim(), url: result.zip && URL.createObjectURL(result.zip) };
    if (done.error) go(); else { web(); $("go").scrollIntoView({ block: "center" }); }
  }

  // files: [path, File] pairs as dropped or picked; a folder keeps its paths
  const DIRS = { in: "/in/", ps5: "/ps5/", keep: "/keep/" };
  async function take_(id, list) {
    const c = chosen[id] = { busy: true, root: [...new Set(list.map(([p]) => p.split("/")[0]))].slice(0, 2).join(", ") || "it" };
    reset(); paint(id);
    const fail = (error) => { if (chosen[id] === c) { chosen[id] = { error }; paint(id); } };
    const ps5 = id === "ps5" || (id === "in" && isPs5(last[0]));
    const wanted = list.filter(([p]) => !p.includes("/") || /(^|\/)(saves|v\d+|sdimg_[^/]*)\//i.test(p) || /\.zip$/i.test(p) || /(^|\/)(SARC\d+|memory\.dat)$/i.test(p));
    const size = wanted.reduce((n, [, f]) => n + f.size, 0);
    if (size > 1.5e9) return fail("That's too big to be a GTA VI save. Choose the save zip.");
    const nothing = ps5 ? (jail ? "There are no readable saves in it. It's probably still locked. In Garlic Save Manager press Export All Decrypted, not Export All Saves." : "There are no readable saves in it. It's probably still locked. Use the zip you get after Decrypt.")
      : id === "keep" || imports(last[0]) ? "There are no GTA VI saves in it. Choose the zip you just made." : "There are no GTA VI saves in it. Choose the folder named 7952987A.";
    if (!wanted.length) return fail(nothing);
    const paths = {}, tops = new Set(wanted.map(([p]) => p.split("/")[0]));
    try { for (const [p, f] of wanted) paths[DIRS[id] + p] = new Uint8Array(await f.arrayBuffer()); } catch { return fail("Your browser couldn't read it. Close the game and try again."); }
    const root = DIRS[id] + (tops.size === 1 ? [...tops][0] : "");
    const { result } = await ask(["inspect", root], paths);
    if (chosen[id] !== c) return;
    const cut = Object.entries(paths).some(([p, b]) => /\.zip$/i.test(p) && !hasEnd(b));
    if (result.error) return fail(cut ? "This zip is broken. Maybe the download didn't finish. Get it again." : /^No GTA VI/.test(result.error) ? nothing : result.error);
    const right = result.saves.filter((s) => s.ps5 === ps5);
    if (!right.length) return fail(ps5 ? "These are PC saves, not PS5 saves. Choose the zip from your PS5." : "These are PS5 saves, not PC saves. " + (id === "in" ? "Pick PS5 under \"My saves are on\", or choose your emulator's saves." : "Choose the zip from your emulator."));
    chosen[id] = { paths, root, saves: right };
    paint(id);
  }
  function hasEnd(b) {                        // a whole zip ends with its "PK 5 6" record
    for (let i = b.length - 22; i >= 0 && i >= b.length - 65557; i--) if (b[i] === 0x50 && b[i + 1] === 0x4b && b[i + 2] === 5 && b[i + 3] === 6) return true;
    return false;
  }
  function paint(id) { const s = document.querySelector(`[data-slot="${id}"]`); if (s) s.innerHTML = boxHtml(id); go(); }
  function pick(id, dir) {
    const i = document.createElement("input");
    i.type = "file";
    if (dir) i.webkitdirectory = true;
    i.onchange = () => { if (i.files.length) take_(id, [...i.files].map((f) => [f.webkitRelativePath || f.name, f])); };
    i.click();
  }
  async function dropped(id, data) {
    const entries = [...data.items].map((i) => i.webkitGetAsEntry?.()).filter(Boolean), files = [...data.files], out = [];
    const walk = async (e) => {
      if (e.isFile) return out.push([e.fullPath.slice(1), await new Promise((ok, no) => e.file(ok, no))]);
      const r = e.createReader();
      for (let more; (more = await new Promise((ok, no) => r.readEntries(ok, no))).length;) for (const x of more) await walk(x);
    };
    try { for (const e of entries) await walk(e); } catch { out.length = 0; chosen[id] = { error: "Your browser couldn't read it. Close the game and try again." }; return paint(id); }
    take_(id, entries.length ? out : files.map((f) => [f.name, f]));
  }
  const panel = $("web");
  // once per visit, after the zip was downloaded: a small window that asks for support on Ko-fi
  let thanked = false;
  function thanks() {
    if (thanked) return;
    thanked = true;
    const d = document.createElement("dialog");
    d.className = "thanks";
    d.setAttribute("aria-labelledby", "thankstitle");
    d.innerHTML = `<b class="tick" aria-hidden="true">✓</b><h2 id="thankstitle">Done! Your save is converted.</h2><p>This tool is free. If it helped you, please support me on Ko-fi.</p><a class="btn" href="https://ko-fi.com/noamb15" target="_blank" rel="noopener">Support me on Ko-fi</a><button type="button" class="btn alt">Maybe next time</button>`;
    d.addEventListener("click", (e) => { if (e.target === d || e.target.closest(".btn")) d.close(); });
    d.addEventListener("close", () => d.remove());
    document.body.append(d);
    d.showModal();
  }
  panel.addEventListener("click", (e) => {
    if (e.target.closest("[data-zip]")) thanks();
    const b = e.target.closest("button");
    if (!b) return;
    const d = b.dataset;
    if (d.pick) pick(d.pick); else if (d.pickdir) pick(d.pickdir, true);
    else if ("go" in d) convert();
    else if (d.jail) { jail = d.jail === "1"; reset(); web(); panel.querySelector(`[data-jail="${d.jail}"]`).focus(); }
    else if (d.edition) { edition = d.edition; reset(); web(); panel.querySelector(`[data-edition="${edition}"]`).focus(); }
    else if (d.copy) navigator.clipboard.writeText(d.copy).then(() => { b.textContent = "Copied"; setTimeout(() => { b.textContent = "Copy"; }, 1500); });
  });
  for (const type of ["dragover", "dragleave", "drop"]) document.addEventListener(type, (e) => {
    const box = e.target.closest?.("[data-box]");
    if ([...(e.dataTransfer?.types || [])].includes("Files")) e.preventDefault();      // a miss never opens the file
    document.querySelectorAll(".drop.over").forEach((b) => b.classList.remove("over"));
    if (!box) return;
    if (type === "dragover") box.classList.add("over");
    if (type === "drop") dropped(box.dataset.box, e.dataTransfer);
  });

  let tab = "web";
  function tabs(t) {
    tab = t || tab;
    const only = onlyApp(...last), here = !only && tab === "web";
    $("tabs").hidden = !!only;
    $("only").hidden = !only;
    $("only").textContent = only;
    $("web").hidden = !here;
    $("app").hidden = here;
    $("tabweb").setAttribute("aria-pressed", here);
    $("tabapp").setAttribute("aria-pressed", !here);
  }
  $("tabweb").addEventListener("click", () => tabs("web"));
  $("tabapp").addEventListener("click", () => tabs("app"));

  let last = [from.value, to.value];
  function show(changed) {
    if (from.value === to.value && from.value !== "ps5") {   // the same on both sides: the other side takes the old value
      const other = changed === from ? to : from;
      other.value = changed === from ? last[0] : last[1];
    }
    if (from.value !== last[0]) delete chosen.in;
    if (to.value !== last[1]) delete chosen.keep;
    last = [from.value, to.value];
    reset();
    const p = plan(...last);
    $("title").textContent = `${name(last[0])} to ${name(last[1])}`;
    $("steps").innerHTML = p.steps.map((s) => `<li>${s}</li>`).join("");
    $("state").className = p.warn ? "state warn" : "state";
    $("state").innerHTML = `${p.warn || p.ok} <a href="${guide(p)}">Full guide</a>`;
    if (!onlyApp(...last)) web();
    tabs();
  }
  from.addEventListener("change", () => show(from));
  to.addEventListener("change", () => show(to));
  $("swap").addEventListener("click", () => { [from.value, to.value] = [to.value, from.value]; show(); });
  // a link can name the route: ./#ps5-vodka
  const [hf, ht] = location.hash.slice(1).split("-"), has = (s, v) => [...s.options].some((o) => o.value === v);
  if ((hf !== ht || hf === "ps5") && has(from, hf) && has(to, ht)) { from.value = hf; to.value = ht; }
  show();
})();
