//! The 25,000 downloads party: confetti over the window, and the window that says thank you (shown once).

use crate::m3::{self, icon, ButtonKind};
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Shape, Stroke, Vec2};
use std::time::Instant;

const PIECES: u32 = 170;
/// Seconds until the last piece is gone.
const LENGTH: f32 = 7.5;
/// The little confetti out of a pressed button: how many pieces, and for how many seconds.
const POP_PIECES: u32 = 18;
const POP_LENGTH: f32 = 0.9;
const COLORS: [u32; 6] = [0xFFD35C, 0xFF2D9B, 0xFF9CC9, 0xFF8A3D, 0xB04CE0, 0x5BE3D0];

/// A number from 0 to 1 that is always the same for the same piece and use.
fn chance(piece: u32, what: u32) -> f32 {
    let mut h = piece.wrapping_mul(0x9E37_79B1) ^ what.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

#[derive(Default)]
pub struct Confetti {
    since: Option<Instant>,
    /// pressed buttons: when, and where
    pops: Vec<(Instant, Rect)>,
}

fn color(piece: u32) -> Color32 {
    let v = COLORS[piece as usize % COLORS.len()];
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// One piece: `half` its size, turned by `turn`.
fn piece(p: &egui::Painter, c: Pos2, half: Vec2, turn: f32, color: Color32) {
    let (sin, cos) = turn.sin_cos();
    let corner = |x: f32, y: f32| {
        let (x, y) = (x * half.x, y * half.y);
        c + Vec2::new(x * cos - y * sin, x * sin + y * cos)
    };
    p.add(Shape::convex_polygon(vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], color, Stroke::NONE));
}

impl Confetti {
    pub fn throw(&mut self) {
        self.since = Some(Instant::now());
    }

    /// Draws the confetti over everything while it falls. Clicks go through it.
    pub fn draw(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.pops.extend(m3::take_pops(ctx).into_iter().map(|r| (now, r)));
        self.pops.retain(|(at, _)| at.elapsed().as_secs_f32() < POP_LENGTH);
        if !self.pops.is_empty() {
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("confetti")));
            for (at, r) in &self.pops {
                let t = at.elapsed().as_secs_f32();
                for i in 0..POP_PIECES {
                    // up and outwards from the button's top, then down again; smaller and smaller at the end
                    let side = chance(i, 21) * 2.0 - 1.0;
                    let from = egui::pos2(r.center().x + side * r.width() * 0.4, r.center().y - r.height() * 0.3);
                    let v = Vec2::new(side * 90.0 + (chance(i, 22) - 0.5) * 80.0, -(130.0 + 130.0 * chance(i, 23)));
                    let c = from + v * t + Vec2::new(0.0, 280.0 * t * t);
                    let size = ((POP_LENGTH - t) / 0.35).min(1.0);
                    let half = Vec2::new(2.5 + 1.5 * chance(i, 24), (3.0 + 2.5 * chance(i, 25)) * (t * 12.0 + 6.3 * chance(i, 26)).cos()) * size;
                    piece(&p, c, half, t * 7.0 + 6.3 * chance(i, 27), color(i));
                }
            }
            ctx.request_repaint();
        }
        self.rain(ctx);
    }

    fn rain(&mut self, ctx: &egui::Context) {
        let Some(since) = self.since else { return };
        let t = since.elapsed().as_secs_f32();
        if t > LENGTH {
            self.since = None;
            return;
        }
        let area = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("confetti")));
        for i in 0..PIECES {
            let t = t - chance(i, 1) * 2.2;
            if t < 0.0 {
                continue;
            }
            let y = area.top() - 20.0 + (190.0 + 210.0 * chance(i, 2)) * t;
            if y > area.bottom() + 20.0 {
                continue;
            }
            let sway = (t * (1.5 + 2.0 * chance(i, 3)) + 6.3 * chance(i, 4)).sin() * (14.0 + 26.0 * chance(i, 5));
            let c = egui::pos2(area.left() + area.width() * chance(i, 6) + sway, y);
            // it turns, and flips over (the height goes through zero)
            let turn = t * (2.0 + 5.0 * chance(i, 7)) + 6.3 * chance(i, 8);
            let flip = (t * (4.0 + 6.0 * chance(i, 9))).cos();
            let half = Vec2::new(4.0 + 3.0 * chance(i, 10), (6.0 + 4.0 * chance(i, 11)) * flip);
            piece(&p, c, half, turn, color(i));
        }
        ctx.request_repaint();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    TimeMachine,
    Vote,
    Gold,
    Close,
}

/// The "25,000 downloads" window. What was pressed, if anything.
pub fn window(ctx: &egui::Context) -> Option<Pressed> {
    let s = m3::scheme(ctx);
    let mut pressed = None;
    let modal = egui::Modal::new(egui::Id::unique("party"))
        .backdrop_color(s.scrim)
        .frame(egui::Frame::new().fill(s.surface_container_high).corner_radius(CornerRadius::same(m3::XL)).inner_margin(Margin::same(28)))
        .show(ctx, |ui| {
            ui.set_width(400.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.vertical_centered(|ui| {
                let gold = if s.dark { Color32::from_rgb(0xFF, 0xD3, 0x5C) } else { Color32::from_rgb(0x8A, 0x5A, 0x00) };
                ui.label(RichText::new("25,000").font(m3::bold(64.0)).color(gold));
                m3::text(ui, "downloads. Thank you!", m3::headline_small(), s.on_surface);
                let text = "I made this app in my free time, and you made it big. To celebrate, there's something new: the Save Time Machine. Keep copies of your saves and go back to any of them.";
                ui.add(egui::Label::new(RichText::new(text).font(m3::body_large()).color(s.on_surface_variant)).wrap());
                m3::text(ui, "Noamb15", m3::title_medium(), s.on_surface);
                ui.add_space(8.0);
                if m3::button_sized(ui, ButtonKind::Filled, Some(icon::CLOCK), "Show me the Time Machine", true, 320.0).clicked() {
                    pressed = Some(Pressed::TimeMachine);
                }
                if gta6save::vote::is_open() && m3::button_sized(ui, ButtonKind::Tonal, Some(icon::CHECK), "Vote for what comes next", true, 320.0).clicked() {
                    pressed = Some(Pressed::Vote);
                }
                if m3::button_sized(ui, ButtonKind::Tonal, Some(icon::STAR), "Try the gold 25K theme", true, 320.0).clicked() {
                    pressed = Some(Pressed::Gold);
                }
                if m3::button_sized(ui, ButtonKind::Text, None, "Close", true, 320.0).clicked() {
                    pressed = Some(Pressed::Close);
                }
            });
        });
    if modal.should_close() {
        pressed = pressed.or(Some(Pressed::Close));
    }
    pressed
}
