//! The consoles on the "Auto Sync" page: a jailbroken PS5, a normal PS5 and an Xbox. Each has a switch, says what it is doing in
//! plain words, and for everything that can go wrong the steps that help and the button for them.

use crate::m3::{self, icon, ButtonKind, CardKind, Tone};
use crate::ui;
use eframe::egui::{self, Align, Layout, RichText, Vec2};
use gta6save::auto_sync::{AutoSync, Command, Console, View};
use gta6save::consoles::{Fix, Kind, State};
use gta6save::{garlic, garlic_saves, normal_ps5, xbox, xbox_code};

/// The picture guides on the website.
const GUIDE: &str = "https://noamb15.github.io/gta6-save-to-anything/faq.html";

#[derive(Default)]
pub struct Cards {
    /// what is typed into the address field; None: what is saved
    typed: Option<String>,
    /// the same for the normal PS5: its account ID and its address
    account: Option<String>,
    normal: Option<String>,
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
            self.console(ui, sync, v, Kind::NormalPs5);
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
            Kind::NormalPs5 => (&v.normal, "PS5 (no jailbreak, experimental)", "Your PS5's saves come to this PC when you press Sync my PS5. Saves only go from the PS5 to this PC.", "#auto-sync-normal-ps5"),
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
            Kind::NormalPs5 => return self.normal(ui, sync, c),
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
            let edit = field(ui, &mut text, "192.168.1.20", 210.0);
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if edit.changed() {
                self.typed = Some(text.clone());
            }
            if (m3::button(ui, if new { ButtonKind::Filled } else { ButtonKind::Tonal }, Some(icon::LINK), "Connect", !text.trim().is_empty()).clicked() || enter) && !text.trim().is_empty() {
                if new {
                    sync.send(Command::Address(Kind::Ps5, text.trim().to_string()));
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

    /// The normal PS5: what is needed once, and the button that starts it.
    fn normal(&mut self, ui: &mut egui::Ui, sync: &AutoSync, c: &Console) {
        let s = m3::scheme(ui.ctx());
        let kind = Kind::NormalPs5;
        // while it works, only what it does is shown
        if matches!(c.state, State::Busy(..) | State::Press | State::Code(_) | State::Pick(_) | State::Looking) {
            return self.state(ui, sync, kind, c);
        }
        // how it went comes first: below the steps it could be out of sight
        self.state(ui, sync, kind, c);
        m3::banner(ui, Tone::Warning, "Experimental: not tested on a real PS5 yet", "It may not work. Back up your PS5 saves first, for example with PS Plus. If something goes wrong, or if it works, please tell me on GitHub.");
        m3::text(ui, "1.  Connect GarlicSaves, once. This free website unlocks your PS5 saves, so they are sent there. You need an account on it.", m3::body_medium(), s.on_surface);
        let connect = matches!(&c.state, State::Trouble(t) if t.fix == Fix::Connect);
        ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 40.0), Layout::left_to_right(Align::Center), |ui| match &c.garlic.name {
            Some(name) if !connect => {
                m3::text(ui, if name.is_empty() { "Connected".to_string() } else { format!("Connected as {name}") }, m3::title_small(), s.primary);
                if m3::button(ui, ButtonKind::Text, None, "Disconnect", true).clicked() {
                    sync.send(Command::Fix(kind, Fix::Disconnect));
                }
            }
            _ => {
                if m3::button(ui, ButtonKind::Filled, Some(icon::LINK), "Connect GarlicSaves", true).clicked() {
                    sync.send(Command::Fix(kind, Fix::Connect));
                }
            }
        });
        m3::text(ui, "2.  Type your PSN account ID, once. It's the 16 letters and digits of your profile on garlicsaves.com.", m3::body_medium(), s.on_surface);
        let mut account = self.account.clone().unwrap_or_else(|| c.account.clone());
        ui.horizontal(|ui| {
            if field(ui, &mut account, "0123456789abcdef", 260.0).changed() {
                self.account = Some(account.clone());
            }
            if !account.trim().is_empty() && !normal_ps5::is_account(&account) {
                m3::text(ui, "16 letters and digits (0-9, a-f)", m3::body_small(), s.on_surface_variant);
            }
        });
        m3::text(ui, "3.  Turn on your PS5, quit GTA VI and stay on the home screen. I look for the PS5 by myself. Only if I can't find it, type its address here:", m3::body_medium(), s.on_surface);
        let mut address = self.normal.clone().unwrap_or_else(|| c.address.clone());
        if field(ui, &mut address, "192.168.1.20", 210.0).changed() {
            self.normal = Some(address.clone());
        }
        m3::text(ui, "4.  Press the button. When I say so, press the power button on the PS5 once. The PS5 restarts at the end.", m3::body_medium(), s.on_surface);
        let ready = c.garlic.name.is_some() && !connect && normal_ps5::is_account(&account);
        if m3::button(ui, if ready { ButtonKind::Filled } else { ButtonKind::Tonal }, Some(icon::SYNC), "Sync my PS5", ready).clicked() {
            // what was typed goes first
            sync.send(Command::Account(account.trim().to_string()));
            sync.send(Command::Address(kind, address.trim().to_string()));
            sync.send(Command::Fix(kind, Fix::Sync));
            (self.account, self.normal) = (None, None);
        }
        m3::text(ui, "GarlicSaves and GarlicTransfer are by earthonion. Thank you!", m3::body_small(), s.on_surface_variant);
    }

    fn state(&self, ui: &mut egui::Ui, sync: &AutoSync, kind: Kind, c: &Console) {
        let s = m3::scheme(ui.ctx());
        let ps5 = kind != Kind::Xbox;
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
            State::Idle => {}
            State::Busy(what, more) => {
                m3::banner(ui, Tone::Info, what, more);
                stop(ui, sync, kind);
            }
            State::Press => {
                m3::banner(ui, Tone::Warning, "Press the power button on your PS5 now", "Press it once, on the PS5 itself, until it beeps. Don't hold it. The PS5 waits about 5 minutes for it.");
                stop(ui, sync, kind);
            }
            State::Code(code) => garlic_code(ui, sync, code),
            State::Playing => m3::banner(ui, Tone::Info, "GTA VI is open on your PS5", "Save in the game and quit it when you're done. The new save comes here by itself about half a minute later."),
            State::Ready if kind == Kind::NormalPs5 => {
                m3::banner(ui, Tone::Success, &format!("Synced: {}", c.who), &format!("{} saves came from your PS5 at {}. Press Sync my PS5 again after you play on it.", c.saves, c.read));
            }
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
                            sync.send(Command::Player(kind, p.clone()));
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
                        // the big buttons below
                        Fix::Connect | Fix::Sync | Fix::Disconnect => return,
                    };
                    if m3::button(ui, ButtonKind::Tonal, Some(ic), label, true).clicked() {
                        sync.send(Command::Fix(kind, t.fix));
                    }
                    if c.garlic.waiting && m3::button(ui, ButtonKind::Text, None, "Copy from the PS5 again", true).clicked() {
                        sync.send(Command::Fix(kind, Fix::Sync));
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

/// A text field.
fn field(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) -> egui::Response {
    let s = m3::scheme(ui.ctx());
    egui::Frame::new()
        .fill(s.surface_container_lowest)
        .stroke(egui::Stroke::new(1.0, s.outline_variant))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text(RichText::new(hint).font(m3::body_large()).color(s.on_surface_variant))
                    .char_limit(60)
                    .frame(egui::Frame::NONE)
                    .font(m3::title_medium())
                    .text_color(s.on_surface)
                    .desired_width(width),
            )
        })
        .inner
}

fn stop(ui: &mut egui::Ui, sync: &AutoSync, kind: Kind) {
    if m3::button(ui, ButtonKind::Text, Some(icon::CLOSE), "Stop", true).clicked() {
        sync.send(Command::Stop(kind));
    }
}

/// The code while garlicsaves.com waits for the person's OK.
fn garlic_code(ui: &mut egui::Ui, sync: &AutoSync, w: &garlic_saves::Code) {
    let s = m3::scheme(ui.ctx());
    m3::card(ui, CardKind::Elevated, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        m3::text(ui, "Your GarlicSaves code", m3::title_medium(), s.on_surface);
        ui.label(RichText::new(&w.code).font(m3::bold(40.0)).color(s.primary));
        m3::text(ui, "1.  Open the page with the button below and sign in to GarlicSaves.", m3::body_medium(), s.on_surface);
        m3::text(ui, "2.  Check that it shows the same code, and approve \"GTA 6 Save to Anything\".", m3::body_medium(), s.on_surface);
        m3::text(ui, "3.  Come back here. The app goes on by itself.", m3::body_medium(), s.on_surface);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if m3::button(ui, ButtonKind::Filled, Some(icon::OPEN_EXTERNAL), "Open garlicsaves.com", true).clicked() {
                ui::open_url(&w.url);
            }
            if m3::button(ui, ButtonKind::Tonal, Some(icon::FILE), "Copy the code", true).clicked() {
                ui.ctx().copy_text(w.code.clone());
            }
            if m3::button(ui, ButtonKind::Text, None, "Cancel", true).clicked() {
                sync.send(Command::Stop(Kind::NormalPs5));
            }
        });
    });
}
