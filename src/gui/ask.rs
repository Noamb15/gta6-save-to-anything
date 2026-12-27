//! Auto Sync's question: a small window in the corner of the screen, "You closed VODKA. Put this save into Victory too?".
//! A program of its own (this one, started with `--ask`), so it also works while the app's window is closed. It gets
//! the question as a line on stdin, prints the answer ("sync", "later" or "open"), and then gets how the sync went.

use crate::m3::{self, icon, ButtonKind, CardKind};
use crate::ui;
use eframe::egui::{self, Align, Layout, Margin, RichText, Vec2};
use gta6save::auto_sync::Question;
use crate::ui::Settings;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const WIDTH: f32 = 480.0;
/// How many saves are named.
const NAMED: usize = 4;
/// How long the result stays on screen, by whether it worked.
const STAY: [Duration; 2] = [Duration::from_secs(12), Duration::from_secs(4)];

enum Now {
    Asking,
    Syncing,
    Done(bool, String, Instant),
}

struct Ask {
    q: Question,
    rx: mpsc::Receiver<Option<(bool, String)>>,
    now: Now,
    placed: bool,
    said: bool,
    test: Option<Test>,
}

/// GTA6SAVE_ASK_TEST="<picture prefix>|<answer>": takes a picture of each step and answers by itself.
struct Test {
    prefix: String,
    answer: String,
    since: Instant,
    shot: usize,
}

fn say(answer: &str) {
    use std::io::Write;
    let mut o = std::io::stdout();
    let _ = writeln!(o, "{answer}");
    let _ = o.flush();
}

impl Ask {
    fn answer(&mut self, ctx: &egui::Context, a: &str) {
        if !self.said {
            self.said = true;
            say(a);
        }
        if a == "sync" {
            self.now = Now::Syncing;
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn drive(&mut self, ctx: &egui::Context) {
        let Some(t) = &mut self.test else { return };
        ctx.request_repaint_after(Duration::from_millis(100));
        let step = match self.now {
            Now::Asking => 1,
            Now::Syncing => return,
            Now::Done(..) => 2,
        };
        let wait = Duration::from_millis(1200);
        if t.shot < step && t.since.elapsed() > wait {
            t.shot = step;
            t.since = Instant::now();
            let file = PathBuf::from(format!("{}{step}.png", t.prefix));
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let _ = ui::save_png(Path::new(&file), &img);
            })));
        } else if t.shot == 1 && step == 1 && t.since.elapsed() > wait {
            let a = t.answer.clone();
            self.answer(ctx, &a);
        }
    }
}

impl eframe::App for Ask {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        match self.rx.try_recv() {
            Ok(Some((ok, text))) => self.now = Now::Done(ok, text, Instant::now()),
            // the app that asked is gone
            Ok(None) | Err(mpsc::TryRecvError::Disconnected) if !matches!(self.now, Now::Done(..)) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
        if let Now::Done(ok, _, at) = &self.now {
            let left = STAY[*ok as usize].saturating_sub(at.elapsed());
            if left.is_zero() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(left);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.said {
            self.said = true;
            say("later");
        }
        self.drive(&ctx);

        let s = m3::scheme(&ctx);
        let mut pressed = None;
        let out = egui::CentralPanel::default().frame(egui::Frame::new().fill(s.surface_container).stroke(egui::Stroke::new(1.0, s.outline_variant)).inner_margin(Margin::same(20))).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
            ui.horizontal(|ui| {
                m3::glyph(ui, icon::SYNC, 22.0, s.primary);
                m3::text(ui, self.q.title.as_str(), m3::title_large(), s.on_surface);
            });
            m3::card(ui, CardKind::Outlined, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (name, what) in self.q.saves.iter().take(NAMED) {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(what).font(m3::body_small()).color(s.on_surface_variant));
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(egui::Label::new(RichText::new(name).font(m3::title_small()).color(s.on_surface)).truncate());
                            });
                        });
                    });
                }
                if self.q.saves.len() > NAMED {
                    m3::text(ui, format!("and {} more", self.q.saves.len() - NAMED), m3::body_small(), s.on_surface_variant);
                }
            });
            match &self.now {
                Now::Asking => {
                    m3::text(ui, self.q.text.as_str(), m3::body_medium(), s.on_surface_variant);
                    ui.horizontal(|ui| {
                        let (ic, yes, answer) = if self.q.choose { (icon::CHECK, "Open the app", "open") } else { (icon::SYNC, "Sync", "sync") };
                        if m3::button(ui, ButtonKind::Filled, Some(ic), yes, true).clicked() {
                            pressed = Some(answer);
                        }
                        if m3::button(ui, ButtonKind::Text, None, "Not now", true).clicked() {
                            pressed = Some("later");
                        }
                    });
                }
                Now::Syncing => {
                    let slow = self.q.text.contains("your PS5") || self.q.text.contains("your Xbox");
                    m3::text(ui, if slow { "Syncing… A console takes a minute or two. Don't start the game on it yet." } else { "Syncing…" }, m3::body_medium(), s.on_surface_variant);
                    m3::linear_progress(ui, None, None);
                }
                Now::Done(ok, text, _) => {
                    m3::text(ui, text.as_str(), m3::body_medium(), if *ok { s.primary } else { s.error });
                }
            }
            ui.cursor().top() - ui.max_rect().top() - ui.spacing().item_spacing.y
        });
        if let Some(a) = pressed {
            self.answer(&ctx, a);
            ctx.request_repaint();
        }
        // as high as what is in it, in the bottom right corner above the taskbar
        let size = Vec2::new(WIDTH, (out.inner + 42.0).ceil());
        let (have, screen) = ctx.input(|i| (i.content_rect().size(), i.viewport().monitor_size));
        if (have.y - size.y).abs() > 1.0 || !self.placed {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            if let Some(m) = screen.filter(|_| std::env::var_os("GTA6SAVE_TEST_POS").is_none()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(m.x - size.x - 16.0, m.y - size.y - 64.0)));
            }
            self.placed = true;
        }
    }
}

pub fn run(title: &str, icon: &[u8]) -> eframe::Result {
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    let Some(q) = Question::from_line(&line) else { return Ok(()) };
    let test = std::env::var("GTA6SAVE_ASK_TEST").ok().and_then(|v| {
        let (p, a) = v.split_once('|')?;
        Some(Test { prefix: p.into(), answer: a.into(), since: Instant::now(), shot: 0 })
    });
    let theme = m3::Theme::from_key(&Settings::load("settings-ui.json").get("theme"));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([WIDTH, 230.0])
        .with_resizable(false)
        .with_decorations(false)
        .with_always_on_top()
        .with_active(false)
        .with_icon(egui::IconData { rgba: icon.to_vec(), width: 64, height: 64 });
    if let Some((x, y)) = std::env::var("GTA6SAVE_TEST_POS").ok().and_then(|p| p.split_once(',').and_then(|(x, y)| Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?)))) {
        viewport = viewport.with_position([x, y]);
    }
    eframe::run_native(
        title,
        eframe::NativeOptions { viewport, ..Default::default() },
        Box::new(move |cc| {
            ui::setup(&cc.egui_ctx, theme);
            let (tx, rx) = mpsc::channel();
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                let mut line = String::new();
                let _ = std::io::stdin().lock().read_line(&mut line);
                let r = serde_json::from_str::<serde_json::Value>(&line).ok();
                let _ = tx.send(r.map(|v| (v["ok"].as_bool().unwrap_or(false), v["text"].as_str().unwrap_or("").to_string())));
                ctx.request_repaint();
            });
            Ok(Box::new(Ask { q, rx, now: Now::Asking, placed: false, said: false, test }))
        }),
    )
}
