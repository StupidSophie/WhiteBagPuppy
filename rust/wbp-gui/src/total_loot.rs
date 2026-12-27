//! Loot > Total loot (Java `TotalLootPage`, 2.34.64/80): every item you've had in a bag, as a picture with how many,
//! shinies first with a gold edge and a sparkle. From loot-log.txt, so it counts everything since the pup started
//! logging bags. Filter by when, bag colour and rarity, sort, and search; hover an item for when you got it.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;
use wbp_core::lootlog::{self, Total, BAGS, RARITY, SORT, WHEN};

/// Since when to count (Unix seconds): today from midnight, the last 7 or 30 days.
fn since(filter: usize) -> i64 {
    let now = chrono::Local::now();
    match filter {
        1 => now
            .date_naive()
            .and_hms_opt(0, 0, 0)
            .and_then(|d| d.and_local_timezone(chrono::Local).single())
            .map_or(0, |t| t.timestamp()),
        2 => now.timestamp() - 7 * 86_400,
        3 => now.timestamp() - 30 * 86_400,
        _ => 0,
    }
}

fn thousands(n: usize) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (k, c) in d.chars().enumerate() {
        if k > 0 && (d.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let file = crate::live::data_dir(&app.settings).join("loot-log.txt");
    let version = app.state.files_version;
    let st = &mut app.ui_state;
    let stale = st
        .loot_log
        .as_ref()
        .is_none_or(|(v, at, _)| *v != version || at.elapsed().as_secs() >= 10);
    if stale {
        st.loot_log = Some((
            version,
            std::time::Instant::now(),
            std::sync::Arc::new(lootlog::read(&file)),
        ));
    }
    let bags = st.loot_log.as_ref().unwrap().2.clone();
    let files = app.files.clone();
    let name = |id: i32| {
        files
            .get()
            .map(|g| g.items.info(id).name)
            .unwrap_or_default()
    };
    let shiny = |id: i32| files.get().is_some_and(|g| g.items.is_shiny(id));
    let from = since(st.total_when);
    let all = lootlog::totals(
        &bags,
        from,
        st.total_bag,
        st.total_rarity,
        st.total_sort,
        &st.total_search,
        name,
        shiny,
    );
    let want = lootlog::slots_for(st.total_rarity);
    let bag_count = bags
        .iter()
        .filter(|e| e.at >= from && lootlog::bag_in(st.total_bag, e.kind))
        .filter(|e| match want {
            None => true,
            Some(w) => e
                .items
                .iter()
                .enumerate()
                .any(|(k, id)| *id > 0 && e.rarity_of(k) == w),
        })
        .count();
    let items: usize = all.iter().map(|t| t.count).sum();
    let shinies: usize = all.iter().filter(|t| t.shiny).map(|t| t.count).sum();
    let w = ui.available_width();
    let mut hovered: Option<Total> = None;
    widgets::card(ui, &pal, w, true, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "loot", "Total loot");
        if !all.is_empty() {
            widgets::hint(
                ui,
                &pal,
                &format!(
                    "{} items · {} different{}",
                    thousands(items),
                    thousands(all.len()),
                    if shinies > 0 {
                        format!(" · {} shiny", thousands(shinies))
                    } else {
                        String::new()
                    }
                ),
            );
        }
        ui.add_space(8.0);
        let st = &mut app.ui_state;
        if let Some(i) = widgets::chips(ui, &pal, &WHEN, st.total_when) {
            st.total_when = i;
        }
        if let Some(i) = widgets::chips(ui, &pal, &BAGS, st.total_bag) {
            st.total_bag = i;
        }
        if let Some(i) = widgets::chips(ui, &pal, &RARITY, st.total_rarity) {
            st.total_rarity = i;
        }
        ui.horizontal(|ui| {
            if let Some(i) = widgets::chips(ui, &pal, &SORT, st.total_sort) {
                st.total_sort = i;
            }
            ui.add(
                egui::TextEdit::singleline(&mut st.total_search)
                    .hint_text("Find an item")
                    .desired_width(200.0)
                    .margin(egui::Margin::symmetric(10, 7)),
            );
        });
        ui.add_space(10.0);
        if all.is_empty() {
            let q = st.total_search.trim();
            widgets::hint(
                ui,
                &pal,
                &if bags.is_empty() {
                    "Nothing yet. Every bag the pup sees you loot is counted here, with how many of each item you've had."
                        .to_string()
                } else if !q.is_empty() {
                    format!("No items with \"{q}\" in them.")
                } else if st.total_rarity > 0 {
                    format!(
                        "No {} in this time or bag colour.",
                        if st.total_rarity == 5 {
                            "items without slots".to_string()
                        } else {
                            format!("{} items", RARITY[st.total_rarity])
                        }
                    )
                } else {
                    "No bags in this time or bag colour.".to_string()
                },
            );
            return;
        }
        widgets::hint(
            ui,
            &pal,
            &format!(
                "From {} bags. Hover an item for when you got it.",
                thousands(bag_count)
            ),
        );
        ui.add_space(8.0);
        // the tiles: the picture, ×count under it; shinies have a gold edge and a sparkle
        const TW: f32 = 58.0;
        const TH: f32 = 70.0;
        const GAP: f32 = 6.0;
        let cols = (((ui.available_width() + GAP) / (TW + GAP)).floor() as usize).max(1);
        let rows = all.len().div_ceil(cols);
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(cols as f32 * (TW + GAP) - GAP, rows as f32 * (TH + GAP)),
            Sense::hover(),
        );
        let over = resp.hover_pos().and_then(|p| {
            let (c, r) = (
                ((p.x - rect.left()) / (TW + GAP)) as usize,
                ((p.y - rect.top()) / (TH + GAP)) as usize,
            );
            let i = r * cols + c;
            (c < cols && i < all.len()).then_some(i)
        });
        let clip = ui.clip_rect();
        for (i, t) in all.iter().enumerate() {
            let at = rect.min
                + Vec2::new(
                    (i % cols) as f32 * (TW + GAP),
                    (i / cols) as f32 * (TH + GAP),
                );
            let tile = Rect::from_min_size(at, Vec2::new(TW, TH));
            if !clip.intersects(tile) {
                continue;
            }
            let hover = over == Some(i);
            let p = ui.painter();
            p.rect_filled(
                tile,
                draw::rr(12.0),
                if hover { pal.pink_soft } else { pal.lav_soft },
            );
            if t.shiny {
                p.rect_stroke(
                    tile.shrink(1.0),
                    draw::rr(11.0),
                    Stroke::new(2.0, Color32::from_rgb(0xE8, 0xB3, 0x3A)),
                    StrokeKind::Middle,
                );
            } else if hover {
                p.rect_stroke(
                    tile.shrink(0.75),
                    draw::rr(11.0),
                    Stroke::new(1.5, pal.pink),
                    StrokeKind::Middle,
                );
            }
            let pic =
                Rect::from_min_size(at + Vec2::new((TW - 40.0) / 2.0, 6.0), Vec2::splat(40.0));
            match files.get().and_then(|g| g.sprite(t.id)) {
                Some(sp) => app.pics.sprite(ui, t.id, &sp, pic, 255),
                None => {
                    ui.painter().rect_filled(
                        Rect::from_min_size(at + Vec2::new(11.0, 6.0), Vec2::splat(36.0)),
                        draw::rr(8.0),
                        pal.line,
                    );
                }
            }
            let p = ui.painter();
            if t.shiny {
                sparkle(p, at + Vec2::new(9.0, 9.0));
            }
            if let Some(dots) = want.filter(|d| *d > 0) {
                // with a rarity picked, its slot dots, top right
                let c = crate::pages::rarity_colour(wbp_core::enchant::Rarity::ALL[dots]);
                for k in 0..dots {
                    let x = at.x + TW - 9.0 - k as f32 * 7.0;
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(x, at.y + 4.0), Vec2::splat(6.0)),
                        0.0,
                        Color32::WHITE,
                    );
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(x + 1.0, at.y + 5.0), Vec2::splat(4.0)),
                        0.0,
                        c,
                    );
                }
            }
            p.text(
                Pos2::new(at.x + TW / 2.0, at.y + TH - 9.0),
                Align2::CENTER_BOTTOM,
                lootlog::count(t.count),
                draw::bold(12.0),
                if t.shiny {
                    Color32::from_rgb(0xB9, 0x78, 0x1E)
                } else {
                    pal.ink
                },
            );
        }
        if let Some(i) = over {
            hovered = Some(all[i].clone());
            resp.on_hover_ui(|ui| tip(ui, &all[i]));
        }
    });
    let _ = hovered;
}

/// "Crown ✨ / 3 drops, first 1 Dec 2026, last 9 Dec 2026 / 2 Divine, 1 Rare"
fn tip(ui: &mut egui::Ui, t: &Total) {
    let d = |s: i64| {
        chrono::DateTime::from_timestamp(s, 0)
            .map(|x| {
                x.with_timezone(&chrono::Local)
                    .format("%-d %b %Y")
                    .to_string()
            })
            .unwrap_or_default()
    };
    ui.label(RichText::new(format!("{}{}", t.name, if t.shiny { " ✨" } else { "" })).strong());
    let when = if t.count == 1 {
        format!("on {}", d(t.last))
    } else {
        format!("first {}, last {}", d(t.first), d(t.last))
    };
    ui.label(format!(
        "{} {}, {when}",
        thousands(t.count),
        if t.count == 1 { "drop" } else { "drops" }
    ));
    let rar: Vec<String> = (1..=4)
        .rev()
        .filter(|r| t.by_rarity[*r] > 0)
        .map(|r| {
            format!(
                "{} {}",
                thousands(t.by_rarity[r]),
                wbp_core::enchant::Rarity::ALL[r].label()
            )
        })
        .collect();
    if !rar.is_empty() {
        ui.label(rar.join(", "));
    }
}

fn sparkle(p: &egui::Painter, c: Pos2) {
    let (r, k) = (6.0, 1.6);
    let pts = vec![
        c + Vec2::new(0.0, -r),
        c + Vec2::new(k, -k),
        c + Vec2::new(r, 0.0),
        c + Vec2::new(k, k),
        c + Vec2::new(0.0, r),
        c + Vec2::new(-k, k),
        c + Vec2::new(-r, 0.0),
        c + Vec2::new(-k, -k),
    ];
    p.add(egui::Shape::convex_polygon(
        pts,
        Color32::from_rgb(0xF2, 0xC1, 0x4E),
        Stroke::new(1.1, Color32::WHITE),
    ));
}
