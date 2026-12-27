//! Loot > Bags > History and Loot > Stats (Java `LootHistoryPage` and `MoreTabs.LootPage`), from the loot-log.txt
//! and runs-log.txt both pups share: every bag logged, searchable and narrowed by colour, time, character and
//! enemy; and the counts by colour, dry streaks, bags by place, drop rates and the best drops.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;
use wbp_core::bags::BagKind;
use wbp_core::enchant::Rarity;
use wbp_core::lootlog::{self, Entry};
use wbp_core::runlog::{self, Run};

/// loot-log.txt, read again when a file changes or every 10 s.
pub fn log(app: &mut PupApp) -> Arc<Vec<Entry>> {
    let file = crate::live::data_dir(&app.settings).join("loot-log.txt");
    let version = app.state.files_version;
    let st = &mut app.ui_state;
    if st
        .loot_log
        .as_ref()
        .is_none_or(|(v, at, _)| *v != version || at.elapsed().as_secs() >= 10)
    {
        st.loot_log = Some((
            version,
            std::time::Instant::now(),
            Arc::new(lootlog::read(&file)),
        ));
    }
    st.loot_log.as_ref().unwrap().2.clone()
}

/// runs-log.txt, the same way.
pub fn runs(app: &mut PupApp) -> Vec<Run> {
    let v = app.state.files_version;
    if !matches!(&app.ui_state.runs, Some((ver, at, _)) if *ver == v && at.elapsed().as_secs() < 30)
    {
        let r = runlog::read(&crate::live::data_dir(&app.settings).join("runs-log.txt"));
        app.ui_state.runs = Some((v, std::time::Instant::now(), r));
    }
    app.ui_state
        .runs
        .as_ref()
        .map(|(_, _, r)| r.clone())
        .unwrap_or_default()
}

fn colour_of(k: Option<BagKind>) -> Option<BagKind> {
    k.map(|k| k.colour())
}

fn when_long(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%-d %b %Y, %-I:%M %p")
                .to_string()
        })
        .unwrap_or_default()
}

/// Java `MoreTabs.when`: "3 Dec, 9:41 PM".
fn when_short(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%-d %b, %-I:%M %p")
                .to_string()
        })
        .unwrap_or_default()
}

fn grouped(n: usize) -> String {
    lootlog::count(n).trim_start_matches('×').to_string()
}

/// Items as small pictures in their rarity's frame, with slot dots; hover for the name, rarity and enchantments
/// (Java `AboutMe.ItemStrip.withEnchants`).
pub fn item_strip(app: &mut PupApp, ui: &mut egui::Ui, e: &Entry, most: usize) {
    let pal = app.pal;
    let files = app.files.clone();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        for (k, id) in e.items.iter().take(most).enumerate() {
            let rarity = Rarity::ALL
                .get(e.rarity_of(k))
                .copied()
                .unwrap_or(Rarity::None);
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, draw::rr(8.0), pal.lav_soft);
            if rarity != Rarity::None {
                p.rect_stroke(
                    r.shrink(1.0),
                    draw::rr(7.0),
                    Stroke::new(2.0, crate::pages::rarity_colour(rarity)),
                    egui::StrokeKind::Middle,
                );
            }
            match files.get().and_then(|g| g.sprite(*id)) {
                Some(sp) => app.pics.sprite(ui, *id, &sp, r.shrink(5.0), 255),
                None => {
                    ui.painter()
                        .rect_filled(r.shrink(8.0), draw::rr(4.0), pal.line);
                }
            }
            let dots = rarity as usize;
            let p = ui.painter();
            for d in 0..dots {
                let x = r.right() - 7.0 - d as f32 * 6.0;
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(x, r.top() + 3.0), Vec2::splat(5.0)),
                    0.0,
                    Color32::WHITE,
                );
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(x + 1.0, r.top() + 4.0), Vec2::splat(3.0)),
                    0.0,
                    crate::pages::rarity_colour(rarity),
                );
            }
            let g = files.get();
            let name = g
                .map(|g| g.items.info(*id).name)
                .unwrap_or_else(|| format!("Item #{id}"));
            let slots: Vec<String> = e
                .enchants
                .get(k)
                .map(|s| {
                    s.iter()
                        .map(|n| {
                            if *n < 0 {
                                "(empty slot)".to_string()
                            } else {
                                g.and_then(|g| g.enchant_names.get(n))
                                    .map_or(format!("Enchantment #{n}"), |(n, _)| n.clone())
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            resp.on_hover_ui(|ui| {
                ui.label(RichText::new(&name).font(draw::bold(13.0)));
                if rarity != Rarity::None {
                    ui.label(
                        RichText::new(rarity.label()).color(crate::pages::rarity_colour(rarity)),
                    );
                }
                for s in &slots {
                    ui.label(RichText::new(format!("• {s}")).font(draw::text(12.0)));
                }
            });
        }
    });
}

// ------------------------------------------------------------------------------------------------ History

const COLOURS: [&str; 6] = ["Any bag", "White", "Red", "Orange", "Gold", "Other"];
const WHEN: [&str; 4] = ["All time", "Today", "This week", "This month"];
const SHOW: usize = 150;

fn colour_matches(filter: usize, k: Option<BagKind>) -> bool {
    let c = colour_of(k);
    match filter {
        1 => c == Some(BagKind::White),
        2 => c == Some(BagKind::Red),
        3 => c == Some(BagKind::Orange),
        4 => c == Some(BagKind::Gold),
        5 => !matches!(
            c,
            Some(BagKind::White | BagKind::Red | BagKind::Orange | BagKind::Gold)
        ),
        _ => true,
    }
}

/// The start of today, this week (6 days back) or this month (29 days back), as Unix seconds.
fn since(when: usize) -> i64 {
    let back = match when {
        1 => 0,
        2 => 6,
        3 => 29,
        _ => return 0,
    };
    let day = chrono::Local::now().date_naive() - chrono::Duration::days(back);
    day.and_hms_opt(0, 0, 0)
        .and_then(|d| d.and_local_timezone(chrono::Local).earliest())
        .map_or(0, |d| d.timestamp())
}

pub fn history(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let all = log(app);
    let files = app.files.clone();
    let name = |id: i32| {
        files
            .get()
            .map_or(format!("Item #{id}"), |g| g.items.info(id).name)
    };
    let class = |t: i32| {
        if t <= 0 {
            String::new()
        } else {
            files
                .get()
                .map_or(format!("Class {t}"), |g| g.items.info(t).name)
        }
    };
    // the character and enemy choices: whatever your bags have, most bags first
    let mut classes: HashMap<String, usize> = HashMap::new();
    let mut enemies: HashMap<String, usize> = HashMap::new();
    for e in all.iter() {
        let c = class(e.char_class);
        if !c.is_empty() {
            *classes.entry(c).or_default() += 1;
        }
        if !e.enemy.is_empty() {
            *enemies.entry(e.enemy.clone()).or_default() += 1;
        }
    }
    let order = |m: HashMap<String, usize>| {
        let mut v: Vec<(String, usize)> = m.into_iter().collect();
        v.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
        });
        v.into_iter().map(|(k, _)| k).collect::<Vec<_>>()
    };
    let (classes, enemies) = (order(classes), order(enemies));
    let w = ui.available_width();
    let mut found: Vec<&Entry> = Vec::new();
    {
        let st = &app.ui_state;
        let q = st.bags_search.trim().to_lowercase();
        let from = since(st.bags_when);
        for e in all.iter() {
            if e.at < from || !colour_matches(st.bags_colour, e.kind) {
                continue;
            }
            if st
                .bags_class
                .as_ref()
                .is_some_and(|c| *c != class(e.char_class))
            {
                continue;
            }
            if st.bags_enemy.as_ref().is_some_and(|c| *c != e.enemy) {
                continue;
            }
            if !q.is_empty() {
                let kind = e.kind.map(|k| k.name()).unwrap_or("").to_lowercase();
                let hit = e.map.to_lowercase().contains(&q)
                    || kind.contains(&q)
                    || e.enemy.to_lowercase().contains(&q)
                    || class(e.char_class).to_lowercase().contains(&q)
                    || e.items
                        .iter()
                        .any(|id| name(*id).to_lowercase().contains(&q));
                if !hit {
                    continue;
                }
            }
            found.push(e);
        }
    }
    found.sort_by_key(|e| std::cmp::Reverse(e.at));
    let found: Vec<Entry> = found.into_iter().cloned().collect();
    widgets::card(ui, &pal, w, true, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "loot", "Loot history");
            if !found.is_empty() {
                widgets::hint(ui, &pal, &format!("{} bags", grouped(found.len())));
            }
        });
        ui.add_space(8.0);
        let st = &mut app.ui_state;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut st.bags_search)
                    .hint_text("Search: item, dungeon, enemy or bag")
                    .desired_width(260.0)
                    .margin(egui::Margin::symmetric(10, 7)),
            );
            let pick = |ui: &mut egui::Ui,
                        id: &str,
                        any: &str,
                        now: &mut Option<String>,
                        opts: &[String],
                        tip: &str| {
                egui::ComboBox::from_id_salt(id)
                    .selected_text(now.clone().unwrap_or_else(|| any.to_string()))
                    .width(180.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(now, None, any);
                        for o in opts {
                            ui.selectable_value(now, Some(o.clone()), o);
                        }
                    })
                    .response
                    .on_hover_text(tip);
            };
            pick(
                ui,
                "history-class",
                "Any character",
                &mut st.bags_class,
                &classes,
                "Only bags looted on this class (saved for bags from 2.30.40 on)",
            );
            pick(
                ui,
                "history-enemy",
                "Any enemy",
                &mut st.bags_enemy,
                &enemies,
                "Only bags this enemy dropped (saved for bags from 2.30.40 on)",
            );
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if let Some(i) = widgets::chips(ui, &pal, &COLOURS, st.bags_colour) {
                st.bags_colour = i;
            }
            ui.add_space(6.0);
            if let Some(i) = widgets::chips(ui, &pal, &WHEN, st.bags_when) {
                st.bags_when = i;
            }
        });
        ui.add_space(10.0);
        if found.is_empty() {
            let nothing = st.bags_search.trim().is_empty()
                && st.bags_colour == 0
                && st.bags_when == 0
                && st.bags_class.is_none()
                && st.bags_enemy.is_none();
            widgets::hint(
                ui,
                &pal,
                if nothing {
                    "Every bag the puppy sees while it's watching shows up here."
                } else {
                    "No bags match that. Try fewer words, or a different bag or time."
                },
            );
            return;
        }
        for e in found.iter().take(SHOW) {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(16.0, 36.0), Sense::hover());
                let c = e.kind.map_or(0xC9BBC3, |k| k.color());
                ui.painter()
                    .circle_filled(r.center(), 7.0, crate::theme::rgb(c));
                ui.painter()
                    .circle_stroke(r.center(), 7.0, Stroke::new(1.0, pal.line));
                ui.vertical(|ui| {
                    ui.set_width(260.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let kind = e.kind.map_or("?".to_string(), |k| k.name().to_string());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{kind} bag"))
                                .font(draw::bold(13.0))
                                .color(pal.ink),
                        );
                        if !e.map.is_empty() {
                            ui.label(
                                RichText::new(format!("in {}", runlog::label(&e.map)))
                                    .font(draw::text(13.0))
                                    .color(pal.ink),
                            );
                        }
                    });
                    ui.label(
                        RichText::new(when_long(e.at))
                            .font(draw::text(12.5))
                            .color(pal.muted),
                    );
                    let cls = class(e.char_class);
                    let extra = match (e.enemy.is_empty(), cls.is_empty()) {
                        (true, true) => String::new(),
                        (false, true) => format!("from {}", e.enemy),
                        (true, false) => cls,
                        (false, false) => format!("from {} · {cls}", e.enemy),
                    };
                    if !extra.is_empty() {
                        ui.label(RichText::new(extra).font(draw::text(12.5)).color(pal.muted));
                    }
                });
                if !e.items.is_empty() {
                    item_strip(app, ui, e, 8);
                }
            });
            ui.add_space(6.0);
        }
        if found.len() > SHOW {
            widgets::hint(
                ui,
                &pal,
                &format!(
                    "Showing the newest {SHOW}. Search or pick a bag or time to narrow it down."
                ),
            );
        }
    });
}

// ------------------------------------------------------------------------------------------------ Stats

const STAT_COLOURS: [BagKind; 7] = [
    BagKind::White,
    BagKind::Red,
    BagKind::Orange,
    BagKind::Gold,
    BagKind::Egg,
    BagKind::Blue,
    BagKind::Cyan,
];

pub(crate) fn table(
    ui: &mut egui::Ui,
    pal: &crate::theme::Palette,
    id: &str,
    rows: &[Vec<String>],
) {
    egui::Grid::new(id)
        .striped(true)
        .spacing(Vec2::new(26.0, 6.0))
        .show(ui, |ui| {
            for (k, r) in rows.iter().enumerate() {
                for c in r {
                    if k == 0 {
                        ui.label(
                            RichText::new(c.to_uppercase())
                                .font(draw::bold(11.0))
                                .color(pal.muted),
                        );
                    } else {
                        ui.label(RichText::new(c).font(draw::text(13.0)).color(pal.ink));
                    }
                }
                ui.end_row();
            }
        });
}

fn heading(ui: &mut egui::Ui, pal: &crate::theme::Palette, t: &str) {
    ui.add_space(18.0);
    let r = ui.label(
        RichText::new(t.to_uppercase())
            .font(draw::heavy(14.0))
            .color(pal.ink),
    );
    crate::search::note(ui, r.rect, t, false);
    ui.add_space(8.0);
}

/// "Not in this table: 100 bags (7 white) from places the pup didn't see you go into ..." (Java 2.34.80).
pub fn unplaced_note(bags: usize, whites: usize) -> String {
    format!(
        "Not in this table: {} {}{} from places the pup didn't see you go into (it was started, or listening again, partway through), so it couldn't tell where they dropped.",
        grouped(bags),
        if bags == 1 { "bag" } else { "bags" },
        if whites == 0 { String::new() } else { format!(" ({} white)", grouped(whites)) }
    )
}

pub fn stats(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let all = log(app);
    let runs = runs(app);
    let session = chrono::Utc::now().timestamp() - app.started().elapsed().as_secs() as i64;
    let skip = wbp_core::drystreak::skip_list(app.settings.get_or("dryStreak.skip", ""));
    let w = ui.available_width();
    widgets::card(ui, &pal, w, true, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "loot", "Loot");
        ui.add_space(6.0);
        if all.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "Every coloured bag the pup sees is counted here (all colours, not just the ones you get pinged for), this session and all time.",
            );
            return;
        }
        // per colour
        let mut counts: HashMap<BagKind, [usize; 3]> = HashMap::new();
        for e in all.iter() {
            let Some(k) = e.kind else { continue };
            if !STAT_COLOURS.contains(&k.colour()) {
                continue;
            }
            let c = counts.entry(k.colour()).or_default();
            c[1] += 1;
            if k != k.colour() {
                c[2] += 1;
            }
            if e.at >= session {
                c[0] += 1;
            }
        }
        let mut rows = vec![vec![
            "Bag".into(),
            "This session".into(),
            "All time".into(),
            "Boosted".into(),
        ]];
        let (mut s, mut t) = (0, 0);
        for c in STAT_COLOURS {
            let n = counts.get(&c).copied().unwrap_or_default();
            rows.push(vec![
                c.name().into(),
                n[0].to_string(),
                n[1].to_string(),
                n[2].to_string(),
            ]);
            s += n[0];
            t += n[1];
        }
        rows.push(vec![
            "Total".into(),
            s.to_string(),
            t.to_string(),
            String::new(),
        ]);
        table(ui, &pal, "loot-colours", &rows);

        // dry streaks: runs since the last white bag
        let streaks = wbp_core::drystreak::compute(&runs, &all, &skip);
        heading(ui, &pal, "Dry streaks");
        let overall = &streaks[0];
        if overall.runs == 0 {
            widgets::hint(ui, &pal, "Counts the dungeon runs since your last white bag, in each dungeon and overall, from your next run on (the realm isn't counted).");
        } else {
            let big = if overall.current == 0 {
                "Your last dungeon run had a white bag! Streak: 0 runs".to_string()
            } else {
                format!(
                    "{} {} since your last white bag{}",
                    overall.current,
                    if overall.current == 1 {
                        "dungeon run"
                    } else {
                        "dungeon runs"
                    },
                    if overall.last_white > 0 {
                        format!(" ({})", when_short(overall.last_white))
                    } else {
                        String::new()
                    }
                )
            };
            ui.label(
                RichText::new(big)
                    .font(draw::bold(16.0))
                    .color(if overall.current >= 20 {
                        pal.pink_ink
                    } else {
                        pal.ink
                    }),
            );
            widgets::hint(
                ui,
                &pal,
                &format!(
                    "Longest dry streak overall: {} {}{}",
                    overall.longest,
                    if overall.longest == 1 { "run" } else { "runs" },
                    if overall.is_record() {
                        "  (that's this one, a new record!)"
                    } else {
                        ""
                    }
                ),
            );
            let worst = wbp_core::drystreak::worst(&streaks);
            if !worst.is_empty() {
                ui.add_space(8.0);
                let mut dr = vec![vec![
                    "Dungeon".into(),
                    "Runs without a white".into(),
                    "Longest ever".into(),
                    "Last white".into(),
                ]];
                for s in worst.iter().take(10) {
                    dr.push(vec![
                        s.map.clone(),
                        format!(
                            "{}{}",
                            s.current,
                            if s.is_record() { "  (record!)" } else { "" }
                        ),
                        s.longest.to_string(),
                        if s.last_white > 0 {
                            when_short(s.last_white)
                        } else {
                            "not yet".into()
                        },
                    ]);
                }
                table(ui, &pal, "loot-dry", &dr);
            }
        }

        // by place (bags with no place are left out, with a note)
        let mut by_map: Vec<(String, [usize; 2])> = Vec::new();
        let mut unplaced = [0usize; 2];
        for e in all.iter() {
            let white = colour_of(e.kind) == Some(BagKind::White);
            let n = if e.map.trim().is_empty() {
                &mut unplaced
            } else {
                match by_map.iter().position(|(m, _)| *m == e.map) {
                    Some(i) => &mut by_map[i].1,
                    None => {
                        by_map.push((e.map.clone(), [0; 2]));
                        &mut by_map.last_mut().unwrap().1
                    }
                }
            };
            n[0] += 1;
            if white {
                n[1] += 1;
            }
        }
        by_map.sort_by(|a, b| b.1[1].cmp(&a.1[1]).then(b.1[0].cmp(&a.1[0])));
        heading(ui, &pal, "By place");
        let mut mr = vec![vec!["Where".into(), "Bags".into(), "White bags".into()]];
        let n = if app.ui_state.stats_all_places {
            by_map.len()
        } else {
            by_map.len().min(12)
        };
        for (m, c) in by_map.iter().take(n) {
            mr.push(vec![runlog::label(m), c[0].to_string(), c[1].to_string()]);
        }
        table(ui, &pal, "loot-places", &mr);
        if by_map.len() > 12 {
            let t = if app.ui_state.stats_all_places {
                "Show fewer".to_string()
            } else {
                format!("Show all {} places", by_map.len())
            };
            if ui.button(t).clicked() {
                app.ui_state.stats_all_places = !app.ui_state.stats_all_places;
            }
        }
        if unplaced[0] > 0 {
            ui.add_space(4.0);
            widgets::hint(ui, &pal, &unplaced_note(unplaced[0], unplaced[1]));
        }

        // drop rates: white bags per run
        heading(ui, &pal, "Drop rates");
        if runs.is_empty() {
            widgets::hint(ui, &pal, "Every dungeon run gets counted from now on (each visit of 20 seconds or more), so this shows how many runs a white bag takes in each dungeon, and how many runs it's been since your last one.");
        } else {
            let first = runs.iter().map(|r| r.at).min().unwrap_or(0);
            let mut rate: Vec<(String, [i64; 4])> = Vec::new();
            for r in &runs {
                match rate.iter().position(|(m, _)| *m == r.map) {
                    Some(i) => rate[i].1[0] += 1,
                    None => rate.push((r.map.clone(), [1, 0, 0, 0])),
                }
            }
            for e in all
                .iter()
                .filter(|e| e.at >= first && colour_of(e.kind) == Some(BagKind::White))
            {
                if let Some(i) = rate.iter().position(|(m, _)| *m == e.map) {
                    rate[i].1[1] += 1;
                    rate[i].1[2] = rate[i].1[2].max(e.at);
                }
            }
            for (m, n) in rate.iter_mut() {
                if let Some(s) = streaks.iter().find(|s| s.map == *m) {
                    n[3] = s.current;
                }
            }
            rate.sort_by(|a, b| b.1[0].cmp(&a.1[0]));
            let mut rr = vec![vec![
                "Where".into(),
                "Runs".into(),
                "White bags".into(),
                "1 white per".into(),
                "Runs since last".into(),
            ]];
            let n = if app.ui_state.stats_all_rates {
                rate.len()
            } else {
                rate.len().min(15)
            };
            for (m, c) in rate.iter().take(n) {
                let per = if c[1] == 0 {
                    "-".into()
                } else {
                    format!("{:.1} runs", c[0] as f64 / c[1] as f64)
                };
                let since_last = if !streaks.iter().any(|s| s.map == *m) {
                    "-".to_string()
                } else if c[1] == 0 {
                    format!("{} (none yet)", c[3])
                } else {
                    c[3].to_string()
                };
                rr.push(vec![
                    runlog::label(m),
                    c[0].to_string(),
                    c[1].to_string(),
                    per,
                    since_last,
                ]);
            }
            table(ui, &pal, "loot-rates", &rr);
            if rate.len() > 15 {
                let t = if app.ui_state.stats_all_rates {
                    "Show fewer".to_string()
                } else {
                    format!("Show all {} places", rate.len())
                };
                if ui.button(t).clicked() {
                    app.ui_state.stats_all_rates = !app.ui_state.stats_all_rates;
                }
            }
            ui.add_space(4.0);
            widgets::hint(
                ui,
                &pal,
                &format!(
                    "Counted since {}. White bags count when they drop in that dungeon.",
                    when_short(first)
                ),
            );
        }
    });

    // best drops: white bags, newest first
    ui.add_space(14.0);
    let best: Vec<Entry> = all
        .iter()
        .rev()
        .filter(|e| colour_of(e.kind) == Some(BagKind::White))
        .take(10)
        .cloned()
        .collect();
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "loot", "Best drops");
        ui.add_space(6.0);
        if best.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "No white bags yet. They'll be listed here when they drop.",
            );
            return;
        }
        let files = app.files.clone();
        for e in &best {
            let place = if e.map.is_empty() {
                "somewhere".to_string()
            } else if runlog::is_realm(&e.map) {
                "in the realm".to_string()
            } else {
                runlog::label(&e.map)
            };
            let kind = e.kind.map_or("White", |k| k.name());
            ui.label(
                RichText::new(format!("{kind} bag, {place}, {}", when_short(e.at)))
                    .font(draw::text(12.5))
                    .color(pal.muted),
            );
            if !e.items.is_empty() {
                item_strip(app, ui, e, usize::MAX);
                let names: Vec<String> = e
                    .items
                    .iter()
                    .map(|id| {
                        files
                            .get()
                            .map_or(format!("Item #{id}"), |g| g.items.info(*id).name)
                    })
                    .collect();
                ui.label(
                    RichText::new(names.join(", "))
                        .font(draw::text(12.5))
                        .color(pal.ink),
                );
            }
            ui.add_space(10.0);
        }
    });
}
