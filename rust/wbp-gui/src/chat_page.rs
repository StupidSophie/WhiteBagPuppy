//! Chat: this session's chat, filtered by kind and searched (the Java's `ChatPanel`), and Players: who's in view on
//! your map with what they wear, your party first, and who left or died near you (its `PlayersPage`).

use eframe::egui::{self, Color32, RichText, Sense, Vec2};
use wbp_core::chat::Kind;
use wbp_core::players::Thing;

use crate::app::PupApp;
use crate::draw::{self, Pictures};
use crate::fights::{gear_row, sprite, thousands};
use crate::theme::{rgb, Palette};
use crate::widgets;

type Files = std::sync::Arc<std::sync::OnceLock<wbp_items::GameFiles>>;

const FILTERS: [&str; 5] = ["All", "Guild", "Party", "Whispers", "NPCs"];

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    match app.ui_state.chat_tab {
        0 => chat(app, ui),
        1 => trades(app, ui),
        _ => players(app, ui),
    }
}

/// Chat > Trades (Java `MoreTabs.TradesPage`): every trade you finished, newest first, from trade-log.txt.
fn trades(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let all = wbp_core::tradelog::read(&crate::live::data_dir(&app.settings).join("trade-log.txt"));
    let files = app.files.clone();
    let name = |id: i32| {
        files
            .get()
            .map_or(format!("Item #{id}"), |g| g.items.info(id).name)
    };
    let w = ui.available_width();
    widgets::card(ui, &pal, w, true, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "chat", "Trades");
            if !all.is_empty() {
                widgets::hint(
                    ui,
                    &pal,
                    &format!(
                        "{} {}",
                        all.len(),
                        if all.len() == 1 { "trade" } else { "trades" }
                    ),
                );
            }
        });
        ui.add_space(8.0);
        if all.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "Every trade you finish is written down here: who with, what you gave and what you got (with each item's rarity). It's kept in trade-log.txt next to the app.",
            );
            return;
        }
        for t in all.iter().rev().take(40) {
            let when = chrono::DateTime::from_timestamp(t.at, 0)
                .map(|d| {
                    d.with_timezone(&chrono::Local)
                        .format("%-d %b, %-I:%M %p")
                        .to_string()
                })
                .unwrap_or_default();
            let who = if t.partner.is_empty() {
                "someone"
            } else {
                t.partner.as_str()
            };
            ui.label(
                egui::RichText::new(format!("{when}   with {who}"))
                    .font(draw::text(12.5))
                    .color(pal.muted),
            );
            ui.add_space(4.0);
            for (label, side) in [("Gave", &t.gave), ("Got", &t.got)] {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(label)
                            .font(draw::bold(13.0))
                            .color(pal.ink),
                    );
                    if side.is_empty() {
                        ui.label(
                            egui::RichText::new("nothing")
                                .font(draw::text(13.0))
                                .color(pal.ink),
                        );
                    } else {
                        let e = wbp_core::lootlog::Entry {
                            items: side.iter().map(|(id, _)| *id).collect(),
                            rarity: side.iter().map(|(_, r)| *r as i32).collect(),
                            ..Default::default()
                        };
                        crate::loot_pages::item_strip(app, ui, &e, usize::MAX);
                    }
                });
                if !side.is_empty() {
                    widgets::hint(
                        ui,
                        &pal,
                        &side
                            .iter()
                            .map(|(id, _)| name(*id))
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                }
                ui.add_space(4.0);
            }
            ui.add_space(10.0);
        }
    });
}

fn chat(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    ui.horizontal(|ui| {
        if let Some(i) = widgets::chips(ui, &pal, &FILTERS, app.ui_state.chat_filter) {
            app.ui_state.chat_filter = i;
        }
    });
    ui.add(
        egui::TextEdit::singleline(&mut app.ui_state.chat_search)
            .hint_text("Search chat")
            .desired_width(260.0)
            .margin(egui::Margin::symmetric(10, 7)),
    );
    ui.add_space(8.0);
    // chat pings: a chime for your name, whispers and your own words
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Ping me for:")
                .font(draw::bold(13.0))
                .color(pal.ink),
        );
        let saved = pings(&app.settings).words_text();
        let text = app.ui_state.ping_words.get_or_insert(saved);
        let r = ui
            .add(
                egui::TextEdit::singleline(text)
                    .hint_text("words, split by commas (e.g. white bag, oryx)")
                    .desired_width(300.0)
                    .margin(egui::Margin::symmetric(10, 7)),
            )
            .on_hover_text(
                "Chime when someone says any of these words in chat. Split them with commas.",
            );
        if r.lost_focus() {
            let words = wbp_core::chat::Pings::parse(text).join(", ");
            if words != app.settings.get_or("chat.pings", "") {
                app.settings.set("chat.pings", words.clone());
                app.save_settings();
            }
            app.ui_state.ping_words = Some(words);
        }
        for (key, label) in [
            ("chat.pingName", "My name"),
            ("chat.pingWhispers", "Whispers"),
        ] {
            let mut on = app.settings.get_or(key, "true") == "true";
            if widgets::switch(ui, &pal, &mut on, label) {
                app.settings.set(key, on.to_string());
                app.save_settings();
            }
        }
    });
    ui.add_space(10.0);
    let pinger = pings(&app.settings);
    let q = app.ui_state.chat_search.trim().to_lowercase();
    let filter = app.ui_state.chat_filter;
    let my_name = app
        .state
        .me
        .get(&app.state.playing)
        .map(|(_, t)| t.name())
        .unwrap_or_default();
    let lines: Vec<&wbp_core::chat::Line> = app
        .state
        .chat
        .iter()
        .map(|(_, l)| l)
        .filter(|l| match filter {
            1 => l.kind == Kind::Guild,
            2 => l.kind == Kind::Party,
            3 => l.kind == Kind::Whisper,
            4 => l.kind == Kind::System,
            _ => true,
        })
        .filter(|l| {
            q.is_empty() || l.text.to_lowercase().contains(&q) || l.name.to_lowercase().contains(&q)
        })
        .collect();
    let w = ui.available_width();
    widgets::card(ui, &pal, w, true, |ui| {
        if lines.is_empty() {
            widgets::hint(
                ui,
                &pal,
                if app.state.chat.is_empty() {
                    "Chat shows up here while the pup is watching: everyone's, your guild's and party's, whispers and what NPCs and bosses say."
                } else {
                    "Nothing matches."
                },
            );
            return;
        }
        egui::ScrollArea::vertical()
            .max_height(560.0)
            .auto_shrink([false, true])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for l in lines.iter().rev().take(800).rev() {
                    let pinged =
                        !wbp_core::chat::server_notice(l) && pinger.reason(l, &my_name).is_some();
                    line(ui, &pal, l, &my_name, pinged);
                }
            });
    });
}

/// The chat pings set on the Chat tab (Java `ChatPings`, read from the settings).
pub fn pings(s: &wbp_app::Settings) -> wbp_core::chat::Pings {
    wbp_core::chat::Pings {
        words: wbp_core::chat::Pings::parse(s.get_or("chat.pings", "")),
        name: s.get_or("chat.pingName", "true") == "true",
        whispers: s.get_or("chat.pingWhispers", "true") == "true",
    }
}

fn line(ui: &mut egui::Ui, pal: &Palette, l: &wbp_core::chat::Line, my_name: &str, pinged: bool) {
    let time = chrono::DateTime::from_timestamp_millis(l.time_ms)
        .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
        .unwrap_or_default();
    let (who, colour) = match l.kind {
        Kind::Guild => (
            format!("[Guild] {}", l.name),
            rgb(if pal.dark { 0x5FD6B8 } else { 0x1F8A72 }),
        ),
        Kind::Party => (
            format!("[Party] {}", l.name),
            rgb(if pal.dark { 0xB79CF5 } else { 0x6A4BD6 }),
        ),
        Kind::Whisper => (
            if l.from_me {
                format!("To {}", l.other)
            } else {
                format!("From {}", l.other)
            },
            pal.pink_ink,
        ),
        Kind::System => (
            l.name.clone(),
            rgb(if pal.dark { 0xE0A06A } else { 0xB4642A }),
        ),
        Kind::All => (
            l.name.clone(),
            if l.from_me { pal.pink_ink } else { pal.ink },
        ),
    };
    // about you: not your own lines or the game's notices (Java `LogTabs.append`)
    let mine = (l.about_me(my_name) && !wbp_core::chat::server_notice(l)) || pinged;
    egui::Frame::NONE
        .fill(if mine && !l.from_me {
            pal.pink_soft
        } else {
            Color32::TRANSPARENT
        })
        .corner_radius(draw::rr(8.0))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(time).font(draw::text(11.5)).color(pal.muted));
                if !who.is_empty() {
                    ui.label(
                        RichText::new(format!("{who}:"))
                            .font(draw::bold(13.0))
                            .color(colour),
                    );
                }
                let text = RichText::new(&l.text).font(draw::text(13.0));
                ui.label(if l.kind == Kind::System {
                    text.italics()
                        .color(rgb(if pal.dark { 0xD9B79F } else { 0x8A6650 }))
                } else {
                    text.color(pal.ink)
                });
            });
        });
}

fn players(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let now = app
        .state
        .players
        .get(&app.state.playing)
        .cloned()
        .unwrap_or_default();
    let files = app.files.clone();
    let w = ui.available_width();
    let pics = &mut app.pics;
    let (party, rest): (Vec<_>, Vec<_>) = now.players.iter().partition(|p| p.party);
    let heading = |ui: &mut egui::Ui, t: &str, n: Option<String>| {
        ui.label(
            RichText::new(match n {
                Some(n) => format!("{t}  ·  {n}"),
                None => t.to_string(),
            })
            .font(draw::heavy(18.0))
            .color(pal.ink),
        );
        ui.add_space(6.0);
    };
    heading(
        ui,
        "your party",
        (!party.is_empty()).then(|| format!("{} here", party.len())),
    );
    if party.is_empty() {
        widgets::hint(
            ui,
            &pal,
            if now.party > 0 {
                "Nobody from your party is in view right now. They show up here when they're on the same map as you."
            } else {
                "Join a party in game and your party members' gear shows up here first when they're nearby."
            },
        );
    }
    for p in &party {
        player_card(ui, &pal, pics, &files, &p.thing, true, None, w);
    }
    ui.add_space(14.0);
    let died = now.gone.iter().filter(|g| g.died).count();
    heading(
        ui,
        "left or died",
        (!now.gone.is_empty()).then(|| format!("{died} died  ·  {} left", now.gone.len() - died)),
    );
    if now.gone.is_empty() {
        widgets::hint(
            ui,
            &pal,
            "When someone near you disappears, they show up here with the gear they had on: \"died\" if a gravestone \
             appeared where they stood, \"left\" if not (nexused, went to the vault or logged off).",
        );
    }
    let latest = now.gone.iter().map(|g| g.at).max().unwrap_or(0);
    for g in now.gone.iter().take(15) {
        let ago = (latest - g.at) / 1000;
        let when = if ago < 60 {
            "just now".to_string()
        } else {
            format!("{} min before the last", ago / 60)
        };
        let what = format!(
            "{} {when}{}",
            if g.died { "Died" } else { "Left" },
            if !g.died && (0..50).contains(&g.hp_pct) {
                format!(" at {}% HP (probably nexused)", g.hp_pct)
            } else {
                String::new()
            }
        );
        player_card(
            ui,
            &pal,
            pics,
            &files,
            &g.thing,
            g.party,
            Some((what, g.died)),
            w,
        );
    }
    ui.add_space(14.0);
    heading(
        ui,
        &if now.map.is_empty() {
            "players nearby".to_string()
        } else {
            format!("players in {}", now.map.to_lowercase())
        },
        (!rest.is_empty()).then(|| rest.len().to_string()),
    );
    if rest.is_empty() {
        widgets::hint(ui, &pal, "Other players show up here with their gear once they're in view (the game only sends the people near you).");
    }
    for p in rest.iter().take(60) {
        player_card(ui, &pal, pics, &files, &p.thing, false, None, w);
    }
    if rest.len() > 60 {
        widgets::hint(ui, &pal, &format!("...and {} more.", rest.len() - 60));
    }
}

#[allow(clippy::too_many_arguments)]
fn player_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    pics: &mut Pictures,
    files: &Files,
    t: &Thing,
    party: bool,
    status: Option<(String, bool)>,
    w: f32,
) {
    use wbp_core::characters::stat;
    let cls = files
        .get()
        .and_then(|g| g.items.object(t.object_type))
        .map(|o| o.id_name.clone())
        .unwrap_or_else(|| "Player".into());
    let stars = t.int(stat::NUM_STARS).unwrap_or(-1);
    let fame = t.int(stat::CURR_FAME).unwrap_or(-1);
    let guild = t.text(stat::GUILD);
    let line2 = format!(
        "Level {} {cls}{}",
        t.int(stat::LEVEL).unwrap_or(1),
        if stars >= 0 {
            format!("  ·  {stars} stars")
        } else {
            String::new()
        }
    );
    let mut bits = Vec::new();
    if let Some((s, _)) = &status {
        bits.push(s.clone());
    }
    if fame > 0 {
        bits.push(format!("{} fame", thousands(fame as i64)));
    }
    if !guild.is_empty() {
        bits.push(format!("Guild: {guild}"));
    }
    if party {
        bits.push("in your party".into());
    }
    let died = status.as_ref().is_some_and(|s| s.1);
    egui::Frame::NONE
        .fill(if died { pal.pink_soft } else { pal.sheet })
        .corner_radius(draw::rr(16.0))
        .stroke(egui::Stroke::new(1.0, pal.card_edge))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(w - 24.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                ui.painter()
                    .rect_filled(r, draw::rr(12.0), pal.primary_soft);
                let look = t
                    .int(stat::SKIN)
                    .filter(|s| *s > 0)
                    .unwrap_or(t.object_type);
                if !sprite(ui, pics, files, look, r.shrink(5.0), 255) {
                    sprite(ui, pics, files, t.object_type, r.shrink(5.0), 255);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let mut name = t.name();
                    if let Some((_, d)) = &status {
                        name += if *d { "  (died)" } else { "  (left)" };
                    }
                    ui.label(RichText::new(name).font(draw::heavy(15.0)).color(if died {
                        pal.pink_ink
                    } else {
                        pal.ink
                    }));
                    ui.label(RichText::new(line2).font(draw::text(12.0)).color(pal.muted));
                    if !bits.is_empty() {
                        ui.label(
                            RichText::new(bits.join("  ·  "))
                                .font(draw::text(12.0))
                                .color(pal.muted),
                        );
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let gear = t.gear();
                    let (r, _) =
                        ui.allocate_exact_size(Vec2::new(4.0 * 34.0, 30.0), Sense::hover());
                    gear_row(
                        ui,
                        pics,
                        files,
                        pal,
                        &gear,
                        t.gear_data().as_deref(),
                        r.min,
                        30.0,
                        false,
                    );
                });
            });
        });
    ui.add_space(6.0);
}
