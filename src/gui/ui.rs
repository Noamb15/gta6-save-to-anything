//! Shared egui window logic, in Material Design 3 (see m3.rs).
//!
//! The window: a top app bar (app name, what it does, a light/dark switch), a navigation rail with two
//! pages, and the credits bar at the bottom.
//!   - Convert: the From / To route, option cards, the numbered steps (each with a file or folder and a
//!     "Choose…" button), one big Convert button, the result card and the detailed log behind
//!     "Show details". The conversion runs on a background thread.
//!   - Saves: what is inside the saves (name, story progress, picture, checks); see viewer.rs.
//!
//! GTA6SAVE_TEST (a JSON file) drives the window without a person, for the automated tests and the
//! README screenshots: scripted dialog answers, screenshots, and a report.

#![allow(dead_code)]

use crate::m3::{self, icon, ButtonKind, CardKind, IconButtonKind, Tone};
use crate::party::{self, Confetti, Pressed};
use crate::pick::Pick;
use crate::sync_page::{SyncPage, Way};
use crate::time_page::TimePage;
use crate::viewer::Viewer;
use crate::vote_page::VotePage;
pub use eframe::egui::Color32;
use eframe::egui::{self, Align, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Layout, Margin, RichText, Stroke, Vec2};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::Arc;

use gta6save::{xbox, xbox_code};

pub const X_URL: &str = "https://x.com/BusiNoam";
pub const REPO_URL: &str = "https://github.com/Noamb15/gta6-save-to-anything";
pub const KOFI_URL: &str = "https://ko-fi.com/noamb15";

/// Linux: messages and questions are shown in the app itself (the desktop may have no program for them), and the
/// fonts come with the app. Tests on Windows turn this on with GTA6SAVE_LINUX_LOOK=<the assets\linux folder>.
pub fn linux_look() -> bool {
    cfg!(unix) || std::env::var_os("GTA6SAVE_LINUX_LOOK").is_some()
}

/// Puts text on the clipboard (through egui).
fn copy(ui: &egui::Ui, text: &str) {
    ui.ctx().copy_text(text.to_string());
}

/// The Xbox sign-in code, while Microsoft waits for the person.
pub fn sign_in_code(ui: &mut egui::Ui, w: &xbox_code::Waiting) -> egui::Rect {
    let s = m3::scheme(ui.ctx());
    m3::card(ui, CardKind::Elevated, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        m3::text(ui, "Your Xbox sign-in code", m3::title_medium(), s.on_surface);
        ui.label(RichText::new(&w.code).font(m3::bold(40.0)).color(s.primary));
        m3::text(ui, "1.  Open microsoft.com/link, on this PC or on your phone, and type the code.", m3::body_medium(), s.on_surface);
        m3::text(ui, "2.  Sign in with the account you play GTA VI on. Microsoft will show \"Minecraft for Android\".", m3::body_medium(), s.on_surface);
        m3::text(ui, "3.  Come back here. The app goes on by itself.", m3::body_medium(), s.on_surface);
        let left = w.until.saturating_duration_since(std::time::Instant::now()).as_secs().div_ceil(60);
        m3::text(ui, format!("Waiting for you. The code works for {} more minute{}.", left, if left == 1 { "" } else { "s" }), m3::body_small(), s.on_surface_variant);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if m3::button(ui, ButtonKind::Filled, Some(icon::OPEN_EXTERNAL), "Open microsoft.com/link", true).clicked() {
                open_url(xbox_code::LINK);
            }
            if m3::button(ui, ButtonKind::Tonal, Some(icon::FILE), "Copy the code", true).clicked() {
                copy(ui, &w.code);
            }
            if m3::button(ui, ButtonKind::Text, None, "Cancel", true).clicked() {
                xbox_code::cancel();
            }
        });
    })
    .response
    .rect
}

/// Opens a web page in the default browser (the standard Windows way, with a fallback).
/// With GTA6SAVE_OPEN_LOG set (tests), the address is written to that file instead.
pub fn open_url(url: &str) {
    if let Some(log) = std::env::var_os("GTA6SAVE_OPEN_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(f, "{}", url);
        }
        return;
    }
    if !shell_open(url) && cfg!(windows) {
        let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    }
}

/// Opens the file's folder in File Explorer with the file selected.
/// Explorer needs exactly `/select,"C:\path\file.zip"`: the normal argument quoting would wrap the whole
/// `/select,...` in quotes when the path has spaces, and Explorer then ignores it and opens Documents.
pub fn reveal_in_explorer(path: &Path) {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let file = norm(&full);
    if let Some(log) = std::env::var_os("GTA6SAVE_OPEN_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(f, "explorer /select,\"{}\"", file);
        }
    }
    if full.is_dir() {
        if shell_open(&file) {
            return;
        }
    }
    if full.is_file() {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            if std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", file)).spawn().is_ok() {
                return;
            }
        }
    }
    // the file is gone (or Explorer can't start): open its folder instead
    if let Some(dir) = full.parent() {
        shell_open(&norm(dir));
    }
}

#[cfg(windows)]
fn shell_open(url: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(hwnd: *mut core::ffi::c_void, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }
    let wide = |s: &str| std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (op, file) = (wide("open"), wide(url));
    // SW_SHOWNORMAL = 1; a result above 32 means success
    unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1) > 32 }
}

#[cfg(not(windows))]
fn shell_open(url: &str) -> bool {
    match std::process::Command::new("xdg-open").arg(url).spawn() {
        Ok(mut c) => {
            std::thread::spawn(move || c.wait());
            true
        }
        Err(_) => false,
    }
}

pub fn black(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("black".into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

// ---------------------------------------------------------------------------------------------
// Settings (same JSON files as before, in %LOCALAPPDATA%\gta6-ps5-to-victory, or ~/.config)
// ---------------------------------------------------------------------------------------------
pub struct Settings {
    path: PathBuf,
    pub map: serde_json::Map<String, serde_json::Value>,
}

impl Settings {
    pub fn load(name: &str) -> Self {
        let path = gta6save::places::settings_base().join("gta6-ps5-to-victory").join(name);
        let map = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Settings { path, map }
    }
    pub fn get(&self, k: &str) -> String {
        self.map.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
    }
    pub fn set(&mut self, k: &str, v: &str) {
        self.map.insert(k.to_string(), serde_json::Value::String(v.to_string()));
        self.write();
    }
    pub fn remove(&mut self, k: &str) {
        if self.map.shift_remove(k).is_some() {
            self.write();
        }
    }
    fn write(&self) {
        if let Some(d) = self.path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&self.path, serde_json::to_vec(&self.map).unwrap_or_default());
    }
}

pub fn downloads() -> String {
    gta6save::places::user_folder("Downloads").map(|d| d.to_string_lossy().to_string()).unwrap_or_default()
}

pub fn norm(p: &Path) -> String {
    gta6save::show_path(p)
}

pub fn dir_of(p: &str) -> String {
    Path::new(p).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Dialogs: real ones, or scripted answers in test mode
// ---------------------------------------------------------------------------------------------
#[derive(Default)]
pub struct TestScript {
    pub open: Vec<String>,
    pub folder: Vec<String>,
    pub save: Vec<String>,
    pub drop: Vec<String>,
    pub shots_dir: Option<String>,
    pub prefix: String,
    pub report: Option<String>,
    pub stay_open: bool,
    /// with `stay_open`: click these points of the window, one every 2 seconds (the real mouse isn't touched)
    pub clicks: Vec<(f32, f32)>,
    /// with `stay_open`: take a picture this many seconds after the start ("shot-1.png", ...), then close after the last
    pub shots_at: Vec<f32>,
    /// with `stay_open`, after `clicks`: drag from (x1, y1) to (x2, y2) to select text, then copy it as Ctrl+C does
    pub drag_copy: Option<(f32, f32, f32, f32)>,
    drag_step: usize,
    shots_taken: usize,
    started: Option<std::time::Instant>,
    /// how many input events of `clicks` were sent, and when the last click ended
    click_step: usize,
    click_wait: Option<std::time::Instant>,
    /// answer "No" to every confirm question (default: "Yes")
    pub decline: bool,
    /// show questions in the window instead of answering them (for pictures and clicks)
    pub real_questions: bool,
    /// show the 30,000 downloads window (tests leave it out by default)
    pub party: bool,
    /// answer a step that has both buttons with its "Zip..." button (from `open`) instead of "Folder..."
    pub zip_button: bool,
    /// choices to pick before anything else (index of the choice for each option card)
    pub options: Vec<usize>,
    /// the route to pick first: (from, to)
    pub route: Option<(usize, usize)>,
    /// the window's height for screenshots (default 1300)
    pub width: Option<f32>,
    pub height: Option<f32>,
    /// after the result: scroll down to the end of the details (for pictures of them)
    pub scroll_end: bool,
    /// open the Saves page with these saves, screenshot it ("saves.png"), and close
    pub view: Option<String>,
    /// with `view`: also open this card's details ("saves-detail.png")
    pub select: Option<usize>,
    /// with `select`: then open its Save Card ("save-card.png"), and again after `clicks` ("save-card-2.png")
    pub card: bool,
    /// "light" or "dark" (default: the saved choice)
    pub theme: Option<String>,
    /// the Saves page's one-click sources, [[label, path], ...] (default: the ones found on this PC)
    pub sources: Option<Vec<(String, String)>>,
    pub asked: Vec<String>,
    pub warnings: Vec<String>,
}

impl TestScript {
    fn from_env() -> Option<Self> {
        let p = std::env::var_os("GTA6SAVE_TEST")?;
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
        let list = |k: &str| -> Vec<String> {
            v.get(k).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
        };
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
        Some(TestScript {
            open: list("open"),
            folder: list("folder"),
            save: list("save"),
            drop: list("drop"),
            shots_dir: s("shots_dir"),
            prefix: s("prefix").unwrap_or_default(),
            report: s("report"),
            stay_open: v.get("stay_open").and_then(|x| x.as_bool()).unwrap_or(false),
            clicks: v.get("clicks").and_then(|a| a.as_array()).map(|a| {
                a.iter().filter_map(|p| Some((p.get(0)?.as_f64()? as f32, p.get(1)?.as_f64()? as f32))).collect()
            }).unwrap_or_default(),
            drag_copy: v.get("drag_copy").and_then(|a| a.as_array()).and_then(|a| {
                let n = |i: usize| a.get(i).and_then(|x| x.as_f64()).map(|x| x as f32);
                Some((n(0)?, n(1)?, n(2)?, n(3)?))
            }),
            shots_at: v.get("shots_at").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64().map(|n| n as f32)).collect()).unwrap_or_default(),
            decline: v.get("decline").and_then(|x| x.as_bool()).unwrap_or(false),
            real_questions: v.get("real_questions").and_then(|x| x.as_bool()).unwrap_or(false),
            party: v.get("party").and_then(|x| x.as_bool()).unwrap_or(false),
            zip_button: v.get("zip_button").and_then(|x| x.as_bool()).unwrap_or(false),
            options: v.get("options").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default(),
            width: v.get("width").and_then(|x| x.as_f64()).map(|w| w as f32),
            height: v.get("height").and_then(|x| x.as_f64()).map(|h| h as f32),
            scroll_end: v.get("scroll_end").and_then(|x| x.as_bool()).unwrap_or(false),
            view: s("view"),
            card: v.get("card").and_then(|x| x.as_bool()).unwrap_or(false),
            select: v.get("select").and_then(|x| x.as_u64()).map(|n| n as usize),
            theme: s("theme"),
            sources: v.get("sources").and_then(|a| a.as_array()).map(|a| {
                a.iter().filter_map(|x| Some((x.get(0)?.as_str()?.to_string(), x.get(1)?.as_str()?.to_string()))).collect()
            }),
            route: v.get("route").and_then(|a| a.as_array()).and_then(|a| Some((a.first()?.as_u64()? as usize, a.get(1)?.as_u64()? as usize))),
            ..Default::default()
        })
    }
}

impl TestScript {
    /// Puts the next event of `clicks` (move, press or release) into this frame's input.
    fn send_clicks(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let Some(&(x, y)) = self.clicks.get(self.click_step / 3) else { return self.send_drag_copy(ctx, raw) };
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
        let since = *self.click_wait.get_or_insert_with(std::time::Instant::now);
        if since.elapsed().as_secs_f32() < 2.0 {
            return;
        }
        let pos = egui::pos2(x, y);
        raw.events.push(match self.click_step % 3 {
            0 => egui::Event::PointerMoved(pos),
            n => egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: n == 1, modifiers: Default::default() },
        });
        self.click_step += 1;
        if self.click_step % 3 == 0 {
            self.click_wait = None;
        }
    }

    /// The events of `drag_copy`, one every 300 ms: move, press, move halfway, move to the end, release, copy.
    fn send_drag_copy(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let Some((x1, y1, x2, y2)) = self.drag_copy else { return };
        if self.drag_step > 5 {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
        let since = *self.click_wait.get_or_insert_with(std::time::Instant::now);
        if since.elapsed().as_secs_f32() < if self.drag_step == 0 { 2.0 } else { 0.3 } {
            return;
        }
        let (a, b, mid) = (egui::pos2(x1, y1), egui::pos2(x2, y2), egui::pos2((x1 + x2) / 2.0, (y1 + y2) / 2.0));
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        raw.events.push(match self.drag_step {
            0 => egui::Event::PointerMoved(a),
            1 => button(a, true),
            2 => egui::Event::PointerMoved(mid),
            3 => egui::Event::PointerMoved(b),
            4 => button(b, false),
            _ => egui::Event::Copy,
        });
        self.drag_step += 1;
        self.click_wait = None;
    }
}

pub struct Dialogs {
    pub test: Option<TestScript>,
    /// messages are shown in the app itself, after the step that gave them
    pub in_app: bool,
    /// the messages waiting to be shown (title, text)
    notes: Vec<(String, String)>,
    /// The app window. Every file window and message is attached to it, so it always opens in front of the
    /// app (and the app can't cover it while it waits for an answer).
    pub parent: Option<Parent>,
}

/// The app window's handle, for attaching file windows and messages to it. Kept as a plain number so it can
/// go to the thread a file window runs on.
#[derive(Clone, Copy)]
pub struct Parent {
    hwnd: std::num::NonZeroIsize,
}

impl Parent {
    pub fn of(frame: &eframe::Frame) -> Option<Parent> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        match frame.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(Parent { hwnd: h.hwnd }),
            _ => None,
        }
    }
}

impl raw_window_handle::HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let raw = raw_window_handle::RawWindowHandle::Win32(raw_window_handle::Win32WindowHandle::new(self.hwnd));
        // Safety: the app window lives as long as the app, and dialogs only open while it runs.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

impl raw_window_handle::HasDisplayHandle for Parent {
    fn display_handle(&self) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Ok(raw_window_handle::DisplayHandle::windows())
    }
}

/// Runs `f` (a file window or message) on a fresh thread, and keeps handling this thread's window messages
/// until it's done.
///
/// Why: a Windows file window lists big folders like Downloads in the background, and needs the thread it runs
/// on to be set up just for it. The app's own main thread isn't, so in Downloads the file window could stay on
/// "Working on it..." forever. On its own thread (rfd sets COM up there), it works like in any other program.
/// The app window keeps working meanwhile: it stays disabled behind the file window, as with any file window.
fn on_own_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    loop {
        match rx.try_recv() {
            Ok(v) => {
                let _ = worker.join();
                return Some(v);
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                let _ = worker.join();
                return None; // the file window failed: treat it like Cancel
            }
            Err(mpsc::TryRecvError::Empty) => pump_messages(),
        }
    }
}

/// Waits a moment for window messages and handles the ones that came (what a file window does for its owner).
/// At most a batch at a time, so the caller can check for the answer in between.
#[cfg(windows)]
fn pump_messages() {
    use windows_sys::Win32::Graphics::Gdi::ValidateRect;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MsgWaitForMultipleObjects, PeekMessageW, PostQuitMessage, TranslateMessage, MSG, PM_REMOVE,
        QS_ALLINPUT, WM_PAINT, WM_QUIT,
    };
    unsafe {
        MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 30, QS_ALLINPUT);
        let mut msg: MSG = std::mem::zeroed();
        let mut handled = 0;
        while handled < 64 && PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            handled += 1;
            if msg.message == WM_QUIT {
                PostQuitMessage(msg.wParam as i32); // leave it for the app's own loop
                return;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if msg.message == WM_PAINT && !msg.hwnd.is_null() {
                // The app can't draw while it waits for the file window (it's in the middle of a step), so its
                // window would ask to be painted again and again. Mark it painted: the app redraws itself as
                // soon as the file window closes.
                ValidateRect(msg.hwnd, std::ptr::null());
            }
        }
    }
}

#[cfg(not(windows))]
fn pump_messages() {
    std::thread::sleep(std::time::Duration::from_millis(30));
}

fn first_word(title: &str) -> String {
    title.split(':').next().unwrap_or(title).to_string()
}

/// A file window attached to the app window (built on the thread it runs on).
fn file_dialog(parent: Option<Parent>, title: &str, start: &str) -> rfd::FileDialog {
    let mut d = rfd::FileDialog::new().set_title(title);
    if let Some(p) = &parent {
        d = d.set_parent(p);
    }
    if !start.is_empty() && Path::new(start).is_dir() {
        d = d.set_directory(start);
    }
    d
}

impl Dialogs {
    pub fn open_zip(&mut self, title: &str, start: &str) -> Option<String> {
        if let Some(t) = &mut self.test {
            t.asked.push(first_word(title));
            return (!t.open.is_empty()).then(|| t.open.remove(0)).filter(|s| !s.is_empty()).map(|s| norm(Path::new(&s)));
        }
        let (parent, title, start) = (self.parent, title.to_string(), start.to_string());
        on_own_thread(move || {
            file_dialog(parent, &title, &start).add_filter("Zip files", &["zip"]).add_filter("All files", &["*"]).pick_file()
        })
        .flatten()
        .map(|p| norm(&p))
    }
    pub fn folder(&mut self, title: &str, start: &str) -> Option<String> {
        if let Some(t) = &mut self.test {
            t.asked.push(format!("{} [folder, starts in {}]", first_word(title), Path::new(start).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or("-".into())));
            return (!t.folder.is_empty()).then(|| t.folder.remove(0)).filter(|s| !s.is_empty()).map(|s| norm(Path::new(&s)));
        }
        let (parent, title, start) = (self.parent, title.to_string(), start.to_string());
        on_own_thread(move || file_dialog(parent, &title, &start).pick_folder()).flatten().map(|p| norm(&p))
    }
    pub fn save_zip(&mut self, title: &str, start_dir: &str, file_name: &str) -> Option<String> {
        if let Some(t) = &mut self.test {
            t.asked.push(format!("{} [save as {}]", first_word(title), file_name));
            return (!t.save.is_empty()).then(|| t.save.remove(0)).filter(|s| !s.is_empty()).map(|s| norm(Path::new(&s)));
        }
        let (parent, title, start, name) = (self.parent, title.to_string(), start_dir.to_string(), file_name.to_string());
        on_own_thread(move || file_dialog(parent, &title, &start).add_filter("Zip files", &["zip"]).set_file_name(&name).save_file())
            .flatten()
            .map(|p| {
                let s = norm(&p);
                if s.to_lowercase().ends_with(".zip") { s } else { format!("{}.zip", s) }
            })
    }
    pub fn save_picture(&mut self, title: &str, start_dir: &str, file_name: &str) -> Option<String> {
        if let Some(t) = &mut self.test {
            t.asked.push(format!("{} [save as {}]", first_word(title), file_name));
            return (!t.save.is_empty()).then(|| t.save.remove(0)).filter(|s| !s.is_empty()).map(|s| norm(Path::new(&s)));
        }
        let (parent, title, start, name) = (self.parent, title.to_string(), start_dir.to_string(), file_name.to_string());
        on_own_thread(move || file_dialog(parent, &title, &start).add_filter("PNG pictures", &["png"]).set_file_name(&name).save_file())
            .flatten()
            .map(|p| {
                let s = norm(&p);
                if s.to_lowercase().ends_with(".png") { s } else { format!("{}.png", s) }
            })
    }
    pub fn warn(&mut self, title: &str, text: &str) {
        if self.in_app && self.test.as_ref().is_none_or(|t| t.real_questions) {
            self.notes.push((title.to_string(), text.to_string()));
            return;
        }
        if let Some(t) = &mut self.test {
            t.warnings.push(text.lines().next().unwrap_or("").to_string());
            return;
        }
        let (parent, title, text) = (self.parent, title.to_string(), text.to_string());
        on_own_thread(move || {
            let mut m = rfd::MessageDialog::new().set_level(rfd::MessageLevel::Warning).set_title(&title).set_description(&text).set_buttons(rfd::MessageButtons::Ok);
            if let Some(p) = &parent {
                m = m.set_parent(p);
            }
            m.show();
        });
    }
}

// ---------------------------------------------------------------------------------------------
// What each app supplies
// ---------------------------------------------------------------------------------------------
pub struct Look {
    pub window_title: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub chip: &'static str,
    /// a note at the top: title, text, and whether it is a warning (amber) or good news (green)
    pub banner: Option<(&'static str, &'static str, bool)>,
    pub go_text: &'static str,
    /// the "from ➜ to" card above everything else: (title, hint, the choices), picked with two dropdowns
    pub route: Option<(&'static str, &'static str, Vec<&'static str>)>,
    pub steps: Vec<(String, String)>,
    /// choice cards shown above the steps: (title, hint, the choices)
    pub options: Vec<(&'static str, &'static str, Vec<&'static str>)>,
    /// 64x64 RGBA pixels for the window's title bar icon (also shown in the app bar)
    pub icon: &'static [u8],
}

/// A finished conversion: (zip, saves converted, skipped slots).
pub type Done = (PathBuf, usize, Vec<String>);
pub type Job = Box<dyn FnOnce(&mut dyn FnMut(&str)) -> gta6save::Result<Done> + Send>;

pub trait Converter {
    fn look(&self) -> Look;
    /// The text shown in each step's field ("" = not chosen yet).
    fn values(&self) -> Vec<String>;
    /// Opens the dialog for step `i`. True when something was chosen.
    fn choose(&mut self, i: usize, d: &mut Dialogs) -> bool;
    /// True when step `i` takes a zip as well as a folder: it then has a "Zip..." button next to "Folder..."
    /// (a Windows file window can pick files or folders, not both).
    fn takes_zip_too(&self, _i: usize) -> bool {
        false
    }
    /// Opens the zip dialog of a step that takes both. True when something was chosen.
    fn choose_zip(&mut self, _i: usize, _d: &mut Dialogs) -> bool {
        false
    }
    /// The questions asked when the window opens.
    fn first_run(&mut self, d: &mut Dialogs) -> bool;
    fn on_drop(&mut self, path: &str, d: &mut Dialogs);
    /// None when everything is chosen, otherwise what is missing.
    fn ready(&self) -> Option<String>;
    /// A last Yes/No question before the job starts (title, text, the Yes button), or None.
    fn confirm(&self) -> Option<(String, String, &'static str)> {
        None
    }
    fn job(&self) -> Job;
    /// The result card's title and its "Next" lines (text, bold).
    fn success(&self, done: &Done) -> (String, Vec<(String, bool, Option<Color32>)>);
    /// The picked choice of option card `i` (see Look::options).
    fn option(&self, _i: usize) -> usize {
        0
    }
    fn set_option(&mut self, _i: usize, _choice: usize) {}
    /// The saves whose "Which saves" list can be shown, once they are chosen.
    fn saves_to_pick(&self) -> Option<&str> {
        None
    }
    /// The slots that list leaves behind.
    fn leave_out(&mut self, _slots: u32) {}
    /// The picked (from, to) of the route card (see Look::route).
    fn route(&self) -> (usize, usize) {
        (0, 0)
    }
    fn set_route(&mut self, _from: usize, _to: usize) {}
    /// Saves the Saves page can open with one click: (label, path). Found on this PC, or chosen in a step.
    fn save_sources(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Whether step `i` holds saves that the Saves page can show (a "View saves" button next to it).
    fn viewable(&self, _i: usize) -> bool {
        false
    }
}

enum Msg {
    Log(String),
    Done(Result<Done, String>),
}

enum Outcome {
    Ok { title: String, path: String, next: Vec<(String, bool, Option<Color32>)> },
    Err(String),
}

enum Shot {
    Idle,
    Opened,
    Chosen,
    Running,
    Done,
    Finished,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Convert,
    Saves,
    Time,
    Sync,
    Vote,
}

pub struct Shell<C: Converter> {
    conv: C,
    dialogs: Dialogs,
    look: Look,
    frames: u64,
    first_run_done: bool,
    /// the question on screen (title, text, the Yes button)
    question: Option<(String, String, &'static str)>,
    /// the "your save is converted" window is on screen, and it was shown already (once each time the app is opened)
    thanks: bool,
    thanked: bool,
    rx: Option<mpsc::Receiver<Msg>>,
    /// a sign-in code is on screen: it was scrolled into view
    code_seen: bool,
    /// the "cloud saves are in use" card was scrolled to
    in_use_seen: bool,
    log: String,
    show_log: bool,
    /// the last finished conversion as text (what, the result, the log), also kept in last-log.txt
    last_run: String,
    /// when "Copy report" was pressed (a short "Copied" note)
    copied_at: Option<std::time::Instant>,
    /// the system was looked up for the report (it starts when the details are first opened)
    warmed: bool,
    outcome: Option<Outcome>,
    out_path: Option<PathBuf>,
    shot: Shot,
    shot_rx: Option<mpsc::Receiver<()>>,
    /// a new result: scroll it into view for the next few frames, until its size has settled (it can be
    /// below the window's bottom edge)
    scroll_to_result: u8,
    /// test screenshots: when the result came (the picture waits for the scroll to it)
    shot_since: Option<std::time::Instant>,
    page: Page,
    pick: Pick,
    viewer: Viewer,
    time: TimePage,
    /// made with the first frame, which it needs to ask for new ones
    sync: Option<SyncPage>,
    vote: VotePage,
    /// the 30,000 downloads window is still to be closed
    party: bool,
    confetti: Confetti,
    /// the app icon, for the app bar
    icon_tex: Option<egui::TextureHandle>,
    /// the window's own settings (light or dark)
    ui_settings: Settings,
    /// the Saves page's one-click sources, looked up again every few seconds (they come from the disk)
    sources: Option<(std::time::Instant, Vec<(String, String)>)>,
    /// test mode with `view`: how far the Saves page screenshots are
    view_step: u8,
}

impl<C: Converter> Shell<C> {
    pub fn new(mut conv: C) -> Self {
        let test = TestScript::from_env();
        if let Some(t) = &test {
            if let Some((f, to)) = t.route {
                conv.set_route(f, to);
            }
            for (i, &c) in t.options.iter().enumerate() {
                conv.set_option(i, c);
            }
        }
        let ui_settings = Settings::load("settings-ui.json");
        // not in the scripted pictures, which it would cover, unless they ask for it
        let party = ui_settings.get("party30k").is_empty() && test.as_ref().is_none_or(|t| t.party);
        let look = conv.look(); // again: the route and options above can change the steps
        let shot = if test.as_ref().and_then(|t| t.shots_dir.as_ref()).is_some() { Shot::Opened } else { Shot::Idle };
        Shell {
            conv,
            dialogs: Dialogs { test, parent: None, in_app: linux_look(), notes: Vec::new() },
            look,
            frames: 0,
            first_run_done: false,
            question: None,
            thanks: false,
            thanked: false,
            rx: None,
            code_seen: false,
            in_use_seen: false,
            log: String::new(),
            show_log: false,
            last_run: String::new(),
            copied_at: None,
            warmed: false,
            outcome: None,
            out_path: None,
            shot,
            shot_rx: None,
            scroll_to_result: 0,
            shot_since: None,
            page: if std::env::args().nth(1).as_deref() == Some(gta6save::auto_sync::PAGE_ARG) { Page::Sync } else { Page::Convert },
            pick: Pick::default(),
            viewer: Viewer::default(),
            time: TimePage::default(),
            sync: None,
            vote: VotePage::default(),
            party,
            confetti: Confetti::default(),
            icon_tex: None,
            ui_settings,
            sources: None,
            view_step: 0,
        }
    }

    fn busy(&self) -> bool {
        self.rx.is_some()
    }

    fn start(&mut self, ctx: &egui::Context) {
        if self.busy() {
            return;
        }
        if let Some(missing) = self.conv.ready().or_else(|| self.pick.missing().map(String::from)) {
            self.dialogs.warn(self.look.window_title, &missing);
            return;
        }
        if let Some((title, text, yes)) = self.conv.confirm() {
            match self.dialogs.test.as_mut().filter(|t| !t.real_questions) {
                Some(t) => {
                    t.asked.push(format!("confirm: {}", title));
                    if t.decline {
                        return;
                    }
                }
                None => {
                    self.question = Some((title, text, yes));
                    return;
                }
            }
        }
        self.go(ctx);
    }

    /// Starts the job (everything is chosen, and the question was answered with Yes).
    fn go(&mut self, ctx: &egui::Context) {
        self.outcome = None;
        self.log.clear();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let job = self.conv.job();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tx2 = tx.clone();
            let ctx2 = ctx.clone();
            let mut log = move |s: &str| {
                let _ = tx2.send(Msg::Log(s.to_string()));
                ctx2.request_repaint();
            };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut log)));
            let msg = match r {
                Ok(Ok(d)) => Ok(d),
                Ok(Err(e)) => Err(if e.is_user() { e.to_string() } else { format!("Something went wrong: {}", e) }),
                Err(_) => Err("Something went wrong (internal error).".to_string()),
            };
            let _ = tx.send(Msg::Done(msg));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut finished = None;
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Log(s) => {
                    self.log.push_str(&s);
                    self.log.push('\n');
                }
                Msg::Done(r) => finished = Some(r),
            }
        }
        if let Some(r) = finished {
            self.rx = None;
            self.scroll_to_result = 4;
            let result = match &r {
                Ok(d) => format!("Done: {} save(s) converted, {}", d.1, norm(&d.0)),
                Err(e) => format!("Couldn't convert: {}", e),
            };
            self.last_run = self.run_text(&result);
            let _ = gta6save::report::save_last_log(&self.last_run);
            match r {
                Ok(d) => {
                    let (title, next) = self.conv.success(&d);
                    self.out_path = Some(d.0.clone());
                    self.outcome = Some(Outcome::Ok { title, path: norm(&d.0), next });
                    // not in the scripted pictures of the result, which it would cover
                    if !self.thanked && self.dialogs.test.as_ref().is_none_or(|t| t.stay_open) {
                        self.thanked = true;
                        self.thanks = true;
                    }
                }
                Err(e) => {
                    self.out_path = None;
                    self.outcome = Some(Outcome::Err(e));
                    self.show_log = true;
                }
            }
        }
    }

    /// What was converted, the result and the log, as text (for last-log.txt and the report).
    fn run_text(&self, result: &str) -> String {
        let mut route = String::new();
        if let Some((_, _, choices)) = &self.look.route {
            let (f, t) = self.conv.route();
            route = format!("{} ➜ {}", choices.get(f).copied().unwrap_or("?"), choices.get(t).copied().unwrap_or("?"));
        }
        for (i, (title, _, choices)) in self.look.options.iter().enumerate() {
            if let Some(c) = choices.get(self.conv.option(i)) {
                route.push_str(&format!("; {}: {}", title, c));
            }
        }
        gta6save::report::conversion_text(env!("CARGO_PKG_VERSION"), &route, &self.conv.values(), result, &self.log)
    }

    fn open_folder(&self) {
        if let Some(p) = &self.out_path {
            reveal_in_explorer(p);
        }
    }

    fn write_report(&self) {
        let Some(t) = &self.dialogs.test else { return };
        let Some(report) = &t.report else { return };
        let (title, path) = match &self.outcome {
            Some(Outcome::Ok { title, path, .. }) => (title.clone(), path.clone()),
            Some(Outcome::Err(e)) => ("Couldn't convert".to_string(), e.clone()),
            None => (String::new(), String::new()),
        };
        let v = serde_json::json!({
            "asked": t.asked, "warnings": t.warnings, "result_title": title, "result_path": path,
            "zip_written": self.out_path.as_ref().map(|p| p.exists()).unwrap_or(false),
            "values": self.conv.values(), "log": self.log,
        });
        let _ = std::fs::write(report, serde_json::to_vec_pretty(&v).unwrap_or_default());
    }

    fn screenshot(&mut self, ctx: &egui::Context, name: &str) {
        let Some(dir) = self.dialogs.test.as_ref().and_then(|t| t.shots_dir.clone()) else { return };
        let file = PathBuf::from(dir).join(format!("{}{}", self.dialogs.test.as_ref().unwrap().prefix, name));
        let (tx, rx) = mpsc::channel();
        self.shot_rx = Some(rx);
        let ctx2 = ctx.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
            let _ = save_png(&file, &img);
            let _ = tx.send(());
            ctx2.request_repaint();
        })));
    }

    /// Test mode: the scripted steps, one per frame once the window has settled.
    fn drive_test(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.shot_rx {
            if rx.try_recv().is_err() {
                ctx.request_repaint();
                return;
            }
            self.shot_rx = None;
        }
        ctx.request_repaint();
        if self.frames < 8 {
            return;
        }
        if let Some(view) = self.dialogs.test.as_ref().and_then(|t| t.view.clone()) {
            self.drive_view(ctx, &view);
            return;
        }
        if self.dialogs.test.as_ref().map(|t| t.stay_open).unwrap_or(false) {
            // test: use the scripted answers once (converts if they're all there), then keep the window open
            // for real mouse clicks
            if !self.first_run_done {
                self.first_run_done = true;
                if self.conv.first_run(&mut self.dialogs) {
                    self.start(ctx);
                }
            }
            let t = self.dialogs.test.as_mut().unwrap();
            let since = t.started.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32();
            match t.shots_at.get(t.shots_taken) {
                Some(at) if since >= *at => {
                    t.shots_taken += 1;
                    let name = format!("shot-{}.png", t.shots_taken);
                    self.screenshot(ctx, &name);
                }
                None if !t.shots_at.is_empty() => {
                    self.write_report();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
            return;
        }
        match self.shot {
            Shot::Idle => {
                if !self.first_run_done {
                    self.first_run_done = true;
                    let drops = self.dialogs.test.as_mut().map(|t| std::mem::take(&mut t.drop)).unwrap_or_default();
                    if !drops.is_empty() {
                        for d in drops {
                            self.conv.on_drop(&norm(Path::new(&d)), &mut self.dialogs);
                        }
                        self.write_report();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                    if self.conv.first_run(&mut self.dialogs) {
                        self.start(ctx);
                    }
                }
                if !self.busy() && self.frames > 10 {
                    self.write_report();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Shot::Opened => {
                self.first_run_done = true;
                self.screenshot(ctx, "1-app-opened.png");
                self.shot = Shot::Chosen;
            }
            Shot::Chosen => {
                for i in 0..self.look.steps.len() {
                    if self.conv.values()[i].is_empty() || i > 0 {
                        if self.conv.takes_zip_too(i) && self.dialogs.test.as_ref().is_some_and(|t| t.zip_button) {
                            self.conv.choose_zip(i, &mut self.dialogs);
                        } else {
                            self.conv.choose(i, &mut self.dialogs);
                        }
                    }
                }
                self.shot = Shot::Running;
            }
            Shot::Running => {
                self.screenshot(ctx, "2-files-chosen.png");
                self.start(ctx);
                self.shot = Shot::Done;
            }
            Shot::Done => {
                if !self.busy() && self.outcome.is_some() {
                    self.show_log = true;
                    self.shot = Shot::Finished;
                    self.shot_since = Some(std::time::Instant::now());
                }
            }
            Shot::Finished => {
                let settled = self.shot_since.map(|t| t.elapsed().as_millis() >= 900).unwrap_or(true);
                if settled && self.frames % 3 == 0 {
                    self.screenshot(ctx, "3-done.png");
                    self.write_report();
                    self.shot = Shot::Idle;
                    self.first_run_done = true;
                    // close after the screenshot is saved
                    self.frames = 0;
                }
            }
        }
    }

    fn icon_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        if self.icon_tex.is_none() {
            let img = if self.look.icon.len() == 64 * 64 * 4 {
                egui::ColorImage::from_rgba_unmultiplied([64, 64], self.look.icon)
            } else {
                egui::ColorImage::filled([2, 2], Color32::TRANSPARENT)
            };
            self.icon_tex = Some(ctx.load_texture("app-icon", img, egui::TextureOptions::LINEAR));
        }
        self.icon_tex.clone().unwrap()
    }

    /// The Saves page's one-click sources (looked up again every 3 seconds).
    fn save_sources(&mut self) -> Vec<(String, String)> {
        let fresh = self.sources.as_ref().map(|(t, _)| t.elapsed().as_secs_f32() < 3.0).unwrap_or(false);
        if let Some(list) = self.dialogs.test.as_ref().and_then(|t| t.sources.clone()) {
            return list;
        }
        if !fresh {
            self.sources = Some((std::time::Instant::now(), self.conv.save_sources()));
        }
        self.sources.as_ref().map(|(_, v)| v.clone()).unwrap_or_default()
    }

    fn show_saves(&mut self, path: &str, ctx: &egui::Context) {
        self.page = Page::Saves;
        if self.viewer.path() != Some(path) {
            self.viewer.load(path, ctx);
        }
    }

    /// Test mode with `view`: the Saves page, its screenshot, and the details of one save.
    fn drive_view(&mut self, ctx: &egui::Context, view: &str) {
        let t = self.dialogs.test.as_ref().unwrap();
        let (select, theme) = (t.select, t.theme.clone());
        let waited = self.shot_since.map(|t| t.elapsed().as_millis()).unwrap_or(0);
        match self.view_step {
            0 => {
                self.first_run_done = true;
                if let Some(th) = theme {
                    m3::set_scheme(ctx, m3::Theme::from_key(&th));
                }
                self.show_saves(&norm(Path::new(view)), ctx);
                self.view_step = 1;
            }
            1 if !self.viewer.is_loading() => {
                self.shot_since = Some(std::time::Instant::now());
                self.view_step = 2;
            }
            2 if waited > 800 => {
                self.screenshot(ctx, "saves.png");
                self.view_step = 3;
            }
            3 => {
                match select {
                    Some(i) => {
                        self.viewer.select(i);
                        self.shot_since = Some(std::time::Instant::now());
                        self.view_step = 4;
                    }
                    None => self.view_step = 6,
                }
            }
            4 if waited > 800 => {
                self.screenshot(ctx, "saves-detail.png");
                self.view_step = if self.dialogs.test.as_ref().is_some_and(|t| t.card) { 8 } else { 6 };
            }
            8 => {
                self.viewer.open_card(ctx);
                self.shot_since = Some(std::time::Instant::now());
                self.view_step = 9;
            }
            9 if waited > 1500 => {
                self.screenshot(ctx, "save-card.png");
                self.shot_since = Some(std::time::Instant::now());
                self.view_step = 10;
            }
            10 if waited > 1500 && self.dialogs.test.as_ref().is_some_and(|t| t.click_step >= t.clicks.len() * 3) => {
                self.screenshot(ctx, "save-card-2.png");
                self.view_step = 6;
            }
            6 => {
                self.write_report();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                self.view_step = 7;
            }
            _ => {}
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.frames += 1;
        self.look = self.conv.look(); // the steps follow the choices
        self.poll();
        if self.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // drag and drop: on the Saves page a save is opened, on the Convert page it fills its step
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| egui::DroppedFile::path(f.as_ref()).to_path_buf()).collect());
        if let Some(p) = dropped.first() {
            if self.page == Page::Saves {
                self.viewer.load(&norm(p), &ctx);
            } else if self.page == Page::Convert && !self.busy() {
                self.conv.on_drop(&norm(p), &mut self.dialogs);
            }
        }

        if self.dialogs.test.is_some() {
            self.drive_test(&ctx);
        } else if !self.first_run_done && self.frames >= 3 {
            self.first_run_done = true;
            if self.conv.first_run(&mut self.dialogs) {
                self.start(&ctx);
            }
        }

        let s = m3::scheme(&ctx);
        let icon_tex = self.icon_texture(&ctx);

        // top app bar
        let mut new_theme = None;
        egui::Panel::top("app-bar")
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(s.surface).inner_margin(Margin { left: 20, right: 16, top: 12, bottom: 8 }))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new((icon_tex.id(), Vec2::splat(40.0))).corner_radius(CornerRadius::same(m3::MD)));
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(self.look.title).font(m3::title_large()).color(s.on_surface));
                        ui.add(egui::Label::new(RichText::new(self.look.chip).font(m3::label_medium()).color(s.on_surface_variant)).truncate());
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // dark, light, gold, and around again; the icon is the next one
                        let (next, ic, tip) = match m3::theme(&ctx) {
                            m3::Theme::Dark => (m3::Theme::Light, icon::SUN, "Switch to the light theme"),
                            m3::Theme::Light => (m3::Theme::Gold, icon::STAR, "Switch to the gold theme"),
                            m3::Theme::Gold => (m3::Theme::Dark, icon::MOON, "Switch to the dark theme"),
                        };
                        if m3::icon_button(ui, IconButtonKind::Standard, ic, tip, true).clicked() {
                            new_theme = Some(next);
                        }
                        // down to the consoles, and from there back up to the emulators
                        if let Some(sync) = self.sync.as_mut().filter(|_| self.page == Page::Sync) {
                            if let Some(way) = sync.way() {
                                let (ic, text) = match way {
                                    Way::Consoles => (icon::CHEVRON_DOWN, "Scroll straight to Xbox / PS5"),
                                    Way::Emulators => (icon::CHEVRON_UP, "Scroll straight to emulators"),
                                };
                                if m3::button(ui, ButtonKind::Tonal, Some(ic), text, true).clicked() {
                                    sync.go(way);
                                }
                            }
                        }
                    });
                });
            });
        if let Some(t) = new_theme {
            self.use_theme(&ctx, t);
        }

        // credits, always visible at the bottom: "Made by Noamb15" (X account), the GitHub link and the Ko-fi link
        egui::Panel::bottom("made-by")
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(s.surface_container).inner_margin(Margin::symmetric(12, 4)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let wide = ui.available_width() > 960.0;
                    let links = [
                        (icon::LINK, if wide { "Made by Noamb15  ·  @BusiNoam on X" } else { "Made by Noamb15" }, X_URL, "Open @BusiNoam on X"),
                        (icon::CODE, if wide { "GitHub: Noamb15/gta6-save-to-anything" } else { "GitHub" }, REPO_URL, "Open this project on GitHub"),
                        (icon::HEART, "Support me on Ko-fi", KOFI_URL, "Support Noamb15 on Ko-fi"),
                    ];
                    for (ic, label, url, tip) in links {
                        if m3::button(ui, ButtonKind::Text, Some(ic), label, true).on_hover_text(tip).clicked() {
                            open_url(url);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).font(m3::label_medium()).color(s.on_surface_variant));
                    });
                });
            });

        self.questions(&ctx);
        self.thanks_window(&ctx);
        self.party_window(&ctx);
        self.confetti.draw(&ctx);

        // navigation rail
        let sync = self.sync.get_or_insert_with(|| SyncPage::new(&ctx));
        let in_use = ctx.input(|i| i.viewport().focused.unwrap_or(true) && !i.viewport().minimized.unwrap_or(false));
        if sync.frame(self.page == Page::Sync && in_use) {
            self.page = Page::Sync;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        let mut go_to = None;
        egui::Panel::left("rail")
            .resizable(false)
            .exact_size(114.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(s.surface).inner_margin(Margin { left: 8, right: 8, top: 12, bottom: 8 }))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    if m3::rail_item(ui, icon::SWAP, "Convert", self.page == Page::Convert).on_hover_text("Move saves between consoles and emulators").clicked() {
                        go_to = Some(Page::Convert);
                    }
                    if m3::rail_item(ui, icon::PICTURE, "Saves", self.page == Page::Saves).on_hover_text("See what is inside your saves").clicked() {
                        go_to = Some(Page::Saves);
                    }
                    if m3::rail_item(ui, icon::CLOCK, "Time Machine", self.page == Page::Time).on_hover_text("Go back to an older save").clicked() {
                        go_to = Some(Page::Time);
                    }
                    if m3::rail_item(ui, icon::SYNC, "Auto Sync", self.page == Page::Sync).on_hover_text("Keep your emulators on the same saves").clicked() {
                        go_to = Some(Page::Sync);
                    }
                    if gta6save::vote::is_open() && m3::rail_item(ui, icon::CHECK, "Vote", self.page == Page::Vote).on_hover_text("Choose what I add next").clicked() {
                        go_to = Some(Page::Vote);
                    }
                });
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    let tip = "Nothing of it keeps running on this PC until you open it again. Your settings stay.";
                    if m3::rail_item(ui, icon::CLOSE, "Close app\ncompletely", false).on_hover_text(tip).clicked() {
                        sync.close_completely(&ctx);
                    }
                });
            });
        if let Some(p) = go_to {
            if p == Page::Time && self.page != p {
                self.time.refresh(&ctx);
            }
            if p == Page::Sync {
                sync.look();
            }
            self.page = p;
        }

        egui::CentralPanel::default().frame(egui::Frame::new().fill(s.surface).inner_margin(Margin { left: 4, right: 4, top: 0, bottom: 0 })).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                // the content: centered, at most 960 wide, with 24 dp margins
                let max = 960.0;
                let w = ui.available_width();
                let inner = (w.min(max) - 40.0).max(300.0);
                let side = ((w - inner) / 2.0).max(0.0);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(inner);
                        match self.page {
                            Page::Convert => self.convert_page(ui, &ctx),
                            Page::Saves => {
                                let sources = self.save_sources();
                                self.viewer.ui(ui, &sources, &mut self.dialogs);
                            }
                            Page::Time => {
                                let converting = self.busy();
                                self.time.ui(ui, converting);
                            }
                            Page::Sync => {
                                if let Some(p) = &mut self.sync {
                                    p.ui(ui);
                                }
                            }
                            Page::Vote => {
                                if self.vote.ui(ui, &mut self.ui_settings) {
                                    self.confetti.throw();
                                }
                            }
                        }
                        ui.add_space(24.0);
                    });
                });
            });
        });
    }

    fn use_theme(&mut self, ctx: &egui::Context, t: m3::Theme) {
        m3::set_scheme(ctx, t);
        self.ui_settings.set("theme", t.key());
        if t == m3::Theme::Gold {
            self.confetti.throw();
        }
    }

    /// The first time this version opens: "30,000 downloads. Thank you!", with confetti.
    fn party_window(&mut self, ctx: &egui::Context) {
        if self.frames < 5 || !self.party || self.question.is_some() || !self.dialogs.notes.is_empty() {
            return;
        }
        if self.ui_settings.get("party30k").is_empty() {
            self.ui_settings.set("party30k", "seen");
            self.confetti.throw();
        }
        let Some(pressed) = party::window(ctx) else { return };
        self.party = false;
        match pressed {
            Pressed::AutoSync => {
                if let Some(sync) = &self.sync {
                    sync.look();
                }
                self.page = Page::Sync;
            }
            Pressed::Vote => self.page = Page::Vote,
            Pressed::Gold => self.use_theme(ctx, m3::Theme::Gold),
            Pressed::Close => {}
        }
    }

    /// The question or message on screen, over the app.
    fn questions(&mut self, ctx: &egui::Context) {
        let s = m3::scheme(ctx);
        let asking = self.question.is_some();
        let Some((title, text, yes)) = self.question.clone().or_else(|| self.dialogs.notes.first().map(|(t, x)| (t.clone(), x.clone(), "OK"))) else { return };
        let mut answer: Option<bool> = None;
        let modal = m3::window(ctx, "question", 24, |ui| {
                ui.set_width(500.0);
                ui.spacing_mut().item_spacing.y = 14.0;
                m3::text(ui, title, m3::headline_small(), s.on_surface);
                ui.add(egui::Label::new(RichText::new(text).font(m3::body_medium()).color(s.on_surface_variant)).wrap());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if m3::button(ui, ButtonKind::Filled, None, yes, true).clicked() {
                        answer = Some(true);
                    }
                    if asking && m3::button(ui, ButtonKind::Text, None, "Cancel", true).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if modal.should_close() {
            answer = answer.or(Some(false));
        }
        let Some(yes) = answer else { return };
        if !asking {
            self.dialogs.notes.remove(0);
            return;
        }
        self.question = None;
        if yes {
            self.go(ctx);
        }
    }

    /// After a conversion that worked: a small window that says so and asks for support on Ko-fi.
    fn thanks_window(&mut self, ctx: &egui::Context) {
        if !self.thanks || self.question.is_some() || !self.dialogs.notes.is_empty() {
            return;
        }
        let s = m3::scheme(ctx);
        let mut close = false;
        let modal = m3::window(ctx, "thanks", 24, |ui| {
                ui.set_width(360.0);
                ui.spacing_mut().item_spacing.y = 12.0;
                ui.vertical_centered(|ui| {
                    m3::glyph(ui, icon::CHECK, 44.0, s.success);
                    m3::text(ui, "Done! Your save is converted.", m3::headline_small(), s.on_surface);
                    let ask = "This app is free. If it helped you, please support me on Ko-fi.";
                    ui.add(egui::Label::new(RichText::new(ask).font(m3::body_large()).color(s.on_surface_variant)).wrap());
                    ui.add_space(6.0);
                    if m3::button_sized(ui, ButtonKind::Filled, Some(icon::HEART), "Support me on Ko-fi", true, 300.0).on_hover_text(KOFI_URL).clicked() {
                        open_url(KOFI_URL);
                        close = true;
                    }
                    if m3::button_sized(ui, ButtonKind::Text, None, "Maybe next time", true, 300.0).clicked() {
                        close = true;
                    }
                });
            });
        if close || modal.should_close() {
            self.thanks = false;
        }
    }

    fn code_card(&mut self, ui: &mut egui::Ui, w: &xbox_code::Waiting) {
        let rect = sign_in_code(ui, w);
        if !self.code_seen {
            self.code_seen = true;
            ui.scroll_to_rect(rect, Some(Align::Max));
        }
    }

    /// An M3 "exposed dropdown menu": a label, and an outlined field that opens the list.
    fn dropdown(ui: &mut egui::Ui, id: &str, label: &str, value: &mut usize, choices: &[&str], width: f32, enabled: bool) {
        let s = m3::scheme(ui.ctx());
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new(label).font(m3::label_medium()).color(s.on_surface_variant));
            let shown = choices.get(*value).copied().unwrap_or("");
            ui.add_enabled_ui(enabled, |ui| {
                let v = ui.visuals_mut();
                for wv in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                    wv.corner_radius = CornerRadius::same(m3::XS);
                    wv.expansion = 0.0;
                }
                v.widgets.inactive.weak_bg_fill = s.surface_container_highest;
                v.widgets.inactive.bg_stroke = Stroke::new(1.0, s.outline);
                v.widgets.hovered.weak_bg_fill = m3::blend(s.surface_container_highest, s.on_surface, m3::HOVER);
                v.widgets.hovered.bg_stroke = Stroke::new(1.0, s.on_surface);
                v.widgets.open.weak_bg_fill = s.surface_container_highest;
                v.widgets.open.bg_stroke = Stroke::new(2.0, s.primary);
                v.widgets.active.bg_stroke = Stroke::new(2.0, s.primary);
                v.window_fill = s.surface_container;
                v.window_stroke = Stroke::NONE;
                v.selection.bg_fill = s.secondary_container;
                ui.spacing_mut().interact_size.y = 48.0;
                ui.spacing_mut().button_padding = Vec2::new(14.0, 12.0);
                egui::ComboBox::from_id_salt(id)
                    .width(width)
                    .height(683.0)
                    .selected_text(RichText::new(shown).font(m3::body_large()).color(s.on_surface))
                    .show_ui(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        // 33 choices: tight rows, so the whole list shows without scrolling (m3.rs sets how high a popup may be)
                        ui.spacing_mut().interact_size.y = 20.0;
                        ui.spacing_mut().button_padding = Vec2::new(12.0, 0.0);
                        let v = ui.visuals_mut();
                        v.selection.bg_fill = s.secondary_container;
                        v.selection.stroke = Stroke::new(1.0, s.on_secondary_container);
                        v.widgets.hovered.weak_bg_fill = m3::blend(s.surface_container, s.on_surface, m3::HOVER);
                        v.widgets.hovered.bg_stroke = Stroke::NONE;
                        v.widgets.inactive.bg_stroke = Stroke::NONE;
                        for (k, c) in choices.iter().enumerate() {
                            ui.selectable_value(value, k, RichText::new(*c).font(m3::body_medium()));
                        }
                    });
            });
        });
    }

    fn convert_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let s = m3::scheme(ctx);
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 16.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            m3::text(ui, "Convert", m3::headline_small(), s.on_surface);
            m3::text(ui, self.look.subtitle, m3::body_medium(), s.on_surface_variant);
        });

        if let Some((t, x, warn)) = self.look.banner {
            m3::banner(ui, if warn { Tone::Warning } else { Tone::Success }, t, x);
        }

        // the route: from ➜ to, two dropdowns and a swap button
        if let Some((title, hint, choices)) = self.look.route.clone() {
            let (mut from, mut to) = self.conv.route();
            let (old_from, old_to) = (from, to);
            let busy = self.busy();
            m3::card(ui, CardKind::Elevated, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                m3::text(ui, title, m3::title_medium(), s.on_surface);
                m3::text(ui, hint, m3::body_small(), s.on_surface_variant);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let swap_w = 40.0;
                    let gap = ui.spacing().item_spacing.x;
                    let w = ((ui.available_width() - swap_w - 4.0 * gap - 8.0) / 2.0).max(140.0);
                    Self::dropdown(ui, "route-from", "From", &mut from, &choices, w, !busy);
                    ui.vertical(|ui| {
                        ui.add_space(26.0);
                        if m3::icon_button(ui, IconButtonKind::Tonal, icon::SWAP, "Swap From and To", !busy).clicked() {
                            std::mem::swap(&mut from, &mut to);
                        }
                    });
                    Self::dropdown(ui, "route-to", "To", &mut to, &choices, w, !busy);
                });
            });
            if (from, to) != (old_from, old_to) {
                self.conv.set_route(from, to);
                self.outcome = None;
            }
        }

        // choice cards
        let options = self.look.options.clone();
        for (k, (title, hint, choices)) in options.iter().enumerate() {
            let picked = self.conv.option(k);
            let mut clicked: Option<usize> = None;
            let busy = self.busy();
            m3::card(ui, CardKind::Elevated, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                m3::text(ui, *title, m3::title_medium(), s.on_surface);
                m3::text(ui, *hint, m3::body_small(), s.on_surface_variant);
                ui.add_space(8.0);
                clicked = m3::segmented(ui, choices, picked, !busy);
            });
            if let Some(c) = clicked {
                self.conv.set_option(k, c);
            }
        }

        // steps
        let values = self.conv.values();
        let steps = self.look.steps.clone();
        let mut chose: Option<usize> = None;
        let mut chose_zip: Option<usize> = None;
        let mut view: Option<String> = None;
        if !steps.is_empty() {
            let ready = values.iter().filter(|v| !v.is_empty()).count();
            let busy = self.busy();
            m3::card(ui, CardKind::Elevated, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                ui.horizontal(|ui| {
                    m3::text(ui, "Your files", m3::title_medium(), s.on_surface);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let all = ready == steps.len();
                        m3::chip(
                            ui,
                            Some(if all { icon::CHECK } else { icon::LIST }),
                            &format!("{} of {} ready", ready, steps.len()),
                            Some(if all { s.success_container } else { s.surface_container_highest }),
                            Some(if all { s.on_success_container } else { s.on_surface_variant }),
                            false,
                        );
                    });
                });
                for (i, (title, hint)) in steps.iter().enumerate() {
                    let value = values.get(i).cloned().unwrap_or_default();
                    let done = !value.is_empty();
                    if i > 0 {
                        m3::divider(ui);
                    }
                    ui.horizontal_top(|ui| {
                        // the step's number, or a check mark once it is chosen
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), egui::Sense::hover());
                        if done {
                            ui.painter().circle_filled(rect.center(), 16.0, s.primary);
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, icon::CHECK, m3::icon_font(16.0), s.on_primary);
                        } else {
                            ui.painter().circle(rect.center(), 15.5, Color32::TRANSPARENT, Stroke::new(1.5, s.outline));
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, (i + 1).to_string(), m3::title_small(), s.on_surface_variant);
                        }
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            m3::text(ui, title.as_str(), m3::title_small(), s.on_surface);
                            m3::text(ui, hint.as_str(), m3::body_small(), s.on_surface_variant);
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let can_view = done && self.conv.viewable(i);
                                // a Windows file window picks files or folders, not both: such a step has two buttons
                                let both = self.conv.takes_zip_too(i);
                                let gap = ui.spacing().item_spacing.x;
                                let buttons = if both { m3::button_width(ui, "Zip…") + gap + m3::button_width(ui, "Folder…") } else { m3::button_width(ui, "Choose…") };
                                let reserve = buttons + gap + if can_view { 40.0 + gap } else { 0.0 } + 2.0;
                                let w = (ui.available_width() - reserve).max(120.0);
                                let shown = if done { value.clone() } else { "Not chosen yet".to_string() };
                                let is_dir = Path::new(&value).is_dir();
                                egui::Frame::new()
                                    .stroke(Stroke::new(1.0, if done { s.outline } else { s.outline_variant }))
                                    .corner_radius(CornerRadius::same(m3::XS))
                                    .inner_margin(Margin::symmetric(12, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(w - 24.0);
                                        ui.horizontal(|ui| {
                                            m3::glyph(ui, if is_dir { icon::FOLDER } else { icon::FILE }, 16.0, if done { s.primary } else { s.on_surface_variant });
                                            ui.add(
                                                egui::Label::new(RichText::new(&shown).font(m3::body_medium()).color(if done { s.on_surface } else { m3::alpha(s.on_surface_variant, 0.7) }))
                                                    .truncate(),
                                            )
                                            .on_hover_text(if done { value.as_str() } else if both { "Press Zip… or Folder… to pick it" } else { "Press Choose… to pick it" });
                                        });
                                    });
                                if both && m3::button(ui, ButtonKind::Tonal, Some(icon::FILE), "Zip…", !busy).clicked() {
                                    chose_zip = Some(i);
                                }
                                if m3::button(ui, ButtonKind::Tonal, Some(icon::FOLDER_OPEN), if both { "Folder…" } else { "Choose…" }, !busy).clicked() {
                                    chose = Some(i);
                                }
                                if can_view && m3::icon_button(ui, IconButtonKind::Standard, icon::PICTURE, "See what is inside these saves", true).clicked() {
                                    view = Some(value.clone());
                                }
                            });
                        });
                    });
                }
            });
        }
        if let Some(i) = chose_zip {
            self.conv.choose_zip(i, &mut self.dialogs);
        } else if let Some(i) = chose {
            self.conv.choose(i, &mut self.dialogs);
        }
        if let Some(p) = view {
            self.show_saves(&p, ctx);
        }
        let busy = self.busy();
        match self.conv.saves_to_pick() {
            Some(p) => self.pick.ui(ui, p, !busy),
            None => self.pick = Pick::default(),
        }
        self.conv.leave_out(self.pick.leave_out());

        // convert
        let busy = self.busy();
        let code = if busy { xbox_code::waiting() } else { None };
        let in_use = if busy { xbox::waiting_for_cloud() } else { None };
        let label = match (busy, &code) {
            (true, Some(_)) => "Waiting for your sign-in…",
            (true, None) if in_use.is_some() => "Waiting for your Xbox saves…",
            (true, None) => "Converting…",
            _ => self.look.go_text,
        };
        if m3::button_sized(ui, ButtonKind::Hero, Some(if busy { icon::SYNC } else { icon::PLAY }), label, !busy, ui.available_width()).clicked() {
            self.start(ctx);
        }
        if let Some(w) = &code {
            self.code_card(ui, w);
        } else if let Some(n) = in_use {
            let card = ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                m3::linear_progress(ui, None, None);
                let text = format!("{}\n\nTry {} of 5. The app tries again by itself for about 2 minutes, so leave it open.", xbox::QUIT_THE_GAME, n);
                m3::banner(ui, m3::Tone::Warning, "Your Xbox cloud saves are still in use", &text);
            });
            if !self.in_use_seen {
                self.in_use_seen = true;
                ui.scroll_to_rect(card.response.rect, Some(Align::Max));
            }
        } else if busy {
            self.code_seen = false;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                m3::linear_progress(ui, None, None);
                m3::text(ui, "Converting and checking every save, please wait…", m3::body_small(), s.on_surface_variant);
            });
        }

        if in_use.is_none() {
            self.in_use_seen = false;
        }

        // result
        let mut open = false;
        let mut view_result = false;
        let mut result_rect: Option<egui::Rect> = None;
        if let Some(o) = &self.outcome {
            let ok = matches!(o, Outcome::Ok { .. });
            let (bg, fg, ic) = m3::tone_colors(&s, if ok { Tone::Success } else { Tone::Error });
            let card = egui::Frame::new().fill(bg).corner_radius(CornerRadius::same(m3::LG)).inner_margin(Margin::same(20)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    m3::glyph(ui, ic, 22.0, fg);
                    let title = match o {
                        Outcome::Ok { title, .. } => title.trim_start_matches('✓').trim().to_string(),
                        Outcome::Err(_) => "Couldn't convert".to_string(),
                    };
                    ui.label(RichText::new(title).font(m3::title_large()).color(fg));
                });
                match o {
                    Outcome::Ok { path, next, .. } => {
                        ui.add(egui::Label::new(RichText::new(path).font(m3::body_medium()).color(fg)).wrap().selectable(true));
                        for (t, strong, color) in next {
                            let font = if *strong { m3::title_small() } else { m3::body_medium() };
                            ui.add(egui::Label::new(RichText::new(t).font(font).color(color.unwrap_or(fg))).wrap());
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if m3::button(ui, ButtonKind::Filled, Some(icon::FOLDER_OPEN), "Open folder", true).clicked() {
                                open = true;
                            }
                            let can_view = self.out_path.as_ref().map(|p| p.exists()).unwrap_or(false);
                            if can_view && m3::button(ui, ButtonKind::Outlined, Some(icon::PICTURE), "View the result", true).on_hover_text("See what is inside the saves that were made").clicked() {
                                view_result = true;
                            }
                        });
                    }
                    Outcome::Err(e) => {
                        ui.add(egui::Label::new(RichText::new(e).font(m3::body_medium()).color(fg)).wrap().selectable(true));
                    }
                }
            });
            result_rect = Some(card.response.rect);
        }
        if open {
            self.open_folder();
        }
        if view_result {
            if let Some(p) = self.out_path.clone() {
                self.show_saves(&norm(&p), ctx);
            }
        }

        // details
        let (ic, toggle) = if self.show_log { (icon::CHEVRON_UP, "Hide details") } else { (icon::CHEVRON_DOWN, "Show details") };
        if m3::button(ui, ButtonKind::Text, Some(ic), toggle, true).clicked() {
            self.show_log = !self.show_log;
        }
        if self.show_log {
            egui::Frame::new().fill(s.surface_container_lowest).stroke(Stroke::new(1.0, s.outline_variant)).corner_radius(CornerRadius::same(m3::MD)).inner_margin(Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().id_salt("log").max_height(260.0).stick_to_bottom(true).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let text = if self.log.is_empty() { "Nothing yet: the log of the next conversion shows up here." } else { self.log.as_str() };
                    ui.add(egui::Label::new(RichText::new(text).monospace().size(12.5).color(s.on_surface_variant)).wrap());
                });
            });
            if !self.warmed {
                self.warmed = true;
                gta6save::report::warm_up();
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if m3::button(ui, ButtonKind::Tonal, Some(icon::FILE), "Copy report", true).clicked() {
                    let run = if self.last_run.is_empty() { self.run_text("") } else { self.last_run.clone() };
                    copy(ui, &gta6save::report::report(&run));
                    self.copied_at = Some(std::time::Instant::now());
                }
                if m3::button(ui, ButtonKind::Text, Some(icon::OPEN_EXTERNAL), "Report a problem", true).clicked() {
                    open_url(gta6save::report::ISSUE_URL);
                }
            });
            let copied = self.copied_at.map(|t| t.elapsed().as_secs() < 8).unwrap_or(false);
            let note = if copied {
                "Copied. Paste it into the \"Log / report\" box of your report on GitHub."
            } else {
                "The report has your app version, system and this log. Your user name, gamertag and sign-in details are hidden."
            };
            m3::text(ui, note, m3::body_small(), if copied { s.primary } else { s.on_surface_variant });
            ui.horizontal_wrapped(|ui| {
                m3::text(ui, "The log is also saved on your PC.", m3::body_small(), s.on_surface_variant);
                let file = gta6save::report::last_log_path();
                if file.exists() && m3::button(ui, ButtonKind::Text, Some(icon::FOLDER_OPEN), "Show the log file", true).clicked() {
                    reveal_in_explorer(&file);
                }
            });
            if copied {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        // tests: pictures of the details, below the result
        if self.scroll_to_result == 0 && self.outcome.is_some() && self.dialogs.test.as_ref().is_some_and(|t| t.scroll_end) {
            ui.scroll_to_cursor(Some(Align::Max));
        }
        // last, so the window's own scroll area takes it (not the log's, which is inside it)
        if let Some(rect) = result_rect.filter(|_| self.scroll_to_result > 0) {
            self.scroll_to_result -= 1;
            ui.scroll_to_rect(rect, Some(Align::Max));
            ui.ctx().request_repaint();
        }
    }
}

impl<C: Converter> eframe::App for Shell<C> {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(t) = self.dialogs.test.as_mut() {
            t.send_clicks(ctx, raw_input);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.dialogs.parent.is_none() {
            self.dialogs.parent = Parent::of(frame);
        }
        self.draw(ui);
    }
}

/// Opens the window (or, with arguments, runs headless; see each app's main).
pub fn run<C: Converter + 'static>(conv: C) -> eframe::Result {
    let look = conv.look();
    let title = look.window_title;
    let theme = m3::Theme::from_key(&Settings::load("settings-ui.json").get("theme"));
    eframe::run_native(
        title,
        options(title, look.icon),
        Box::new(move |cc| {
            setup(&cc.egui_ctx, theme);
            Ok(Box::new(Shell::new(conv)))
        }),
    )
}

/// The window couldn't open. On a Wayland desktop the app tries once more the X11 way (through XWayland), and
/// otherwise says why.
pub fn no_window(why: &str) -> ! {
    eprintln!("The window couldn't open: {}", why);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
        if set("DISPLAY") && (set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET")) {
            if let Ok(me) = std::env::current_exe() {
                eprintln!("Trying again with X11...");
                let e = std::process::Command::new(me).args(std::env::args_os().skip(1)).env_remove("WAYLAND_DISPLAY").env_remove("WAYLAND_SOCKET").exec();
                eprintln!("{}", e);
            }
        }
    }
    std::process::exit(1)
}

// ---------------------------------------------------------------------------------------------
// Setup: fonts and colors
// ---------------------------------------------------------------------------------------------
/// The fonts for Linux, which has no Segoe: Noto Sans, and Material Symbols for the icons.
fn linux_fonts(fonts: &mut FontDefinitions) {
    #[cfg(unix)]
    let files: [Vec<u8>; 3] = [
        include_bytes!("../../assets/linux/text.ttf").to_vec(),
        include_bytes!("../../assets/linux/text-bold.ttf").to_vec(),
        include_bytes!("../../assets/linux/icons.ttf").to_vec(),
    ];
    #[cfg(not(unix))]
    let files = ["text.ttf", "text-bold.ttf", "icons.ttf"].map(|f| {
        std::env::var_os("GTA6SAVE_LINUX_LOOK").and_then(|d| std::fs::read(PathBuf::from(d).join(f)).ok()).unwrap_or_default()
    });
    for (name, bytes) in ["noto", "noto-bold", "icons"].into_iter().zip(files) {
        if !bytes.is_empty() {
            fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
        }
    }
    let mut add = |family: FontFamily, names: &[&str]| {
        let fam = fonts.families.entry(family).or_default();
        for (i, n) in names.iter().enumerate() {
            fam.insert(i, n.to_string());
        }
    };
    add(FontFamily::Proportional, &["noto", "icons"]);
    add(FontFamily::Name("semibold".into()), &["noto-bold"]);
    add(FontFamily::Name("black".into()), &["noto-bold"]);
    add(FontFamily::Name("icons".into()), &["icons"]);
    fonts.families.entry(FontFamily::Monospace).or_default().push("noto".to_string());
}

/// Every font of the app (read from this PC, or the ones that come with the Linux app).
pub fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    if linux_look() {
        linux_fonts(&mut fonts);
    }
    let windir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    let mut add = |name: &str, files: &[&str], family: FontFamily, first: bool| -> bool {
        if linux_look() {
            return false;
        }
        for file in files {
            if let Ok(bytes) = std::fs::read(windir.join("Fonts").join(file)) {
                fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
                let fam = fonts.families.entry(family).or_default();
                if first {
                    fam.insert(0, name.to_string());
                } else {
                    fam.push(name.to_string());
                }
                return true;
            }
        }
        false
    };
    add("segoe", &["segoeui.ttf"], FontFamily::Proportional, true);
    add("segoe-semibold", &["seguisb.ttf"], FontFamily::Name("semibold".into()), false);
    add("segoe-bold", &["segoeuib.ttf", "ariblk.ttf"], FontFamily::Name("black".into()), false);
    add("segoe-symbol", &["seguisym.ttf"], FontFamily::Proportional, false);
    add("segoe-emoji", &["seguiemj.ttf"], FontFamily::Proportional, false);
    add("cascadia", &["CascadiaMono.ttf", "consola.ttf"], FontFamily::Monospace, true);
    add("segoe-symbol-mono", &["seguisym.ttf"], FontFamily::Monospace, false);
    // icons: Segoe Fluent Icons (Windows 11), else Segoe MDL2 Assets (Windows 10)
    add("icons", &["SegoeIcons.ttf", "segmdl2.ttf"], FontFamily::Name("icons".into()), false);
    {
        // the "semibold", "black" and "icons" families: the normal fonts as fallback (✓, ⚠, ➜ ...)
        let regular = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        for family in ["semibold", "black", "icons"] {
            let fam = fonts.families.entry(FontFamily::Name(family.into())).or_default();
            for f in &regular {
                if !fam.contains(f) {
                    fam.push(f.clone());
                }
            }
        }
    }
    fonts
}

pub fn setup(ctx: &egui::Context, theme: m3::Theme) {
    ctx.set_fonts(fonts());
    m3::set_scheme(ctx, theme);
    ctx.all_styles_mut(|st| {
        st.spacing.scroll = egui::style::ScrollStyle::floating();
        // what has no size of its own: the tips, and the log
        for (style, font) in st.text_styles.iter_mut() {
            font.size = match style {
                egui::TextStyle::Small => 14.0,
                egui::TextStyle::Monospace => 15.0,
                egui::TextStyle::Heading => 24.0,
                _ => 16.0,
            };
        }
        st.spacing.button_padding = Vec2::new(12.0, 6.0);
    });
}

/// Native window options shared by both apps.
pub fn options(title: &str, icon: &[u8]) -> eframe::NativeOptions {
    // tests that take the README screenshots use a tall window so everything fits in one picture
    let test = TestScript::from_env();
    let tall = test.as_ref().filter(|t| t.shots_dir.is_some()).map(|t| t.height.unwrap_or(1300.0));
    // GTA6SAVE_TEST_POS="x,y" puts a test window on another screen, without taking the focus
    let pos = test.as_ref().and_then(|_| {
        let p = std::env::var("GTA6SAVE_TEST_POS").ok()?;
        let (x, y) = p.split_once(',')?;
        Some([x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?])
    });
    let mut viewport = egui::ViewportBuilder::default();
    if let Some(p) = pos {
        viewport = viewport.with_position(p).with_active(false);
    }
    eframe::NativeOptions {
        viewport: viewport
            .with_title(title)
            .with_inner_size([test.as_ref().and_then(|t| t.width).unwrap_or(1040.0), tall.unwrap_or(800.0)])
            .with_min_inner_size([780.0, 560.0])
            .with_drag_and_drop(true)
            .with_icon(egui::IconData { rgba: icon.to_vec(), width: 64, height: 64 }),
        ..Default::default()
    }
}

/// Writes a screenshot as PNG (8-bit RGB).
pub fn save_png(path: &Path, img: &egui::ColorImage) -> std::io::Result<()> {
    use std::io::Write;
    let (w, h) = (img.size[0], img.size[1]);
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        for x in 0..w {
            let c = img.pixels[y * w + x];
            raw.extend_from_slice(&[c.r(), c.g(), c.b()]);
        }
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&raw)?;
    let idat = z.finish()?;
    let chunk = |out: &mut Vec<u8>, t: &[u8], d: &[u8]| {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        out.extend_from_slice(t);
        out.extend_from_slice(d);
        let mut crc = flate2::Crc::new();
        crc.update(t);
        crc.update(d);
        out.extend_from_slice(&crc.sum().to_be_bytes());
    };
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &idat);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png)
}

/// Headless mode for the command line: writes the log next to the output (a windowed .exe has no console).
pub fn headless(log_name: &str, dest: &str, job: Job) -> i32 {
    let mut lines: Vec<String> = Vec::new();
    let r = {
        let mut log = |s: &str| lines.push(s.to_string());
        job(&mut log)
    };
    let dest_dir = if dest.to_lowercase().ends_with(".zip") { dir_of(dest) } else { dest.to_string() };
    let (dir, code) = match r {
        // saves put straight into an emulator: the log goes next to its data folder (where its save-backups
        // are), never into the save folder itself
        Ok((out, _, _)) if out.is_dir() => (
            out.ancestors()
                .find(|a| a.file_name().map(|n| n.eq_ignore_ascii_case("7952987A")).unwrap_or(false))
                .and_then(|t| t.parent())
                .and_then(|d| d.parent())
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or(dest_dir.clone()),
            0,
        ),
        Ok((out, _, _)) => (out.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(), 0),
        Err(e) => {
            lines.push(format!("ERROR: {}", e));
            (dest_dir, if e.is_user() { 1 } else { 2 })
        }
    };
    let dir = if dir.is_empty() { ".".to_string() } else { dir };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(Path::new(&dir).join(log_name), lines.join("\n") + "\n");
    code
}
