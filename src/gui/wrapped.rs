//! Story Wrapped: someone's whole story as one picture to share (how far it is, how it got there and the missions
//! on the way), and the window that shows it. Like the Save Card, nothing private is on it: no file names, folders
//! or accounts. What it knows comes from gta6save::story.

use crate::m3::{self, ButtonKind};
use crate::save_card::{self, PictureWindow, HOT, NIGHT, PINK, SOFT, SUN};
use crate::ui::Dialogs;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2};
use gta6save::inspect::SaveInfo;
use gta6save::story::{self, Story};
use gta6save::files;
use std::sync::mpsc;

/// How many missions are written down.
const NAMES: usize = 6;

pub fn draw(story: &Story) -> egui::ColorImage {
    save_card::render(|p, sunset, logo| {
        save_card::backdrop(p, sunset, 620.0, 0.35);
        let left = 64.0;
        p.text(egui::pos2(left, 50.0), Align2::LEFT_TOP, "MY GTA VI STORY, WRAPPED", m3::medium(26.0), PINK);

        // how far the story is
        // ("100%" a little smaller, or the words after it would run into the missions)
        let (size, top) = if story.last().percent < 100 { (150.0, 70.0) } else { (124.0, 90.0) };
        let g = p.layout_no_wrap(format!("{}%", story.last().percent), m3::bold(size), SUN);
        let (w, h) = (g.size().x, g.size().y);
        p.galley(egui::pos2(left - 6.0, top), g, SUN);
        let g = p.layout_no_wrap("of the story".into(), m3::medium(34.0), Color32::WHITE);
        save_card::sticker(p, egui::pos2(left + w + 14.0, top + h * 0.76 - g.size().y), g, 0.0, 2.5);

        curve(p, story, Rect::from_min_max(egui::pos2(left, 262.0), egui::pos2(568.0, 424.0)));

        // in numbers
        let many = |n: usize, one: &str| if n == 1 { one.to_string() } else { format!("{one}s") };
        let mut facts = vec![(story.saves.to_string(), many(story.saves, "save")), (story.days.to_string(), format!("{} with a save", many(story.days, "day")))];
        if let Some((moved, when)) = story.best_day() {
            facts.push((format!("+{moved}%"), format!("best day, {}", day(when))));
        }
        let mut x = left;
        for (number, what) in facts {
            let a = p.text(egui::pos2(x, 474.0), Align2::LEFT_TOP, number, m3::bold(44.0), Color32::WHITE);
            let b = p.text(egui::pos2(x, 526.0), Align2::LEFT_TOP, what, m3::regular(20.0), SOFT);
            x = a.right().max(b.right()) + 40.0;
        }
        save_card::footer(p, logo, left);

        road(p, story, Rect::from_min_max(egui::pos2(620.0, 48.0), egui::pos2(1152.0, 627.0)));
    })
}

/// "May 30": the year is on the missions beside it.
fn day(when: u64) -> String {
    let d = files::local_day(when);
    d.split_once(',').map_or(d.clone(), |(d, _)| d.to_string())
}

/// The percentage over time.
fn curve(p: &egui::Painter, story: &Story, area: Rect) {
    let (first, last) = (story.first(), story.last());
    let time = (last.when - first.when).max(1) as f32;
    let top = last.percent.max(1) as f32;
    let at = |s: &story::Stop| egui::pos2(area.left() + area.width() * ((s.when - first.when) as f32 / time), area.bottom() - area.height() * (s.percent as f32 / top));
    // it stays where it was until the next save, then moves on: straight lines between the saves
    let points: Vec<Pos2> = story.stops.iter().map(at).collect();
    let mut under = egui::Mesh::default();
    for q in &points {
        let n = under.vertices.len() as u32;
        under.colored_vertex(*q, m3::alpha(HOT, 0.55));
        under.colored_vertex(egui::pos2(q.x, area.bottom()), m3::alpha(HOT, 0.05));
        if n > 0 {
            under.add_triangle(n - 2, n - 1, n);
            under.add_triangle(n - 1, n + 1, n);
        }
    }
    p.add(egui::Shape::mesh(under));
    p.line_segment([area.left_bottom(), area.right_bottom()], Stroke::new(2.0, Color32::from_white_alpha(70)));
    let end = *points.last().unwrap_or(&area.min);
    p.add(egui::Shape::line(points, Stroke::new(5.0, HOT)));
    p.circle_filled(end, 11.0, NIGHT);
    p.circle_filled(end, 8.0, SUN);
    p.text(area.left_bottom() + Vec2::new(0.0, 8.0), Align2::LEFT_TOP, files::local_day(first.when), m3::regular(18.0), SOFT);
    if files::local_day(first.when) != files::local_day(last.when) {
        p.text(area.right_bottom() + Vec2::new(0.0, 8.0), Align2::RIGHT_TOP, files::local_day(last.when), m3::regular(18.0), SOFT);
    }
}

/// The missions on the way, the first at the top.
fn road(p: &egui::Painter, story: &Story, area: Rect) {
    p.rect_filled(area, 28.0, m3::alpha(NIGHT, 0.72));
    p.rect_stroke(area, 28.0, Stroke::new(2.0, m3::alpha(HOT, 0.55)), egui::StrokeKind::Inside);
    p.text(area.min + Vec2::new(32.0, 24.0), Align2::LEFT_TOP, "The road so far", m3::bold(30.0), Color32::WHITE);
    let stops = story.highlights(NAMES);
    let (x, top) = (area.left() + 44.0, area.top() + 104.0);
    let step = ((area.bottom() - 60.0 - top) / (stops.len() - 1) as f32).min(120.0);
    let y = |i: usize| top + step * i as f32;
    p.line_segment([egui::pos2(x, y(0)), egui::pos2(x, y(stops.len() - 1))], Stroke::new(4.0, m3::alpha(HOT, 0.7)));
    for (i, s) in stops.iter().enumerate() {
        let c = egui::pos2(x, y(i));
        let now = i + 1 == stops.len();
        p.circle_filled(c, 12.0, NIGHT);
        p.circle_filled(c, if now { 10.0 } else { 8.0 }, if now { SUN } else { HOT });
        let right = area.right() - 32.0;
        let percent = p.text(egui::pos2(right, c.y), Align2::RIGHT_CENTER, format!("{}%", s.percent), m3::bold(28.0), if now { SUN } else { Color32::WHITE });
        let from = x + 30.0;
        let name = if s.name.is_empty() { "Story save" } else { &s.name };
        let mut job = egui::text::LayoutJob::simple(name.to_string(), m3::medium(25.0), Color32::WHITE, percent.left() - 16.0 - from);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        let g = p.layout_job(job);
        p.galley(egui::pos2(from, c.y + 1.0 - g.size().y), g, Color32::WHITE);
        p.text(egui::pos2(from, c.y + 4.0), Align2::LEFT_TOP, files::local_day(s.when), m3::regular(18.0), SOFT);
    }
}

type Source = (String, Vec<SaveInfo>);

/// The window. With saves in more than one emulator, one of them can be picked.
pub struct Wrapped {
    rx: mpsc::Receiver<Vec<Source>>,
    sources: Option<Vec<Source>>,
    /// 0: all together
    chosen: usize,
    picture: Option<PictureWindow>,
}

impl Wrapped {
    /// The story in every emulator on this PC and in the Time Machine's copies.
    pub fn everywhere(ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(story::everywhere());
            ctx.request_repaint();
        });
        Wrapped { rx, sources: None, chosen: 0, picture: None }
    }

    /// The story in these saves.
    pub fn of(saves: Vec<SaveInfo>, ctx: &egui::Context) -> Self {
        let mut w = Wrapped { rx: mpsc::channel().1, sources: Some(vec![(String::new(), saves)]), chosen: 0, picture: None };
        w.make(ctx);
        w
    }

    fn make(&mut self, ctx: &egui::Context) {
        let sources = self.sources.as_deref().unwrap_or_default();
        let story = match self.chosen {
            0 => Story::of(sources.iter().flat_map(|s| &s.1)),
            i => sources.get(i - 1).and_then(|s| Story::of(&s.1)),
        };
        self.picture = story.map(|s| {
            let name = format!("GTA VI Story Wrapped {}%.png", s.last().percent);
            PictureWindow::new("Your Story Wrapped", "Your story so far, from your saves and Time Machine copies. Only what you see here is on it.", name, ctx, move || draw(&s))
        });
    }

    /// Whether the window stays open.
    pub fn show(&mut self, ctx: &egui::Context, dialogs: &mut Dialogs) -> bool {
        if self.sources.is_none() {
            match self.rx.try_recv() {
                Ok(s) => {
                    self.sources = Some(s);
                    self.make(ctx);
                }
                Err(mpsc::TryRecvError::Disconnected) => self.sources = Some(Vec::new()),
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let labels: Vec<String> = self.sources.iter().flatten().map(|s| s.0.clone()).collect();
        let (chosen, mut pick) = (self.chosen, None);
        let mut chips = |ui: &mut egui::Ui| {
            if labels.len() < 2 {
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for (i, l) in std::iter::once("All together").chain(labels.iter().map(String::as_str)).enumerate() {
                    if m3::filter_chip(ui, l, i == chosen).clicked() && i != chosen {
                        pick = Some(i);
                    }
                }
            });
        };
        let open = match &mut self.picture {
            Some(w) => w.show_with(ctx, dialogs, chips),
            None => {
                let s = m3::scheme(ctx);
                let mut open = true;
                let reading = self.sources.is_none();
                let modal = m3::window(ctx, "story-wrapped", 24, |ui| {
                    ui.set_width((ctx.content_rect().width() - 96.0).clamp(320.0, 560.0));
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);
                    m3::text(ui, "Your Story Wrapped", m3::headline_small(), s.on_surface);
                    chips(ui);
                    if reading {
                        m3::text(ui, "Reading your saves and copies…", m3::body_medium(), s.on_surface_variant);
                        m3::linear_progress(ui, None, None);
                    } else {
                        m3::text(ui, "There's no story to tell yet. It needs saves from at least two moments of the story: play on, save again, and come back.", m3::body_medium(), s.on_surface_variant);
                    }
                    if m3::button(ui, ButtonKind::Text, None, "Close", true).clicked() {
                        open = false;
                    }
                });
                open && !modal.should_close()
            }
        };
        if let Some(i) = pick {
            self.chosen = i;
            self.make(ctx);
        }
        open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gta6save::story::Stop;

    fn story(stops: &[(&str, u32, u64)], saves: usize, days: usize) -> Story {
        Story { stops: stops.iter().map(|&(n, percent, day)| Stop { name: n.into(), percent, when: 1_795_500_000 + day * 8_640 }).collect(), saves, days }
    }

    /// Every kind of story fits. With GTA6SAVE_CARDS=<folder> the pictures are kept.
    #[test]
    fn every_story_can_be_drawn() {
        let long = "A very long mission name that goes on and on until nobody can read it any more";
        let pictures = [
            ("wrapped-usual", story(&[("Building a Life", 4, 0), ("Leonida Nights", 9, 10), ("Vice Beach Run", 15, 12), ("Port Gellhorn Heist", 26, 45), ("Island Dreams", 31, 46), ("Swamp Lights", 44, 80), ("Ride or Die", 52, 118)], 24, 9)),
            ("wrapped-two", story(&[("First", 0, 0), ("Second", 1, 1)], 2, 1)),
            ("wrapped-long", story(&[(long, 1, 0), ("ようこそバイスシティへ", 40, 100), ("WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW", 60, 200), (long, 100, 3000)], 1234, 365)),
            ("wrapped-same-second", story(&[("", 0, 5), ("", 0, 5)], 1, 1)),
        ];
        let mut seen = Vec::new();
        for (file, s) in pictures {
            let img = draw(&s);
            assert_eq!(img.size, save_card::SIZE);
            assert!(!seen.contains(&img.pixels), "{file} looks like another one");
            if let Some(d) = std::env::var_os("GTA6SAVE_CARDS") {
                crate::ui::save_png(&std::path::Path::new(&d).join(format!("{file}.png")), &img).unwrap();
            }
            seen.push(img.pixels);
        }
    }
}
