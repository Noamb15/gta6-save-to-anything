//! The "Saves" page: shows what is inside GTA VI story saves (the name the game shows, the story
//! progress, the picture, when it was saved and every integrity check) as a grid of cards, with a
//! details dialog for each. It only reads: nothing is ever changed.

use crate::save_card::PictureWindow;
use crate::wrapped::Wrapped;
use crate::m3::{self, icon, ButtonKind, CardKind, IconButtonKind, Tone};
use crate::ui::{self, Dialogs};
use eframe::egui::{self, Align2, Color32, CornerRadius, Margin, Rect, Sense, Stroke, StrokeKind, Vec2};
use gta6save::inspect::{self, ImageKind, Inspection, SaveImage, SaveInfo};
use std::sync::mpsc;

struct Loaded {
    insp: Inspection,
    images: Vec<Option<egui::ColorImage>>,
}

enum State {
    Empty,
    Loading { path: String, rx: mpsc::Receiver<Result<Loaded, String>> },
    Loaded { path: String, saves: Vec<SaveInfo>, notes: Vec<String>, textures: Vec<Option<egui::TextureHandle>> },
    Failed { path: String, error: String },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Newest,
    Progress,
    Slot,
}

pub struct Viewer {
    state: State,
    selected: Option<usize>,
    query: String,
    sort: Sort,
    /// shown for saves without a picture (PC and Xbox saves have none)
    art: Option<egui::TextureHandle>,
    /// the open Save Card window
    card: Option<PictureWindow>,
    /// the open Story Wrapped window
    story: Option<Wrapped>,
}

impl Default for Viewer {
    fn default() -> Self {
        Viewer { state: State::Empty, selected: None, query: String::new(), sort: Sort::Newest, art: None, card: None, story: None }
    }
}

/// Decodes a save's picture, made at most 768 pixels wide.
fn decode(img: &SaveImage) -> Option<egui::ColorImage> {
    let fmt = match img.kind {
        ImageKind::Png => image::ImageFormat::Png,
        ImageKind::Jpeg => image::ImageFormat::Jpeg,
    };
    let mut d = image::load_from_memory_with_format(&img.bytes, fmt).ok()?;
    if d.width() > 768 {
        d = d.thumbnail(768, (768.0 * d.height() as f32 / d.width() as f32).round().max(1.0) as u32);
    }
    let rgba = d.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

/// The part of a picture that fills `want` without stretching (cropped evenly).
fn cover_uv(img: Vec2, want: Vec2) -> Rect {
    let (ia, ra) = (img.x / img.y.max(1.0), want.x / want.y.max(1.0));
    if ra > ia {
        let v = ia / ra;
        Rect::from_min_max(egui::pos2(0.0, (1.0 - v) / 2.0), egui::pos2(1.0, (1.0 + v) / 2.0))
    } else {
        let f = ra / ia;
        Rect::from_min_max(egui::pos2((1.0 - f) / 2.0, 0.0), egui::pos2((1.0 + f) / 2.0, 1.0))
    }
}

pub fn human_size(n: usize) -> String {
    let n = n as f64;
    if n >= 1024.0 * 1024.0 {
        format!("{:.1} MB", n / 1024.0 / 1024.0)
    } else if n >= 1024.0 {
        format!("{:.0} KB", n / 1024.0)
    } else {
        format!("{} bytes", n)
    }
}

pub fn percent_text(p: f32) -> String {
    format!("{}%", inspect::menu_percent(p))
}

/// "Slot 1" for SARC0000, "Autosave" for the autosave.
pub fn slot_label(s: &SaveInfo) -> String {
    if s.autosave {
        return "Autosave".into();
    }
    match s.slot.strip_prefix("SARC").and_then(|n| n.parse::<u32>().ok()) {
        Some(n) => format!("Slot {}", n + 1),
        None => s.slot.clone(),
    }
}

/// The file on disk a save came from (for a file inside a zip: the zip).
fn disk_path(source: &str) -> String {
    source.split('!').next().unwrap_or(source).to_string()
}

impl Viewer {
    /// The saves being shown (or loaded), if any.
    pub fn path(&self) -> Option<&str> {
        match &self.state {
            State::Empty => None,
            State::Loading { path, .. } | State::Loaded { path, .. } | State::Failed { path, .. } => Some(path),
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.state, State::Loading { .. })
    }

    /// Opens the details of the `i`-th save card (in the order shown).
    pub fn select(&mut self, i: usize) {
        if let State::Loaded { saves, .. } = &self.state {
            let mut order: Vec<usize> = (0..saves.len()).collect();
            order.sort_by(|&a, &b| saves[b].timestamp.cmp(&saves[a].timestamp));
            self.selected = order.get(i).copied();
        }
    }

    /// Opens the Save Card of the open details.
    pub fn open_card(&mut self, ctx: &egui::Context) {
        if let (State::Loaded { saves, .. }, Some(i)) = (&self.state, self.selected.take()) {
            self.card = saves.get(i).map(|s| PictureWindow::save_card(s, ctx));
        }
    }

    /// Starts reading the saves at `path` in the background.
    pub fn load(&mut self, path: &str, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let p = std::path::PathBuf::from(path);
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| {
                inspect::inspect(&p, true).map(|insp| {
                    let images = insp.saves.iter().map(|s| s.image.as_ref().and_then(decode)).collect();
                    Loaded { insp, images }
                })
            });
            let msg = match r {
                Ok(Ok(l)) => Ok(l),
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err("Something went wrong while reading the saves (internal error).".into()),
            };
            let _ = tx.send(msg);
            ctx2.request_repaint();
        });
        self.selected = None;
        self.state = State::Loading { path: path.to_string(), rx };
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let State::Loading { path, rx } = &self.state else { return };
        let Ok(r) = rx.try_recv() else { return };
        let path = path.clone();
        self.state = match r {
            Ok(l) => {
                let textures = l
                    .images
                    .into_iter()
                    .enumerate()
                    .map(|(i, img)| img.map(|img| ctx.load_texture(format!("save-pic-{}-{}", path, i), img, egui::TextureOptions::LINEAR)))
                    .collect();
                State::Loaded { path, saves: l.insp.saves, notes: l.insp.notes, textures }
            }
            Err(error) => State::Failed { path, error },
        };
    }

    /// The page. `sources`: (label, path) of saves found on this PC or chosen in the converter.
    pub fn ui(&mut self, ui: &mut egui::Ui, sources: &[(String, String)], dialogs: &mut Dialogs) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        if self.art.is_none() {
            let img = SaveImage { bytes: include_bytes!("../../assets/sunset-bg.png").to_vec(), kind: ImageKind::Png, origin: String::new() };
            self.art = decode(&img).map(|i| ctx.load_texture("no-picture", i, egui::TextureOptions::LINEAR));
        }
        let s = m3::scheme(&ctx);
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);

        m3::text(ui, "Saves", m3::headline_small(), s.on_surface);
        m3::text(
            ui,
            "Look inside any GTA VI save before you move it: the name the game shows, your story progress and when it was saved. Open one to make a Save Card, a picture of your progress to share. Saves are only read, never changed.",
            m3::body_medium(),
            s.on_surface_variant,
        );

        // where to read from: the saves found on this PC, or a zip / folder
        let current = self.path().map(str::to_string);
        let mut pick: Option<String> = None;
        m3::card(ui, CardKind::Outlined, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            m3::text(ui, "Open saves", m3::title_medium(), s.on_surface);
            if sources.is_empty() {
                m3::text(ui, "No saves were found on this PC by themselves. Open a save zip or folder.", m3::body_small(), s.on_surface_variant);
            } else {
                m3::text(ui, "Found on this PC, or chosen on the Convert page:", m3::body_small(), s.on_surface_variant);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    for (label, path) in sources {
                        let on = current.as_deref() == Some(path.as_str());
                        if m3::filter_chip(ui, label, on).on_hover_text(path).clicked() && !on {
                            pick = Some(path.clone());
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if m3::button(ui, ButtonKind::Tonal, Some(icon::FILE), "Open a zip…", true).clicked() {
                    if let Some(p) = dialogs.open_zip("Open a GTA VI save zip (PS5, Victory, Mandy or an Xbox backup)", &ui::downloads()) {
                        pick = Some(p);
                    }
                }
                if m3::button(ui, ButtonKind::Outlined, Some(icon::FOLDER_OPEN), "Open a folder…", true).clicked() {
                    if let Some(p) = dialogs.folder("Open a folder with GTA VI saves (an emulator's data folder, or an unzipped PS5 save)", "") {
                        pick = Some(p);
                    }
                }
                if current.is_some() && m3::icon_button(ui, IconButtonKind::Standard, icon::REFRESH, "Read again", !matches!(self.state, State::Loading { .. })).clicked() {
                    pick = current.clone();
                }
            });
        });
        if let Some(p) = pick {
            self.load(&p, &ctx);
        }

        match &self.state {
            State::Empty => empty_state(ui),
            State::Loading { path, .. } => {
                ui.add_space(8.0);
                m3::linear_progress(ui, None, None);
                m3::text(ui, format!("Reading and checking the saves in {}…", path), m3::body_medium(), s.on_surface_variant);
            }
            State::Failed { error, .. } => {
                m3::banner(ui, Tone::Error, "Couldn't read these saves", error);
            }
            State::Loaded { .. } => self.loaded(ui),
        }
        self.detail(&ctx);
        if let Some(c) = &mut self.card {
            if !c.show(&ctx, dialogs) {
                self.card = None;
            }
        }
        if self.story.as_mut().is_some_and(|w| !w.show(&ctx, dialogs)) {
            self.story = None;
        }
    }

    fn loaded(&mut self, ui: &mut egui::Ui) {
        let s = m3::scheme(ui.ctx());
        let State::Loaded { path, saves, notes, textures } = &self.state else { return };

        // summary
        let mut story = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            let n = saves.len();
            m3::chip(ui, Some(icon::SAVE), &format!("{} save{}", n, if n == 1 { "" } else { "s" }), Some(s.secondary_container), Some(s.on_secondary_container), false);
            if let Some(best) = saves.iter().filter_map(|x| x.percent).fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.max(b)))) {
                m3::chip(ui, Some(icon::STAR), &format!("Best progress {}", percent_text(best)), None, None, false);
            }
            if let Some(newest) = saves.iter().max_by_key(|x| x.timestamp) {
                m3::chip(ui, Some(icon::CLOCK), &format!("Last saved {}", newest.saved_at()), None, None, false);
            }
            let bad = saves.iter().filter(|x| x.check.as_ref().map(|c| !c.ok).unwrap_or(false)).count();
            if bad > 0 {
                m3::chip(ui, Some(icon::WARNING), &format!("{} failed checks", bad), Some(s.error_container), Some(s.on_error_container), false);
            } else if saves.iter().all(|x| x.check.is_some()) {
                m3::chip(ui, Some(icon::SHIELD), "All checks passed", Some(s.success_container), Some(s.on_success_container), false);
            }
            story = saves.len() > 1 && m3::button(ui, ButtonKind::Tonal, Some(icon::STAR), "Story Wrapped", true).on_hover_text("The story in these saves as one picture to share").clicked();
        });
        if story {
            self.story = Some(Wrapped::of(saves.clone(), ui.ctx()));
        }
        m3::text(ui, path.as_str(), m3::body_small(), s.on_surface_variant).on_hover_text("Where these saves were read from");
        for n in notes {
            m3::banner(ui, Tone::Warning, "Note", n);
        }

        // search and sort
        let mut sort = self.sort;
        let labels = ["Newest", "Progress", "Slot"];
        ui.horizontal(|ui| {
            let seg_w = m3::segmented_width(ui, &labels);
            let search_w = (ui.available_width() - seg_w - 2.0 * ui.spacing().item_spacing.x).max(160.0);
            egui::Frame::new().fill(s.surface_container_high).corner_radius(CornerRadius::same(m3::FULL)).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.set_width(search_w - 32.0);
                ui.horizontal(|ui| {
                    m3::glyph(ui, icon::SEARCH, 16.0, s.on_surface_variant);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text(egui::RichText::new("Search by name or slot").font(m3::body_large()).color(s.on_surface_variant))
                            .frame(egui::Frame::NONE)
                            .font(m3::body_large())
                            .desired_width(search_w - 64.0),
                    );
                });
            });
            let order = [Sort::Newest, Sort::Progress, Sort::Slot];
            let at = order.iter().position(|x| *x == sort).unwrap_or(0);
            if let Some(i) = m3::segmented(ui, &labels, at, true) {
                sort = order[i];
            }
        });
        self.sort = sort;

        // the cards
        let q = self.query.trim().to_lowercase();
        let mut order: Vec<usize> = (0..saves.len())
            .filter(|&i| q.is_empty() || saves[i].title.to_lowercase().contains(&q) || slot_label(&saves[i]).to_lowercase().contains(&q) || saves[i].slot.to_lowercase().contains(&q))
            .collect();
        match self.sort {
            Sort::Newest => order.sort_by(|&a, &b| saves[b].timestamp.cmp(&saves[a].timestamp)),
            Sort::Progress => order.sort_by(|&a, &b| saves[b].percent.unwrap_or(-1.0).total_cmp(&saves[a].percent.unwrap_or(-1.0))),
            Sort::Slot => order.sort_by(|&a, &b| (!saves[a].autosave, &saves[a].slot).cmp(&(!saves[b].autosave, &saves[b].slot))),
        }
        if order.is_empty() {
            m3::text(ui, "No save matches your search.", m3::body_medium(), s.on_surface_variant);
            return;
        }
        let gap = 16.0;
        let avail = ui.available_width();
        let cols = (((avail + gap) / (250.0 + gap)).floor() as usize).max(1);
        let w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
        let img_h = (w * 9.0 / 16.0).round();
        let h = img_h + 154.0;
        let mut clicked = None;
        for row in order.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &i in row {
                    if save_card(ui, &saves[i], textures.get(i).and_then(|t| t.as_ref()).or(self.art.as_ref()), Vec2::new(w, h), img_h).clicked() {
                        clicked = Some(i);
                    }
                }
            });
            ui.add_space(gap - 12.0);
        }
        if clicked.is_some() {
            self.selected = clicked;
        }
    }

    /// The details dialog of the selected save.
    fn detail(&mut self, ctx: &egui::Context) {
        let Some(i) = self.selected else { return };
        let State::Loaded { saves, textures, .. } = &self.state else {
            self.selected = None;
            return;
        };
        let Some(save) = saves.get(i) else {
            self.selected = None;
            return;
        };
        let s = m3::scheme(ctx);
        let tex = textures.get(i).and_then(|t| t.as_ref());
        let mut close = false;
        let mut reveal = false;
        let mut make_card = false;
        let screen = ctx.content_rect();
        let width = (screen.width() - 96.0).clamp(360.0, 760.0);
        let resp = m3::window(ctx, "save-detail", 24, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                egui::ScrollArea::vertical().max_height((screen.height() - 140.0).max(240.0)).show(ui, |ui| {
                    // the picture, wide
                    let img_w = ui.available_width();
                    let img_h = (img_w * 9.0 / 16.0).min(if tex.is_some() { 300.0 } else { 140.0 }).round();
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(img_w, img_h), Sense::hover());
                    paint_picture(ui.painter(), rect, CornerRadius::same(m3::LG), tex.or(self.art.as_ref()), save, &s, true);

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        m3::chip(ui, Some(icon::SAVE), &slot_label(save), Some(s.secondary_container), Some(s.on_secondary_container), false);
                        m3::chip(ui, Some(icon::GAME), &save.platform.label(), None, None, false);
                        match &save.check {
                            Some(c) if c.ok => {
                                m3::chip(ui, Some(icon::SHIELD), "All checks passed", Some(s.success_container), Some(s.on_success_container), false);
                            }
                            Some(_) => {
                                m3::chip(ui, Some(icon::WARNING), "Failed its checks", Some(s.error_container), Some(s.on_error_container), false);
                            }
                            None => {
                                m3::chip(ui, Some(icon::INFO), "Not checked", None, None, false);
                            }
                        }
                    });
                    let title = if save.clean_title().is_empty() { "(no name)".to_string() } else { save.clean_title() };
                    m3::text(ui, title, m3::headline_small(), s.on_surface);

                    // progress
                    ui.horizontal(|ui| {
                        match save.percent {
                            Some(p) => {
                                ui.label(egui::RichText::new(percent_text(p)).font(m3::display_small()).color(s.primary));
                                ui.vertical(|ui| {
                                    ui.add_space(6.0);
                                    m3::text(ui, "Story progress", m3::title_small(), s.on_surface);
                                    m3::text(ui, "As the game's load menu shows it", m3::body_small(), s.on_surface_variant);
                                });
                            }
                            None => {
                                m3::text(ui, "This save doesn't store a progress percentage.", m3::body_medium(), s.on_surface_variant);
                            }
                        }
                    });
                    if let Some(p) = save.percent {
                        m3::linear_progress(ui, Some(p / 100.0), None);
                    }
                    ui.add_space(4.0);
                    m3::divider(ui);

                    // everything else
                    let check = save.check.as_ref();
                    let yes_no = |b: bool| if b { "OK" } else { "Doesn't match" };
                    let mut rows: Vec<(&str, &str, String)> = vec![
                        (icon::CALENDAR, "Saved", save.saved_at()),
                        (icon::SAVE, "Slot", format!("{} ({})", slot_label(save), save.slot)),
                        (icon::GAME, "Format", format!("{} — save format version {}", save.platform.label(), save.header.version)),
                        (
                            icon::PICTURE,
                            "Picture",
                            save.image.as_ref().map(|im| im.origin.clone()).unwrap_or_else(|| "None stored in this save".into()),
                        ),
                        (
                            icon::SHIELD,
                            "Checks",
                            match check {
                                Some(c) if c.ok => "Header checksum, integrity trailer, encryption padding, sizes and block index all OK".into(),
                                Some(_) => "At least one check failed: this save may be damaged".into(),
                                None => "Not decrypted, so only the header was checked".into(),
                            },
                        ),
                        (icon::CHECK, "Header checksum", yes_no(save.header.checksum_ok).into()),
                    ];
                    if let Some(c) = check {
                        rows.push((
                            icon::CHECK,
                            "Integrity trailer",
                            match c.tag_ok {
                                Some(t) => yes_no(t).into(),
                                None => "None (unprotected save)".into(),
                            },
                        ));
                        rows.push((icon::CODE, "Save data", format!("{} decrypted · {} code blocks · {} script blocks", human_size(c.decoded_size), c.code_blocks, c.script_blocks)));
                    }
                    rows.push((icon::DOCUMENT, "File size", human_size(save.size)));
                    rows.push((icon::INFO, "Header", format!("flags 0x{:X} · kind {} · mode {}", save.header.flags, save.header.kind, save.header.mode)));
                    if save.other_copies > 0 {
                        rows.push((icon::LIST, "Other copies", format!("{} more (PS5 backup copies or older versions); the best one is shown", save.other_copies)));
                    }
                    rows.push((icon::FOLDER, "File", save.source.clone()));
                    egui::Grid::new("save-detail-grid").num_columns(2).spacing(Vec2::new(16.0, 10.0)).striped(false).show(ui, |ui| {
                        for (ic, k, v) in rows {
                            ui.horizontal(|ui| {
                                m3::glyph(ui, ic, 16.0, s.on_surface_variant);
                                ui.label(egui::RichText::new(k).font(m3::label_large()).color(s.on_surface_variant));
                            });
                            ui.add(egui::Label::new(egui::RichText::new(v).font(m3::body_medium()).color(s.on_surface)).wrap().selectable(true));
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if m3::button(ui, ButtonKind::Filled, None, "Close", true).clicked() {
                        close = true;
                    }
                    if m3::button(ui, ButtonKind::Text, Some(icon::FOLDER_OPEN), "Show in folder", true).clicked() {
                        reveal = true;
                    }
                    if m3::button(ui, ButtonKind::Tonal, Some(icon::PICTURE), "Save Card", true).on_hover_text("Make a picture of this progress to share").clicked() {
                        make_card = true;
                    }
                });
            });
        if reveal {
            ui::reveal_in_explorer(std::path::Path::new(&disk_path(&save.source)));
        }
        if make_card {
            self.card = Some(PictureWindow::save_card(save, ctx));
        }
        if make_card || close || resp.should_close() {
            self.selected = None;
        }
    }
}

fn empty_state(ui: &mut egui::Ui) {
    let s = m3::scheme(ui.ctx());
    ui.add_space(24.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(96.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 48.0, s.secondary_container);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon::PICTURE, m3::icon_font(40.0), s.on_secondary_container);
        ui.add_space(8.0);
        ui.label(egui::RichText::new("No saves open").font(m3::title_large()).color(s.on_surface));
        ui.label(egui::RichText::new("Pick saves found on this PC above, open a zip or a folder, or drop one on this window.").font(m3::body_medium()).color(s.on_surface_variant));
    });
}

/// A save's picture in `rect`, or a placeholder when it has none.
fn paint_picture(p: &egui::Painter, rect: Rect, radius: CornerRadius, tex: Option<&egui::TextureHandle>, save: &SaveInfo, s: &m3::Scheme, big: bool) {
    match tex {
        Some(t) => {
            let uv = cover_uv(t.size_vec2(), rect.size());
            p.add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(t.id(), uv));
        }
        None => {
            p.rect_filled(rect, radius, s.primary_container);
            // a soft second tone, for depth
            let inner = Rect::from_min_max(egui::pos2(rect.center().x, rect.top()), rect.max);
            p.rect_filled(inner, CornerRadius { nw: 0, sw: 0, ne: radius.ne, se: radius.se }, m3::blend(s.primary_container, s.tertiary_container, 0.45));
            let c = rect.center() - Vec2::new(0.0, if big { 12.0 } else { 8.0 });
            p.text(c, Align2::CENTER_CENTER, icon::GAME, m3::icon_font(if big { 48.0 } else { 32.0 }), m3::alpha(s.on_primary_container, 0.75));
            p.text(
                c + Vec2::new(0.0, if big { 44.0 } else { 30.0 }),
                Align2::CENTER_CENTER,
                if save.image.is_some() { "Picture couldn't be shown" } else { "No picture in this save" },
                m3::label_medium(),
                m3::alpha(s.on_primary_container, 0.75),
            );
        }
    }
}

/// One save card: picture, slot, name, progress and date. Clicked = open the details.
fn save_card(ui: &mut egui::Ui, save: &SaveInfo, tex: Option<&egui::TextureHandle>, size: Vec2, img_h: f32) -> egui::Response {
    let s = m3::scheme(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
    let p = ui.painter();
    let r = CornerRadius::same(m3::MD);
    // elevation 1 -> 2 on hover
    p.rect_filled(rect.translate(Vec2::new(0.0, 1.0 + 2.0 * hover)), r, Color32::from_black_alpha(((if s.dark { 70.0 } else { 26.0 }) * (0.6 + 0.4 * hover)) as u8));
    m3::paint_sky(p, rect, m3::MD, resp.hovered());

    let img = Rect::from_min_size(rect.min, Vec2::new(rect.width(), img_h));
    paint_picture(p, img, CornerRadius { nw: m3::MD, ne: m3::MD, sw: 0, se: 0 }, tex, save, &s, false);

    // the slot over the picture
    let label = slot_label(save).to_uppercase();
    let g = p.layout_no_wrap(label, m3::label_small(), s.inverse_on_surface);
    let pill = Rect::from_min_size(img.min + Vec2::new(12.0, 12.0), g.size() + Vec2::new(16.0, 8.0));
    p.rect_filled(pill, CornerRadius::same(m3::SM), m3::alpha(s.inverse_surface, 0.88));
    p.galley(pill.min + Vec2::new(8.0, 4.0), g, s.inverse_on_surface);
    // the checks, top right
    if let Some(c) = &save.check {
        let (bg, fg, ic) = if c.ok { (s.success_container, s.on_success_container, icon::SHIELD) } else { (s.error_container, s.on_error_container, icon::WARNING) };
        let center = egui::pos2(img.right() - 24.0, img.top() + 24.0);
        p.circle_filled(center, 14.0, bg);
        p.text(center, Align2::CENTER_CENTER, ic, m3::icon_font(14.0), fg);
    }

    // name (two lines at most)
    let pad = 16.0;
    let title = if save.clean_title().is_empty() { "(no name)".to_string() } else { save.clean_title() };
    let mut job = egui::text::LayoutJob::simple(title, m3::title_medium(), s.on_surface, rect.width() - pad * 2.0);
    job.wrap.max_rows = 2;
    job.wrap.break_anywhere = false;
    job.wrap.overflow_character = Some('…');
    let tg = ui.painter().layout_job(job);
    let mut y = img.bottom() + 12.0;
    p.galley(egui::pos2(rect.left() + pad, y), tg, s.on_surface);
    y += 54.0;

    // progress
    let bar_l = rect.left() + pad;
    let bar_r = rect.right() - pad;
    match save.percent {
        Some(pc) => {
            p.text(egui::pos2(bar_l, y + 8.0), Align2::LEFT_CENTER, "Story progress", m3::body_small(), s.on_surface_variant);
            p.text(egui::pos2(bar_r, y + 8.0), Align2::RIGHT_CENTER, percent_text(pc), m3::title_small(), s.primary);
            let by = y + 27.0;
            let f = (pc / 100.0).clamp(0.0, 1.0);
            let split = bar_l + (bar_r - bar_l) * f;
            p.rect_filled(Rect::from_min_max(egui::pos2((split + 4.0).min(bar_r), by), egui::pos2(bar_r, by + 4.0)), CornerRadius::same(2), s.secondary_container);
            if f > 0.0 {
                p.rect_filled(Rect::from_min_max(egui::pos2(bar_l, by), egui::pos2(split, by + 4.0)), CornerRadius::same(2), s.primary);
            }
        }
        None => {
            p.text(egui::pos2(bar_l, y + 8.0), Align2::LEFT_CENTER, "No progress stored", m3::body_small(), s.on_surface_variant);
        }
    }
    y += 49.0;

    // date and platform
    p.text(egui::pos2(bar_l + 7.0, y + 8.0), Align2::CENTER_CENTER, icon::CALENDAR, m3::icon_font(14.0), s.on_surface_variant);
    p.text(egui::pos2(bar_l + 21.0, y + 8.0), Align2::LEFT_CENTER, save.saved_at(), m3::body_small(), s.on_surface_variant);
    p.text(egui::pos2(bar_r, y + 8.0), Align2::RIGHT_CENTER, save.platform.label(), m3::label_medium(), s.on_surface_variant);

    // state layer and focus outline
    if hover > 0.0 {
        p.rect_filled(rect, r, m3::alpha(s.on_surface, m3::HOVER * hover));
    }
    if resp.has_focus() {
        p.rect_stroke(rect, r, Stroke::new(2.0, s.primary), StrokeKind::Outside);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Show everything in this save")
}
