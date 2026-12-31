//! The Save Card: a picture of someone's progress to share (the save's name, story percentage and date), and the
//! window that shows it. Nothing private is on it: no file names, folders or accounts.
//!
//! The picture is drawn with the app's own drawing code (egui), but on its own canvas of a fixed size, so it is the
//! same on every screen and on Linux. `paint` turns egui's triangles into pixels.

use crate::m3::{self, icon, ButtonKind};
use crate::ui::{self, Dialogs};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, TextureId, Vec2};
use gta6save::{files, inspect, inspect::SaveInfo, story::without_percent};
use std::collections::HashMap;
use std::sync::{mpsc, Arc};

/// 16:9: X, Discord and Reddit show all of it.
pub const SIZE: [usize; 2] = [1200, 675];

pub const NIGHT: Color32 = Color32::from_rgb(0x16, 0x05, 0x26);
pub const HOT: Color32 = Color32::from_rgb(0xFF, 0x2D, 0x9B);
pub const PINK: Color32 = Color32::from_rgb(0xFF, 0x9C, 0xC9);
pub const SUN: Color32 = Color32::from_rgb(0xFF, 0xD3, 0x5C);
pub const SOFT: Color32 = Color32::from_rgb(0xE6, 0xD3, 0xF0);

/// What is written on a card.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub name: String,
    pub percent: Option<u32>,
    pub date: Option<String>,
}

impl Words {
    pub fn of(save: &SaveInfo) -> Words {
        Words {
            name: without_percent(&save.clean_title()),
            percent: save.percent.map(inspect::menu_percent),
            date: (save.timestamp != 0).then(|| files::local_day(save.timestamp)).filter(|d| !d.is_empty()),
        }
    }

    /// "GTA VI Save Card - Afternoon Delight 37%.png"
    pub fn file_name(&self) -> String {
        let name: String = self.name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).take(60).collect();
        let name = name.trim().trim_end_matches('.');
        let percent = self.percent.map(|p| format!(" {p}%")).unwrap_or_default();
        if name.is_empty() { format!("GTA VI Save Card{percent}.png") } else { format!("GTA VI Save Card - {name}{percent}.png") }
    }
}

/// Draws the card.
pub fn draw(words: &Words) -> egui::ColorImage {
    render(|p, sunset, logo| card(p, words, sunset, logo))
}

/// Turns what `add` draws (it gets the sunset and the app's logo) into a picture.
pub fn render(add: impl Fn(&egui::Painter, &egui::TextureHandle, &egui::TextureHandle)) -> egui::ColorImage {
    let size = Vec2::new(SIZE[0] as f32, SIZE[1] as f32);
    let ctx = egui::Context::default();
    ctx.set_fonts(ui::fonts());
    ctx.add_font_provider(Arc::new(egui_system_font_provider::SystemFontProvider::new()));
    let sunset = ctx.load_texture("sunset", picture(include_bytes!("../../assets/sunset-bg.png")), egui::TextureOptions::LINEAR);
    let logo = ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([64, 64], include_bytes!("../../assets/anything.rgba")), egui::TextureOptions::LINEAR);
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| {
        let p = ui.ctx().layer_painter(egui::LayerId::background());
        add(&p, &sunset, &logo);
    });
    let mut textures: HashMap<TextureId, egui::ColorImage> = HashMap::new();
    for (id, deltas) in out.textures_delta.set.drain() {
        for d in deltas {
            let egui::ImageData::Color(img) = d.image;
            match d.pos {
                None => {
                    textures.insert(id, (*img).clone());
                }
                Some([x, y]) => {
                    let Some(t) = textures.get_mut(&id) else { continue };
                    for row in 0..img.size[1] {
                        let (to, from) = ((y + row) * t.size[0] + x, row * img.size[0]);
                        t.pixels[to..to + img.size[0]].copy_from_slice(&img.pixels[from..from + img.size[0]]);
                    }
                }
            }
        }
    }
    out.textures_delta.clear();
    paint(&ctx.tessellate(std::mem::take(&mut out.shapes), 1.0), &textures)
}

fn picture(png: &[u8]) -> egui::ColorImage {
    let img = image::load_from_memory(png).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

/// The sunset, darker towards the left where the words are: from `right` on it is `end` dark.
pub fn backdrop(p: &egui::Painter, sunset: &egui::TextureHandle, right: f32, end: f32) {
    let all = Rect::from_min_size(Pos2::ZERO, Vec2::new(SIZE[0] as f32, SIZE[1] as f32));
    // the part of the sunset with its sun on the right (1200 x 675 of its 1400 x 1300 pixels, so it stays sharp)
    let part = Rect::from_min_size(egui::pos2(200.0, 465.0), all.size());
    let s = sunset.size_vec2();
    p.image(sunset.id(), all, Rect::from_min_max((part.min.to_vec2() / s).to_pos2(), (part.max.to_vec2() / s).to_pos2()), Color32::WHITE);
    // darker towards the left, where the words are
    let shade = |x0: f32, x1: f32, a0: f32, a1: f32| {
        let mut m = egui::Mesh::default();
        for (x, a) in [(x0, a0), (x1, a1)] {
            m.colored_vertex(egui::pos2(x, 0.0), m3::alpha(NIGHT, a));
            m.colored_vertex(egui::pos2(x, all.bottom()), m3::alpha(NIGHT, a));
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 3, 2);
        p.add(egui::Shape::mesh(m));
    };
    shade(0.0, 340.0, 0.94, 0.86);
    shade(340.0, right, 0.86, end);
    shade(right, all.right(), end, end);
}

/// Who made it, at the bottom left.
pub fn footer(p: &egui::Painter, logo: &egui::TextureHandle, left: f32) {
    let foot = Rect::from_min_size(egui::pos2(left, 592.0), Vec2::splat(52.0));
    p.image(logo.id(), foot, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
    line(p, foot.right_top() + Vec2::new(16.0, -3.0), "GTA 6 Save to Anything", m3::medium(24.0), Color32::WHITE);
    line(p, foot.right_top() + Vec2::new(16.0, 27.0), "github.com/Noamb15/gta6-save-to-anything", m3::regular(19.0), SOFT);
}

/// Everything on the card.
fn card(p: &egui::Painter, words: &Words, sunset: &egui::TextureHandle, logo: &egui::TextureHandle) {
    backdrop(p, sunset, 700.0, 0.0);
    let left = 64.0;
    p.text(egui::pos2(left, 58.0), Align2::LEFT_TOP, "MY GTA VI STORY", m3::medium(26.0), PINK);

    // the name: on one line if it can be big there, else as big as it fits on two
    let name = if words.name.is_empty() { "Story save" } else { &words.name };
    let galley = |size: f32, rows: usize| {
        let mut job = egui::text::LayoutJob::simple(name.to_string(), m3::bold(size), Color32::WHITE, 700.0);
        job.wrap.max_rows = rows;
        job.wrap.overflow_character = Some('…');
        p.layout_job(job)
    };
    let sizes = [(76.0, 1), (70.0, 1), (64.0, 1), (76.0, 2), (68.0, 2), (60.0, 2), (52.0, 2)];
    let g = sizes.iter().map(|&(size, rows)| galley(size, rows)).find(|g| !g.elided).unwrap_or_else(|| galley(46.0, 2));
    let y = 100.0;
    let height = g.size().y;
    sticker(p, egui::pos2(left, y), g, 7.0, 3.5);

    // the percentage, and how far along that is
    let mut y = y + height.max(120.0) + 6.0;
    if let Some(percent) = words.percent {
        let g = p.layout_no_wrap(format!("{percent}%"), m3::bold(150.0), SUN);
        let (w, h) = (g.size().x, g.size().y);
        p.galley(egui::pos2(left - 6.0, y - 14.0), g, SUN);
        let g = p.layout_no_wrap("of the story".into(), m3::medium(34.0), Color32::WHITE);
        sticker(p, egui::pos2(left + w + 14.0, y - 14.0 + h * 0.76 - g.size().y), g, 0.0, 2.5);
        y += h - 26.0;
        let bar = Rect::from_min_size(egui::pos2(left, y), Vec2::new(560.0, 16.0));
        p.rect_filled(bar, 8.0, Color32::from_white_alpha(46));
        let done = bar.width() * (percent as f32 / 100.0).clamp(0.0, 1.0);
        if done > 0.0 {
            p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(done.max(16.0), 16.0)), 8.0, HOT);
        }
        y += 34.0;
    }
    if let Some(date) = &words.date {
        line(p, egui::pos2(left, y), &format!("Saved on {date}"), m3::regular(28.0), SOFT);
    }

    footer(p, logo, left);
}

pub fn line(p: &egui::Painter, at: Pos2, text: &str, font: FontId, color: Color32) {
    p.text(at, Align2::LEFT_TOP, text, font, color);
}

/// Text like the app's logo: a pink edge around a dark one (0: without it).
pub fn sticker(p: &egui::Painter, at: Pos2, g: Arc<egui::Galley>, pink: f32, dark: f32) {
    for (r, color) in [(pink, HOT), (dark, Color32::from_rgb(0x2A, 0x06, 0x40))] {
        for i in 0..if r > 0.0 { 32 } else { 0 } {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            p.add(egui::epaint::TextShape::new(at + r * Vec2::angled(a), g.clone(), color).with_override_text_color(color));
        }
    }
    p.galley(at, g, Color32::WHITE);
}

/// Turns egui's triangles into pixels, the way the graphics card does it for the window.
fn paint(shapes: &[egui::ClippedPrimitive], textures: &HashMap<TextureId, egui::ColorImage>) -> egui::ColorImage {
    let [w, h] = SIZE;
    let mut to = vec![[0.0f32; 3]; w * h];
    for shape in shapes {
        let egui::epaint::Primitive::Mesh(m) = &shape.primitive else { continue };
        let Some(t) = textures.get(&m.texture_id) else { continue };
        let clip = shape.clip_rect.intersect(Rect::from_min_size(Pos2::ZERO, Vec2::new(w as f32, h as f32)));
        for tri in m.indices.chunks_exact(3) {
            triangle(&mut to, w, clip, [0, 1, 2].map(|i| &m.vertices[tri[i] as usize]), t);
        }
    }
    let byte = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u8;
    egui::ColorImage::new(SIZE, to.iter().map(|c| Color32::from_rgb(byte(c[0]), byte(c[1]), byte(c[2]))).collect())
}

/// One triangle, drawn over what is there. Whole numbers (1/256 pixel) decide which pixels are in it, so two
/// triangles next to each other never miss a pixel or draw one twice.
fn triangle(to: &mut [[f32; 3]], width: usize, clip: Rect, mut v: [&egui::epaint::Vertex; 3], t: &egui::ColorImage) {
    if clip.is_negative() || v.iter().any(|v| !v.pos.is_finite()) {
        return;
    }
    let mut q = v.map(|v| [(v.pos.x * 256.0).round() as i64, (v.pos.y * 256.0).round() as i64]);
    let side = |a: [i64; 2], b: [i64; 2], c: [i64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut area = side(q[0], q[1], q[2]);
    if area == 0 {
        return;
    }
    if area < 0 {
        v.swap(1, 2);
        q.swap(1, 2);
        area = -area;
    }
    let range = |k: usize, lo: f32, hi: f32| {
        let (a, b) = (q.iter().map(|p| p[k]).min().unwrap_or(0) as f32 / 256.0, q.iter().map(|p| p[k]).max().unwrap_or(0) as f32 / 256.0);
        (a.max(lo).floor() as i64)..(b.min(hi).ceil() as i64)
    };
    // a pixel exactly on an edge belongs to the triangle on one side of it only
    let edge = |a: [i64; 2], b: [i64; 2]| if (a[1] == b[1] && b[0] > a[0]) || b[1] < a[1] { 0 } else { 1 };
    let least = [edge(q[1], q[2]), edge(q[2], q[0]), edge(q[0], q[1])];
    let color = v.map(|v| v.color.to_array().map(f32::from));
    for y in range(1, clip.top(), clip.bottom()) {
        for x in range(0, clip.left(), clip.right()) {
            let c = [x * 256 + 128, y * 256 + 128];
            let part = [side(q[1], q[2], c), side(q[2], q[0], c), side(q[0], q[1], c)];
            if (0..3).any(|i| part[i] < least[i]) {
                continue;
            }
            let k = part.map(|p| p as f32 / area as f32);
            let mix = |f: [f32; 3]| f[0] * k[0] + f[1] * k[1] + f[2] * k[2];
            let tex = texel(t, mix(v.map(|v| v.uv.x)), mix(v.map(|v| v.uv.y)));
            let from: [f32; 4] = std::array::from_fn(|i| mix(color.map(|c| c[i])) * tex[i] / 255.0);
            let under = &mut to[y as usize * width + x as usize];
            for i in 0..3 {
                under[i] = from[i] + under[i] * (1.0 - from[3] / 255.0);
            }
        }
    }
}

/// The color of a texture at (u, v), between its four nearest pixels.
fn texel(t: &egui::ColorImage, u: f32, v: f32) -> [f32; 4] {
    let at = |f: f32, n: usize| {
        let f = (f * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        (f as usize, (f as usize + 1).min(n - 1), f.fract())
    };
    let ((x0, x1, fx), (y0, y1, fy)) = (at(u, t.size[0]), at(v, t.size[1]));
    let px = |x: usize, y: usize| t.pixels[y * t.size[0] + x].to_array().map(f32::from);
    let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
    std::array::from_fn(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
}

// ---------------------------------------------------------------------------------------------
// The window
// ---------------------------------------------------------------------------------------------
enum Note {
    Saved(String),
    Copied,
    Failed(String),
}

/// The window that shows a picture and saves or copies it.
pub struct PictureWindow {
    /// "Your Save Card"
    title: &'static str,
    hint: &'static str,
    file_name: String,
    rx: mpsc::Receiver<egui::ColorImage>,
    ready: Option<(egui::ColorImage, egui::TextureHandle)>,
    note: Option<Note>,
}

impl PictureWindow {
    /// Starts drawing the picture in the background (it takes a moment).
    pub fn new(title: &'static str, hint: &'static str, file_name: String, ctx: &egui::Context, draw: impl FnOnce() -> egui::ColorImage + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(draw());
            ctx.request_repaint();
        });
        PictureWindow { title, hint, file_name, rx, ready: None, note: None }
    }

    /// One save's card.
    pub fn save_card(save: &SaveInfo, ctx: &egui::Context) -> Self {
        let words = Words::of(save);
        let name = words.file_name();
        Self::new("Your Save Card", "A picture of your progress to share. Only what you see here is on it.", name, ctx, move || draw(&words))
    }

    /// Whether the window stays open.
    pub fn show(&mut self, ctx: &egui::Context, dialogs: &mut Dialogs) -> bool {
        self.show_with(ctx, dialogs, |_| {})
    }

    /// The same, with `extra` above the picture.
    pub fn show_with(&mut self, ctx: &egui::Context, dialogs: &mut Dialogs, extra: impl FnOnce(&mut egui::Ui)) -> bool {
        let s = m3::scheme(ctx);
        if self.ready.is_none() {
            match self.rx.try_recv() {
                Ok(img) => {
                    let t = ctx.load_texture("save-card", img.clone(), egui::TextureOptions::LINEAR);
                    self.ready = Some((img, t));
                }
                Err(mpsc::TryRecvError::Disconnected) if self.note.is_none() => self.note = Some(Note::Failed("The picture couldn't be drawn.".into())),
                Err(_) => {}
            }
        }
        let screen = ctx.content_rect();
        let ratio = SIZE[1] as f32 / SIZE[0] as f32;
        let width = (screen.width() - 96.0).min((screen.height() - 300.0) / ratio).clamp(360.0, 760.0);
        let (mut open, mut save, mut copy) = (true, false, false);
        let modal = m3::window(ctx, "save-card", 24, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);
            m3::text(ui, self.title, m3::headline_small(), s.on_surface);
            // what happened takes the place of the hint, so the window keeps its size
            let (hint, color) = match &self.note {
                None => (self.hint.to_string(), s.on_surface_variant),
                Some(Note::Saved(p)) => (format!("Saved: {}", std::path::Path::new(p).file_name().unwrap_or_default().to_string_lossy()), s.primary),
                Some(Note::Copied) => ("Copied. Paste it anywhere with Ctrl+V.".to_string(), s.primary),
                Some(Note::Failed(why)) => (why.clone(), s.error),
            };
            m3::text(ui, hint, m3::body_medium(), color);
            extra(ui);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, width * ratio), egui::Sense::hover());
            match &self.ready {
                Some((_, t)) => {
                    let whole = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
                    ui.painter().add(egui::epaint::RectShape::filled(rect, m3::MD, Color32::WHITE).with_texture(t.id(), whole));
                }
                None => {
                    ui.painter().rect_filled(rect, m3::MD, s.surface_container_high);
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, if self.note.is_some() { "No picture" } else { "Drawing…" }, m3::title_medium(), s.on_surface_variant);
                }
            }
            ui.horizontal_wrapped(|ui| {
                let ready = self.ready.is_some();
                save = m3::button(ui, ButtonKind::Filled, Some(icon::SAVE), "Save picture…", ready).clicked();
                copy = m3::button(ui, ButtonKind::Tonal, Some(icon::PICTURE), "Copy picture", ready).clicked();
                if let Some(Note::Saved(p)) = &self.note {
                    if m3::button(ui, ButtonKind::Text, Some(icon::FOLDER_OPEN), "Show in folder", true).clicked() {
                        ui::reveal_in_explorer(std::path::Path::new(p));
                    }
                }
                if m3::button(ui, ButtonKind::Text, None, "Close", true).clicked() {
                    open = false;
                }
            });
        });
        if let Some((img, _)) = &self.ready {
            if copy {
                ctx.copy_image(img.clone());
                self.note = Some(Note::Copied);
            }
            if save {
                let start = gta6save::places::user_folder("Pictures").map(|d| d.to_string_lossy().to_string()).unwrap_or_else(ui::downloads);
                if let Some(p) = dialogs.save_picture("Save your picture", &start, &self.file_name) {
                    self.note = Some(match ui::save_png(std::path::Path::new(&p), img) {
                        Ok(()) => Note::Saved(p),
                        Err(e) => Note::Failed(format!("The picture couldn't be saved there ({e}). Try another folder.")),
                    });
                }
            }
        }
        open && !modal.should_close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(name: &str, percent: Option<u32>, date: Option<&str>) -> Words {
        Words { name: name.into(), percent, date: date.map(String::from) }
    }

    #[test]
    fn the_name_has_no_percentage_and_makes_a_good_file_name() {
        assert_eq!(without_percent("Building a Life (17%)"), "Building a Life");
        assert_eq!(without_percent("Building a Life (part 2)"), "Building a Life (part 2)");
        assert_eq!(without_percent(" Ride or Die "), "Ride or Die");
        assert_eq!(words("What? \"No\": a/b", Some(37), None).file_name(), "GTA VI Save Card - What No ab 37%.png");
        assert_eq!(words("", None, None).file_name(), "GTA VI Save Card.png");
    }

    /// Two triangles that share an edge fill a square: every pixel once, none outside.
    #[test]
    fn triangles_next_to_each_other_draw_every_pixel_once() {
        let mut m = egui::Mesh::default();
        let half = Color32::from_rgba_premultiplied(100, 100, 100, 128);
        for (x, y) in [(3.3, 2.7), (40.5, 5.0), (38.0, 44.2), (1.0, 39.9)] {
            m.colored_vertex(egui::pos2(x, y), half);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        let white = egui::ColorImage::filled([1, 1], Color32::WHITE);
        let all = Rect::from_min_size(Pos2::ZERO, Vec2::new(SIZE[0] as f32, SIZE[1] as f32));
        let shape = egui::ClippedPrimitive { clip_rect: all, primitive: egui::epaint::Primitive::Mesh(m) };
        let img = paint(&[shape], &HashMap::from([(TextureId::default(), white)]));
        let mut colors: Vec<u8> = img.pixels.iter().map(|c| c.r()).collect();
        colors.sort();
        colors.dedup();
        assert_eq!(colors, [0, 100]); // not 150: a pixel drawn twice
        assert_eq!(img.pixels[20 * SIZE[0] + 20].r(), 100);
        assert_eq!(img.pixels[20 * SIZE[0] + 60].r(), 0);
    }

    /// The card shows what it is given, for every kind of save. With GTA6SAVE_CARDS=<folder> the pictures are kept.
    #[test]
    fn every_card_can_be_drawn() {
        let date = Some("May 30, 2026");
        let cards = [
            ("short", words("Afternoon Delight", Some(37), date)),
            ("long", words("Twist Wrist, Smash, Grab", Some(38), date)),
            ("longest", words("A very long mission name that goes on and on until nobody can read it any more, and then some more words", Some(100), date)),
            ("other-letters", words("ようこそバイスシティへ", Some(5), date)),
            ("bare", words("", None, None)),
            ("zero", words("Welcome to Vice City", Some(0), date)),
        ];
        let mut seen = Vec::new();
        for (file, w) in cards {
            let img = draw(&w);
            assert_eq!(img.size, SIZE);
            assert!(!seen.contains(&img.pixels), "{file} looks like another card");
            if let Some(d) = std::env::var_os("GTA6SAVE_CARDS") {
                ui::save_png(&std::path::Path::new(&d).join(format!("{file}.png")), &img).unwrap();
            }
            seen.push(img.pixels);
        }
    }
}
