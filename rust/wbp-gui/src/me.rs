//! Me > Characters: the character you're on now (its stats against the class's caps, what it wears and carries), and
//! every character the pups have seen (`character-items.txt`) with the graveyard (`deaths.txt`), as the Java's
//! `CharactersPage`.

use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use wbp_core::characters::{stat, Char, Death, STATS, STAT_NAMES};

use crate::app::PupApp;
use crate::draw::{self, Pictures};
use crate::fights::{enchant_colour, sprite, thousands};
use crate::theme::Palette;
use crate::widgets;

pub(crate) type Files = std::sync::Arc<std::sync::OnceLock<wbp_items::GameFiles>>;

pub(crate) fn object_name(files: &Files, t: i32, fallback: &str) -> String {
    files
        .get()
        .and_then(|g| g.items.object(t))
        .map(|o| {
            if o.display.is_empty() || o.display.starts_with('{') {
                o.id_name.clone()
            } else {
                o.display.clone()
            }
        })
        .unwrap_or_else(|| fallback.to_string())
}

pub(crate) fn item_name(files: &Files, id: i32) -> String {
    match files.get() {
        Some(g) => g.items.info(id).name,
        None => format!("item {id}"),
    }
}

fn class_max(files: &Files, t: i32) -> Option<[i32; 8]> {
    files
        .get()
        .and_then(|g| g.items.object(t))
        .filter(|o| o.max_stats.iter().any(|m| *m > 0))
        .map(|o| o.max_stats)
}

/// A character's header: its picture, name (and Seasonal), a line under it, and fame on the right.
#[allow(clippy::too_many_arguments)]
pub(crate) fn header(
    ui: &mut egui::Ui,
    pal: &Palette,
    pics: &mut Pictures,
    files: &Files,
    look: i32,
    name: &str,
    seasonal: bool,
    line: &str,
    fame: i32,
) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
        ui.painter()
            .rect_filled(r, draw::rr(16.0), pal.primary_soft);
        sprite(ui, pics, files, look, r.shrink(6.0), 255);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).font(draw::heavy(18.0)).color(pal.ink));
                if seasonal {
                    ui.label(
                        RichText::new(" Seasonal ")
                            .font(draw::bold(10.5))
                            .color(pal.peach_ink)
                            .background_color(pal.peach_soft),
                    );
                }
            });
            ui.label(RichText::new(line).font(draw::text(12.5)).color(pal.muted));
        });
        if fame >= 0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(thousands(fame as i64))
                            .font(draw::heavy(20.0))
                            .color(pal.peach_ink),
                    );
                    ui.label(
                        RichText::new("fame")
                            .font(draw::text(11.0))
                            .color(pal.muted),
                    );
                });
            });
        }
    });
}

/// The eight stats, each against its cap, and how many are maxed.
fn stats(ui: &mut egui::Ui, pal: &Palette, stats: &[i32], max: Option<[i32; 8]>) {
    if stats.len() != 8 || stats[0] < 0 {
        return;
    }
    if let Some(m) = max {
        let maxed = (0..8).filter(|&k| m[k] > 0 && stats[k] >= m[k]).count();
        ui.horizontal(|ui| {
            for k in 0..8 {
                let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                ui.painter().circle_filled(
                    r.center(),
                    6.0,
                    if k < maxed { pal.green } else { pal.switch_off },
                );
            }
            ui.label(
                RichText::new(format!("{maxed}/8 maxed"))
                    .font(draw::bold(12.5))
                    .color(pal.mint_ink),
            );
        });
        ui.add_space(4.0);
    }
    let w = ui.available_width();
    let col = ((w - 12.0) / 4.0).max(80.0);
    for row in 0..2 {
        ui.horizontal(|ui| {
            for c in 0..4 {
                let k = row * 4 + c;
                let (r, _) = ui.allocate_exact_size(Vec2::new(col - 8.0, 44.0), Sense::hover());
                let p = ui.painter();
                let cap = max.map_or(0, |m| m[k]);
                let full = cap > 0 && stats[k] >= cap;
                p.rect_filled(
                    r,
                    draw::rr(12.0),
                    if full { pal.mint_soft } else { pal.lav_soft },
                );
                p.text(
                    Pos2::new(r.left() + 10.0, r.top() + 13.0),
                    Align2::LEFT_CENTER,
                    STAT_NAMES[k],
                    draw::bold(10.5),
                    pal.muted,
                );
                p.text(
                    Pos2::new(r.left() + 10.0, r.top() + 30.0),
                    Align2::LEFT_CENTER,
                    if cap > 0 {
                        format!("{} / {cap}", stats[k])
                    } else {
                        stats[k].to_string()
                    },
                    draw::heavy(15.0),
                    if full { pal.mint_ink } else { pal.ink },
                );
                if cap > 0 && !full {
                    let bar = Rect::from_min_size(
                        Pos2::new(r.left() + 10.0, r.bottom() - 6.0),
                        Vec2::new(r.width() - 20.0, 3.0),
                    );
                    p.rect_filled(bar, draw::rr(2.0), pal.switch_off);
                    let f = (stats[k] as f32 / cap as f32).clamp(0.0, 1.0);
                    p.rect_filled(
                        Rect::from_min_size(bar.min, Vec2::new(bar.width() * f, 3.0)),
                        draw::rr(2.0),
                        pal.primary,
                    );
                }
            }
        });
    }
}

/// Item pictures in a grid, with their enchantments' colours (hover for the name).
pub(crate) fn items(
    ui: &mut egui::Ui,
    pal: &Palette,
    pics: &mut Pictures,
    files: &Files,
    ids: &[i32],
    data: Option<&[String]>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (k, &id) in ids.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(
                r,
                draw::rr(12.0),
                if id > 0 { pal.lav_soft } else { pal.sheet },
            );
            p.rect_stroke(
                r.shrink(0.5),
                draw::rr(12.0),
                Stroke::new(1.0, pal.line),
                StrokeKind::Middle,
            );
            if let Some(c) = data
                .and_then(|d| d.get(k))
                .and_then(|d| enchant_colour(Some(d)))
            {
                p.rect_stroke(
                    r.shrink(1.25),
                    draw::rr(11.0),
                    Stroke::new(2.5, c),
                    StrokeKind::Middle,
                );
            }
            if id > 0 {
                if !sprite(ui, pics, files, id, r.shrink(7.0), 255) {
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "?",
                        draw::bold(12.0),
                        pal.muted,
                    );
                }
                resp.on_hover_text(item_name(files, id));
            }
        }
    });
}

fn label(ui: &mut egui::Ui, pal: &Palette, t: &str) {
    ui.label(RichText::new(t).font(draw::bold(12.5)).color(pal.ink));
}

/// Me's tabs, as the Java groups them (each with a second row of chips where it has more than one page).
pub const TABS: [&str; 5] = ["Characters", "Quests", "Fame", "Vault", "Badges"];

fn sub(ui: &mut egui::Ui, pal: &Palette, names: &[&str], at: &mut usize) -> usize {
    if let Some(i) = widgets::chips(ui, pal, names, *at) {
        *at = i;
    }
    ui.add_space(10.0);
    (*at).min(names.len() - 1)
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    match TABS.get(app.ui_state.me_tab).copied() {
        Some("Fame") => match sub(
            ui,
            &pal,
            &["Fame", "Fame Bonuses"],
            &mut app.ui_state.fame_sub,
        ) {
            0 => crate::fame_page::fame(app, ui),
            _ => crate::fame_page::bonuses(app, ui),
        },
        Some("Vault") => crate::vault_page::show(app, ui),
        Some("Quests") => crate::quests_page::show(app, ui),
        Some("Badges") => match sub(
            ui,
            &pal,
            &["Badges", "Titles", "Wardrobe"],
            &mut app.ui_state.badges_sub,
        ) {
            0 => crate::badges_page::show(app, ui),
            1 => crate::titles_page::show(app, ui),
            _ => crate::wardrobe::show(app, ui),
        },
        _ => match sub(
            ui,
            &pal,
            &["This character", "All characters"],
            &mut app.ui_state.chars_sub,
        ) {
            0 => this_character(app, ui),
            _ => all_characters(app, ui),
        },
    }
}

fn this_character(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let files = app.files.clone();
    let now = app.state.me.get(&app.state.playing).cloned();
    let map = app.state.here().map(|h| h.map.clone()).unwrap_or_default();
    let pics = &mut app.pics;
    widgets::card(ui, &pal, w, true, |ui| {
        let Some((char_id, t)) = now else {
            widgets::card_title(ui, &pal, pics, "me", "This character");
            widgets::hint(ui, &pal, "Load in on a character while the pup is watching, and it shows up here: its stats, what it wears and what it carries.");
            return;
        };
        let cls = object_name(&files, t.object_type, "Character");
        let level = t.int(stat::LEVEL).unwrap_or(-1);
        let stars = t.int(stat::NUM_STARS).unwrap_or(-1);
        let guild = t.text(stat::GUILD).to_string();
        let mut line = format!(
            "{}{cls}  ·  #{char_id}",
            if level > 0 {
                format!("Level {level} ")
            } else {
                String::new()
            }
        );
        if stars >= 0 {
            line += &format!("  ·  {stars} stars");
        }
        if !guild.is_empty() {
            line += &format!("  ·  {guild}");
        }
        if !map.is_empty() {
            line += &format!("  ·  in {map}");
        }
        let skin = t
            .int(stat::SKIN)
            .filter(|s| *s > 0)
            .unwrap_or(t.object_type);
        let seasonal = t.int(stat::SEASONAL).unwrap_or(0) != 0;
        header(
            ui,
            &pal,
            pics,
            &files,
            skin,
            &t.name(),
            seasonal,
            &line,
            t.int(stat::CURR_FAME).unwrap_or(-1),
        );
        ui.add_space(12.0);
        let base: Vec<i32> = STATS
            .iter()
            .map(|&(s, boost)| t.int(s).map_or(-1, |v| v - t.int(boost).unwrap_or(0)))
            .collect();
        stats(ui, &pal, &base, class_max(&files, t.object_type));
        // HP and MP right now
        let (hp, mhp, mp, mmp) = (
            t.int(stat::HP).unwrap_or(-1),
            t.int(stat::MAX_HP).unwrap_or(-1),
            t.int(stat::MP).unwrap_or(-1),
            t.int(stat::MAX_MP).unwrap_or(-1),
        );
        if mhp > 0 {
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "HP {hp} / {mhp}{}",
                    if mmp > 0 {
                        format!("   ·   MP {mp} / {mmp}")
                    } else {
                        String::new()
                    }
                ))
                .font(draw::bold(12.5))
                .color(pal.muted),
            );
        }
        ui.add_space(12.0);
        label(ui, &pal, "Equipped");
        let data = t.gear_data();
        items(ui, &pal, pics, &files, &t.gear(), data.as_deref());
        let bag: Vec<i32> = (12..=19)
            .chain(131..=146)
            .map(|s| t.int(s).unwrap_or(-1))
            .filter(|v| *v > 0)
            .collect();
        if !bag.is_empty() {
            ui.add_space(10.0);
            label(
                ui,
                &pal,
                &format!("Inventory and backpack  ({})", bag.len()),
            );
            items(ui, &pal, pics, &files, &bag, None);
        }
    });
    crate::pet_card::show(app, ui);
}

const MODES: [&str; 3] = ["Characters", "Graveyard", "Close calls"];

fn all_characters(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let dir = crate::live::data_dir(&app.settings);
    let v = app.state.files_version;
    let fresh = |at: &std::time::Instant| at.elapsed().as_secs() < 10;
    if !matches!(&app.ui_state.chars, Some((ver, at, _)) if *ver == v && fresh(at)) {
        let mut c = wbp_core::characters::read_chars(&dir.join("character-items.txt"));
        c.sort_by_key(|x| std::cmp::Reverse(x.at));
        app.ui_state.chars = Some((v, std::time::Instant::now(), c));
    }
    if !matches!(&app.ui_state.deaths, Some((ver, at, _)) if *ver == v && fresh(at)) {
        let mut d = wbp_core::characters::read_deaths(&dir.join("deaths.txt"));
        d.sort_by_key(|x| std::cmp::Reverse(x.at));
        app.ui_state.deaths = Some((v, std::time::Instant::now(), d));
    }
    if let Some(i) = widgets::chips(ui, &pal, &MODES, app.ui_state.chars_mode) {
        app.ui_state.chars_mode = i;
    }
    ui.add_space(12.0);
    let files = app.files.clone();
    let w = ui.available_width();
    let cols = if w >= 760.0 { 2 } else { 1 };
    let cw = (w - (cols - 1) as f32 * 14.0) / cols as f32;
    if app.ui_state.chars_mode == 2 {
        close_calls(app, ui, &dir, cols, cw);
        return;
    }
    if app.ui_state.chars_mode == 0 {
        let chars = app.ui_state.chars.as_ref().unwrap().2.clone();
        if chars.is_empty() {
            widgets::card(ui, &pal, w, true, |ui| {
                widgets::hint(ui, &pal, "Load in on each of your characters once while the pup is watching and they all show up here, with their gear, inventory and how close they are to maxed.");
            });
            return;
        }
        let mut forget = None;
        for (title, seasonal) in [("Regular", false), ("Seasonal", true)] {
            let list: Vec<&Char> = chars.iter().filter(|c| c.seasonal == seasonal).collect();
            if list.is_empty() {
                continue;
            }
            ui.label(
                RichText::new(format!("{}  ·  {}", title.to_lowercase(), list.len()))
                    .font(draw::heavy(18.0))
                    .color(pal.ink),
            );
            ui.add_space(6.0);
            for pair in list.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for c in pair {
                        ui.vertical(|ui| {
                            widgets::card(ui, &pal, cw, false, |ui| {
                                if char_card(ui, &pal, &mut app.pics, &files, c) {
                                    forget = Some((c.account.clone(), c.char_id));
                                }
                            });
                        });
                    }
                });
                ui.add_space(14.0);
            }
        }
        if let Some((acc, id)) = forget {
            wbp_core::characters::forget_char(&dir.join("character-items.txt"), &acc, id);
            app.state.files_version += 1;
        }
    } else {
        let deaths = app.ui_state.deaths.as_ref().unwrap().2.clone();
        if deaths.is_empty() {
            widgets::card(ui, &pal, w, true, |ui| {
                widgets::hint(ui, &pal, "No deaths yet. If a character dies while the pup is watching, it's remembered here: what killed it, where, its fame and the gear it had on.");
            });
            return;
        }
        let fame: i64 = deaths.iter().map(|d| d.total_fame.max(0) as i64).sum();
        ui.label(
            RichText::new(format!(
                "graveyard  ·  {} deaths{}",
                deaths.len(),
                if fame > 0 {
                    format!("  ·  {} fame", thousands(fame))
                } else {
                    String::new()
                }
            ))
            .font(draw::heavy(18.0))
            .color(pal.ink),
        );
        let mut killers: Vec<(String, usize)> = Vec::new();
        for d in &deaths {
            if d.killed_by.is_empty() {
                continue;
            }
            match killers.iter_mut().find(|(k, _)| *k == d.killed_by) {
                Some((_, n)) => *n += 1,
                None => killers.push((d.killed_by.clone(), 1)),
            }
        }
        killers.sort_by_key(|k| std::cmp::Reverse(k.1));
        if deaths.len() > 1 && !killers.is_empty() {
            let top: Vec<String> = killers
                .iter()
                .take(3)
                .map(|(k, n)| format!("{k} ×{n}"))
                .collect();
            widgets::hint(
                ui,
                &pal,
                &format!("Killed you the most: {}", top.join(", ")),
            );
        }
        ui.add_space(8.0);
        for pair in deaths.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for d in pair {
                    ui.vertical(|ui| {
                        widgets::card(ui, &pal, cw, false, |ui| {
                            death_card(ui, &pal, &mut app.pics, &files, d)
                        });
                    });
                }
            });
            ui.add_space(14.0);
        }
    }
}

/// Every time your HP got really low but you lived (`close-calls.txt`, Java `CharactersPage.closeCalls`).
fn close_calls(app: &mut PupApp, ui: &mut egui::Ui, dir: &std::path::Path, cols: usize, cw: f32) {
    let pal = app.pal;
    let file = dir.join("close-calls.txt");
    let mut cache = std::mem::take(&mut app.ui_state.close_calls);
    let all = cache
        .get(
            app.state.files_version,
            "",
            std::time::Duration::from_secs(10),
            || wbp_core::close_calls::of(&wbp_core::close_calls::read(&file), &|_| true),
        )
        .clone();
    app.ui_state.close_calls = cache;
    let w = ui.available_width();
    if all.is_empty() {
        widgets::card(ui, &pal, w, true, |ui| {
            widgets::hint(ui, &pal, &format!("No close calls yet. When your HP drops to {}% or less and you live (you heal up, or get out to the Nexus), it's noted here with what hit you. Danger warnings then warn you about those enemies too, not just the ones that killed you.", (wbp_core::close_calls::LOW * 100.0).round()));
        });
        return;
    }
    ui.label(
        RichText::new(format!(
            "close calls  ·  {} close call{}",
            all.len(),
            if all.len() == 1 { "" } else { "s" }
        ))
        .font(draw::heavy(18.0))
        .color(pal.ink),
    );
    let mut by: Vec<(String, usize)> = Vec::new();
    for c in all.iter().filter(|c| !c.by.is_empty()) {
        match by.iter_mut().find(|(k, _)| *k == c.by) {
            Some((_, n)) => *n += 1,
            None => by.push((c.by.clone(), 1)),
        }
    }
    by.sort_by_key(|k| std::cmp::Reverse(k.1));
    if all.len() > 1 && !by.is_empty() {
        let top: Vec<String> = by
            .iter()
            .take(3)
            .map(|(k, n)| format!("{k} ×{n}"))
            .collect();
        widgets::hint(
            ui,
            &pal,
            &format!("Nearly got you the most: {}", top.join(", ")),
        );
    }
    ui.add_space(8.0);
    let files = app.files.clone();
    let mut remove = None;
    for pair in all.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for c in pair {
                ui.vertical(|ui| {
                    widgets::card(ui, &pal, cw, false, |ui| {
                        let cls = object_name(&files, c.class_type, "Character");
                        let title = format!(
                            "{}  ·  {}% HP",
                            if c.name.is_empty() { &cls } else { &c.name },
                            c.percent()
                        );
                        let mut line = String::new();
                        if c.hp >= 0 && c.max_hp > 0 {
                            line = format!(
                                "{} of {} HP",
                                thousands(c.hp as i64),
                                thousands(c.max_hp as i64)
                            );
                        }
                        if !c.by.is_empty() {
                            line += &format!("  ·  hit by {}", c.by);
                        }
                        line += if c.escaped {
                            "  ·  got out of there"
                        } else {
                            "  ·  healed up"
                        };
                        header(
                            ui,
                            &pal,
                            &mut app.pics,
                            &files,
                            c.class_type,
                            &title,
                            false,
                            &line,
                            -1,
                        );
                        let when = chrono::DateTime::from_timestamp(c.at, 0)
                            .map(|t| {
                                t.with_timezone(&chrono::Local)
                                    .format("%-d %b %Y, %-I:%M %p")
                                    .to_string()
                            })
                            .unwrap_or_default();
                        ui.add_space(6.0);
                        widgets::hint(
                            ui,
                            &pal,
                            &format!(
                                "{}{when}",
                                if c.where_.is_empty() {
                                    String::new()
                                } else {
                                    format!("in {}, ", c.where_)
                                }
                            ),
                        );
                        ui.add_space(6.0);
                        if widgets::chips(ui, &pal, &["Remove"], 1).is_some() {
                            remove = Some(c.clone());
                        }
                    });
                });
            }
        });
        ui.add_space(14.0);
    }
    if let Some(c) = remove {
        wbp_core::close_calls::remove(&file, &c);
        app.state.files_version += 1;
    }
}

/// One character; true if "Forget" was pressed.
fn char_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    pics: &mut Pictures,
    files: &Files,
    c: &Char,
) -> bool {
    let cls = object_name(files, c.class_type, "Character");
    let line = format!(
        "{}{cls}  ·  #{}",
        if c.level > 0 {
            format!("Level {} ", c.level)
        } else {
            String::new()
        },
        c.char_id
    );
    let seen = chrono::DateTime::from_timestamp(c.at, 0)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("seen %-d %b")
                .to_string()
        })
        .unwrap_or_default();
    header(
        ui,
        pal,
        pics,
        files,
        if c.skin > 0 { c.skin } else { c.class_type },
        if c.name.is_empty() { &cls } else { &c.name },
        c.seasonal,
        &format!("{line}  ·  {seen}"),
        c.fame,
    );
    ui.add_space(10.0);
    stats(ui, pal, &c.stats, class_max(files, c.class_type));
    ui.add_space(10.0);
    label(ui, pal, "Equipped");
    items(ui, pal, pics, files, &c.gear, None);
    if !c.bags.is_empty() {
        ui.add_space(8.0);
        label(
            ui,
            pal,
            &format!("Inventory and backpack  ({})", c.bags.len()),
        );
        items(ui, pal, pics, files, &c.bags, None);
    }
    ui.add_space(10.0);
    widgets::chips(ui, pal, &["Forget"], 1).is_some()
}

fn death_card(ui: &mut egui::Ui, pal: &Palette, pics: &mut Pictures, files: &Files, d: &Death) {
    let cls = object_name(files, d.class_type, "Character");
    let max = class_max(files, d.class_type);
    let maxed = max
        .filter(|_| d.stats.len() == 8 && d.stats[0] >= 0)
        .map(|m| (0..8).filter(|&k| m[k] > 0 && d.stats[k] >= m[k]).count());
    let line = format!(
        "{}{cls}{}",
        if d.level > 0 {
            format!("Level {} ", d.level)
        } else {
            String::new()
        },
        maxed
            .map(|m| format!("  ·  {m}/8 maxed"))
            .unwrap_or_default()
    );
    header(
        ui,
        pal,
        pics,
        files,
        d.class_type,
        if d.name.is_empty() { &cls } else { &d.name },
        d.seasonal,
        &line,
        d.total_fame.max(d.base_fame),
    );
    ui.add_space(8.0);
    if !d.killed_by.is_empty() {
        ui.label(
            RichText::new(format!("Killed by {}", d.killed_by))
                .font(draw::bold(13.0))
                .color(pal.pink_ink),
        );
    }
    let when = chrono::DateTime::from_timestamp(d.at, 0)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%-d %b %Y, %H:%M")
                .to_string()
        })
        .unwrap_or_default();
    widgets::hint(
        ui,
        pal,
        &format!(
            "{}{when}",
            if d.where_.is_empty() {
                String::new()
            } else {
                format!("in {}, ", d.where_)
            }
        ),
    );
    if d.total_fame >= 0 && d.base_fame >= 0 && d.total_fame != d.base_fame {
        widgets::hint(
            ui,
            pal,
            &format!(
                "{} base + {} from death bonuses{}",
                thousands(d.base_fame as i64),
                thousands((d.total_fame - d.base_fame) as i64),
                if d.bonuses.is_empty() {
                    String::new()
                } else {
                    format!(": {}", d.bonuses.join(", "))
                }
            ),
        );
    }
    if let Some(h) = &d.last_hits {
        widgets::hint(ui, pal, &format!("Last hits: {h}"));
    }
    let lost: Vec<i32> = d
        .gear
        .iter()
        .chain(&d.bags)
        .copied()
        .filter(|v| *v > 0)
        .collect();
    if !lost.is_empty() {
        ui.add_space(8.0);
        label(ui, pal, "Lost with it");
        items(ui, pal, pics, files, &lost, None);
    }
}
