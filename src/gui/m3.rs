//! A small Material Design 3 kit for egui: the color roles (dark and light schemes from one magenta seed),
//! the type scale, the shape scale, and the components the app uses (buttons, cards, segmented buttons,
//! chips, a navigation rail, banners and progress indicators).
//!
//! The values follow the M3 spec (m3.material.io): roles like primary / secondary container / surface
//! container, 40 dp buttons with full rounding, 12 dp cards, 8 dp chips, state layers of 8% (hover) and
//! 12% (pressed) of the content color. Icons come from Windows' own icon font (Segoe Fluent Icons, or
//! Segoe MDL2 Assets on Windows 10).

#![allow(dead_code)]

use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Margin, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

// ---------------------------------------------------------------------------------------------
// Color roles
// ---------------------------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scheme {
    pub dark: bool,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary: Color32,
    pub on_secondary: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
    pub surface: Color32,
    pub surface_dim: Color32,
    pub surface_container_lowest: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub inverse_surface: Color32,
    pub inverse_on_surface: Color32,
    pub scrim: Color32,
    // extended roles (M3 "custom colors"): success and warning
    pub success: Color32,
    pub success_container: Color32,
    pub on_success_container: Color32,
    pub warning: Color32,
    pub warning_container: Color32,
    pub on_warning_container: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Scheme {
    /// The dark scheme (tonal palettes of seed #C2185B, "Vice City magenta").
    pub const fn dark() -> Self {
        Scheme {
            dark: true,
            primary: hex(0xFFB1C8),
            on_primary: hex(0x5E1133),
            primary_container: hex(0x7B2949),
            on_primary_container: hex(0xFFD9E2),
            secondary: hex(0xE3BDC6),
            on_secondary: hex(0x422931),
            secondary_container: hex(0x6E2F5E),
            on_secondary_container: hex(0xFFD9E2),
            tertiary: hex(0xEFBD94),
            tertiary_container: hex(0x623F1E),
            on_tertiary_container: hex(0xFFDCC2),
            error: hex(0xFFB4AB),
            error_container: hex(0x93000A),
            on_error_container: hex(0xFFDAD6),
            surface: hex(0x140A1B),
            surface_dim: hex(0x140A1B),
            surface_container_lowest: hex(0x0E0614),
            surface_container_low: hex(0x1E1028),
            surface_container: hex(0x23132E),
            surface_container_high: hex(0x2E1B3B),
            surface_container_highest: hex(0x3B2549),
            on_surface: hex(0xEFDFE1),
            on_surface_variant: hex(0xEADCF0),
            outline: hex(0xAD8FB3),
            outline_variant: hex(0x654A70),
            inverse_surface: hex(0xEFDFE1),
            inverse_on_surface: hex(0x372E30),
            scrim: Color32::from_black_alpha(140),
            success: hex(0x7BDAA8),
            success_container: hex(0x005234),
            on_success_container: hex(0x97F7C3),
            warning: hex(0xF4BF5F),
            warning_container: hex(0x5C4300),
            on_warning_container: hex(0xFFDEA6),
        }
    }

    /// The light scheme (same seed).
    pub const fn light() -> Self {
        Scheme {
            dark: false,
            primary: hex(0x984061),
            on_primary: hex(0xFFFFFF),
            primary_container: hex(0xFFD9E2),
            on_primary_container: hex(0x3E001D),
            secondary: hex(0x74565F),
            on_secondary: hex(0xFFFFFF),
            secondary_container: hex(0xFFD9E2),
            on_secondary_container: hex(0x2B151C),
            tertiary: hex(0x7C5635),
            tertiary_container: hex(0xFFDCC2),
            on_tertiary_container: hex(0x2E1500),
            error: hex(0xBA1A1A),
            error_container: hex(0xFFDAD6),
            on_error_container: hex(0x410002),
            surface: hex(0xFFF8F8),
            surface_dim: hex(0xE6D6D9),
            surface_container_lowest: hex(0xFFFFFF),
            surface_container_low: hex(0xFFF0F2),
            surface_container: hex(0xFAEAED),
            surface_container_high: hex(0xF4E4E7),
            surface_container_highest: hex(0xEEDEE1),
            on_surface: hex(0x22191B),
            on_surface_variant: hex(0x514347),
            outline: hex(0x837377),
            outline_variant: hex(0xD5C2C6),
            inverse_surface: hex(0x372E30),
            inverse_on_surface: hex(0xFDEDEF),
            scrim: Color32::from_black_alpha(110),
            success: hex(0x006C46),
            success_container: hex(0x97F7C3),
            on_success_container: hex(0x002113),
            warning: hex(0x7A5900),
            warning_container: hex(0xFFDEA6),
            on_warning_container: hex(0x261900),
        }
    }
}

impl Scheme {
    /// The 25K scheme: gold on a Vice City night. A dark scheme too.
    pub const fn gold() -> Self {
        Scheme {
            primary: hex(0xFFD35C),
            on_primary: hex(0x3D2C00),
            primary_container: hex(0x5C4300),
            on_primary_container: hex(0xFFE7A8),
            secondary: hex(0xE5C98F),
            on_secondary: hex(0x3B2C08),
            secondary_container: hex(0x54406E),
            on_secondary_container: hex(0xFFE7A8),
            tertiary: hex(0xFF9CC9),
            tertiary_container: hex(0x6E1F4B),
            on_tertiary_container: hex(0xFFD9E8),
            surface: hex(0x170A26),
            surface_dim: hex(0x170A26),
            surface_container_lowest: hex(0x10061C),
            surface_container_low: hex(0x201030),
            surface_container: hex(0x28163B),
            surface_container_high: hex(0x332046),
            surface_container_highest: hex(0x3F2B53),
            on_surface: hex(0xF6ECFB),
            on_surface_variant: hex(0xD8C6E2),
            outline: hex(0xA08CAE),
            outline_variant: hex(0x584569),
            inverse_surface: hex(0xF6ECFB),
            inverse_on_surface: hex(0x332046),
            ..Self::dark()
        }
    }
}

/// The looks to choose from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Dark,
    Light,
    Gold,
}

impl Theme {
    pub fn from_key(k: &str) -> Theme {
        match k {
            "light" => Theme::Light,
            "gold" => Theme::Gold,
            _ => Theme::Dark,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::Gold => "gold",
        }
    }
}

fn scheme_id() -> egui::Id {
    egui::Id::unique("m3-scheme")
}

/// The scheme in use.
pub fn scheme(ctx: &egui::Context) -> Scheme {
    match theme(ctx) {
        Theme::Dark => Scheme::dark(),
        Theme::Light => Scheme::light(),
        Theme::Gold => Scheme::gold(),
    }
}

pub fn theme(ctx: &egui::Context) -> Theme {
    ctx.data(|d| d.get_temp::<Theme>(scheme_id())).unwrap_or(Theme::Dark)
}

/// Switches the scheme and the egui widgets' colors with it.
pub fn set_scheme(ctx: &egui::Context, theme: Theme) {
    ctx.data_mut(|d| d.insert_temp(scheme_id(), theme));
    let s = scheme(ctx);
    let dark = s.dark;
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = s.surface;
    v.window_fill = s.surface_container;
    v.window_stroke = Stroke::new(1.0, s.outline_variant);
    v.window_corner_radius = CornerRadius::same(XS);
    v.menu_corner_radius = CornerRadius::same(XS);
    v.extreme_bg_color = s.surface_container_highest;
    v.faint_bg_color = s.surface_container_low;
    v.override_text_color = Some(s.on_surface);
    v.hyperlink_color = s.primary;
    v.selection.bg_fill = s.secondary_container;
    v.selection.stroke = Stroke::new(1.0, s.on_secondary_container);
    v.text_cursor.stroke = Stroke::new(2.0, s.primary);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(XS);
        w.fg_stroke = Stroke::new(1.0, s.on_surface);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, s.outline_variant);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, s.on_surface_variant);
    v.widgets.inactive.weak_bg_fill = s.surface_container_highest;
    v.widgets.inactive.bg_fill = s.surface_container_highest;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, s.outline);
    v.widgets.hovered.weak_bg_fill = blend(s.surface_container_highest, s.on_surface, HOVER);
    v.widgets.hovered.bg_fill = v.widgets.hovered.weak_bg_fill;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, s.on_surface);
    v.widgets.active.weak_bg_fill = blend(s.surface_container_highest, s.on_surface, PRESS);
    v.widgets.active.bg_fill = v.widgets.active.weak_bg_fill;
    v.widgets.active.bg_stroke = Stroke::new(2.0, s.primary);
    v.widgets.open.weak_bg_fill = s.surface_container_highest;
    v.widgets.open.bg_fill = s.surface_container_highest;
    v.widgets.open.bg_stroke = Stroke::new(2.0, s.primary);
    v.popup_shadow = egui::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 40 }) };
    v.window_shadow = egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if dark { 110 } else { 50 }) };
    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(theme);
    ctx.style_mut_of(theme, |st| {
        st.visuals = v;
        // the most a popup may be high: room for the whole From / To list (33 rows)
        st.spacing.default_area_size.y = 710.0;
    });
}

/// State layer opacities.
pub const HOVER: f32 = 0.08;
pub const PRESS: f32 = 0.12;

/// `base` with `layer` laid over it at `amount` opacity (an M3 state layer, as a solid color).
pub fn blend(base: Color32, layer: Color32, amount: f32) -> Color32 {
    let l = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * amount).round() as u8;
    Color32::from_rgba_unmultiplied(l(base.r(), layer.r()), l(base.g(), layer.g()), l(base.b(), layer.b()), base.a())
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
}

// ---------------------------------------------------------------------------------------------
// Shapes and type
// ---------------------------------------------------------------------------------------------
pub const XS: u8 = 4;
pub const SM: u8 = 8;
pub const MD: u8 = 12;
pub const LG: u8 = 16;
pub const XL: u8 = 28;
pub const FULL: u8 = 255;

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("black".into()))
}
pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

// Every size is a little bigger than in M3, the small ones the most: easier to read.
pub fn display_small() -> FontId {
    regular(38.0)
}
pub fn headline_medium() -> FontId {
    regular(30.0)
}
pub fn headline_small() -> FontId {
    regular(26.0)
}
pub fn title_large() -> FontId {
    regular(24.0)
}
pub fn title_medium() -> FontId {
    medium(19.0)
}
pub fn title_small() -> FontId {
    medium(17.0)
}
pub fn body_large() -> FontId {
    regular(18.0)
}
pub fn body_medium() -> FontId {
    regular(17.0)
}
pub fn body_small() -> FontId {
    regular(16.0)
}
pub fn label_large() -> FontId {
    medium(16.5)
}
pub fn label_medium() -> FontId {
    medium(15.0)
}
pub fn label_small() -> FontId {
    medium(14.0)
}

/// Icons (Segoe Fluent Icons / Segoe MDL2 Assets code points).
pub mod icon {
    pub const SWAP: &str = "\u{E8AB}";
    pub const SYNC: &str = "\u{E895}";
    pub const SAVE: &str = "\u{E74E}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const FOLDER_OPEN: &str = "\u{E838}";
    pub const FILE: &str = "\u{E8A5}";
    pub const ZIP: &str = "\u{F012}";
    pub const PICTURE: &str = "\u{E8B9}";
    pub const INFO: &str = "\u{E946}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const ERROR: &str = "\u{E783}";
    pub const CHECK: &str = "\u{E73E}";
    pub const CLOSE: &str = "\u{E711}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const SEARCH: &str = "\u{E721}";
    pub const CALENDAR: &str = "\u{E787}";
    pub const GAME: &str = "\u{E7FC}";
    pub const SUN: &str = "\u{E706}";
    pub const MOON: &str = "\u{E708}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const CHEVRON_UP: &str = "\u{E70E}";
    pub const CHEVRON_RIGHT: &str = "\u{E76C}";
    pub const LINK: &str = "\u{E71B}";
    pub const HEART: &str = "\u{EB51}";
    pub const SHIELD: &str = "\u{EA18}";
    pub const LIST: &str = "\u{E8FD}";
    pub const GRID: &str = "\u{E80A}";
    pub const OPEN_EXTERNAL: &str = "\u{E8A7}";
    pub const PLAY: &str = "\u{E768}";
    pub const CODE: &str = "\u{E943}";
    pub const DOCUMENT: &str = "\u{E7C3}";
    pub const CLOCK: &str = "\u{E823}";
    pub const STAR: &str = "\u{E734}";
}

// ---------------------------------------------------------------------------------------------
// Components
// ---------------------------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CardKind {
    Filled,
    Outlined,
    Elevated,
}

/// The evening sky over Vice City, behind every card and window: two colors from the top left to the bottom right,
/// a border that goes from one neon color to the other, and a setting sun in the corner.
struct Sky {
    from: Color32,
    to: Color32,
    neon: [Color32; 2],
    /// the sun's top and bottom
    sun: [Color32; 2],
}

impl Sky {
    /// `lit`: a card that stands out.
    fn of(ctx: &egui::Context, lit: bool) -> Sky {
        let sky = |from, to, a, b, sun: f32| Sky { from: hex(from), to: hex(to), neon: [hex(a), hex(b)], sun: [alpha(hex(b), sun), alpha(hex(a), sun)] };
        match (theme(ctx), lit) {
            (Theme::Dark, false) => sky(0x2A1147, 0x4B1636, 0xFF4FA3, 0xFFA45C, 0.13),
            (Theme::Dark, true) => sky(0x3B1B62, 0x6B1F4A, 0xFF7ABB, 0xFFC07A, 0.13),
            (Theme::Light, false) => sky(0xF3E4FF, 0xFFE6D6, 0xF0559F, 0xFF9A4D, 0.17),
            (Theme::Light, true) => sky(0xE6CCFF, 0xFFD0BA, 0xD93A88, 0xF5842F, 0.18),
            (Theme::Gold, false) => sky(0x2B1450, 0x4D2A16, 0xFFD35C, 0xFF5FA8, 0.13),
            (Theme::Gold, true) => sky(0x43237A, 0x744013, 0xFFE08A, 0xFF8DC2, 0.13),
        }
    }

    /// The shapes, for a rectangle with round corners.
    fn shapes(&self, rect: Rect, radius: f32) -> Vec<egui::Shape> {
        let edge = round_rect(rect.shrink(0.5), radius);
        let mut fill = egui::Mesh::default();
        for &p in &edge {
            fill.colored_vertex(p, mix(self.from, self.to, along(rect, p)));
        }
        for i in 2..edge.len() as u32 {
            fill.add_triangle(0, i - 1, i);
        }
        let mut out = vec![egui::Shape::mesh(fill)];
        if rect.height() >= 96.0 && rect.width() >= 380.0 {
            out.push(egui::Shape::mesh(self.sun(rect)));
        }
        let [a, b] = self.neon;
        let neon = egui::epaint::PathStroke::new_uv(1.5, move |r, p| mix(a, b, along(r, p)));
        out.push(egui::Shape::Path(egui::epaint::PathShape { points: edge, closed: true, fill: Color32::TRANSPARENT, stroke: neon }));
        out
    }

    /// Half a sun on the bottom edge, with the gaps that get wider further down.
    fn sun(&self, rect: Rect) -> egui::Mesh {
        const ROWS: usize = 48;
        let r = (rect.height() * 0.62).min(120.0);
        let (x, floor) = (rect.right() - r - 28.0, rect.bottom() - 1.5);
        let mut m = egui::Mesh::default();
        for i in 0..ROWS {
            let (t0, t1) = (i as f32 / ROWS as f32, (i + 1) as f32 / ROWS as f32);
            // six stripes below the middle
            let stripe = (t0 - 0.4) / 0.6 * 6.0;
            if stripe > 0.0 && stripe.fract() < 0.18 + 0.4 * t0 * t0 {
                continue;
            }
            let half = |t: f32| r * (1.0 - (1.0 - t) * (1.0 - t)).max(0.0).sqrt();
            let n = m.vertices.len() as u32;
            for t in [t0, t1] {
                let (y, c) = (floor - r * (1.0 - t), mix(self.sun[0], self.sun[1], t));
                m.colored_vertex(egui::pos2(x - half(t), y), c);
                m.colored_vertex(egui::pos2(x + half(t), y), c);
            }
            m.add_triangle(n, n + 1, n + 2);
            m.add_triangle(n + 1, n + 3, n + 2);
        }
        m
    }
}

/// How far a point is from the top left (0) to the bottom right (1).
fn along(rect: Rect, p: egui::Pos2) -> f32 {
    let d = (p - rect.min) / rect.size().max(Vec2::splat(1.0));
    ((d.x + d.y) / 2.0).clamp(0.0, 1.0)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

/// The edge of a rectangle with round corners, clockwise from the top left.
fn round_rect(rect: Rect, radius: f32) -> Vec<egui::Pos2> {
    const STEPS: usize = 10;
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let c = rect.shrink(r);
    let corners = [(c.left_top(), 180.0), (c.right_top(), 270.0), (c.right_bottom(), 0.0), (c.left_bottom(), 90.0f32)];
    corners.iter().flat_map(|&(o, from)| (0..=STEPS).map(move |i| o + r * Vec2::angled((from + 90.0 * i as f32 / STEPS as f32).to_radians()))).collect()
}

/// Paints the sky into `rect` now.
pub fn paint_sky(p: &egui::Painter, rect: Rect, radius: u8, lit: bool) {
    p.extend(Sky::of(p.ctx(), lit).shapes(rect, radius as f32));
}

/// `add` in a frame with the sky behind it.
fn on_sky<R>(ui: &mut Ui, radius: u8, margin: i8, lit: bool, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let behind = ui.painter().add(egui::Shape::Noop); // its size is known after what is in it
    let r = egui::Frame::new().inner_margin(Margin::same(margin)).show(ui, add);
    if ui.is_rect_visible(r.response.rect) {
        ui.painter().set(behind, egui::Shape::Vec(Sky::of(ui.ctx(), lit).shapes(r.response.rect, radius as f32)));
    }
    r
}

/// An M3 card: 12 dp corners, 16 dp padding.
pub fn card<R>(ui: &mut Ui, kind: CardKind, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    on_sky(ui, MD, 16, kind == CardKind::Filled, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    })
}

/// A window over the app, with the rest darkened.
pub fn window<R>(ctx: &egui::Context, id: &str, margin: i8, add: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
    let m = egui::Modal::new(egui::Id::unique(id)).backdrop_color(scheme(ctx).scrim).frame(egui::Frame::new());
    let r = m.show(ctx, |ui| on_sky(ui, XL, margin, false, add).inner);
    r
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Filled,
    Tonal,
    Outlined,
    Text,
    /// the big action: an extended FAB-sized filled button (56 dp, 16 dp corners)
    Hero,
}

/// An M3 common button (40 dp high, fully rounded), with an optional leading icon.
pub fn button(ui: &mut Ui, kind: ButtonKind, icon: Option<&str>, text: &str, enabled: bool) -> Response {
    button_sized(ui, kind, icon, text, enabled, 0.0)
}

/// How wide `button` draws this text with an icon.
pub fn button_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.to_string(), label_large(), Color32::WHITE).size().x + 18.0 + 8.0 + 16.0 * 2.0
}

/// Like `button`, at least `min_width` wide (use ui.available_width() for full width).
pub fn button_sized(ui: &mut Ui, kind: ButtonKind, icon: Option<&str>, text: &str, enabled: bool, min_width: f32) -> Response {
    let s = scheme(ui.ctx());
    let (height, radius, font, icon_size, pad) = match kind {
        ButtonKind::Hero => (56.0, LG, medium(17.5), 22.0, 24.0),
        ButtonKind::Text => (40.0, FULL, label_large(), 18.0, 12.0),
        _ => (40.0, FULL, label_large(), 18.0, if icon.is_some() { 16.0 } else { 24.0 }),
    };
    let (fill, fg, stroke) = match kind {
        ButtonKind::Filled | ButtonKind::Hero => (s.primary, s.on_primary, Stroke::NONE),
        ButtonKind::Tonal => (s.secondary_container, s.on_secondary_container, Stroke::NONE),
        ButtonKind::Outlined => (Color32::TRANSPARENT, s.primary, Stroke::new(1.0, s.outline)),
        ButtonKind::Text => (Color32::TRANSPARENT, s.primary, Stroke::NONE),
    };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), fg);
    let icon_w = if icon.is_some() { icon_size + 8.0 } else { 0.0 };
    let content_w = galley.size().x + icon_w;
    let width = (content_w + pad * 2.0).max(min_width).max(if kind == ButtonKind::Text { 0.0 } else { 64.0 });
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let (fill, fg, stroke) = if enabled {
            (fill, fg, stroke)
        } else {
            // disabled: 12% container, 38% content
            let f = if fill == Color32::TRANSPARENT { fill } else { alpha(s.on_surface, 0.12) };
            let st = if stroke.width > 0.0 { Stroke::new(1.0, alpha(s.on_surface, 0.12)) } else { stroke };
            (f, alpha(s.on_surface, 0.38), st)
        };
        if kind == ButtonKind::Hero && enabled {
            p.rect_filled(rect.translate(Vec2::new(0.0, 2.0)), CornerRadius::same(radius), Color32::from_black_alpha(if s.dark { 80 } else { 40 }));
        }
        p.rect(rect, CornerRadius::same(radius), fill, stroke, StrokeKind::Inside);
        if enabled {
            let layer = if resp.is_pointer_button_down_on() { PRESS } else if resp.hovered() { HOVER } else { 0.0 };
            if layer > 0.0 {
                p.rect_filled(rect, CornerRadius::same(radius), alpha(fg, layer));
            }
        }
        let mut x = rect.center().x - content_w / 2.0;
        if let Some(ic) = icon {
            p.text(egui::pos2(x + icon_size / 2.0, rect.center().y), Align2::CENTER_CENTER, ic, icon_font(icon_size), fg);
            x += icon_w;
        }
        let g = ui.painter().layout_no_wrap(text.to_string(), font, fg);
        p.galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
    }
    if enabled {
        pop(ui.ctx(), &resp);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

fn pops_id() -> egui::Id {
    egui::Id::unique("button-pops")
}

/// A pressed button: a little confetti comes out of it (drawn by party::Confetti).
fn pop(ctx: &egui::Context, resp: &Response) {
    if resp.clicked() {
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<egui::Rect>>(pops_id()).push(resp.rect));
    }
}

/// The buttons pressed since the last call.
pub fn take_pops(ctx: &egui::Context) -> Vec<egui::Rect> {
    ctx.data_mut(|d| std::mem::take(d.get_temp_mut_or_default::<Vec<egui::Rect>>(pops_id())))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconButtonKind {
    Standard,
    Tonal,
    Filled,
    Outlined,
}

/// An M3 icon button (40 dp, round).
pub fn icon_button(ui: &mut Ui, kind: IconButtonKind, icon: &str, tip: &str, enabled: bool) -> Response {
    let s = scheme(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), if enabled { Sense::click() } else { Sense::hover() });
    let (fill, fg, stroke) = match kind {
        IconButtonKind::Standard => (Color32::TRANSPARENT, s.on_surface_variant, Stroke::NONE),
        IconButtonKind::Tonal => (s.secondary_container, s.on_secondary_container, Stroke::NONE),
        IconButtonKind::Filled => (s.primary, s.on_primary, Stroke::NONE),
        IconButtonKind::Outlined => (Color32::TRANSPARENT, s.on_surface_variant, Stroke::new(1.0, s.outline)),
    };
    let fg = if enabled { fg } else { alpha(s.on_surface, 0.38) };
    let p = ui.painter();
    p.circle(rect.center(), 20.0, fill, stroke);
    if enabled {
        let layer = if resp.is_pointer_button_down_on() { PRESS } else if resp.hovered() { HOVER } else { 0.0 };
        if layer > 0.0 {
            p.circle_filled(rect.center(), 20.0, alpha(fg, layer));
        }
    }
    p.text(rect.center(), Align2::CENTER_CENTER, icon, icon_font(18.0), fg);
    let resp = resp.on_hover_text(tip);
    if enabled {
        pop(ui.ctx(), &resp);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// An M3 segmented button: returns the segment clicked.
pub fn segmented(ui: &mut Ui, choices: &[&str], selected: usize, enabled: bool) -> Option<usize> {
    let s = scheme(ui.ctx());
    let font = label_large();
    let check_w = 26.0;
    let widths: Vec<f32> = choices.iter().map(|c| ui.painter().layout_no_wrap(c.to_string(), font.clone(), s.on_surface).size().x + 24.0 * 2.0 + check_w).collect();
    let total: f32 = widths.iter().sum();
    let scale = 1.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, 40.0), Sense::hover());
    let mut clicked = None;
    let mut x = rect.left();
    let n = choices.len();
    for (i, c) in choices.iter().enumerate() {
        let w = widths[i] * scale;
        let seg = Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(w, 40.0));
        let resp = ui.interact(seg, ui.scope_id().with(("seg", i, c)), if enabled { Sense::click() } else { Sense::hover() });
        let on = i == selected;
        let radius = CornerRadius {
            nw: if i == 0 { 20 } else { 0 },
            sw: if i == 0 { 20 } else { 0 },
            ne: if i + 1 == n { 20 } else { 0 },
            se: if i + 1 == n { 20 } else { 0 },
        };
        let fg = if !enabled {
            alpha(s.on_surface, 0.38)
        } else if on {
            s.on_secondary_container
        } else {
            s.on_surface
        };
        let p = ui.painter();
        if on {
            p.rect_filled(seg, radius, s.secondary_container);
        }
        if enabled && (resp.hovered() || resp.is_pointer_button_down_on()) {
            p.rect_filled(seg, radius, alpha(fg, if resp.is_pointer_button_down_on() { PRESS } else { HOVER }));
        }
        p.rect_stroke(seg, radius, Stroke::new(1.0, s.outline), StrokeKind::Inside);
        let g = ui.painter().layout_no_wrap(c.to_string(), font.clone(), fg);
        let content = g.size().x + if on { check_w } else { 0.0 };
        let mut cx = seg.center().x - content / 2.0;
        if on {
            p.text(egui::pos2(cx + 9.0, seg.center().y), Align2::CENTER_CENTER, icon::CHECK, icon_font(16.0), fg);
            cx += check_w;
        }
        p.galley(egui::pos2(cx, seg.center().y - g.size().y / 2.0), g, fg);
        if resp.on_hover_cursor(if enabled { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Default }).clicked() {
            clicked = Some(i);
        }
        x += w;
    }
    clicked
}

/// How wide `segmented` draws these choices.
pub fn segmented_width(ui: &Ui, choices: &[&str]) -> f32 {
    let s = scheme(ui.ctx());
    choices.iter().map(|c| ui.painter().layout_no_wrap(c.to_string(), label_large(), s.on_surface).size().x + 24.0 * 2.0 + 26.0).sum()
}

/// An M3 assist chip (32 dp, 8 dp corners). Not clickable unless `clickable`.
pub fn chip(ui: &mut Ui, icon: Option<&str>, text: &str, fill: Option<Color32>, fg: Option<Color32>, clickable: bool) -> Response {
    let s = scheme(ui.ctx());
    let fg = fg.unwrap_or(s.on_surface_variant);
    let font = label_large();
    let g = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let icon_w = if icon.is_some() { 18.0 + 8.0 } else { 0.0 };
    let w = g.size().x + icon_w + if icon.is_some() { 8.0 + 16.0 } else { 32.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), if clickable { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    match fill {
        Some(f) => {
            p.rect_filled(rect, CornerRadius::same(SM), f);
        }
        None => {
            p.rect_stroke(rect, CornerRadius::same(SM), Stroke::new(1.0, s.outline_variant), StrokeKind::Inside);
        }
    }
    if clickable && resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(SM), alpha(fg, HOVER));
    }
    let mut x = rect.left() + if icon.is_some() { 8.0 } else { 16.0 };
    if let Some(ic) = icon {
        p.text(egui::pos2(x + 9.0, rect.center().y), Align2::CENTER_CENTER, ic, icon_font(16.0), fg);
        x += icon_w;
    }
    p.galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
    if clickable {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// An M3 filter chip: selected = secondary container with a check mark.
pub fn filter_chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let s = scheme(ui.ctx());
    if selected {
        chip(ui, Some(icon::CHECK), text, Some(s.secondary_container), Some(s.on_secondary_container), true)
    } else {
        chip(ui, None, text, None, Some(s.on_surface_variant), true)
    }
}

/// A navigation rail destination: a 56x32 pill indicator with the icon, and the label below.
pub fn rail_item(ui: &mut Ui, icon: &str, label: &str, selected: bool) -> Response {
    let s = scheme(ui.ctx());
    let more = label.lines().count().saturating_sub(1) as f32 * 16.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(98.0, 58.0 + more), Sense::click());
    let pill = Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 16.0), Vec2::new(56.0, 32.0));
    let t = ui.ctx().animate_bool_with_time(resp.id.with("sel"), selected, 0.15);
    let p = ui.painter();
    if t > 0.0 {
        let w = 56.0 * (0.5 + 0.5 * t);
        p.rect_filled(Rect::from_center_size(pill.center(), Vec2::new(w, 32.0)), CornerRadius::same(FULL), alpha(s.secondary_container, t));
    }
    let fg = if selected { s.on_secondary_container } else { s.on_surface_variant };
    if resp.hovered() {
        p.rect_filled(pill, CornerRadius::same(FULL), alpha(s.on_surface, if resp.is_pointer_button_down_on() { PRESS } else { HOVER }));
    }
    p.text(pill.center(), Align2::CENTER_CENTER, icon, icon_font(20.0), fg);
    for (i, line) in label.lines().enumerate() {
        p.text(
            egui::pos2(rect.center().x, rect.top() + 48.0 + i as f32 * 16.0),
            Align2::CENTER_CENTER,
            line,
            medium(14.0),
            if selected { s.on_surface } else { s.on_surface_variant },
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Warning,
    Success,
    Error,
}

/// The container and content colors of a tone.
pub fn tone_colors(s: &Scheme, tone: Tone) -> (Color32, Color32, &'static str) {
    match tone {
        Tone::Info => (s.secondary_container, s.on_secondary_container, icon::INFO),
        Tone::Warning => (s.warning_container, s.on_warning_container, icon::WARNING),
        Tone::Success => (s.success_container, s.on_success_container, icon::CHECK),
        Tone::Error => (s.error_container, s.on_error_container, icon::ERROR),
    }
}

/// A tonal banner: an icon, a title and text.
pub fn banner(ui: &mut Ui, tone: Tone, title: &str, text: &str) {
    let s = scheme(ui.ctx());
    let (bg, fg, ic) = tone_colors(&s, tone);
    egui::Frame::new().fill(bg).corner_radius(CornerRadius::same(MD)).inner_margin(Margin::symmetric(16, 14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            ui.label(egui::RichText::new(ic).font(icon_font(20.0)).color(fg));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(egui::RichText::new(title).font(title_small()).color(fg));
                ui.add(egui::Label::new(egui::RichText::new(text).font(body_medium()).color(fg)).wrap());
            });
        });
    });
}

/// An M3 linear progress indicator (4 dp): a fraction, or None for indeterminate.
pub fn linear_progress(ui: &mut Ui, fraction: Option<f32>, color: Option<Color32>) {
    let s = scheme(ui.ctx());
    let color = color.unwrap_or(s.primary);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
    let p = ui.painter();
    let track = s.secondary_container;
    match fraction {
        Some(f) => {
            let f = f.clamp(0.0, 1.0);
            let split = rect.left() + rect.width() * f;
            if f < 1.0 {
                p.rect_filled(Rect::from_min_max(egui::pos2((split + 4.0).min(rect.right()), rect.top()), rect.max), CornerRadius::same(2), track);
            }
            if f > 0.0 {
                p.rect_filled(Rect::from_min_max(rect.min, egui::pos2(split, rect.bottom())), CornerRadius::same(2), color);
            }
        }
        None => {
            p.rect_filled(rect, CornerRadius::same(2), track);
            let t = (ui.input(|i| i.time) as f32 * 0.7).fract();
            let w = rect.width() * 0.35;
            let x0 = rect.left() - w + (rect.width() + w) * t;
            let bar = Rect::from_min_max(egui::pos2(x0.max(rect.left()), rect.top()), egui::pos2((x0 + w).min(rect.right()), rect.bottom()));
            if bar.width() > 0.0 {
                p.rect_filled(bar, CornerRadius::same(2), color);
            }
            ui.ctx().request_repaint();
        }
    }
}

/// A full-width M3 divider.
pub fn divider(ui: &mut Ui) {
    let s = scheme(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, s.outline_variant));
}

/// Text in a font and color.
pub fn text(ui: &mut Ui, s: impl Into<String>, font: FontId, color: Color32) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(s.into()).font(font).color(color)).wrap())
}

/// An icon glyph.
pub fn glyph(ui: &mut Ui, icon: &str, size: f32, color: Color32) -> Response {
    ui.label(egui::RichText::new(icon).font(icon_font(size)).color(color))
}
