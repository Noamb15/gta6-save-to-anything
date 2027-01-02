![GTA 6 Save to Anything: 50,000 downloads, thank you!](docs/images/road-to-50k.png)

# GTA 6 Save to Anything: GTA 6 save converter for PS5 ⇄ Xbox ⇄ PC emulators

[![Latest version](https://img.shields.io/github/v/release/Noamb15/gta6-save-to-anything?label=version&color=orange)](https://github.com/Noamb15/gta6-save-to-anything/releases/latest) [![Downloads](https://img.shields.io/github/downloads/Noamb15/gta6-save-to-anything/total?label=downloads&color=brightgreen)](https://github.com/Noamb15/gta6-save-to-anything/releases) [![VirusTotal: 0 of 70 scanners found anything](https://img.shields.io/badge/VirusTotal-0%2F70%20detections-brightgreen?logo=virustotal)](https://www.virustotal.com/gui/file/8a8cc81eaa48120eb31ed24a0980b06cd3ae2b585807d4c6d0b31548be86e163) [![Stars](https://badgen.net/github/stars/Noamb15/gta6-save-to-anything?color=yellow&icon=github)](https://github.com/Noamb15/gta6-save-to-anything/stargazers) [![Website visits](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fgta6save.goatcounter.com%2Fcounter%2FTOTAL.json%3Fno-events%3D1&query=%24.count&label=website%20visits&color=blue)](https://noamb15.github.io/gta6-save-to-anything/) [![Runs on Windows and Linux](https://img.shields.io/badge/runs%20on-Windows%20%2B%20Linux-0078D4)](https://github.com/Noamb15/gta6-save-to-anything/releases/latest) [![MIT license](https://img.shields.io/github/license/Noamb15/gta6-save-to-anything?label=license&color=8A2BE2)](LICENSE) [![Support me on Ko-fi](https://img.shields.io/badge/Ko--fi-support%20me-FF5E5B?logo=kofi&logoColor=white)](https://ko-fi.com/noamb15)

A free **GTA 6 save converter**: move your **GTA VI story saves** anywhere, with **one app**. Website with step-by-step guides: **[noamb15.github.io/gta6-save-to-anything](https://noamb15.github.io/gta6-save-to-anything/)**

- **PS5 ➜ PC:** play your PS5 progress in Victory, Mandy, VODKA, vodka-continued, LarpCity, MiniXS, larp-amd, victory-bogdy, JustCity, VIctory-xmem,
  Darner, ReVIctory, ReVictory-RDNA3, kestrel-next, victory-rx580, Leila, ReVive, vodka-rdna, DarlingLucia,
  Gimmzy, Kelvaroq, yotikz, clancy-larp, PengVIn, WingVIn, larp-more-better, Palmline, TEQUILA,
  Suspect, coroq, vcrr, SHADDER or KytyPS5.
- **PC ➜ PS5:** take your PC progress back to your PS5.
- **PS5 ➜ PS5:** move your saves to another edition of the game, for example from Australia (PPSA38500) to
  US / Europe (PPSA01547). Works in the game. See [PS5 ➜ PS5](#ps5--ps5-another-edition-of-the-game).
- **PC ➜ PC:** move your saves from one emulator to another (for example VODKA ➜ LarpCity, or Mandy ➜ Victory).
- **Xbox ⇄ anything (BETA: Xbox ➜ PC and PC ➜ Xbox both work in the game):** Xbox Series X|S ⇄ PS5, and Xbox ⇄ every
  emulator, through the Xbox cloud. See [Xbox Series X|S (BETA)](#xbox-series-xs-beta).

These PC emulators run the Xbox Series build of GTA VI and keep the **same save files**, so your saves move between any of them.
(KytyPS5 is a PS5 emulator and keeps the PS5's own files; the app changes them for you.)
It works with a **jailbroken PS5** (Garlic Save Manager) and, through [garlicsaves.com](https://garlicsaves.com/), with a **normal PS5** too.

## **[⬇ Download GTA6-Save-to-Anything.exe](https://github.com/Noamb15/gta6-save-to-anything/releases/latest/download/GTA6-Save-to-Anything.exe)**

**On Linux: [⬇ Download GTA6-Save-to-Anything-linux.tar.gz](https://github.com/Noamb15/gta6-save-to-anything/releases/latest/download/GTA6-Save-to-Anything-linux.tar.gz)** ([how to open it](#on-linux))

**Don't want to download anything? [Convert in your browser](https://noamb15.github.io/gta6-save-to-anything/).** It works for the PS5 and
the PC emulators, with picture steps, and your saves stay on your computer. Xbox and KytyPS5 work only in the app.

The app moves saves between the PS5, the Xbox and 33 PC emulators, and puts them in for you.
**⚠ The Xbox part is still experimental (BETA), but it works:** Xbox ➜ PC and PC ➜ Xbox were both played. Keep the backup zip the app makes.
Read [the warnings](#xbox-series-xs-beta) before you use it. Everything else works the same if you never pick Xbox.

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/L4L01R5S8A)

> **Before v3.0.0 there were two apps** (`PS5-save-to-Victory.exe` and `Victory-save-to-PS5.exe`).
> `GTA6-Save-to-Anything.exe` does everything they did, and much more, in one app.

---

## See what is inside your saves

![The Saves page: every save with its name and story progress](docs/images/m3-saves.png)

The **Saves** page (left side of the window) shows what is in any GTA VI save **before** you move it: open your decrypted PS5 save,
an emulator's saves (the ones on this PC are one click away), a Victory / Mandy save zip, or an Xbox backup, or drop one on the window.
For every story save you see:

- **the name** the game's load menu shows, for example *Building a Life*
- **the story progress** (the percentage the load menu shows) and **when it was saved**
- **the slot** (Slot 1, 2, ... or the autosave) and whether it is a PS5 or an Xbox / PC save
- **every integrity check**: the header checksum, the integrity trailer, the encryption, the sizes and the block index

PS5 saves show the GTA VI picture the PS5 uses for them. PC and Xbox saves have no picture inside, so they show a sunset.
Click a save for all its details. Saves are only read, never changed. After a conversion, **View the result** opens the saves that were made.

![A save's details](docs/images/m3-saves-detail.png)

The window's design and the Saves page were made by [PonyTrap420](https://github.com/PonyTrap420). It follows Material Design 3, in a dark and a light theme (the sun / moon button at the top right):

![The Saves page in the light theme](docs/images/m3-saves-light.png)

---

## Choose which saves to move

![Which saves: two of six picked, and only those two moved](docs/images/m3-which-saves.png)

The app moves **all** your saves, unless you press **Only the ones I pick** under **Which saves**. The list shows the newest save first,
with its name, story progress and date. The saves you don't pick stay as they are, on both sides.

From an Xbox the list can't be shown, because the app only sees those saves after downloading them. Use `--only=` in the
[console](#command-line-optional), or pick From **Another emulator** and choose the Xbox backup zip the app made.

## Story Wrapped: your story in one picture

![Story Wrapped: 52% of the story, how it got there, and the missions on the way](docs/images/story-wrapped.png)

New in v5.0.0, for 50,000 downloads: **Story Wrapped** turns your saves into one picture of your GTA VI story: how far you are, how you got there,
your best day, and the missions on the way.
Open the **Time Machine** page and press **Story Wrapped**. It reads the saves of every emulator on this PC and your Time Machine copies, or only the emulator you pick.
For the saves of a PS5 or an Xbox, open them on the **Saves** page and press **Story Wrapped** there.
It only knows the moments you still have a save or a copy from, so the more copies, the better the story. Your file names, folders and accounts are not on it.

## Save Card: share your progress

![A Save Card: the save's name, 37% of the story and the date](docs/images/save-card.png)

A **Save Card** is a picture of your progress to share: your save's name, story percentage and date.
Open the **Saves** page, click a save and press **Save Card**. Then save the picture, or copy it and paste it anywhere.
It works with saves from a PS5, an Xbox and every PC emulator. Your file names, folders and accounts are not on it.

---

## Save Time Machine: go back to an older save

![The Time Machine page: every copy of the saves on a timeline](docs/images/m3-time-machine.png)

New in v4.0.0, for 25,000 downloads. The **Time Machine** page (left side of the window) keeps copies of a PC emulator's saves
and puts any of them back:

- **Save a copy now** before a big mission. Click its name to call it what you want.
- **Put all back** goes back to a copy. **Put back** does the same for one save.
- **Your saves from now are copied first**, so you can undo it from the same page. Saves in other slots, your profile and your
  settings stay as they are.
- **The backups the app already made** before earlier conversions are on the timeline too.

Close the game and the emulator before you go back. Then pick the save in the game's Load menu, because "Continue" may open a newer one.
It works with every PC emulator the app finds, not with saves on a PS5 or an Xbox. The copies are normal zips in `save-backups`, next to
the emulator's `data` folder.

---

## Auto Sync: the same saves everywhere

![The Auto Sync page: the emulators, a PS5 and an Xbox have the same saves](docs/images/m3-auto-sync.png)

New in v4.1.0. You voted for it, and it won. Play in one place, close the game, and the others get the new save by themselves:
your PC emulators, a **jailbroken PS5** and an **Xbox (BETA)**. [Tutorial (pictures included)](https://noamb15.github.io/gta6-save-to-anything/faq.html#auto-sync).
It is **off until you turn it on**, on the **Auto Sync** page (left side of the window):

- **All of them**, or **only the ones I pick**. An emulator that isn't shown? Press **Choose a folder**, pick it, and choose the folder it is in (also on the Time Machine page). [Picture](docs/images/choose-a-folder.png).
- **It asks before it replaces something different.** When two places have different saves in the same slot, you choose which one to keep.
- **It waits until your emulators are closed**, and it makes a copy before every change. The copies are on the Time Machine page
  (its newest 10 for each emulator, and every one you gave a name).
- **It never deletes a save.** Your profile and your settings stay as they are.

It works while the app is open (minimized is fine), and catches up when you open it later.

**My consoles**, on the same page:

- **PS5 (jailbroken)**: first open [Garlic SaveMgr](https://github.com/earthonion/garlic-savemgr) 2.0.8 or newer on the PS5. You have to open it again after every
  restart of the PS5. Then type the PS5's address in the app and press **Connect**. It goes over your home network.
  [Tutorial (pictures included)](https://noamb15.github.io/gta6-save-to-anything/faq.html#auto-sync-ps5).
- **PS5 (no jailbreak, experimental)**: your saves come from the PS5 to your PC when you press **Sync my PS5**. Press the PS5's power button once when the app says so.
  **⚠ This part is experimental and has not been tested on a real PS5 yet.** It may not work, so back up your PS5 saves first (for example with PS Plus),
  and please [tell me how it went](https://github.com/Noamb15/gta6-save-to-anything/issues/new/choose).
  The PS5 restarts at the end. You need a free [garlicsaves.com](https://garlicsaves.com/) account: that website unlocks your saves, so they are sent there.
  Saves only go from the PS5 to the PC.
  [Tutorial (pictures included)](https://noamb15.github.io/gta6-save-to-anything/faq.html#auto-sync-normal-ps5).
- **Xbox (BETA)**: sign in to the Xbox app on this PC with the account you play on. It goes through your Xbox cloud saves.
  [Tutorial (pictures included)](https://noamb15.github.io/gta6-save-to-anything/faq.html#auto-sync-xbox).
- **Quit the game on the console** to get its new save on the PC, and don't start it there while a save goes in (a minute or two).
- **A save only goes into a slot that already has one on the console.** The app says which slots are missing.
- **Backups** from before each change are in `Documents\GTA6 Save to Anything`.
- **An error?** The app says what to do, and [every message is explained here](https://noamb15.github.io/gta6-save-to-anything/faq.html#errors).

**When I stop playing** is a separate choice on the same page, also **off until you turn it on**:

- **Ask me**: you play in VODKA, save and quit, and a small window asks if you want to put the new save into your other emulators. **Sync** does it, **Not now** leaves them alone.
- **Sync by itself**: the same, without asking.

![The small window: You closed VODKA. Put this save into your other emulators too?](docs/images/auto-sync-ask.png)

With one of these on, it goes on after you close the app, without a window, until you restart the PC. **If you don't want it to keep running after you use it, closing the window with X isn't enough:** press **Close app completely** at the bottom left (your settings stay), or choose **Off**.
Before you replace or delete the app's file, open the app, choose **Off** and close it, or Windows says the file is in use.

An emulator joins once it has a save, so start the game in it and save once.

---

## Which emulators work

| Emulator | How the saves get in | Where it keeps its saves (the app finds them by itself) | Tested |
|---|---|---|---|
| **Victory** (VIctory, VIctory-NVIDIA, foxhound) | a zip for the in-game **F1 ➜ IMPORT SAVE** | `%LOCALAPPDATA%\victory\data` | ✅ loaded in the game |
| **Mandy** (Leonida launcher) | a zip for the launcher's **Saves ➜ Restore** | `%LOCALAPPDATA%\Leonida\d3d12\data` | ✅ loaded in the game |
| **[VODKA](https://github.com/skuza-oss/vodka)** | straight into its save folder | `%APPDATA%\app.skuza.vodka\data` | ✅ loaded in the game |
| **[vodka-continued](https://git.gtahub.st/ClemEsBot1/vodka-continued)** (Vodka Continued) | straight into its save folder | VODKA's folder, `%APPDATA%\app.skuza.vodka\data`, or the data folder you chose in its launcher | ✔ checked against its save code |
| **LarpCity** | straight into its save folder | the `data` folder in your `Larp` folder, or `%LOCALAPPDATA%\larp\data` | ✔ checked against its save code |
| **MiniXS** | straight into its save folder | `%LOCALAPPDATA%\larp\data` (or a `data` folder next to it) | ✔ checked against its save code |
| **larp-amd** | straight into its save folder | the `data` folder next to its `.exe`, or `%LOCALAPPDATA%\larp\data` | ✔ checked against its save code |
| **victory-bogdy** | straight into its save folder | `%LOCALAPPDATA%\VIctoryBogdy\data` (its `PLAY_AMD.cmd`), or `%LOCALAPPDATA%\victory\data` | ✔ checked against its save code |
| **[JustCity](https://github.com/JustNowaa/JustCity)** | straight into its save folder | `%LOCALAPPDATA%\JustCity\data` | ✅ loaded in the game |
| **VIctory-xmem** | straight into its save folder | `%LOCALAPPDATA%\victory\data` | ✔ checked against its save code |
| **Darner** | straight into its save folder | `%LOCALAPPDATA%\darner\data` | ✔ checked through JustCity (a Darner build) |
| **ReVIctory** | straight into its save folder | `%LOCALAPPDATA%\revictory\data` (its default profile) | ✔ checked against its save code |
| **ReVictory-RDNA3** | straight into its save folder | the `data` folder in your `ReVictory-RDNA3` folder (its launchers), or `%LOCALAPPDATA%\larp\data` | ✔ checked against its save code |
| **[kestrel-next](https://github.com/niansi12580/kestrel-next)** | straight into its save folder | `native\data` in your `kestrel-next` folder, or the `data` folder there if you play Classic (the one you played last), or `%LOCALAPPDATA%\kestrel-next\data` | ✔ checked against its save code |
| **[victory-rx580](https://github.com/bymsec/victory-rx580)** | straight into its save folder | `%LOCALAPPDATA%\victory\data` | ✔ checked against its save code |
| **[Leila](https://github.com/tshadofr/Leila)** | straight into its save folder | the `data` folder in Leila's install folder (`%LOCALAPPDATA%\Leila\data` unless you moved it) | ✔ checked against its save code |
| **[ReVive](https://github.com/VictoryX-dev/Revive)** (formerly VictoryX) | straight into its save folder | `%LOCALAPPDATA%\ReVIve\data` (builds before December 30, 2026: `%LOCALAPPDATA%\VictoryX\game\data`), or the Data folder you chose in its launcher | ✔ checked with its own save code |
| **[vodka-rdna](https://github.com/VGLALALA/vodka-rdna)** | straight into its save folder | `%APPDATA%\app.vglalala.vodka-rdna\data`, or the data folder you chose in its launcher | ✔ checked with its own save code |
| **[DarlingLucia](https://github.com/Praisser/DarlingLucia)** | straight into its save folder | `%LOCALAPPDATA%\DarlingLucia\data`, or the saves folder you chose in its launcher | ✔ checked with its own save code |
| **Gimmzy** (GIMZZY larp) | straight into its save folder | `%LOCALAPPDATA%\larp\data` (or a `data` folder next to it) | ✔ checked with the save code of its [public V4 source](https://github.com/atox07/GimmzyLARP-3.0-out-preload) |
| **[Kelvaroq](https://github.com/fablinoo/kelvaroq)** | straight into its save folder | `%LOCALAPPDATA%\Kelvaroq\data`, or the folder or player profile you chose in its launcher | ✔ checked with its own save code |
| **[yotikz](https://github.com/Kosko4578/yotikz)** | straight into its save folder | the `data` folder next to `Yotikz.exe` | ✔ checked with its own save code |
| **[clancy-larp](https://github.com/ka1qux/clancy-larp)** | straight into its save folder | the `data` folder next to `Clancy Launcher.exe`, or the folder you chose in its launcher | ✔ checked with its own save code |
| **PengVIn** (Linux only) | straight into its save folder | `~/.local/share/PengVIn/saves`, or the folder set in its `config.toml` (also per profile) | ✅ loaded in the game |
| **[WingVIn](https://radicle.network/nodes/oak.radicle.garden/rad%3Az3LpR11DDTA6XyYrPfBAXGt4DGCho)** (PengVIn for Windows, AMD cards) | straight into its save folder | the `saves` folder next to `WingVIn.exe` (also per profile) | ✔ checked against its save code |
| **[larp-more-better](https://github.com/larp-more-better/larp-more-better)** | straight into its save folder | the `data` folder next to `larp-launcher.exe` | ✔ checked with its own save code |
| **[Palmline](https://github.com/DismalWraps/Palmline)** | straight into its save folder | `%LOCALAPPDATA%\palmline\data`, or the save you chose in its launcher | ✔ checked with its own save code |
| **[TEQUILA](https://github.com/recompdev/tequila)** | straight into its save folder | the data folder in its launcher (usually `%APPDATA%\app.tequila.launcher\data`) | ✔ checked with its own save code |
| **[Suspect](https://github.com/DKSus17/Suspect)** (VIctory Suspect before 3.0.0) | straight into its save folder | `%LOCALAPPDATA%\Suspect\data`, or `%LOCALAPPDATA%\Suspect\native\home\data` when Suspect Native is chosen in its launcher (before 3.0.0: `%LOCALAPPDATA%\VIctorySuspect\data`) | ✔ checked with its own save code |
| **coroq** | straight into its save folder | `%LOCALAPPDATA%\Coroq\data`, or the folder or player profile you chose in its launcher | ✔ checked with its own save code |
| **[vcrr](https://github.com/sh4rron/vcrr)** | straight into its save folder | the `data` folder in your `VCRR` folder (next to `vcrr-launcher.exe`), or the `data_dir` in its `options.ini` | ✔ checked with its own save code |
| **[SHADDER](https://github.com/shadder6/SHADDER)** | straight into its save folder | the `data` folder next to `Shadder.exe`, or the folder you chose in its launcher | ✔ checked against its save code |
| **[KytyPS5](https://github.com/KytyPS5/KytyPS5)** (PS5 emulator, BETA) | straight into its save folder | the `_SaveData` folder next to `kyty_emulator`, or `~/.local/share/KytyPS5-Native/data` on Linux | ✅ a VODKA autosave was loaded in the game on KytyPS5-Native; the other slots were checked with its own save code. [Read this first](#kytyps5-beta) |
| **Another emulator** | straight into its save folder | you choose its `data` folder (the one with `7952987A` in it) | ✔ only if its saves look the same |

These are the top builds on [PortWatch](https://portwatch-vi.xyz/)'s ranking, plus Victory and Mandy, and five more that players
there got to "playable" (ReVIctory, ReVictory-RDNA3, kestrel-next, victory-rx580 and Leila).
One ranked build has no public code to check: **larp-xmem** (taken down). For it, or any new build,
pick **Another emulator** and choose its `data` folder (**Folder…**). Under **From** you can also pick a save zip with **Zip…**,
for example a backup zip the app made. The app only writes there if the saves already in that folder use the same layout,
so start the game in it and save once first.

![Another emulator: choose a save zip or its folder](docs/images/anything-zip-button.png)

**"✔ checked against its save code"** means: I read each emulator's own save code (`xgamesave.rs`). The folder names, the files
(`0`, `1`, `manifest`) and the rule for which save version loads are **the same in all of them**. Every install is then tested on copies
of real save folders with that rule. Not every emulator was started with the saves yet: if you try one, please tell me in an issue.

**Some emulators share one save folder.** LarpCity, MiniXS, larp-amd and ReVictory-RDNA3 all use `%LOCALAPPDATA%\larp\data` when
started without their own launcher (so do VODKA, DelusionFix and bandaid), and Victory, VIctory-xmem and victory-rx580 all use
`%LOCALAPPDATA%\victory\data`. VODKA and vodka-continued both use `%APPDATA%\app.skuza.vodka\data`. Two emulators on the same folder already
share their saves, and the app tells you so. (DelusionFix and bandaid aren't in the list: pick LarpCity for them.)

## What you need

1. One of the emulators above with GTA VI working (for PC ➜ PC, both of them). For the Xbox (BETA): the **Xbox app** on this PC,
   signed in with the account you play GTA VI on, or the riskier sign-in with a code (see [Xbox Series X|S (BETA)](#xbox-series-xs-beta)).
2. For anything with a PS5: **your PS5 save, decrypted** with **Garlic Save Manager** (the `PPSA38500_saves_dec.zip` it gives you),
   or with [garlicsaves.com](https://garlicsaves.com/decrypt). No need to unzip it. See [Get your decrypted PS5 save](#get-your-decrypted-ps5-save).

## How to use it

**[⬇ Download GTA6-Save-to-Anything.exe](https://github.com/Noamb15/gta6-save-to-anything/releases/latest/download/GTA6-Save-to-Anything.exe)** and open it.

**1. Pick From and To.** **From** is where your saves are now, **To** is where you want them (the PS5, the Xbox or an emulator).
   The **⇄** button swaps the two.
   The app remembers your choice for next time.

![From and To: the PS5, the Xbox and every emulator](docs/images/anything-dropdown.png)

**2. Fill in the steps.** They change with your choice. Most of them are **filled in by themselves**: the app finds each emulator's
   saves and data folder on its own. If one is empty, press **Choose…**.

| From ➜ To | Steps |
|---|---|
| **PS5 ➜ PC** | your decrypted PS5 save, then where the saves go (found by itself for most emulators) |
| **PC ➜ PS5** | your PC saves (found by themselves), your decrypted PS5 save, and where to save the new PS5 zip |
| **PS5 ➜ PS5** | which game you have now, your decrypted PS5 save, and where to save the new PS5 zip |
| **PC ➜ PC** | your PC saves (found by themselves), then where they go (found by itself for most emulators) |
| **Xbox ➜ PC or PS5** (BETA) | the folder for the backup of your Xbox cloud saves (filled in), then as above |
| **PC or PS5 ➜ Xbox** (BETA) | your PC saves or decrypted PS5 save, then the folder for the backup of your Xbox cloud saves (filled in) |

**3. Close the game and the emulator** you're putting the saves into, then press **Convert**. It tells you what to do next.

![PS5 to VODKA, done](docs/images/anything-ps5-to-vodka-done.png)

> **No internet needed.** The `.exe` is all you need: PS5 and PC saves convert offline. Only Xbox (BETA) and **Sync my PS5** go online.

> **Tip:** you can also drop your PS5 zip on the window, or on `GTA6-Save-to-Anything.exe`.

> **"Windows protected your PC"?** The app isn't code-signed (that costs money), so Windows warns about every new `.exe`.
> Click **More info** ➜ **Run anyway**. All the code is in this repo, and you can build the `.exe` yourself (see [Build it yourself](#build-it-yourself)).
> **VirusTotal checked v5.0.0, and no antivirus scanner found anything** (January 2, 2027):
> [the app: 0 of 70](https://www.virustotal.com/gui/file/8a8cc81eaa48120eb31ed24a0980b06cd3ae2b585807d4c6d0b31548be86e163), [`gta6save.exe`: 0 of 69](https://www.virustotal.com/gui/file/c9947958a3b25cb7320dd1e195f2835b4f19443325feae73a1518998a32c2e3a).
> **[Code signing policy and privacy](CODE_SIGNING.md)**

### On Linux

1. Download **[GTA6-Save-to-Anything-linux.tar.gz](https://github.com/Noamb15/gta6-save-to-anything/releases/latest/download/GTA6-Save-to-Anything-linux.tar.gz)**, right-click it and extract it.
2. In the new folder, right-click **`GTA6-Save-to-Anything`** and choose **Run as a Program** (on some desktops, double-click it).

The app itself doesn't need Wine. It looks for saves in the emulators' Linux folders and in Wine, Proton, Steam, Lutris, Heroic and Bottles folders.
If it doesn't find yours, press **Choose…**. Everything works like on Windows, except the Xbox sign-in: there is no Xbox app on Linux,
so it uses the [riskier sign-in with a code](#xbox-series-xs-beta). It needs a 64-bit PC and glibc 2.31 or newer (Ubuntu 20.04, Debian 11 and later).

## How the saves get into each emulator

### Victory: a zip for F1 ➜ IMPORT SAVE

For **Save it in**, choose your game's **`Saves`** folder (next to `game_scarlett_master.exe`; choosing the game folder works too).
You get **`PS5 save for Victory import.zip`** there. In the game press **F1 ➜ IMPORT SAVE**, pick it, and **restart the game**:
Victory puts the import in place at the next start (it first zips your old save as "backup before import"). Then load your save. 🎉

| In the zip | From |
|---|---|
| **All** your story saves, with the same slot numbers, including the **autosave** | your PS5 save, or the emulator you chose under From |
| Your Victory profile (`Player`), so it isn't reset | **this PC's Victory saves**, found on its own. If there are none, the game makes a new profile. |

Your game settings stay as they are: Victory never imports game settings. Victory's import swaps the whole saves folder, so your
Victory story saves are **replaced**, but not lost: Victory first zips them into `Saves` as **"backup before import …"**.

### Mandy: a zip for the Leonida launcher's Saves ➜ Restore

For **Save it in**, choose **any folder** (for example Downloads). You get **`PS5 save for Mandy restore.zip`**.
**Close the game.** In the **Leonida launcher**, open **Saves**, press **Restore …**, and pick that zip. Then start the game and load your save.
Mandy backs up your current saves first (a `…-before-restore.zip`), only replaces the saves in the zip, and keeps your profile and settings.

### Every other emulator: straight into its save folder

Every emulator but Victory and Mandy (and "another emulator") has no save import,
so the app puts your saves **straight into the emulator's save folder**, carefully:

- **It backs up the saves that are there first**, to a `save-backups` folder next to the emulator's `data` folder,
  for example `%APPDATA%\app.skuza.vodka\save-backups\VODKA saves before PS5 import <date>.zip`.
- **It won't write while the emulator runs.** It checks for `vodka.exe`, `vodka-continued.exe`, `vodka-native.exe`, `larp.exe`, `MiniXS.exe`, `bandaid.exe`, `victory.exe`,
  `victory-amd.exe`, `JustCity.exe`, `darner.exe`, `ReVictory-RDNA3.exe`, `kestrel-next.exe`, `Kestrel-Native.exe`, `leila.exe`, `DarlingLucia.exe`, `kelvaroq-engine.exe`, `yotikz.exe`, `clancy.exe`, `clancy-game.exe`, `larp-znver5.exe`, `palmline.exe`, `tequila.exe`, `suspect-classic.exe`, `suspect-native.exe`, `victory-suspect.exe`, `coroq-engine.exe`, `vcrr.exe`, `Shadder.exe`, `pengvin`, `WingVIn.exe`, `kyty_emulator` and `revive-runtime.exe`, and asks you to close it first.
- It adds each save **the way the emulator saves by itself**: as a new version, one higher than what's there, so the emulator loads it.
  For LarpCity, clancy-larp, Palmline and SHADDER it also writes the `blobs` file they keep next to each save.
- **Your profile and settings there stay as they are.** Slots you don't bring over stay too.
- It only writes if the saves already there use the same layout. Otherwise it stops and changes nothing.

**To undo:** close the emulator, empty `…\data\7952987A\saves`, and unzip the backup into it.

**Where's my emulator's data folder?** The app looks in the places in the [table above](#which-emulators-work), in the emulator's own
setting (`LARP_DATA_DIR`, `VICTORY_DATA_DIR`, `DARNER_DATA_DIR`, `LEONIDA_DATA_DIR`, `KN_DATA_DIR`, `LEILA_DATA_DIR`, `VICTORYX_DATA_DIR`, `KELVAROQ_DATA_DIR`, `YOTIKZ_DATA_DIR`, `CLANCY_DATA_DIR`, `PALMLINE_DATA_DIR`, `TEQUILA_DATA_DIR`, `SUSPECT_DATA_DIR`, `SUSPECT_HOME`, `COROQ_DATA_DIR`, `VCRR_DATA_DIR`) if you set one,
in the folder chosen in VODKA's, vodka-continued's, TEQUILA's, Leila's, ReVive's, vodka-rdna's, DarlingLucia's, Kelvaroq's, clancy-larp's, Palmline's, Suspect's, coroq's or SHADDER's launcher, in vcrr's `options.ini`, and for LarpCity, MiniXS, larp-amd, ReVictory-RDNA3, kestrel-next and Gimmzy
also in a `Larp`, `MiniXS` or `larp-amd` folder on your Desktop, in Downloads, Documents or Games, on any drive, or in one of a drive's main folders (like `E:\My emulators`).
For yotikz, clancy-larp, WingVIn, larp-more-better, TEQUILA, vcrr and SHADDER it looks there for any folder that starts with `yotikz`, `clancy`, `wingvin`, `larp-more-better`, `tequila`, `vcrr` or `shadder` (each version has its own), and takes the one you played last.
A portable TEQUILA keeps its saves in `data` inside its folder, and the first TEQUILA (by neon-agi) in `runner\data`.
PengVIn and WingVIn can keep more than one playthrough and more than one page of saves. The app reads and writes the first playthrough, page 1, and tells you if another one is chosen there.
JustCity can also keep its files in another folder, named in a file `ev-klasoru.txt` next to `JustCity.exe`: then choose that folder's `data` folder yourself.
If it can't find it, press **Choose…** and pick the folder that has `7952987A` in it (start the game in the emulator once if it has never run).

### KytyPS5 (BETA)

KytyPS5 runs the **PS5** build of GTA VI, so it keeps PS5 save files. The app moves saves both ways: PS5, Xbox or any PC emulator ⇄ KytyPS5.
You don't need a PS5 save for it, and all your slots come along, not only the ones it already has.

- **Which build plays the game:** GTA VI plays in **[KytyPS5-Native](https://github.com/MastaG/KytyPS5-Native)** (Linux on a BC-250). The regular KytyPS5 still crashes while loading it.
- **What was tested:** one player loaded an autosave from VODKA in the game there. The other slots open in KytyPS5's own save code, but nobody has confirmed them in the game yet.
- Start GTA VI in KytyPS5 once first, so its save folder exists. If the app can't find it, press **Choose…** and pick the folder with `_SaveData` in it.
- Your KytyPS5 saves are backed up first, to `save-backups` next to `_SaveData`. Your profile and settings there stay as they are, so set your controls and picture again.
- Save Time Machine and Auto Sync don't cover KytyPS5 yet.

## PC ➜ PC: from one emulator to another

Pick the emulator your saves are in under **From**, and the one you want them in under **To**. The first step already shows your saves,
found by themselves. You can also **Choose…** a data folder, a Victory export zip (F1 ➜ EXPORT SAVE) or a Mandy backup zip.

![VODKA to LarpCity, done](docs/images/anything-vodka-to-larpcity-done.png)

Every save is **fully checked** before it's written: it's decrypted, unpacked and checked against its own integrity code, exactly like
the PS5 saves. The save itself is copied **byte for byte**. Only story saves move (the `SARC` slots and the autosave): the profile and
settings of the emulator you put them into stay as they are.

> **Tested:** every emulator to every other one (252 checks), from their real save folders and from save zips, checked with the emulators'
> own loading rule on copies of real save folders: the moved saves are the ones that load, byte for byte, and nothing else changed.

## Xbox Series X|S (BETA)

> [!WARNING]
> **BETA: experimental, but it works.** Xbox ➜ PC and PC ➜ Xbox were both played on the real thing. **Use it at your own risk.**
>
> - **Works: Xbox ➜ PC, for Xbox Series X and Series S** (both use the same Xbox cloud saves). 10 real story saves from an Xbox Series S were downloaded from the Xbox cloud and moved to VODKA.
>   GTA VI lists all 10, and a save was loaded and played. Five more testers moved their Xbox saves to PC too, one of them without the Xbox app. The other emulators use the same files.
> - **Works: PC ➜ Xbox.** Two testers sent their saves to a real Xbox, one from Victory and one from VODKA, and both worked. Achievements carry over too.
> - **Not tested on a real console yet:** PS5 ➜ Xbox (it sends the same kind of save as PC ➜ Xbox) and Xbox ➜ PS5 (the files convert
>   correctly, but nobody has loaded one on a PS5 yet).
> - **Sending to the Xbox replaces saves there.** If something goes wrong, your Xbox may not load them. The app backs up
>   **all** your Xbox cloud saves first: **keep that zip**, it's how you undo.
> - **Unofficial:** it uses Xbox Live the way the console does, which Microsoft doesn't officially support. It may stop
>   working at any time if Microsoft changes something.
> - **Downloading (Xbox ➜ PC or PS5) only reads** your cloud saves and never changes anything on your Xbox, so it's the safe way to try it first.
> - Prefer an app without any Xbox part? **[v3.1.0](https://github.com/Noamb15/gta6-save-to-anything/releases/tag/v3.1.0)** is the last one (15 emulators, the old design, and it puts JustCity saves in the wrong folder).
>
> **If you try it, please tell me in an [issue](https://github.com/Noamb15/gta6-save-to-anything/issues) how it went** (Xbox Series X or S, which direction, did it load).

An Xbox keeps your GTA VI saves **in the Xbox cloud**, and in the **same files** as the PC emulators (they all run the Xbox build).
So the app moves saves between your Xbox and everything else through that cloud. No USB stick and no dev mode needed.

![The BETA warning the app shows whenever Xbox is picked](docs/images/anything-xbox-beta-warning.png)

**What you need:** the **[Xbox app](https://apps.microsoft.com/detail/9mv0b5hzvk9z)** on this PC, signed in with the **same account
you play GTA VI on**. GTA VI doesn't need to be on your PC.

**How it signs in:** the app asks the **Xbox app** to sign each request, the same way PC games use your Xbox account.
It **never sees your password**, and it only reads and writes **GTA VI's** cloud saves, nothing else on your account.

**No Xbox app? There is a second way, but it's riskier.** Under **Xbox sign-in** you can pick **Code from Microsoft**: the app shows a
code and you type it at microsoft.com/link. It's much more experimental than the Xbox app. **Xbox ➜ PC works with it:** a tester moved their Series S saves to PC this way.
**Sending with a code is the riskiest way**, because it changes saves on your Xbox, and nobody has tried it on a real Xbox yet.
Microsoft will show "Minecraft for Android". This isn't official and your account could be at risk, but we found no reports of anyone
getting banned for it so far. The **Xbox app is the recommended way**. On Linux the code is the only way.

1. Under **Xbox sign-in** pick **Code from Microsoft (riskier)**, press the button, read the warning and go on.
2. The app shows a code. Open microsoft.com/link, type it, and sign in with the account you play GTA VI on. Only type a code that the app on your own screen shows you.
3. Go back to the app. It does the rest, and forgets the sign-in when it's done.

The [website](https://noamb15.github.io/gta6-save-to-anything/) can't do the Xbox part: Microsoft blocks websites from this sign-in and from the Xbox saves.

### Xbox ➜ PC or PS5

1. On your Xbox: **save** in GTA VI, **quit the game**, and wait a minute so the save goes up to the cloud.
2. In the app, pick **From: Xbox Series X|S**, and **To:** your emulator or the PS5. Press **Convert**.

It downloads **all** your GTA VI cloud saves and keeps them in a **backup zip** (in `Documents\GTA6 Save to Anything\Xbox backups`
unless you choose another folder). Downloading **never changes anything** on your Xbox.

### PC or PS5 ➜ Xbox

1. On your Xbox: **quit GTA VI** (sending saves makes the Xbox close it anyway).
2. Your Xbox needs **a save in each slot** you bring over: the app **replaces** the same slots, it doesn't add new ones.
   (The app tells you which slots it skipped.)
3. In the app, pick **From:** your emulator or the PS5, and **To: Xbox Series X|S**. Press **Send to Xbox**.
4. On your Xbox, start GTA VI: it gets the new saves from the cloud first. Then load your save.

Before it changes anything, the app **backs up all your Xbox cloud saves** to a zip, and **locks** the cloud like a console does,
so your Xbox can't write at the same time. After sending, it **reads every save back** and checks it byte for byte.
Your profile and settings files on the Xbox stay as they are.

Before sending, the app asks **"Send to your Xbox? (BETA)"** and only goes on if you confirm.

**To undo:** pick **From: Another emulator**, press **Zip…** and choose the backup zip
(the one named `… before … import …`; dropping it on the window works too),
pick **To: Xbox Series X|S** and press **Send to Xbox**.

![VODKA to Xbox, done](docs/images/anything-vodka-to-xbox-done.png)

## Get your decrypted PS5 save

For anything with a PS5, the app needs your PS5 save **decrypted**, as Garlic Save Manager exports it. Here's how to get the right zip:

> **No jailbroken PS5?** Copy your save to your PC and decrypt it with [GarlicTransfer](https://github.com/earthonion/GarlicTransfer/releases/latest) instead (see
> [Normal PS5](#normal-ps5-no-jailbreak-garlicsavescom)). Its zips and garlicsaves.com's work too, including the ones that keep
> the original save inside a `chives.dat` next to a decrypted copy.

1. Open **Garlic Save Manager** for your PS5 and go to the **BROWSE** tab.
2. Find **Grand Theft Auto VI** (`PPSA38500`) and click the **⋮** next to its name.
3. Choose **Export All Decrypted**, then **Download**.
   You get **`PPSA38500_saves_dec.zip`** (a second one is named `PPSA38500_saves_dec (1).zip` and so on, which works the same).

> [!IMPORTANT]
> Choose **Export All *Decrypted***, not **Export All Saves**. *Export All Saves* gives `PPSA38500_saves.zip`, which is still **encrypted**,
> and the app can't read it (it tells you so).

**This is how the right zip looks inside.** Don't unzip it or change it: the app takes it as it is.

```
PPSA38500_saves_dec.zip
└── PPSA38500/
    ├── sdimg_SAVEDATASARC0000/            ← a story save: one folder per slot (SARC0000, SARC0001, …)
    │   ├── SARC0000                         the save itself (a few hundred KB)
    │   ├── chives.json
    │   └── sce_sys/                         param.sfo, keystone, icon0.png
    ├── sdimg_SAVEDATASARC0001/ …
    ├── sdimg_sce_sdmemory/
    │   └── memory.dat                     ← the autosave (2 MB)
    ├── sdimg_SAVEDATAPlayer/              ← your PS5 profile
    ├── sdimg_SAVEDATASettingsProfileSettings/
    ├── sdimg_SAVEDATA00/                  ← an empty save the game makes (no save data in it)
    └── sdimg_sce_bu_…/                    ← the PS5's backup copies of the saves above
```

How many `sdimg_SAVEDATASARC…` folders you have depends on how many save slots you used. One is enough, and so is just the autosave.

| | ✅ Right: decrypted | ❌ Wrong: still encrypted |
|---|---|---|
| Name | `PPSA38500_saves_dec.zip` | `PPSA38500_saves.zip` |
| Each `sdimg_…` inside `PPSA38500` | a **folder** with files in it (`SARC0000`, `chives.json`, `sce_sys`) | a **single file** of 6 to 20 MB, no folders |
| Where it came from | ⋮ ➜ **Export All Decrypted** | ⋮ ➜ Export All Saves |

**Going PC ➜ PS5?** Export a **fresh** decrypted zip from your PS5 right before you convert. The app uses it as the template,
and needs a save in every slot you bring back (see [below](#pc--ps5-take-your-save-back)).

### Any number of saves works

It doesn't matter if you have 1 save, 10 saves, or only the autosave. The app finds every story save on its own:

| Where it is on PS5 | What it is |
|---|---|
| `sdimg_SAVEDATASARC0000/SARC0000`, `…SARC0001`, … | your manual save slots |
| `sdimg_sce_sdmemory/memory.dat` | the **autosave** (it becomes `SARC0015`, like on Xbox) |
| `sdimg_sce_bu_…` | backup copies the PS5 keeps, used only if a main copy is damaged |

If a save is damaged and has no backup, that one save is skipped (it tells you which), and all the others are still converted.

> **Tested:** real PS5 story saves were converted and loaded in Victory (game build 1.0.2.1), Mandy and VODKA.
> Also tested with: only the autosave, a single save, 13 saves, only PS5 backup copies, damaged saves, the Garlic zip as-is,
> and mission names in other languages. Anything it doesn't recognize is reported clearly, and it never writes a broken save.

## PC ➜ PS5: take your save back

> [!TIP]
> # ✅ TESTED ON A REAL PS5
> Saves made by this app were imported with Garlic Save Manager, then loaded and played on a real PS5
> (story slots and the autosave), with the right names and progress in the game's load menu.
> A save made from a **GarlicTransfer** zip was loaded on a real PS5 too.
> Still **keep a backup of your original PS5 save** before you import, just in case.

Pick your emulator under **From** and **PS5** under **To**.

**What you need:** a **fresh decrypted PS5 save zip** from your own PS5: Garlic ➜ BROWSE ➜ ⋮ next to GTA VI ➜ **Export All Decrypted**
(see [Get your decrypted PS5 save](#get-your-decrypted-ps5-save)).
It's used as the template: a PS5 save holds files only your PS5 account can make, so the result works on **your** PS5.

**1. Pick your PS5 and how you want the files:**

| Your PS5 | Files you get | How to put them on your PS5 |
|---|---|---|
| **Jailbroken PS5 (Garlic Save Manager)** ✅ tested | **All in one zip** (default) | Garlic Save Manager's **IMPORT**: steps below |
| **Normal PS5 (garlicsaves.com)** | **One zip per save** (default), because garlicsaves.com encrypts one save at a time | garlicsaves.com's **Encrypt**: see [Normal PS5: garlicsaves.com](#normal-ps5-no-jailbreak-garlicsavescom) |

   You can switch between **All in one zip** and **One zip per save** for either PS5. The app remembers your choices.

   Step 1 already shows your emulator's saves, found by themselves. To use a zip instead (Victory: F1 ➜ EXPORT SAVE;
   Mandy: Saves ➜ Back up), press **Choose…** there. Then choose your **decrypted PS5 save zip**, and where to save the new zip.
   If you pick the wrong zip (a PC save instead of your PS5 save, or the other way round), it tells you and asks again.

**2. Press Convert to PS5.** You get **`Victory save for PS5 (Garlic import).zip`**. It holds **only what Garlic needs**: one folder per save
to import, inside a `PPSA38500` folder, plus **`HOW TO IMPORT INTO GARLIC.txt`**, which says which save each folder is.

![Victory to PS5, done](docs/images/anything-victory-to-ps5-done.png)

**3. Import it with Garlic Save Manager.** Keep a copy of your original PS5 save first (the zip Garlic gave you when you decrypted it).
   1. **Unzip** `Victory save for PS5 (Garlic import).zip` and **open the `PPSA38500` folder** inside it.
   2. **Select all the folders in it**: click one, then press **Ctrl+A**.
   3. In Garlic, open the **IMPORT** tab and **drag the selected folders onto it, all together**.
      Garlic imports each folder as its own save (*"Import complete … (updated)"*) and replaces that slot on your PS5.
   4. Start the game and load your save. The load menu shows each save's mission and progress, e.g. *"Building a Life (17%)"*.

   | In the `PPSA38500` folder | What it is |
   |---|---|
   | `sdimg_SAVEDATASARC0000`, `…0001`, … | your story saves, one folder per slot |
   | `sdimg_sce_sdmemory` | your autosave |

   **Don't drag the `PPSA38500` folder itself:** Garlic would say *"Folder must contain one sce_sys/param.sfo"*, because that folder holds several saves.
   **Not in the zip, on purpose.** They stay as they are on your PS5, and you don't need to import them:

   | Folder | Why it's left out |
   |---|---|
   | `sdimg_SAVEDATAPlayer` | your PS5 profile, not story progress. The PC profile is laid out differently (the PS5 one has extra PS5-only fields), so your PS5 keeps its own, just like the emulators keep theirs in the other direction. |
   | `sdimg_SAVEDATASettingsProfileSettings` | your PS5 game settings. The PC emulators keep their settings elsewhere. |
   | `sdimg_SAVEDATA00` | an empty save the game makes: just a name, with no save data in it |
   | `sdimg_sce_bu_…` | the PS5's backup copies, which point at the same slots as the folders above |
   | any slot your PC saves don't have | your PS5 save in that slot stays as it is |

What's in each save folder, compared with your PS5 save:

| What | How |
|---|---|
| The story save (`SARC0000`, …) or the autosave (`memory.dat`) | your PC save |
| What the PS5 load menu shows (`SUBTITLE` and `SAVEDATA_LIST_PARAM` in `param.sfo`) | set from your PC save, so the menu shows its mission and progress, e.g. "Building a Life (17%)" |
| Everything else in the folder (account files, `chives.json`, icon) | the same as in your PS5 save, byte for byte |
| GarlicTransfer's `chives.dat` next to a decoded save | read as a template for the game save and left out of the converted ZIP |

- **A PS5 slot with no PC save** (for example your PS5 has `SARC0003` but your emulator doesn't) isn't in the zip, so it stays as it is on your PS5.
- **A PC save with no PS5 slot yet** is skipped, and the app tells you which one. Make a save in that slot on your PS5 (or let it autosave), decrypt it again, and run the app again.

> **Tested:** your Victory saves, Victory's own Xbox-made saves, other languages, an unzipped PS5 folder, missing slots, and no PS5 autosave.
> A full circle (PS5 ➜ Victory ➜ export ➜ PS5) gives back **every save byte for byte**, tested with a real Victory export.
> **And on a real PS5:** a full circle (PS5 save ➜ Victory ➜ F1 EXPORT SAVE ➜ this app ➜ Garlic's IMPORT ➜ PS5) loaded and played,
> with every story save and the autosave showing the right mission and progress in the game's load menu.
> Every emulator ➜ PS5 was tested too: emulators with the same saves give the same PS5 files, byte for byte.

### Normal PS5 (no jailbreak): garlicsaves.com

> [!IMPORTANT]
> **Keep a backup of your original PS5 save** before you put a converted save on your PS5.

[garlicsaves.com](https://garlicsaves.com/) (by earthonion, who also made Garlic Save Manager) decrypts and encrypts PS5 saves online,
for **your PS5 account ID**, so you don't need a jailbroken PS5.

**New, from the PS5 to your PC (experimental, not tested on a real PS5 yet):** open **Auto Sync**, turn on **PS5 (no jailbreak, experimental)** and press **Sync my PS5**.
It also keeps the unlocked zip in `Documents\GTA6 Save to Anything\PS5 saves`: that's the zip you need for step 2.

**1. Get your decrypted PS5 save**, with this app as above, or with [GarlicTransfer](https://github.com/earthonion/GarlicTransfer/releases/latest), a free app by the same maker that copies saves from a PS5 to your PC.
   It's experimental, and it needs the latest PS5 firmware, a garlicsaves.com account, and your PS5 and PC on the same network.
   - In **Settings**, press **Authorize this installation** and approve it with your garlicsaves.com account.
   - In **Console**, press **Find PlayStations** and choose your PS5.
   - In **Download**, press **Browse Console Saves**, tick your GTA VI saves and press **Download selected**.
   - In **Library**, open the save and choose **More ▾ › Decrypt and export**. That zip is your template.

   Already have the encrypted save on your PC? You can also upload it on [garlicsaves.com › Decrypt](https://garlicsaves.com/decrypt) and download the decrypted zip:

![garlicsaves.com Decrypt page](docs/images/garlicsaves-decrypt.png)

**2. Make the files:** pick your emulator under **From**, **PS5** under **To**, and **Normal PS5 (garlicsaves.com)** (it picks **One zip per save** for you),
   choose your decrypted zip, and press **Convert to PS5**. You get a folder **`Victory save for PS5 (garlicsaves.com)`** with:
   - one zip per save, like `SARC0000 - Slam Dunk.zip` and `Autosave - Coffee Break.zip` (each holds exactly one save folder with `sce_sys`, as garlicsaves.com wants)
   - **`HOW TO PUT IT ON YOUR PS5 (garlicsaves.com).txt`**, which says which save each zip is

![PC to a normal PS5, done](docs/images/anything-vodka-to-ps5-normal-done.png)

**3. Encrypt them:** on [garlicsaves.com › Encrypt](https://garlicsaves.com/encrypt), pick **your profile (account ID)**: it must be the PS5 account the save goes to.
   Then upload **one** zip (**browse zip**) and press **Encrypt**. Do it once for each zip.

![garlicsaves.com Encrypt page](docs/images/garlicsaves-encrypt.png)

**4. Put them on your PS5** the way garlicsaves.com shows, start the game and load your save.

## PS5 ➜ PS5: another edition of the game

> [!NOTE]
> **Works in the game:** a tester moved an Australia / NZ save (PPSA38500) to a European PS5 (PPSA01547) and it worked. Keep your original zip anyway.

**What it does:** it turns saves from one edition of the game into saves for another. For example, you played `PPSA38500` (Australia) and now
have `PPSA01547` (US / Europe): the app takes your `PPSA38500` saves and makes them `PPSA01547` saves, so the new game can see them.

GTA VI has a different ID in each part of the world, and each edition only sees saves with its own ID:

| Edition | ID |
|---|---|
| US / Europe | `PPSA01547` |
| Australia / New Zealand | `PPSA38500` |
| Japan | `PPSA29660` |

1. Get the **[app](https://github.com/Noamb15/gta6-save-to-anything/releases/latest)** (v3.8.0 or newer), or use the [website](https://noamb15.github.io/gta6-save-to-anything/#ps5-ps5).
2. Pick **PS5** under **From** and **To**, and choose the game you have now.
3. Choose the decrypted zip with the saves of the game you had, and press **Convert**. The new game doesn't need a save first.
4. Import the result like in [PC ➜ PS5](#pc--ps5-take-your-save-back).

Only the ID is changed. Your story progress stays the same, byte for byte, and your PS5 profile and settings aren't moved.
The changed ID file was compared with the one in a real PPSA01547 save: it's identical.

## Command line (optional)

`GTA6-Save-to-Anything.exe` takes these commands too: `GTA6-Save-to-Anything.exe <from> <to> ...` works without a window and writes a log next to the result.

`gta6save.exe` (on the [Releases](https://github.com/Noamb15/gta6-save-to-anything/releases) page) does the same in a console window.
**Double-click it** and it asks you step by step (pick From and To from a list, drag your files into the window), then waits for Enter
so you can read the result. Or give it everything at once:

```
gta6save <from> <to> ...
    from / to: ps5, xbox, victory, mandy, vodka, vodka-continued, larpcity, minixs, larp-amd,
               victory-bogdy, justcity, victory-xmem, darner, revictory, revictory-rdna3, kestrel-next,
               victory-rx580, leila, revive, vodka-rdna, darlinglucia, gimmzy,
               kelvaroq, yotikz, clancy-larp, pengvin, wingvin, larp-more-better, palmline,
               tequila, suspect, coroq, vcrr, shadder, kytyps5, other

gta6save ps5 <emulator> <decrypted PS5 save> [where to save]
gta6save <emulator> ps5 <decrypted PS5 save zip> [its saves, or -] [where to save] [--normal-ps5] [--per-save | --all-in-one]
gta6save ps5 ps5 <decrypted PS5 save> [where to save] --edition=PPSA01547
gta6save <emulator> <emulator> [its saves, or -] [where to save]

    --only=1,3,auto    only these saves (slot numbers as the app shows them, auto = the autosave)
gta6save xbox <emulator> [backup folder, or -] [where to save]
gta6save xbox ps5 <decrypted PS5 save zip> [backup folder, or -] [where to save]
gta6save <emulator> xbox [its saves, or -] [backup folder]
gta6save ps5 xbox <decrypted PS5 save> [backup folder]
```

`-` (or nothing) means the emulator's saves on this PC. Left out, **where to save** is the emulator's data folder (found by itself),
or the current folder for Victory, Mandy and the PS5. For the Xbox, the **backup folder** is where the backup zips of your Xbox cloud
saves go (`Documents\GTA6 Save to Anything\Xbox backups` if left out). The Xbox commands are BETA
(experimental, see the [warnings above](#xbox-series-xs-beta)). On Windows, `gta6save.exe` signs in with a code, so it needs `--code`
(riskier). The recommended way, through the Xbox app, is in `GTA6-Save-to-Anything.exe`. `gta6save --help` shows all of it. The older forms
(`gta6save ps5-to-victory …` and `gta6save victory-to-ps5 …`, with `--mandy`, `--vodka`, `--larpcity` or any emulator name) still work.

`GTA6-Save-to-Anything.exe` takes the same arguments: then it runs without a window and writes `gta6-save-to-anything.log` next to the result.

## Troubleshooting

| Message | What to do |
|---|---|
| `No PS5 GTA VI story saves (SARC files) were found` | The save is still locked by the PS5. Decrypt it with a PS5 save tool first. |
| `already fully decrypted (JSAV/JSON)` | You gave it the output of another save tool. Use the zip straight from your PS5 save tool. |
| `already an Xbox/Victory save` | That's a PC save, not a PS5 one. Choose your PS5 save. |
| `uses save format version N` / `unusual save flags` | Your save comes from a game update this tool doesn't know yet. Please open an issue. |
| `may come from a game region or update this tool does not support yet` | Every save failed its checks. Please open an issue with the messages. |
| `… is running. Close the emulator (and the game) first` | Close the emulator you're putting the saves into, then press Convert again. |
| `… save folder wasn't found` | Press **Choose…** and pick the emulator's `data` folder (the one with `7952987A` in it). Start the game in it once if it has never run. |
| `… use the same save folder here, so they already share these saves` | Nothing to do: both emulators read the same saves. |
| `There are no saves in that folder yet` (another emulator) | Start the game in that emulator and save once, then try again. |
| `… use a layout this tool does not know` | The emulator or the game changed its save format. The tool stops so nothing breaks. Please open an issue. |
| `The Xbox app on this PC isn't signed in` | Open the Xbox app and sign in with the account you play GTA VI on, then try again. |
| `The Xbox app isn't installed` | Install the Xbox app from the Microsoft Store and sign in. |
| `still using your GTA VI cloud saves` / `in use by another device` | On your Xbox, press the Xbox button, highlight GTA VI, press the Menu button and choose **Quit** (a restart may not be enough: Quick Resume can keep the game paused). Wait a few minutes, then try again. **The game isn't open anywhere?** Then the Xbox probably never told Xbox Live that it was closed. Start GTA VI on it while it's online, load your story, wait a minute, quit the game and wait 2 more minutes. If it still stays in use, pick **Take over** under **Cloud saves in use** in the app (`--take-over` in the console) and send again. Progress that Xbox hasn't uploaded yet can be lost. If it doesn't work, tell me in an issue. |
| `SKIPPED: your Xbox has no save in this slot yet` | Save once in that slot on your Xbox, quit the game, then send again. |
| `no GTA VI story saves in the cloud yet` | Save in GTA VI on your Xbox, quit it, wait a minute for the cloud sync, then try again. |
| The game says **"Couldn't load"** | Your PS5 game is probably on a newer update than your PC game dump. Update the dump to the same version. |

## How it works

GTA VI encrypts its story saves (`SARC` files) the same way on PS5 and Xbox, with the **same key**.
So the encrypted save data is copied over **unchanged**. Only the small platform parts are rebuilt:

1. **Header:** format version `1` (PS5) ⇄ `2` (Xbox), plus its checksum (Jenkins one-at-a-time, seed `0x4BF672ED`).
2. **Integrity trailer:** the 32-byte SHA-256-based code at the end of the file.
3. **Slot files:** the `1` (save header) and `manifest` files that every PC emulator keeps next to each save, in a folder named `SARCnnnn~<FNV-1a 64 hash>`.

Between two PC emulators nothing needs rebuilding: all of them use the Xbox layout, so the save moves as it is (after the full check).

**The Xbox** keeps each story save in the cloud (Xbox *Connected Storage*) as two files, `Save Game Data` and `Save Game Header`:
exactly the `0` and `1` files of the emulators. The app talks to the Xbox cloud service the way the console does, and every request is signed
by the Xbox app's own sign-in, in a small PowerShell helper started inside the Xbox app ([`src/xbox_broker.ps1`](src/xbox_broker.ps1)).
That helper only signs requests for GTA VI's cloud saves of the signed-in account, and your sign-in never leaves it.
With the code sign-in, the app signs the same requests itself ([`src/xbox_code.rs`](src/xbox_code.rs)) and forgets the sign-in when it's done.

Safety checks on every run:
- It reads the saves already in the place it writes to, and stops if their layout isn't the one it knows.
- Every save is decrypted again, and must give back **exactly** the same game data, with all integrity checks passing.
- Your input files are never changed. A new zip is always written, never overwriting an old one. Saves put straight into an emulator
  are backed up first, and it never writes while the emulator runs.

Everything is written in **Rust**:

| File | What it is |
|---|---|
| [`src/asav.rs`](src/asav.rs) | the save container: header, checksum, integrity trailer, decryption and all the checks |
| [`src/ps5_to_victory.rs`](src/ps5_to_victory.rs) | PS5 ➜ PC, and putting saves into each emulator (import zip, or straight in) |
| [`src/victory_to_ps5.rs`](src/victory_to_ps5.rs) | PC ➜ PS5 (the same steps in reverse, version `2` ➜ `1`) |
| [`src/emu_to_emu.rs`](src/emu_to_emu.rs) | PC ➜ PC |
| [`src/xbox.rs`](src/xbox.rs) | the Xbox: downloading and sending the cloud saves, the backups, the lock |
| [`src/xbox_broker.ps1`](src/xbox_broker.ps1) | the helper that signs the Xbox requests with the Xbox app's sign-in |
| [`src/xbox_code.rs`](src/xbox_code.rs) | the Xbox sign-in with a code: it only touches GTA VI's cloud saves |
| [`src/places.rs`](src/places.rs) | where folders are on Windows and Linux |
| [`src/xbox_fake.rs`](src/xbox_fake.rs) | a stand-in for the Xbox cloud, used only by the tests |
| [`src/victory.rs`](src/victory.rs) | the emulators: where each keeps its saves, the save layout and slot files |
| [`src/cli.rs`](src/cli.rs) | the command line |
| [`src/params.rs`](src/params.rs) | the key values for the save crypto, found by alfizari |
| [`src/files.rs`](src/files.rs) | reading zips (also zips inside zips) and folders, writing zips |
| [`src/gui/ui.rs`](src/gui/ui.rs) | the app window ([egui](https://github.com/emilk/egui)) |
| [`src/bin/`](src/bin) | the app and the `gta6save` command-line tool |

### Build it yourself

Install [Rust](https://rustup.rs), then run:

```
cargo build --release
```

The app appears in `target\release`: `GTA6-Save-to-Anything.exe`, plus `gta6save.exe` (command line).

The converter on the website is the same code ([`src/web.rs`](src/web.rs)), built for the browser. To build the website:
`rustup target add wasm32-wasip1`, then `sh site/build.sh <output folder>`.

## Credits

This was only possible thanks to:

- **[alfizari](https://github.com/alfizari)**: [GTA-6-Save-decrypt](https://github.com/alfizari/GTA-6-Save-decrypt), which figured out the GTA VI save encryption (AES key, integrity trailer, header checksum).
  The save crypto here is a port of how their tool works, and the key values in [`src/params.rs`](src/params.rs) are the ones they found.
- **[earthonion](https://github.com/earthonion)**: checksum fixes, credited in GTA-6-Save-decrypt.
- **[LilBigJP](https://github.com/LilBigJP)**: [ztrx-ps5-save-import](https://github.com/LilBigJP/ztrx-ps5-save-import), the first PS5-to-Xbox importer. It documented the Xbox slot layout (`1` save header and `manifest`).
- **[trustno1-coder](https://github.com/trustno1-coder)**: VIctory-NVIDIA, the VIctory build this was made and tested with,
  including the **F1 ➜ EXPORT SAVE / IMPORT SAVE** save sharing that this tool's zips are made for.
- **[Marvisak](https://github.com/Marvisak)**: VIctory, the Xbox Series compatibility layer itself, and
  **[readmet3xt-lab](https://github.com/readmet3xt-lab)**: foxhound, plus everyone else credited in their READMEs.
- **Garlic Save Manager**: for decrypting PS5 saves.
- **[earthonion](https://github.com/earthonion)** again: [GarlicTransfer](https://github.com/earthonion/GarlicTransfer), which showed how a normal PS5 hands over its saves, and
  [garlicsaves.com](https://garlicsaves.com/), which unlocks them. **Sync my PS5** wouldn't exist without them. (This app's own code for it was written from a description, not copied.)
- **[ProjectLeonida](https://github.com/ProjectLeonida)**: Mandy, whose save notes and launcher (Saves › Back up / Restore) the Mandy support follows.
- **[skuza-oss](https://github.com/skuza-oss)**: [VODKA](https://github.com/skuza-oss/vodka), **ClemEsBot1**: [vodka-continued](https://git.gtahub.st/ClemEsBot1/vodka-continued), **LarpCity**: larp,
  **[Androtim](https://github.com/Androtim)**: MiniXS, **[iceboerg00](https://github.com/iceboerg00)**: larp-amd,
  **[ByBogdy](https://github.com/ByBogdy)**: victory-bogdy, **[JustNowaa](https://github.com/JustNowaa)**: [JustCity](https://github.com/JustNowaa/JustCity)
  **[lobomfz](https://github.com/lobomfz)**: VIctory-xmem,
  **[ReTerryDavis](https://github.com/ReTerryDavis)**: ReVIctory,
  **[VGLALALA](https://github.com/VGLALALA)**: ReVictory-RDNA3,
  **[niansi12580](https://github.com/niansi12580)**: [kestrel-next](https://github.com/niansi12580/kestrel-next),
  **[bymsec](https://github.com/bymsec)**: [victory-rx580](https://github.com/bymsec/victory-rx580)
  **[tshadofr](https://github.com/tshadofr)**: [Leila](https://github.com/tshadofr/Leila)
  **[VictoryX-dev](https://github.com/VictoryX-dev)**: [ReVive](https://github.com/VictoryX-dev/Revive),
  **[VGLALALA](https://github.com/VGLALALA)**: [vodka-rdna](https://github.com/VGLALALA/vodka-rdna), **GIMZZY**: Gimmzy,
  **[Praisser](https://github.com/Praisser)**: [DarlingLucia](https://github.com/Praisser/DarlingLucia), **[Kelvaroq](https://github.com/fablinoo/kelvaroq)**'s contributors,
  **[Kosko4578](https://github.com/Kosko4578)**: [yotikz](https://github.com/Kosko4578/yotikz),
  **[ka1qux](https://github.com/ka1qux)**: [clancy-larp](https://github.com/ka1qux/clancy-larp), **PengVIn**'s developers, [WingVIn](https://radicle.network/nodes/oak.radicle.garden/rad%3Az3LpR11DDTA6XyYrPfBAXGt4DGCho)'s developer,
  **[larp-more-better](https://github.com/larp-more-better/larp-more-better)**'s contributors,
  **[DismalWraps](https://github.com/DismalWraps)**: [Palmline](https://github.com/DismalWraps/Palmline)
  **[neon-agi](https://github.com/neon-agi)** and recompdev: [TEQUILA](https://github.com/recompdev/tequila),
  **[DKSus17](https://github.com/DKSus17)**: [Suspect](https://github.com/DKSus17/Suspect), **coroq**'s contributors,
  **[sh4rron](https://github.com/sh4rron)**: [vcrr](https://github.com/sh4rron/vcrr)
  and **[shadder6](https://github.com/shadder6)**: [SHADDER](https://github.com/shadder6/SHADDER), whose save code (`xgamesave.rs`) and data folders the support for each follows.
- **[KytyPS5](https://github.com/KytyPS5/KytyPS5)**'s contributors and **[MastaG](https://github.com/MastaG)** ([KytyPS5-Native](https://github.com/MastaG/KytyPS5-Native)), whose save code (`libSaveData.cpp`) the KytyPS5 support follows. None of it is copied.
- **[NotHGM](https://github.com/NotHGM)**: [Save Garage](https://github.com/NotHGM/save-garage), and **[LotteWS](https://github.com/LotteWS)**,
  whose Xbox cloud transfer for it ([NotHGM/save-garage#120](https://github.com/NotHGM/save-garage/pull/120)) first showed how
  GTA VI's Xbox cloud saves can be downloaded and sent back from a Windows PC, signed by the Xbox app. The Xbox support here
  (BETA) follows what they found: the Xbox app's sign-in and the cloud save requests. The code is this repo's own: no Save Garage
  code is copied.
- **[ardax12](https://github.com/ardax12)**: [xbox-cloud-save-downloader](https://github.com/ardax12/xbox-cloud-save-downloader) (MIT), which showed how the sign-in with a code works.
- **[stephenkopylov](https://github.com/stephenkopylov)**: thank you for the PC to PS5 fix for saves with a `chives.dat` ([#1](https://github.com/Noamb15/gta6-save-to-anything/pull/1)).
- **Microsoft's Xbox app** for Windows: its sign-in signs the Xbox requests, so this tool never sees your password.
- **[PortWatch](https://portwatch-vi.xyz/)**: its ranking of the PC builds picked which emulators this supports.
- **[egui / eframe](https://github.com/emilk/egui)** (app window), **[rfd](https://github.com/PolyMeilex/rfd)** (file dialogs) and the Rust crates `zip`, `sha2`, `aes`, `ctr`, `serde_json`, `flate2` and `chrono`, all MIT / Apache-2.0.
- Built by [Noamb15](https://github.com/Noamb15) with help from Claude (Anthropic).

## Disclaimer

Unofficial fan tool. Not affiliated with or endorsed by Rockstar Games, Take-Two, Sony, Microsoft / Xbox, or the developers of any emulator listed here.
Xbox, Xbox Series X|S and Xbox Live are trademarks of Microsoft. The Xbox support is **BETA**: it uses Xbox Live in a way Microsoft
doesn't officially support, few people have tested it, and you use it at your own risk.
This repo contains **no game files and no saves**. Only use it with saves you own. Keep backups.

## License

The code in this repo is [MIT licensed](LICENSE). The GTA VI save format was worked out by alfizari (see [Credits](#credits)).
The app shows **"Made by Noamb15"** at the bottom; clicking it opens [@BusiNoam on X](https://x.com/BusiNoam).
Next to it are links to this repo and to [Ko-fi](https://ko-fi.com/noamb15). If this tool helped you, you can support it there:

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/L4L01R5S8A)
