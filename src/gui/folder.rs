//! The "Choose a folder" window of the Auto Sync and Time Machine pages: for an emulator that the app didn't find by
//! itself. What was chosen is kept by gta6save::time_machine.

use crate::m3::{self, icon, ButtonKind, Tone};
use crate::ui::{self, Dialogs};
use eframe::egui::{self, Align, Layout, RichText};
use gta6save::time_machine::{self as time, Chosen, Place};
use gta6save::victory::Emu;

#[derive(Default)]
pub struct Chooser {
    open: bool,
    /// in the dropdown; 0: none yet
    emulator: usize,
    chosen: Vec<Chosen>,
    /// the emulators whose chosen folder isn't there
    gone: Vec<&'static str>,
    problem: Option<String>,
}

/// What the person did.
pub enum Change {
    Added(Place),
    Removed,
}

/// The emulators in the dropdown. KytyPS5's saves can't be synced yet, and PengVIn runs on Linux only.
fn emulators() -> Vec<Emu> {
    Emu::ALL.into_iter().filter(|e| time::can_choose(*e) && (cfg!(unix) || *e != Emu::PengVin)).collect()
}

impl Chooser {
    /// Looks again whether the chosen folders are there: called when the page is opened.
    pub fn look(&mut self) {
        self.chosen = time::chosen();
        self.gone = self.chosen.iter().filter(|c| !c.is_there()).map(|c| c.emu.display()).collect();
    }

    /// A chosen folder that isn't there any more, said on the page.
    pub fn note(&self, ui: &mut egui::Ui) {
        if !self.gone.is_empty() {
            let text = format!("The folder you chose isn't there now: {}. Press Choose a folder to choose it again.", self.gone.join(", "));
            m3::text(ui, text, m3::body_small(), m3::scheme(ui.ctx()).error);
        }
    }

    /// The button that opens the window.
    pub fn button(&mut self, ui: &mut egui::Ui, enabled: bool) {
        if m3::button(ui, ButtonKind::Outlined, Some(icon::FOLDER_OPEN), "Choose a folder", enabled).on_hover_text("For an emulator that isn't shown here").clicked() {
            *self = Chooser { open: true, ..Default::default() };
            self.look();
        }
    }

    /// The window, when it is open.
    pub fn window(&mut self, ctx: &egui::Context, dialogs: &mut Dialogs) -> Option<Change> {
        if !self.open {
            return None;
        }
        let s = m3::scheme(ctx);
        let emus = emulators();
        let (mut pick, mut forget, mut close) = (false, None, false);
        let modal = m3::window(ctx, "choose-folder", 24, |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing.y = 14.0;
            m3::text(ui, "Is your emulator missing?", m3::headline_small(), s.on_surface);
            let how = "Pick the emulator, then choose the folder it is in. It needs at least one save, so save once in the game first.";
            ui.add(egui::Label::new(RichText::new(how).font(m3::body_medium()).color(s.on_surface_variant)).wrap());
            let names: Vec<&str> = std::iter::once("Pick your emulator").chain(emus.iter().map(|e| e.display())).collect();
            let before = self.emulator;
            ui::dropdown(ui, "choose-folder-emulator", "Emulator", &mut self.emulator, &names, 320.0, true);
            if self.emulator != before {
                self.problem = None;
            }
            if let Some(p) = &self.problem {
                m3::banner(ui, Tone::Error, "That didn't work", p);
            }
            if !self.chosen.is_empty() {
                m3::divider(ui);
                m3::text(ui, "Folders you chose", m3::title_small(), s.on_surface);
                for c in &self.chosen {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let tip = "The app looks for this emulator by itself again. No save is deleted.";
                            if m3::button(ui, ButtonKind::Text, None, "Remove", true).on_hover_text(tip).clicked() {
                                forget = Some(c.emu);
                            }
                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                m3::text(ui, c.emu.display(), m3::body_large(), s.on_surface);
                                let (path, color) = if c.is_there() { (ui::norm(c.data()), s.on_surface_variant) } else { (format!("Not there now: {}", ui::norm(c.data())), s.error) };
                                ui.add(egui::Label::new(RichText::new(path).font(m3::body_small()).color(color)).truncate());
                            });
                        });
                    });
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                pick = m3::button(ui, ButtonKind::Filled, Some(icon::FOLDER_OPEN), "Choose folder", self.emulator > 0).clicked();
                close = m3::button(ui, ButtonKind::Text, None, if self.chosen.is_empty() { "Cancel" } else { "Done" }, true).clicked();
            });
        });
        if close || modal.should_close() {
            self.open = false;
            return None;
        }
        if let Some(e) = forget {
            return self.said(time::forget(e).map(|()| Change::Removed));
        }
        let emu = *emus.get(self.emulator.checked_sub(1)?).filter(|_| pick)?;
        let folder = dialogs.folder(&format!("Choose the folder {} is in", emu.display()), "")?;
        self.said(time::choose(emu, folder.as_ref()).map(Change::Added))
    }

    fn said(&mut self, r: gta6save::Result<Change>) -> Option<Change> {
        self.look();
        self.problem = r.as_ref().err().map(|e| e.to_string());
        if r.is_ok() {
            self.emulator = 0;
        }
        r.ok()
    }
}
