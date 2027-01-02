//! The "Time Machine" page: every copy of an emulator's saves on a timeline, the newest first, with a button to
//! put one save or a whole copy back. The work itself is in gta6save::time_machine.

use crate::folder::{Change, Chooser};
use crate::m3::{self, icon, ButtonKind, CardKind, IconButtonKind, Tone};
use crate::ui::{self, Settings};
use crate::viewer;
use crate::wrapped::Wrapped;
use eframe::egui::{self, Align, Layout, RichText, Stroke, Vec2};
use gta6save::inspect::SaveInfo;
use gta6save::time_machine::{self as time, Moment, Place, Why};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// How many saves of a copy are shown before "Show all".
const FEW: usize = 3;
/// The longest name a copy can have.
const NAME_MAX: usize = 60;

struct Timeline {
    now: Vec<SaveInfo>,
    moments: Vec<Moment>,
}

enum Msg {
    Places(Vec<Place>),
    Timeline(PathBuf, Timeline),
    /// what a job did: good news or an error, and what it says
    Said(bool, String, String),
}

/// What is asked before it is done.
enum Ask {
    /// the zip, the slots (None: all of them), and what is put back
    GoBack { zip: PathBuf, only: Option<Vec<String>>, what: String },
    Delete { zip: PathBuf, what: String },
}

pub struct TimePage {
    places: Option<Vec<Place>>,
    chosen: usize,
    timeline: Option<Timeline>,
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    working: bool,
    converting: bool,
    said: Option<(bool, String, String)>,
    ask: Option<Ask>,
    /// the names given to copies, by the zip's path
    names: Settings,
    /// names being typed
    typing: HashMap<PathBuf, String>,
    /// copies that show all their saves
    open: HashSet<PathBuf>,
    folder: Chooser,
    /// the open Story Wrapped window
    story: Option<Wrapped>,
}

impl Default for TimePage {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        TimePage {
            places: None,
            chosen: 0,
            timeline: None,
            tx,
            rx,
            working: false,
            converting: false,
            said: None,
            ask: None,
            names: Settings::load("time-machine.json"),
            typing: HashMap::new(),
            open: HashSet::new(),
            folder: Chooser::default(),
            story: None,
        }
    }
}

fn key(zip: &Path) -> String {
    zip.to_string_lossy().to_string()
}

fn count(n: usize) -> String {
    format!("{} save{}", n, if n == 1 { "" } else { "s" })
}

fn title_of(s: &SaveInfo) -> String {
    let t = s.clean_title();
    if t.is_empty() { viewer::slot_label(s) } else { t }
}

fn why_text(w: &Why) -> Option<String> {
    match w {
        Why::Asked => Some("Saved by you".into()),
        Why::BeforeImport(from) => Some(format!("Before saves from {} came in", from)),
        Why::BeforeGoingBack => Some("Before going back".into()),
        Why::BeforeSync => Some("Before Auto Sync".into()),
        Why::Unknown => None,
    }
}

impl TimePage {
    /// Looks everything up again: called when the page is opened.
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if self.working {
            return;
        }
        self.folder.look();
        self.run(ctx, |tx| {
            let _ = tx.send(Msg::Places(time::places()));
        });
    }

    /// Runs `job` in the background; what it sends is picked up by `poll`.
    fn run(&mut self, ctx: &egui::Context, job: impl FnOnce(&mpsc::Sender<Msg>) + Send + 'static) {
        self.working = true;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&tx))).is_err() {
                let _ = tx.send(Msg::Said(false, "Something went wrong".into(), "Internal error.".into()));
            }
            ctx.request_repaint();
        });
    }

    fn busy(&self) -> bool {
        self.working || self.converting
    }

    fn place(&self) -> Option<Place> {
        self.places.as_ref()?.get(self.chosen).cloned()
    }

    fn read_timeline(&mut self, ctx: &egui::Context) {
        let Some(place) = self.place() else {
            self.timeline = None;
            return;
        };
        self.run(ctx, move |tx| {
            let t = Timeline { now: time::now(&place), moments: time::moments(&place) };
            let _ = tx.send(Msg::Timeline(place.folder, t));
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            self.working = false;
            match m {
                Msg::Places(found) => {
                    // the same emulator stays chosen; the first time it is the one used last
                    let last = self.place().map(|p| key(&p.folder)).unwrap_or_else(|| self.names.get("last place"));
                    self.chosen = found.iter().position(|p| key(&p.folder) == last).unwrap_or(0);
                    self.places = Some(found);
                    self.read_timeline(ctx);
                }
                Msg::Timeline(folder, t) => {
                    if self.place().is_some_and(|p| p.folder == folder) {
                        self.timeline = Some(t);
                    }
                }
                Msg::Said(good, title, text) => {
                    self.said = Some((good, title, text));
                    self.read_timeline(ctx);
                }
            }
        }
    }

    /// The name shown for a copy: the one it was given, or its date.
    fn name_of(&self, m: &Moment) -> String {
        let n = self.names.get(&key(&m.zip));
        if n.is_empty() { m.when.clone() } else { n }
    }

    /// The page. `converting`: a conversion is running, so nothing may be changed here meanwhile.
    pub fn ui(&mut self, ui: &mut egui::Ui, converting: bool, dialogs: &mut ui::Dialogs) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        self.converting = converting;
        let s = m3::scheme(&ctx);
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);

        m3::text(ui, "Save Time Machine", m3::headline_small(), s.on_surface);
        m3::text(
            ui,
            "Keep copies of your saves and go back to any of them. The app also makes a copy by itself before it puts saves into an emulator.",
            m3::body_medium(),
            s.on_surface_variant,
        );

        match self.folder.window(&ctx, dialogs) {
            Some(Change::Added(p)) => {
                // its saves are shown next
                self.names.set("last place", &key(&p.folder));
                (self.places, self.timeline, self.said) = (None, None, None);
                self.refresh(&ctx);
            }
            Some(Change::Removed) => {
                self.timeline = None;
                self.refresh(&ctx);
            }
            None => {}
        }
        let Some(places) = self.places.clone() else {
            m3::linear_progress(ui, None, None);
            return;
        };
        if places.is_empty() {
            m3::banner(ui, Tone::Info, "No emulator saves on this PC yet", "Start the game in your emulator and save once. Then come back here.");
            self.folder.note(ui);
            self.folder.button(ui, !self.busy());
            return;
        }

        // which emulator, and "Save a copy now"
        let mut pick = None;
        let mut keep = false;
        m3::card(ui, CardKind::Outlined, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            m3::text(ui, "Your emulator", m3::title_medium(), s.on_surface);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for (i, p) in places.iter().enumerate() {
                    if m3::filter_chip(ui, &p.label(), i == self.chosen).on_hover_text(ui::norm(&p.folder)).clicked() && i != self.chosen && !self.busy() {
                        pick = Some(i);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                keep = m3::button(ui, ButtonKind::Filled, Some(icon::SAVE), "Save a copy now", !self.busy()).clicked();
                if m3::button(ui, ButtonKind::Tonal, Some(icon::STAR), "Story Wrapped", !self.busy()).on_hover_text("Your story so far as one picture to share, made from your saves and copies").clicked() {
                    self.open_story(&ctx);
                }
                let copies = places.get(self.chosen).map(|p| p.copies_folder()).filter(|d| d.is_dir());
                if m3::button(ui, ButtonKind::Text, Some(icon::FOLDER_OPEN), "Open the copies folder", copies.is_some()).clicked() {
                    if let Some(d) = copies {
                        ui::reveal_in_explorer(&d);
                    }
                }
                self.folder.button(ui, !self.busy());
            });
            self.folder.note(ui);
        });
        if let Some(i) = pick {
            self.chosen = i;
            self.said = None;
            self.timeline = None;
            let folder = key(&places[i].folder);
            self.names.set("last place", &folder);
            self.read_timeline(&ctx);
        }
        if let (true, Some(place)) = (keep, self.place()) {
            self.said = None;
            self.run(&ctx, move |tx| {
                let _ = tx.send(match time::keep(&place) {
                    Ok(_) => Msg::Said(true, "Copy saved".into(), "It's at the top of the timeline. You can give it a name.".into()),
                    Err(e) => Msg::Said(false, "Couldn't make a copy".into(), e.to_string()),
                });
            });
        }

        if self.working {
            m3::linear_progress(ui, None, None);
        }
        if let Some((good, title, text)) = &self.said {
            m3::banner(ui, if *good { Tone::Success } else { Tone::Error }, title, text);
        }

        // taken out while it is drawn, so names can be typed
        if let Some(t) = self.timeline.take() {
            self.timeline_ui(ui, &t);
            self.timeline.get_or_insert(t);
        }
        self.question(&ctx);
        if self.story.as_mut().is_some_and(|w| !w.show(&ctx, dialogs)) {
            self.story = None;
        }
    }

    /// Opens Story Wrapped with everything on this PC.
    pub fn open_story(&mut self, ctx: &egui::Context) {
        self.story = Some(Wrapped::everywhere(ctx));
    }

    fn timeline_ui(&mut self, ui: &mut egui::Ui, t: &Timeline) {
        let s = m3::scheme(ui.ctx());
        let now_key = PathBuf::from("now");
        entry(ui, true, |ui| {
            ui.horizontal(|ui| {
                m3::text(ui, "Now", m3::title_medium(), s.on_surface);
                m3::chip(ui, Some(icon::GAME), &format!("{} in the emulator", count(t.now.len())), Some(s.secondary_container), Some(s.on_secondary_container), false);
            });
            self.saves_ui(ui, &now_key, &t.now, None);
        });
        for m in &t.moments {
            entry(ui, false, |ui| self.moment_ui(ui, m));
        }
        if t.moments.is_empty() {
            m3::text(ui, "No copies yet. Press \"Save a copy now\" before a big mission, and you can always come back to it.", m3::body_medium(), s.on_surface_variant);
        }
    }

    fn moment_ui(&mut self, ui: &mut egui::Ui, m: &Moment) {
        let s = m3::scheme(ui.ctx());
        ui.horizontal(|ui| {
            // the name: click it to change it
            let saved = self.names.get(&key(&m.zip));
            let text = self.typing.entry(m.zip.clone()).or_insert_with(|| saved.clone());
            let buttons = m3::button_width(ui, "Put all back") + 40.0 + 3.0 * ui.spacing().item_spacing.x;
            let edit = ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text(RichText::new("Give this copy a name").font(m3::title_medium()).color(s.on_surface_variant))
                    .char_limit(NAME_MAX)
                    .frame(egui::Frame::NONE)
                    .font(m3::title_medium())
                    .text_color(s.on_surface)
                    .desired_width((ui.available_width() - buttons).max(120.0)),
            );
            if edit.lost_focus() && text.trim() != saved {
                let name = text.trim().to_string();
                *text = name.clone();
                self.names.set(&key(&m.zip), &name);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if m3::icon_button(ui, IconButtonKind::Standard, icon::CLOSE, "Delete this copy", !self.busy()).clicked() {
                    self.ask = Some(Ask::Delete { zip: m.zip.clone(), what: self.name_of(m) });
                }
                if m3::button(ui, ButtonKind::Tonal, Some(icon::CLOCK), "Put all back", !self.busy()).clicked() {
                    self.ask = Some(Ask::GoBack { zip: m.zip.clone(), only: None, what: format!("all {} of \"{}\"", count(m.saves.len()), self.name_of(m)) });
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            m3::chip(ui, Some(icon::CALENDAR), &m.when, None, None, false);
            if let Some(w) = why_text(&m.why) {
                m3::chip(ui, None, &w, None, None, false);
            }
            m3::chip(ui, None, &format!("{}, {}", count(m.saves.len()), viewer::human_size(m.size as usize)), None, None, false);
        });
        self.saves_ui(ui, &m.zip, &m.saves, Some(m));
    }

    /// The saves of one entry, a line each; `from`: the copy they can be put back from.
    fn saves_ui(&mut self, ui: &mut egui::Ui, id: &Path, saves: &[SaveInfo], from: Option<&Moment>) {
        let s = m3::scheme(ui.ctx());
        let all = self.open.contains(id) || saves.len() <= FEW + 1;
        ui.spacing_mut().item_spacing.y = 4.0;
        for save in saves.iter().take(if all { saves.len() } else { FEW }) {
            ui.horizontal(|ui| {
                ui.set_min_height(36.0);
                let percent = save.percent.map(viewer::percent_text).unwrap_or_else(|| "–".into());
                ui.add_sized([48.0, 20.0], egui::Label::new(RichText::new(percent).font(m3::title_small()).color(s.primary)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(m) = from {
                        if m3::button(ui, ButtonKind::Text, None, "Put back", !self.busy()).on_hover_text("Put only this save back").clicked() {
                            self.ask = Some(Ask::GoBack {
                                zip: m.zip.clone(),
                                only: Some(vec![save.slot.clone()]),
                                what: format!("\"{}\" ({})", title_of(save), viewer::slot_label(save)),
                            });
                        }
                    }
                    ui.label(RichText::new(format!("{}  ·  {}", viewer::slot_label(save), save.saved_at())).font(m3::body_small()).color(s.on_surface_variant));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(title_of(save)).font(m3::body_large()).color(s.on_surface)).truncate());
                    });
                });
            });
        }
        if saves.len() > FEW + 1 {
            let (ic, label) = if all { (icon::CHEVRON_UP, "Show fewer".to_string()) } else { (icon::CHEVRON_DOWN, format!("Show all {}", count(saves.len()))) };
            if m3::button(ui, ButtonKind::Text, Some(ic), &label, true).clicked() && !self.open.remove(id) {
                self.open.insert(id.to_path_buf());
            }
        }
    }

    /// The question before going back or deleting.
    fn question(&mut self, ctx: &egui::Context) {
        let Some(ask) = &self.ask else { return };
        let s = m3::scheme(ctx);
        let (title, text, yes) = match ask {
            Ask::GoBack { what, .. } => (
                "Go back in time?",
                format!(
                    "This puts back {what}.\n\nYour saves from now are copied first, so you can undo it from this page. Saves in other slots stay as they are.\n\nClose the game and the emulator first."
                ),
                "Go back",
            ),
            Ask::Delete { what, .. } => ("Delete this copy?", format!("\"{what}\" will be gone for good. The saves in your emulator stay as they are."), "Delete"),
        };
        let mut answer = None;
        let modal = m3::window(ctx, "time-question", 24, |ui| {
                ui.set_width(460.0);
                ui.spacing_mut().item_spacing.y = 14.0;
                m3::text(ui, title, m3::headline_small(), s.on_surface);
                ui.add(egui::Label::new(RichText::new(text).font(m3::body_medium()).color(s.on_surface_variant)).wrap());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if m3::button(ui, ButtonKind::Filled, None, yes, true).clicked() {
                        answer = Some(true);
                    }
                    if m3::button(ui, ButtonKind::Text, None, "Cancel", true).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if modal.should_close() {
            answer = answer.or(Some(false));
        }
        let Some(yes) = answer else { return };
        let Some(ask) = self.ask.take() else { return };
        let (true, Some(place)) = (yes, self.place()) else { return };
        self.said = None;
        match ask {
            Ask::GoBack { zip, only, .. } => self.run(ctx, move |tx| {
                let mut log = String::new();
                let r = time::go_back(&place, &zip, only.as_deref(), &mut |l: &str| {
                    log.push_str(l);
                    log.push('\n');
                });
                let _ = tx.send(match r {
                    Ok(b) => {
                        let mut text = "Start the game and pick the save in its Load menu. \"Continue\" may open a newer one.".to_string();
                        if !b.skipped.is_empty() {
                            text.push_str(&format!("\nDamaged in this copy, so not used: {}", b.skipped.join(", ")));
                        }
                        Msg::Said(true, format!("{} put back", count(b.slots.len())), text)
                    }
                    Err(e) => Msg::Said(false, "Couldn't go back".into(), e.to_string()),
                });
            }),
            Ask::Delete { zip, .. } => {
                self.names.remove(&key(&zip));
                self.typing.remove(&zip);
                self.run(ctx, move |tx| {
                    let _ = tx.send(match time::delete(&place, &zip) {
                        Ok(()) => Msg::Said(true, "Copy deleted".into(), String::new()),
                        Err(e) => Msg::Said(false, "Couldn't delete it".into(), e.to_string()),
                    });
                });
            }
        }
    }
}

/// One entry of the timeline: a dot on the line at the left, and a card.
fn entry(ui: &mut egui::Ui, now: bool, add: impl FnOnce(&mut egui::Ui)) {
    let s = m3::scheme(ui.ctx());
    let r = ui.horizontal_top(|ui| {
        ui.add_space(28.0);
        ui.vertical(|ui| {
            m3::card(ui, if now { CardKind::Filled } else { CardKind::Elevated }, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                add(ui);
            });
        });
    });
    let (rect, p) = (r.response.rect, ui.painter());
    let dot = egui::pos2(rect.left() + 10.0, rect.top() + 34.0);
    let top = if now { dot.y } else { rect.top() - 12.0 };
    p.line_segment([egui::pos2(dot.x, top), egui::pos2(dot.x, rect.bottom())], Stroke::new(2.0, s.outline_variant));
    p.circle(dot, 7.0, if now { s.primary } else { s.surface }, Stroke::new(2.0, s.primary));
}
