//! "Which saves": all of them, or only the ones picked from a list (newest first).

use crate::m3::{self, CardKind};
use crate::viewer;
use eframe::egui::{self, Align, Layout, RichText};
use gta6save::inspect::{self, SaveInfo};
use gta6save::victory_to_ps5::slot_bit;
use std::sync::mpsc;

enum List {
    Reading(mpsc::Receiver<Result<Vec<SaveInfo>, String>>),
    Saves(Vec<SaveInfo>),
    Failed(String),
}

/// None in `list`: all of them.
#[derive(Default)]
pub struct Pick {
    path: String,
    list: Option<List>,
    picked: u32,
}

impl Pick {
    /// The slots that stay behind, for Options::leave_out.
    pub fn leave_out(&self) -> u32 {
        if self.list.is_some() { !self.picked } else { 0 }
    }

    /// Why the conversion can't start yet, or None.
    pub fn missing(&self) -> Option<&'static str> {
        match &self.list {
            Some(List::Reading(_)) => Some("Still reading your saves. Try again in a moment."),
            Some(_) if self.picked == 0 => Some("Pick at least one save under \"Which saves\", or choose \"All of them\"."),
            _ => None,
        }
    }

    fn read(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let (path, ctx) = (std::path::PathBuf::from(&self.path), ctx.clone());
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| inspect::inspect(&path, false)).unwrap_or_else(|_| Err(gta6save::Error::other("internal error")));
            let _ = tx.send(r.map(|i| i.saves).map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
        self.picked = 0;
        self.list = Some(List::Reading(rx));
    }

    /// `path`: the saves chosen in the steps. Other saves start with "All of them" again.
    pub fn ui(&mut self, ui: &mut egui::Ui, path: &str, enabled: bool) {
        if self.path != path {
            *self = Pick { path: path.to_string(), ..Default::default() };
        }
        if let Some(List::Reading(rx)) = &self.list {
            if let Ok(r) = rx.try_recv() {
                self.list = Some(match r {
                    Ok(mut saves) => {
                        saves.sort_by_key(|s| std::cmp::Reverse(s.timestamp));
                        saves.retain(|s| slot_bit(&s.slot) != 0);
                        self.picked = saves.first().map(|s| slot_bit(&s.slot)).unwrap_or(0);
                        List::Saves(saves)
                    }
                    Err(e) => List::Failed(e),
                });
            }
        }
        let s = m3::scheme(ui.ctx());
        m3::card(ui, CardKind::Elevated, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            m3::text(ui, "Which saves", m3::title_medium(), s.on_surface);
            m3::text(ui, "The saves you don't pick stay as they are, on both sides.", m3::body_small(), s.on_surface_variant);
            ui.add_space(8.0);
            match m3::segmented(ui, &["All of them", "Only the ones I pick"], self.list.is_some() as usize, enabled) {
                Some(0) => self.list = None,
                Some(_) if self.list.is_none() => self.read(ui.ctx()),
                _ => {}
            }
            match &self.list {
                None => {}
                Some(List::Reading(_)) => drop(m3::text(ui, "Reading your saves…", m3::body_medium(), s.on_surface_variant)),
                Some(List::Failed(e)) => drop(m3::text(ui, e.as_str(), m3::body_medium(), s.error)),
                Some(List::Saves(saves)) => {
                    ui.add_space(4.0);
                    for (i, x) in saves.iter().enumerate() {
                        let bit = slot_bit(&x.slot);
                        ui.horizontal(|ui| {
                            ui.set_min_height(36.0);
                            if m3::filter_chip(ui, &viewer::slot_label(x), self.picked & bit != 0).clicked() && enabled {
                                self.picked ^= bit;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(x.saved_at()).font(m3::body_small()).color(s.on_surface_variant));
                                let percent = x.percent.map(viewer::percent_text).unwrap_or_else(|| "–".into());
                                ui.label(RichText::new(percent).font(m3::title_small()).color(s.primary));
                                if i == 0 {
                                    m3::chip(ui, None, "Newest", Some(s.success_container), Some(s.on_success_container), false);
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    let title = if x.title.is_empty() { "Save without a name" } else { &x.title };
                                    ui.add(egui::Label::new(RichText::new(title).font(m3::body_large()).color(s.on_surface)).truncate());
                                });
                            });
                        });
                    }
                }
            }
        });
    }
}
