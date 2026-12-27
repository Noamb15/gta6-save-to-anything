//! The consoles on the "Auto Sync" page: a jailbroken PS5 and an Xbox. Each has a switch, says what it is doing in
//! plain words, and for everything that can go wrong the steps that help and the button for them.

use crate::m3::{self, icon, ButtonKind, CardKind, Tone};
use crate::ui;
use eframe::egui::{self, Align, Layout, RichText, Vec2};
use gta6save::auto_sync::{AutoSync, Command, Console, View};
use gta6save::consoles::{Fix, Kind, State};
use gta6save::{garlic, xbox, xbox_code};

/// The picture guides on the website.
const GUIDE: &str = "https://noamb15.github.io/gta6-save-to-anything/faq.html";

#[derive(Default)]
pub struct Cards {
    /// what is typed into the address field; None: what is saved
    typed: Option<String>,
}

impl Cards {
    /// Where it was drawn.
    pub fn ui(&mut self, ui: &mut egui::Ui, sync: &AutoSync, v: &View) -> egui::Rect {
        let s = m3::scheme(ui.ctx());
        m3::card(ui, CardKind::Outlined, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            m3::text(ui, "My consoles", m3::title_medium(), s.on_surface);
            self.console(ui, sync, v, Kind::Ps5);
            m3::divider(ui);
            self.console(ui, sync, v, Kind::Xbox);
        })
        .response
        .rect
    }

    fn console(&mut self, ui: &mut egui::Ui, sync: &AutoSync, v: &View, kind: Kind) {
        let s = m3::scheme(ui.ctx());
        let (c, title, what, guide) = match kind {
            Kind::Ps5 => (&v.ps5, "PS5 (jailbroken)", "Your PS5 and this PC get each other's new saves by themselves, over your home Wi-Fi. It needs Garlic SaveMgr on the PS5.", "#auto-sync-ps5"),
            Kind::Xbox => (&v.xbox, "Xbox (BETA)", "Your Xbox and this PC get each other's new saves by themselves, through your Xbox cloud saves. No jailbreak.", "#auto-sync-xbox"),
        };
        ui.horizontal(|ui| {
            m3::text(ui, title, m3::title_small(), s.on_surface);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.push_id(title, |ui| {
                    if let Some(i) = m3::segmented(ui, &["Off", "On"], c.on as usize, v.on) {
                        sync.send(Command::Console(kind, i == 1));
                    }
                });
                if m3::button(ui, ButtonKind::Text, Some(icon::PICTURE), "Tutorial (pictures included)", true).clicked() {
                    ui::open_url(&format!("{GUIDE}{guide}"));
                }
            });
        });
        m3::text(ui, what, m3::body_small(), s.on_surface_variant);
        if !v.on {
            m3::text(ui, "Turn on Sync my saves first.", m3::body_small(), s.primary);
            return;
        }
        if !c.on {
            return;
        }
        match kind {
            Kind::Ps5 => self.address(ui, sync, c),
            Kind::Xbox => {
                let how = if xbox::app_installed() { "Sign in to the Xbox app on this PC first, with the account you play GTA VI on." } else { "You sign in with a code, once each time you open this app." };
                let risk = if xbox::app_installed() { "It uses Xbox Live in a way Microsoft doesn't officially support, so use it at your own risk." } else { gta6save::xbox_code::WARNING };
                m3::text(ui, format!("{how} {risk}"), m3::body_small(), s.on_surface_variant);
            }
        }
        self.state(ui, sync, kind, c);
        if !c.missing.is_empty() && matches!(c.state, State::Ready | State::Sending) {
            m3::text(
                ui,
                format!(
                    "Not on {}: {}. A save only goes into a slot that already has one there. To get these too, make a save in that slot there and quit the game. Then I ask which save to keep: pick the one from this PC.",
                    kind.yours(),
                    c.missing.join(", ")
                ),
                m3::body_small(),
                s.on_surface_variant,
            );
        }
    }

    /// What to do on the PS5, and where its address goes.
    fn address(&mut self, ui: &mut egui::Ui, sync: &AutoSync, c: &Console) {
        let s = m3::scheme(ui.ctx());
        m3::text(ui, "1.  Open Garlic SaveMgr on your PS5. This comes first, every time you restart the PS5.", m3::body_medium(), s.on_surface);
        m3::text(ui, "2.  Type your PS5's address here. On the PS5: Settings, Network, Connection Status, View Connection Status, \"IPv4 Address\".", m3::body_medium(), s.on_surface);
        let mut text = self.typed.clone().unwrap_or_else(|| c.address.clone());
        let new = text.trim() != c.address;
        let ok = garlic::address(&text).is_ok();
        ui.horizontal(|ui| {
            let edit = egui::Frame::new().fill(s.surface_container_lowest).stroke(egui::Stroke::new(1.0, s.outline_variant)).corner_radius(8.0).inner_margin(egui::Margin::symmetric(14, 9)).show(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .hint_text(RichText::new("192.168.1.20").font(m3::body_large()).color(s.on_surface_variant))
                        .char_limit(60)
                        .frame(egui::Frame::NONE)
                        .font(m3::title_medium())
                        .text_color(s.on_surface)
                        .desired_width(210.0),
                )
            });
            let enter = edit.inner.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if edit.inner.changed() {
                self.typed = Some(text.clone());
            }
            if (m3::button(ui, if new { ButtonKind::Filled } else { ButtonKind::Tonal }, Some(icon::LINK), "Connect", !text.trim().is_empty()).clicked() || enter) && !text.trim().is_empty() {
                if new {
                    sync.send(Command::Address(text.trim().to_string()));
                } else {
                    sync.send(Command::Fix(Kind::Ps5, Fix::TryAgain));
                }
                self.typed = None;
            }
            if new && ok {
                m3::text(ui, "Press Connect", m3::body_small(), s.on_surface_variant);
            }
        });
    }

    fn state(&self, ui: &mut egui::Ui, sync: &AutoSync, kind: Kind, c: &Console) {
        let s = m3::scheme(ui.ctx());
        let ps5 = kind == Kind::Ps5;
        match &c.state {
            State::Looking => {
                if let Some(w) = xbox_code::waiting().filter(|_| !ps5) {
                    ui::sign_in_code(ui, &w);
                } else if ps5 {
                    m3::banner(ui, Tone::Info, "Talking to your PS5…", "Reading all its saves can take a minute. Leave the PS5 on.");
                } else {
                    m3::banner(ui, Tone::Info, "Looking at your Xbox cloud saves…", "This can take a minute.");
                }
            }
            State::Playing => m3::banner(ui, Tone::Info, "GTA VI is open on your PS5", "Save in the game and quit it when you're done. The new save comes here by itself about half a minute later."),
            State::Ready => {
                let stay = if ps5 { "Leave Garlic SaveMgr open on the PS5." } else { "New saves are found about a minute after you quit the game on the Xbox." };
                m3::banner(ui, Tone::Success, &format!("Connected: {}", c.who), &format!("{} saves, read at {}. {stay}", c.saves, c.read));
            }
            State::Sending => m3::banner(ui, Tone::Info, &format!("Putting the new save on {}…", kind.yours()), &format!("Don't start GTA VI on {} yet. This takes a minute or two.", kind.yours())),
            State::Pick(players) => {
                m3::banner(ui, Tone::Warning, "Whose saves do you want to sync?", "More than one player on this PS5 has GTA VI saves. Pick yours. Nobody else's saves are touched.");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    for p in players {
                        if m3::button(ui, ButtonKind::Tonal, Some(icon::GAME), &p.label(), true).clicked() {
                            sync.send(Command::Player(p.clone()));
                        }
                    }
                });
            }
            State::Trouble(t) => {
                let mut text = t.steps.iter().enumerate().map(|(i, s)| if t.steps.len() > 1 { format!("{}.  {s}", i + 1) } else { s.clone() }).collect::<Vec<_>>().join("\n");
                if !t.detail.is_empty() {
                    text = format!("{text}\n\n{}", t.detail);
                }
                m3::banner(ui, if t.fix == Fix::TryAgain { Tone::Error } else { Tone::Warning }, &t.title, &text);
                ui.horizontal(|ui| {
                    let (ic, label) = match t.fix {
                        Fix::Address => return, // the field above
                        Fix::TryAgain => (icon::REFRESH, "Try again"),
                        Fix::TurnOnWatcher => (icon::CHECK, "Turn it on for me"),
                        Fix::SignIn => (icon::LINK, "Get a code"),
                    };
                    if m3::button(ui, ButtonKind::Tonal, Some(ic), label, true).clicked() {
                        sync.send(Command::Fix(kind, t.fix));
                    }
                    if !t.detail.is_empty() && m3::button(ui, ButtonKind::Text, Some(icon::OPEN_EXTERNAL), "Tell me on GitHub", true).clicked() {
                        ui::open_url(&format!("{}/issues", ui::REPO_URL));
                    }
                });
                if c.saves > 0 {
                    m3::text(ui, format!("Your other saves keep syncing meanwhile. {} was last read at {}.", if ps5 { "The PS5" } else { "The Xbox" }, c.read), m3::body_small(), s.on_surface_variant);
                }
            }
        }
    }
}
