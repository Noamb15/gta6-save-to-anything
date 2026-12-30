//! The "Auto Sync" page: turn it on, choose the emulators, and choose between two different saves when it asks.
//! The work itself is in gta6save::auto_sync, on its own thread, so it goes on while another page is open.

use crate::console_cards::Cards;
use crate::folder::{Change, Chooser};
use crate::m3::{self, icon, ButtonKind, CardKind, Tone};
use crate::{ui, viewer};
use eframe::egui::{self, Align, Layout, RichText, Vec2};
use gta6save::auto_sync::{self, slot_name, AutoSync, Choice, Clash, Command, Offer, OnClose, Phase, View};
use gta6save::consoles::State;
use gta6save::files;
use std::collections::HashMap;

pub struct SyncPage {
    sync: AutoSync,
    /// the choice marked for each slot
    marked: HashMap<String, String>,
    /// how often the question window asked for this page
    brought: u32,
    consoles: Cards,
    jump: Jump,
    hold: Hold,
    folder: Chooser,
}

/// After something in the consoles' card was pressed, the card stays where it is on the screen: the questions above
/// it come, go and change.
#[derive(Default)]
struct Hold {
    /// the card's top: where it stays, and where it was drawn last
    at: Option<(f32, f32)>,
    until: f64,
}

impl Hold {
    /// Long enough for a console to connect and its saves to be read, in seconds.
    const FOR: f64 = 30.0;

    /// Called at the end of the page, with where the card is.
    fn show(&mut self, ui: &egui::Ui, card: egui::Rect) {
        let top = card.top();
        let (now, scrolls, pressed, clicked) = ui.input(|i| (i.time, i.smooth_scroll_delta().y != 0.0, i.pointer.any_pressed(), i.pointer.any_click().then(|| i.pointer.interact_pos()).flatten()));
        if clicked.is_some_and(|p| card.contains(p) && ui.clip_rect().contains(p)) {
            (self.at, self.until) = (Some((top, top)), now + Self::FOR);
        } else if scrolls || pressed || now > self.until {
            self.at = None; // the person moves the page
        }
        let Some((stays, last)) = &mut self.at else { return };
        if (top - *last).abs() > 0.5 && (top - *stays).abs() > 0.5 {
            ui.scroll_with_delta_animation(Vec2::new(0.0, *stays - top), egui::style::ScrollAnimation::none());
            ui.ctx().request_repaint();
        }
        *last = top;
    }
}

/// Where the button in the top bar goes: down to the consoles, and once they are in sight back up to the emulators.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Consoles,
    Emulators,
}

/// That button, and the fading frame around the part it went to.
#[derive(Default)]
struct Jump {
    way: Option<Way>,
    pressed: Option<Way>,
    /// where it went, and when
    shown: Option<(Way, f64)>,
}

/// The way from what is in sight, all in heights on the screen; None: both parts are in sight as they are.
fn way(sight: egui::Rangef, emulators: egui::Rangef, consoles: egui::Rangef) -> Option<Way> {
    let there = consoles.max <= sight.max || consoles.min < sight.center();
    match (there, emulators.min >= sight.min) {
        (false, _) => Some(Way::Consoles),
        (true, false) => Some(Way::Emulators),
        (true, true) => None,
    }
}

impl Jump {
    /// How long the frame is seen, in seconds.
    const SHOWN: f64 = 1.8;

    /// Called at the end of the page, with where the two parts are.
    fn show(&mut self, ui: &egui::Ui, emulators: egui::Rect, consoles: egui::Rect) {
        let now = ui.input(|i| i.time);
        let next = way(ui.clip_rect().y_range(), emulators.y_range(), consoles.y_range());
        if std::mem::replace(&mut self.way, next) != next {
            ui.ctx().request_repaint();
        }
        let place = |w| if w == Way::Emulators { emulators.expand2(Vec2::new(8.0, 5.0)) } else { consoles };
        if let Some(w) = self.pressed.take() {
            self.shown = Some((w, now));
            ui.scroll_to_rect(place(w).expand(6.0), Some(Align::Min));
        }
        let Some((w, at)) = self.shown else { return };
        let left = 1.0 - (now - at) / Self::SHOWN;
        if left > 0.0 {
            let color = m3::alpha(m3::scheme(ui.ctx()).primary, left.min(0.5) as f32 * 2.0);
            ui.painter().rect_stroke(place(w), 12.0, egui::Stroke::new(2.0, color), egui::StrokeKind::Outside);
            ui.ctx().request_repaint();
        } else {
            self.shown = None;
        }
    }
}

impl SyncPage {
    pub fn new(ctx: &egui::Context) -> Self {
        let ctx = ctx.clone();
        SyncPage { sync: AutoSync::start(move || ctx.request_repaint()), marked: HashMap::new(), brought: 0, consoles: Cards::default(), jump: Jump::default(), hold: Hold::default(), folder: Chooser::default() }
    }

    /// Looks for emulators again: called when the page is opened.
    pub fn look(&mut self) {
        self.folder.look();
        self.sync.send(Command::Look);
    }

    /// Called for every frame: whether this page is on screen, in a window in use. True when the question window
    /// asked for this page.
    pub fn frame(&mut self, on_screen: bool) -> bool {
        self.sync.on_page(on_screen);
        let n = self.sync.view().bring;
        std::mem::replace(&mut self.brought, n) != n
    }

    /// Closes the window, and nothing goes on without it.
    pub fn close_completely(&self, ctx: &egui::Context) {
        self.sync.close_completely();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// What the button in the top bar is for now; None: no button.
    pub fn way(&self) -> Option<Way> {
        self.jump.way
    }

    pub fn go(&mut self, way: Way) {
        self.jump.pressed = Some(way);
        self.hold.at = None;
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, dialogs: &mut ui::Dialogs) {
        let s = m3::scheme(ui.ctx());
        let v = self.sync.view();
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);
        let ready = v.places.is_some();
        ui.horizontal(|ui| {
            m3::text(ui, "Auto Sync", m3::headline_small(), s.on_surface);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(i) = m3::segmented(ui, &["Off", "On"], v.on as usize, ready) {
                    self.sync.send(Command::On(i == 1));
                }
                m3::text(ui, "Sync my saves", m3::title_medium(), s.on_surface);
            });
        });
        m3::text(
            ui,
            "Play in one place, save and close the game, and the others get the new save. It works between your PC emulators, a jailbroken PS5 and an Xbox. A PS5 without a jailbreak can give its saves too (experimental).",
            m3::body_medium(),
            s.on_surface_variant,
        );
        let Some(places) = v.places.clone() else {
            m3::linear_progress(ui, None, None);
            return;
        };

        let mut emulators_at = egui::Rect::NOTHING;
        m3::card(ui, CardKind::Outlined, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            let emulators = ui.scope(|ui| {
                m3::text(ui, "Which emulators", m3::title_small(), s.on_surface);
                if let Some(i) = m3::segmented(ui, &["All of them", "Only the ones I pick"], !v.all as usize, true) {
                    self.sync.send(Command::All(i == 0));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    for p in &places {
                        if v.all {
                            m3::chip(ui, Some(icon::GAME), &p.label, None, None, false).on_hover_text(ui::norm(&p.folder));
                        } else if m3::filter_chip(ui, &p.label, p.synced).on_hover_text(ui::norm(&p.folder)).clicked() {
                            self.sync.send(Command::Pick(p.key.clone(), !p.synced));
                        }
                    }
                });
                if places.is_empty() {
                    m3::text(ui, "No emulator saves on this PC yet. Start the game in your emulators and save once in each.", m3::body_medium(), s.on_surface_variant);
                } else if v.all {
                    m3::text(ui, "An emulator shows up here once it has a save. New ones join by themselves.", m3::body_small(), s.on_surface_variant);
                } else {
                    m3::text(ui, "Also pick the one you play in. Only the emulators you pick are read and changed.", m3::body_small(), s.on_surface_variant);
                }
                self.folder.note(ui);
                self.folder.button(ui, true);
            });
            emulators_at = emulators.response.rect;
            m3::divider(ui);
            m3::text(ui, "When I stop playing", m3::title_small(), s.on_surface);
            const CHOICES: [OnClose; 3] = [OnClose::Off, OnClose::Ask, OnClose::ByItself];
            let at = CHOICES.iter().position(|c| *c == v.on_close).unwrap_or(0);
            if let Some(i) = m3::segmented(ui, &["Off", "Ask me", "Sync by itself"], at, v.on) {
                self.sync.send(Command::OnClose(CHOICES[i]));
            }
            let what = match v.on_close {
                _ if !v.on => "Turn on Sync my saves first.",
                OnClose::Off => "Your saves are only synced while this app is open. Nothing keeps running after you close it.",
                OnClose::Ask => "When you close the game with a new save, a small window asks if you want to sync it. It also works after you close this app, until you restart the PC.",
                OnClose::ByItself => "When you close the game, its new save goes to the others without asking. It also works after you close this app, until you restart the PC.",
            };
            m3::text(ui, what, m3::body_small(), s.on_surface_variant);
            if v.on && v.on_close != OnClose::Off {
                m3::text(ui, "Don't want it to keep running after you use it? Closing the window with X isn't enough: press Close app completely. Your settings stay.", m3::body_small(), s.on_surface_variant);
                if m3::button(ui, ButtonKind::Outlined, Some(icon::CLOSE), "Close app completely", true).clicked() {
                    self.close_completely(ui.ctx());
                }
            }
        });

        // a question comes first
        let mut consoles_at = egui::Rect::NOTHING;
        let asks = matches!(v.phase, Phase::Asking | Phase::Offering);
        if !asks {
            consoles_at = self.consoles.ui(ui, &self.sync, &v);
        }
        self.state(ui, &v);
        if v.phase == Phase::Asking {
            self.clashes(ui, &v.clashes);
        }
        if !v.offers.is_empty() {
            self.offers(ui, &v.offers);
        }
        if asks {
            consoles_at = self.consoles.ui(ui, &self.sync, &v);
        }
        if !v.done.is_empty() {
            m3::card(ui, CardKind::Elevated, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                m3::text(ui, "Synced since you opened the app", m3::title_medium(), s.on_surface);
                for (when, what) in &v.done {
                    m3::text(ui, format!("{when}   {what}"), m3::body_medium(), s.on_surface_variant);
                }
            });
        }
        m3::text(
            ui,
            "Before every change it makes a copy, so you can go back on the Time Machine page (for a console: the zips in Documents, GTA6 Save to Anything). Going back is synced too, so turn Auto Sync off first if you want it in one place only. It never deletes a save.",
            m3::body_small(),
            s.on_surface_variant,
        );
        if let Some(c) = self.folder.window(ui.ctx(), dialogs) {
            self.sync.send(Command::Look);
            if let (Change::Added(p), false) = (c, v.all) {
                self.sync.send(Command::Pick(auto_sync::key(&p), true));
            }
        }
        self.hold.show(ui, consoles_at);
        self.jump.show(ui, emulators_at, consoles_at);
    }

    /// What it is doing now.
    fn state(&self, ui: &mut egui::Ui, v: &View) {
        let problems = v.problems.join("\n");
        let consoles: Vec<&State> = [&v.ps5, &v.xbox].into_iter().filter(|c| c.on).map(|c| &c.state).collect();
        let sending = consoles.contains(&&State::Sending);
        let close = if v.on_close != OnClose::Off { "You can close this app and play." } else { "Keep this app open while you play, or open it after." };
        match &v.phase {
            Phase::Off => m3::banner(ui, Tone::Info, "Auto Sync is off", "Nothing is copied until you turn it on."),
            Phase::NeedTwo => m3::banner(ui, Tone::Info, "It needs two places with saves", "Pick two emulators, or one emulator and a console. If one is missing, start the game in it and save once."),
            Phase::NeedConsole => m3::banner(ui, Tone::Info, "Waiting for your console", "What it is doing, or needs from you, is said above."),
            Phase::Waiting(exe) => m3::banner(ui, Tone::Info, "Waiting for you to finish playing", &format!("{exe} is running. Your new saves are looked at when it's closed.")),
            Phase::Looking => m3::banner(ui, Tone::Info, "Checking your saves…", "This takes a few seconds."),
            Phase::InSync => match consoles.iter().all(|c| **c == State::Ready) {
                _ if sending => m3::banner(ui, Tone::Info, "The emulators on this PC are done", "Your console gets the new save now."),
                false => m3::banner(ui, Tone::Success, "The emulators on this PC have the same saves", &format!("Your console catches up when it can be reached. {close}")),
                // the normal PS5 only gives, so nothing is promised about it
                true if consoles.is_empty() => m3::banner(ui, Tone::Success, "All your emulators have the same saves", close),
                true => m3::banner(ui, Tone::Success, "Everything has the same saves", close),
            },
            Phase::Asking | Phase::Offering | Phase::Later => {}
            Phase::Problem => {
                m3::banner(ui, Tone::Error, "Not everything was synced", &problems);
                if m3::button(ui, ButtonKind::Tonal, Some(icon::REFRESH), "Try again", true).clicked() {
                    self.sync.send(Command::Now);
                }
            }
            Phase::OtherWindow => m3::banner(ui, Tone::Warning, "Another window of this app is doing it", "Use Auto Sync there, or close that window."),
        }
        if matches!(v.phase, Phase::Asking | Phase::Offering) && !problems.is_empty() {
            m3::banner(ui, Tone::Error, "Not everything was synced", &problems);
        }
    }

    /// New saves the others don't have yet.
    fn offers(&self, ui: &mut egui::Ui, offers: &[Offer]) {
        let s = m3::scheme(ui.ctx());
        let later = offers.iter().all(|o| o.later);
        if later {
            m3::banner(ui, Tone::Info, "You said not now", "I'll ask again when there is a newer save. You can still sync these.");
        } else {
            m3::banner(ui, Tone::Info, "New saves. Put them into the others too?", "A copy of what is there now is made first.");
        }
        m3::card(ui, CardKind::Outlined, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (i, o) in offers.iter().enumerate() {
                if i > 0 {
                    m3::divider(ui);
                }
                ui.horizontal(|ui| {
                    let percent = o.about.percent.map(viewer::percent_text).unwrap_or_else(|| "–".into());
                    let title = if o.about.title.is_empty() { "Save without a name" } else { &o.about.title };
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(files::local_time(o.about.timestamp)).font(m3::body_small()).color(s.on_surface_variant));
                        ui.label(RichText::new(percent).font(m3::title_small()).color(s.primary));
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(title).font(m3::body_large()).color(s.on_surface)).truncate());
                        });
                    });
                });
                m3::text(ui, format!("{}: from {} to {}", slot_name(&o.slot, &o.about.title), o.from, o.to.join(", ")), m3::body_small(), s.on_surface_variant);
            }
        });
        let all = || offers.iter().map(|o| (o.slot.clone(), o.hash.clone())).collect::<Vec<_>>();
        ui.horizontal(|ui| {
            if m3::button(ui, ButtonKind::Filled, Some(icon::SYNC), "Sync", true).clicked() {
                self.sync.send(Command::Sync(all()));
            }
            if !later && m3::button(ui, ButtonKind::Text, None, "Not now", true).clicked() {
                self.sync.send(Command::Later(all()));
            }
        });
    }

    /// Different saves in the same slot: the person chooses.
    fn clashes(&mut self, ui: &mut egui::Ui, clashes: &[Clash]) {
        let s = m3::scheme(ui.ctx());
        m3::banner(
            ui,
            Tone::Warning,
            if clashes.len() == 1 { "Which save do you want to keep?" } else { "Which saves do you want to keep?" },
            "There are different saves in the same slot. Nothing is replaced there until you choose.",
        );
        // a mark for a save that is gone counts as no mark
        let mark = |c: &Clash, marked: &HashMap<String, String>| marked.get(&c.slot).filter(|h| c.choices.iter().any(|x| &x.hash == *h)).cloned();
        m3::card(ui, CardKind::Outlined, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            // one press for all slots: the newest ones, or one emulator's
            m3::text(ui, "Choose for all", m3::title_small(), s.on_surface);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                if m3::button(ui, ButtonKind::Tonal, Some(icon::CLOCK), "The newest ones", true).clicked() {
                    for c in clashes {
                        if let Some(x) = c.choices.iter().max_by_key(|x| x.about.timestamp) {
                            self.marked.insert(c.slot.clone(), x.hash.clone());
                        }
                    }
                }
                let mut names: Vec<&str> = clashes.iter().flat_map(|c| &c.choices).flat_map(|x| x.who.split(", ")).collect();
                names.sort();
                names.dedup();
                for who in names {
                    if m3::button(ui, ButtonKind::Outlined, None, &format!("From {who}"), true).clicked() {
                        for c in clashes {
                            if let Some(x) = c.choices.iter().find(|x| x.who.split(", ").any(|w| w == who)) {
                                self.marked.insert(c.slot.clone(), x.hash.clone());
                            }
                        }
                    }
                }
            });
            for c in clashes {
                m3::divider(ui);
                m3::text(ui, slot_name(&c.slot, c.choices.iter().map(|x| x.about.title.as_str()).find(|t| t.starts_with('(')).unwrap_or("")), m3::title_small(), s.on_surface);
                let marked = mark(c, &self.marked);
                for x in &c.choices {
                    if choice(ui, x, marked.as_ref() == Some(&x.hash)) {
                        self.marked.insert(c.slot.clone(), x.hash.clone());
                    }
                }
            }
        });
        let picks: Vec<(String, String)> = clashes.iter().filter_map(|c| Some((c.slot.clone(), mark(c, &self.marked)?))).collect();
        let label = if picks.len() == clashes.len() { "Keep these".to_string() } else { format!("Keep these ({} of {} chosen)", picks.len(), clashes.len()) };
        if m3::button(ui, ButtonKind::Filled, Some(icon::CHECK), &label, !picks.is_empty()).clicked() {
            self.marked.clear();
            self.sync.send(Command::Choose(picks));
        }
    }
}

/// One save to choose, a line. True when it was pressed.
fn choice(ui: &mut egui::Ui, x: &Choice, on: bool) -> bool {
    let s = m3::scheme(ui.ctx());
    let mut pressed = false;
    ui.horizontal(|ui| {
        ui.set_min_height(36.0);
        pressed = m3::filter_chip(ui, &x.who, on).clicked();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(files::local_time(x.about.timestamp)).font(m3::body_small()).color(s.on_surface_variant));
            let percent = x.about.percent.map(viewer::percent_text).unwrap_or_else(|| "–".into());
            ui.label(RichText::new(percent).font(m3::title_small()).color(s.primary));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let title = if x.about.title.is_empty() { "Save without a name" } else { &x.about.title };
                ui.add(egui::Label::new(RichText::new(title).font(m3::body_large()).color(s.on_surface)).truncate());
            });
        });
    });
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_goes_to_the_part_that_is_not_in_sight() {
        let r = egui::Rangef::new;
        let sight = r(65.0, 752.0);
        // at the top; with a long list of questions between; in the middle of that list
        assert!(way(sight, r(170.0, 320.0), r(470.0, 990.0)) == Some(Way::Consoles));
        assert!(way(sight, r(170.0, 320.0), r(2400.0, 2900.0)) == Some(Way::Consoles));
        assert!(way(sight, r(-900.0, -750.0), r(1200.0, 1700.0)) == Some(Way::Consoles));
        // down at the consoles; at the very end of the page, below them
        assert!(way(sight, r(-140.0, 10.0), r(70.0, 590.0)) == Some(Way::Emulators));
        assert!(way(sight, r(-900.0, -750.0), r(-60.0, 480.0)) == Some(Way::Emulators));
        // a high window with everything in it
        assert!(way(r(65.0, 1300.0), r(170.0, 320.0), r(470.0, 990.0)).is_none());
    }
}
