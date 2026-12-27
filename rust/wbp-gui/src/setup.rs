//! The first-time setup (Java `SetupWizard`), shown once on a fresh install: Npcap, the Biscuit link, which bags to
//! watch, then start. Every step can be skipped; everything here can be changed later on Home and Settings.

use eframe::egui::{self, Pos2, RichText, Sense, Vec2};
use wbp_core::bags::BagKind;

use crate::app::PupApp;
use crate::draw;
use crate::pup_art::{Ears, Face, Tail};
use crate::theme::rgb;
use crate::widgets;

const STEPS: [(&str, &str); 4] = [
    ("Npcap", "Lets the pup see the game"),
    ("Biscuit link", "Where your posts go"),
    ("Bags to watch", "White bags, and more if you like"),
    ("All set!", "Start watching"),
];
const TITLES: [&str; 4] = [
    "Install Npcap",
    "Connect to Biscuit",
    "Bags to watch",
    "All set!",
];
const KINDS: [BagKind; 7] = [
    BagKind::White,
    BagKind::Red,
    BagKind::Orange,
    BagKind::Gold,
    BagKind::Egg,
    BagKind::Cyan,
    BagKind::Blue,
];

/// Shown on a fresh install (until it's finished, skipped, or you pick a page).
pub fn wanted(app: &PupApp) -> bool {
    app.settings.get_or("setup.done", "") != "true" && !app.settings.flag("autostart", false)
}

fn good(ui: &mut egui::Ui, t: &str) {
    ui.label(
        RichText::new(format!("✔ {t}"))
            .font(draw::bold(13.0))
            .color(rgb(0x2E9E68)),
    );
}

fn done(app: &mut PupApp) {
    app.settings.set("setup.done", "true");
    app.save_settings();
    app.ui_state.setup = None;
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let step = app.ui_state.setup.unwrap_or(0);
    let w = ui.available_width().min(820.0);
    let mut go: Option<usize> = None;
    let mut finish = false;
    let mut start = false;
    ui.add_space(30.0);
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
        widgets::card(ui, &pal, w, true, |ui| {
            ui.horizontal_top(|ui| {
                // the pup and the steps
                ui.vertical(|ui| {
                    ui.set_width(220.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(96.0), Sense::hover());
                    let t = app.started().elapsed().as_millis();
                    let face = if t % 4300 < 140 { Face::Closed } else { Face::Open };
                    let tail = if (t / 380).is_multiple_of(2) { Tail::Up } else { Tail::Side };
                    let month = chrono::Datelike::month(&chrono::Local::now());
                    app.pics.pup(ui, (face, Ears::Up, tail), month, r);
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
                    ui.add_space(14.0);
                    for (k, (name, sub)) in STEPS.iter().enumerate() {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(210.0, 44.0), Sense::hover());
                        let p = ui.painter();
                        let c = Pos2::new(r.left() + 14.0, r.top() + 14.0);
                        let (fill, ink) = if k < step {
                            (pal.mint_ink, egui::Color32::WHITE)
                        } else if k == step {
                            (pal.primary, egui::Color32::WHITE)
                        } else {
                            (pal.line, pal.muted)
                        };
                        p.circle_filled(c, 12.0, fill);
                        p.text(c, egui::Align2::CENTER_CENTER, if k < step { "✔".to_string() } else { (k + 1).to_string() }, draw::bold(12.0), ink);
                        p.text(Pos2::new(r.left() + 36.0, r.top() + 4.0), egui::Align2::LEFT_TOP, *name, draw::bold(13.5), if k == step { pal.ink } else { pal.muted });
                        p.text(Pos2::new(r.left() + 36.0, r.top() + 22.0), egui::Align2::LEFT_TOP, *sub, draw::text(11.5), pal.muted);
                    }
                });
                let (line, _) = ui.allocate_exact_size(Vec2::new(1.0, 330.0), Sense::hover());
                ui.painter().rect_filled(line, 0.0, pal.line);
                ui.add_space(26.0);
                ui.vertical(|ui| {
                    ui.set_min_height(330.0);
                    ui.label(RichText::new(format!("STEP {} OF {}", step + 1, STEPS.len())).font(draw::bold(12.0)).color(pal.muted));
                    ui.add_space(8.0);
                    ui.label(RichText::new(TITLES[step]).font(draw::heavy(26.0)).color(pal.ink));
                    ui.add_space(12.0);
                    let npcap = wbp_app::doctor::npcap_installed();
                    let text = |ui: &mut egui::Ui, t: &str| ui.label(RichText::new(t).font(draw::text(14.0)).color(pal.muted));
                    match step {
                        0 => {
                            text(ui, "The pup reads the game's network traffic to see bags drop, and that needs Npcap. Install it from npcap.com and tick WinPcap API-compatible mode while installing.");
                            ui.add_space(14.0);
                            if npcap {
                                good(ui, "Npcap is installed and ready");
                            } else if widgets::chips(ui, &pal, &["Open npcap.com"], 1).is_some() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab("https://npcap.com/#download"));
                            }
                        }
                        1 => {
                            text(ui, "In the Femcore Discord, type /pup link. Biscuit sends you a link: paste it here and your white bags, badges and deaths go to the guild. A Discord webhook works too.");
                            ui.add_space(16.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.ui_state.webhook)
                                    .hint_text("Paste your link here")
                                    .desired_width(f32::INFINITY)
                                    .margin(egui::Margin::symmetric(10, 7)),
                            );
                            ui.add_space(12.0);
                            if npcap {
                                good(ui, "Npcap is installed and working");
                            }
                        }
                        2 => {
                            text(ui, "The pup barks when one of these drops. White bags are on to start with; you can change this any time on Home.");
                            ui.add_space(14.0);
                            egui::Grid::new("setup-bags").num_columns(2).spacing(Vec2::new(24.0, 6.0)).show(ui, |ui| {
                                for (k, kind) in KINDS.iter().enumerate() {
                                    let key = crate::live::bag_key(*kind);
                                    let mut on = app.settings.flag(&key, kind.default_on());
                                    if ui.checkbox(&mut on, RichText::new(format!("{} bags", kind.name())).font(draw::text(13.5)).color(pal.ink)).changed() {
                                        // the boosted bag of the same colour goes with it
                                        for b in BagKind::ALL.into_iter().filter(|b| b.colour() == *kind) {
                                            app.settings.set(&crate::live::bag_key(b), on.to_string());
                                        }
                                        app.save_settings();
                                        app.posting_changed();
                                    }
                                    if k % 2 == 1 {
                                        ui.end_row();
                                    }
                                }
                            });
                        }
                        _ => {
                            text(ui, "That's everything! Press Start watching, then play. The pup barks when a bag you're watching drops.");
                            ui.add_space(14.0);
                            let mut auto = app.settings.flag("autostart", false);
                            if widgets::switch(ui, &pal, &mut auto, "Start watching when the app opens") {
                                app.settings.set("autostart", auto.to_string());
                                app.save_settings();
                            }
                        }
                    }
                    ui.add_space(24.0);
                    ui.horizontal(|ui| {
                        if step > 0 && widgets::chips(ui, &pal, &["Back"], 1).is_some() {
                            go = Some(step - 1);
                        }
                        let last = step == STEPS.len() - 1;
                        if widgets::chips(ui, &pal, &[if last { "Not yet" } else { "Skip for now" }], 1).is_some() {
                            if last {
                                finish = true;
                            } else {
                                go = Some(step + 1);
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::big_button(ui, &pal, if last { "Start watching" } else { "Next" }).clicked() {
                                if step == 1 && !app.ui_state.webhook.trim().is_empty() {
                                    let link = app.ui_state.webhook.trim().to_string();
                                    app.settings.set("webhook.url", link);
                                    app.save_settings();
                                    app.note("*boop* saved your link! Send a test post from Settings any time.".into());
                                }
                                if last {
                                    start = true;
                                    finish = true;
                                } else {
                                    go = Some(step + 1);
                                }
                            }
                        });
                    });
                });
            });
        });
    });
    if let Some(s) = go {
        app.ui_state.setup = Some(s.min(STEPS.len() - 1));
    }
    if start && !app.is_watching() {
        app.start_watching();
    }
    if finish {
        done(app);
    }
}

/// The step to open on: past Npcap when it's already there.
pub fn first_step() -> usize {
    if wbp_app::doctor::npcap_installed() {
        1
    } else {
        0
    }
}
