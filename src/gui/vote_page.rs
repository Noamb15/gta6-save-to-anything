//! The "Vote" page: pick what comes next and send it. The sending is in gta6save::vote.

use crate::m3::{self, icon, ButtonKind, CardKind, Tone};
use crate::ui::Settings;
use eframe::egui::{self, CornerRadius, RichText, Sense, Stroke, StrokeKind, Vec2};
use gta6save::vote::{self, CHOICES};
use std::sync::mpsc;

#[derive(Default)]
pub struct VotePage {
    picked: Option<usize>,
    sending: Option<mpsc::Receiver<Result<(), String>>>,
    error: Option<String>,
}

const SETTING: &str = "vote25k";

impl VotePage {
    /// The page. True when a vote was just counted.
    pub fn ui(&mut self, ui: &mut egui::Ui, settings: &mut Settings) -> bool {
        let ctx = ui.ctx().clone();
        let s = m3::scheme(&ctx);
        let mut counted = false;
        if let Some(r) = self.sending.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.sending = None;
            match r {
                Ok(()) => {
                    settings.set(SETTING, self.picked.map(|i| CHOICES[i].id).unwrap_or_default());
                    counted = true;
                }
                Err(e) => self.error = Some(e),
            }
        }
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);
        m3::text(ui, "What should I add next?", m3::headline_small(), s.on_surface);
        m3::text(ui, "Pick one and press Send. You need the internet for this. Only your choice is sent, nothing about you or your saves.", m3::body_medium(), s.on_surface_variant);

        let voted = CHOICES.iter().position(|c| c.id == settings.get(SETTING));
        let busy = self.sending.is_some();
        for (i, c) in CHOICES.iter().enumerate() {
            let on = voted.or(self.picked) == Some(i);
            let card = m3::card(ui, if on { CardKind::Filled } else { CardKind::Outlined }, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    let color = if on { s.primary } else { s.on_surface_variant };
                    ui.painter().circle_stroke(r.center(), 9.0, Stroke::new(2.0, color));
                    if on {
                        ui.painter().circle_filled(r.center(), 5.0, color);
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        m3::text(ui, c.title, m3::title_medium(), s.on_surface);
                        ui.add(egui::Label::new(RichText::new(c.text).font(m3::body_medium()).color(s.on_surface_variant)).wrap());
                    });
                });
            });
            if voted.is_none() && !busy {
                let hit = ui.interact(card.response.rect, egui::Id::unique(("vote", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                if hit.has_focus() {
                    ui.painter().rect_stroke(card.response.rect, CornerRadius::same(m3::MD), Stroke::new(2.0, s.primary), StrokeKind::Outside);
                }
                if hit.clicked() {
                    self.picked = Some(i);
                    self.error = None;
                }
            }
        }

        if let Some(i) = voted {
            m3::banner(ui, Tone::Success, "Your vote is in. Thank you!", &format!("You picked {}.", CHOICES[i].title));
            return counted;
        }
        if let Some(e) = &self.error {
            m3::banner(ui, Tone::Error, "Not sent", e);
        }
        let ready = self.picked.is_some() && !busy;
        let pressed = m3::button(ui, ButtonKind::Filled, Some(icon::CHECK), if busy { "Sending…" } else { "Send my vote" }, ready).clicked();
        // Enter sends too, once something is picked
        if ready && (pressed || ctx.input(|i| i.key_pressed(egui::Key::Enter))) {
            self.error = None;
            let (tx, rx) = mpsc::channel();
            let (choice, ctx) = (&CHOICES[self.picked.unwrap_or(0)], ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(vote::send(choice).map_err(|e| e.to_string()));
                ctx.request_repaint();
            });
            self.sending = Some(rx);
        }
        counted
    }
}
