//! Loot > Collection (Java `BookPage`, `ShinyPage`, `DungeonPage`, `HolidayPage`, `QuestChestPage`): every UT and ST
//! item greyed until you have it, by where it drops, and its shiny versions; every shiny you've looted; every
//! dungeon side by side; the event-only items by holiday; and the reward chests you've opened. Every account's loot
//! counts, as in the Java.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::theme::Palette;
use crate::widgets;
use wbp_app::collection::{self as book, Book, Found, Item};
use wbp_core::lootbook::norm;
use wbp_core::runlog;

pub const TABS: [&str; 5] = ["Items", "Shinies", "Dungeons", "Holidays", "Quest Chests"];

/// What the pages share: the book (once the game files are read), the bags, and what you have.
#[derive(Debug)]
pub struct Have {
    pub book: Arc<Book>,
    pub found: HashMap<usize, Found>,
    pub shiny: HashMap<usize, Found>,
}

/// The book and what you have (for the Item finder too).
pub fn have_now(app: &mut PupApp) -> Option<Arc<Have>> {
    have(app)
}

fn have(app: &mut PupApp) -> Option<Arc<Have>> {
    let files = app.files.clone();
    let g = files.get()?;
    let bags = crate::loot_pages::log(app);
    let v = app.state.files_version;
    if !matches!(&app.ui_state.collection, Some((ver, at, _)) if *ver == v && at.elapsed().as_secs() < 10)
    {
        let b = match &app.ui_state.collection {
            Some((_, _, h)) => h.book.clone(),
            None => Arc::new(Book::of(&g.items)),
        };
        let owned = book::read_owned(&crate::live::data_dir(&app.settings).join("owned-items.txt"));
        let h = Have {
            found: b.found(&g.items, &bags, &owned),
            shiny: b.found_shinies(&bags, &owned),
            book: b,
        };
        app.ui_state.collection = Some((v, std::time::Instant::now(), Arc::new(h)));
    }
    app.ui_state.collection.as_ref().map(|(_, _, h)| h.clone())
}

fn not_yet(app: &mut PupApp, ui: &mut egui::Ui, title: &str) {
    let pal = app.pal;
    let w = ui.available_width();
    widgets::card(ui, &pal, w, true, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "loot", title);
        widgets::hint(
            ui,
            &pal,
            "The collection needs the game files: they're read when the pup starts watching.",
        );
    });
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    if let Some(i) = widgets::chips(ui, &pal, &TABS, app.ui_state.collection_tab) {
        app.ui_state.collection_tab = i;
    }
    ui.add_space(8.0);
    match app.ui_state.collection_tab {
        1 => shinies(app, ui),
        2 => dungeons(app, ui),
        3 => holidays(app, ui),
        4 => chests(app, ui),
        _ => items(app, ui),
    }
}

fn day(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%-d %b %Y")
                .to_string()
        })
        .unwrap_or_default()
}

fn grey(px: &[u8]) -> Vec<u8> {
    px.chunks(4)
        .flat_map(|p| {
            let l = (0.3 * p[0] as f64 + 0.59 * p[1] as f64 + 0.11 * p[2] as f64) as u32;
            let l = (150 + l / 3).min(255) as u8;
            [l, l, l, (p[3] as u32 * 45 / 100) as u8]
        })
        .collect()
}

/// An item's picture, in colour or greyed (cached as its own texture).
pub fn picture_at(app: &mut PupApp, ui: &egui::Ui, id: i32, got: bool, r: Rect) -> bool {
    picture(app, ui, id, got, r)
}

fn picture(app: &mut PupApp, ui: &egui::Ui, id: i32, got: bool, r: Rect) -> bool {
    let files = app.files.clone();
    let Some(sp) = files.get().and_then(|g| g.sprite(id)) else {
        return false;
    };
    if got {
        app.pics.sprite(ui, id, &sp, r, 255);
    } else {
        let key = format!("grey-{id}");
        let (w, h) = (sp.w as usize, sp.h as usize);
        let argb: Vec<u32> = grey(&sp.rgba)
            .chunks(4)
            .map(|p| (p[3] as u32) << 24 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32)
            .collect();
        let s = (r.width() / w as f32).min(r.height() / h as f32);
        let at = r.center() - Vec2::new(w as f32, h as f32) * s / 2.0;
        app.pics.art(ui, &key, [w, h], || argb, at, s);
    }
    true
}

fn accent(tier: &str) -> Color32 {
    crate::theme::rgb(if tier == "ST" { 0xE0A100 } else { 0xA35BFF })
}

pub fn heart_at(p: &egui::Painter, at: Pos2, pal: &Palette) {
    heart(p, at, pal)
}

fn heart(p: &egui::Painter, at: Pos2, pal: &Palette) {
    const H: [&str; 6] = [
        ".kk.kk.", "krrkrrk", "krrrrrk", ".krrrk.", "..krk..", "...k...",
    ];
    let s = 10.0 / 7.0;
    for (r, row) in H.iter().enumerate() {
        for (c, ch) in row.chars().enumerate() {
            let col = match ch {
                'k' => pal.ink,
                'r' => pal.pink,
                _ => continue,
            };
            p.rect_filled(
                Rect::from_min_size(
                    at + Vec2::new(c as f32 * s, r as f32 * s),
                    Vec2::splat(s + 0.1),
                ),
                0.0,
                col,
            );
        }
    }
}

fn sparkle(p: &egui::Painter, c: Pos2, col: Color32) {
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
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

/// The tooltip of an item: its tier, where it drops (a few places), and what you have of it.
fn item_tip(ui: &mut egui::Ui, it: &Item, f: Option<&Found>) {
    ui.set_max_width(260.0);
    ui.label(RichText::new(format!("{} ({})", it.name, it.tier)).font(draw::bold(13.0)));
    let where_ = if it.places.len() > 6 {
        format!(
            "Drops in: {} and {} more places",
            it.places[..5].join(", "),
            it.places.len() - 5
        )
    } else {
        format!("Drops in: {}", it.places.join(", "))
    };
    ui.label(where_);
    match f {
        Some(f) => ui.label(f.describe()),
        None => ui.label(RichText::new("Not found yet").italics()),
    };
    ui.label(RichText::new("Click for RealmEye").italics());
}

const SLOT: f32 = 44.0;
const GAP: f32 = 6.0;

/// One place's items as a wrapping grid of slots; missing ones are greyed out (Java `BookPage.Grid`).
fn grid(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    items: &[&Item],
    found: &dyn Fn(&Item) -> Option<Found>,
) {
    let pal = app.pal;
    let per = (((ui.available_width() + GAP) / (SLOT + GAP)).floor() as usize).max(1);
    let rows = items.len().div_ceil(per);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), rows as f32 * (SLOT + GAP)),
        Sense::hover(),
    );
    for (i, it) in items.iter().enumerate() {
        let at = rect.min
            + Vec2::new(
                (i % per) as f32 * (SLOT + GAP),
                (i / per) as f32 * (SLOT + GAP),
            );
        let r = Rect::from_min_size(at, Vec2::splat(SLOT));
        let f = found(it);
        let got = f.is_some();
        let a = accent(&it.tier);
        let p = ui.painter();
        p.rect_filled(
            r,
            draw::rr(12.0),
            if got {
                draw::lerp(pal.sheet, a, 0.14)
            } else {
                pal.lav_soft
            },
        );
        p.rect_stroke(
            r.shrink(1.0),
            draw::rr(11.0),
            Stroke::new(if got { 2.4 } else { 1.4 }, if got { a } else { pal.line }),
            egui::StrokeKind::Middle,
        );
        if !picture(app, ui, it.id, got, r.shrink(6.0)) {
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                &it.tier,
                draw::bold(11.0),
                if got { pal.ink } else { pal.muted },
            );
        }
        let p = ui.painter();
        if got {
            heart(p, Pos2::new(r.right() - 13.0, r.top() + 3.0), &pal);
        }
        if it.name.ends_with("(Shiny)") {
            sparkle(
                p,
                r.min + Vec2::splat(10.0),
                if got {
                    crate::theme::rgb(0xF0B10A)
                } else {
                    pal.line
                },
            );
        }
        let resp = ui.interact(r, ui.scope_id().with(("book", i, it.id)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab(book::realmeye(&it.name)));
        }
        resp.on_hover_ui(|ui| item_tip(ui, it, f.as_ref()));
    }
}

/// A labelled bar: "name   3 / 10".
fn bar(ui: &mut egui::Ui, pal: &Palette, label: &str, right: &str, f: f64) {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(draw::bold(13.0)).color(pal.ink));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(right).font(draw::bold(12.5)).color(pal.muted));
        });
    });
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 8.0), Sense::hover());
    ui.painter().rect_filled(r, draw::rr(4.0), pal.line);
    let fw = (r.width() * f.clamp(0.0, 1.0) as f32).max(if f > 0.0 { 8.0 } else { 0.0 });
    ui.painter().rect_filled(
        Rect::from_min_size(r.min, Vec2::new(fw, 8.0)),
        draw::rr(4.0),
        pal.pink,
    );
}

// ------------------------------------------------------------------------------------------------ Items

fn items(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let Some(h) = have(app) else {
        return not_yet(app, ui, "Collection");
    };
    let bags = crate::loot_pages::log(app);
    let runs = crate::loot_pages::runs(app);
    let shiny = app.ui_state.book_shiny;
    let b = h.book.clone();
    let (list, found): (&[Item], &HashMap<usize, Found>) = if shiny {
        (&b.shinies, &h.shiny)
    } else {
        (&b.items, &h.found)
    };
    let places = if shiny {
        b.shiny_places()
    } else {
        b.places.clone()
    };
    let total = if shiny { b.shinies.len() } else { b.count() };
    let index_of = |it: &Item| list.iter().position(|x| std::ptr::eq(x, it));
    let found_of = |it: &Item| index_of(it).and_then(|i| found.get(&i).cloned());
    let w = ui.available_width();
    let mut bags_by: HashMap<String, usize> = HashMap::new();
    for e in bags.iter().filter(|e| !e.map.is_empty()) {
        *bags_by.entry(e.map.clone()).or_default() += 1;
    }
    let mut runs_by: HashMap<String, usize> = HashMap::new();
    for r in &runs {
        *runs_by.entry(r.map.clone()).or_default() += 1;
    }
    // dungeons you've run first (most runs first), then the rest by name
    let count_in = |m: &HashMap<String, usize>, place: &str| -> usize {
        m.iter()
            .filter(|(k, _)| book::same_place(k, place))
            .map(|(_, n)| n)
            .sum()
    };
    let mut order: Vec<(&book::Place, usize)> = places
        .iter()
        .map(|p| (p, count_in(&runs_by, &p.name)))
        .filter(|(p, n)| app.ui_state.book_all_places || *n > 0 || count_in(&bags_by, &p.name) > 0)
        .collect();
    order.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()))
    });
    let mut share = false;
    widgets::card(ui, &pal, w, true, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "loot", "Collection");
            widgets::hint(ui, &pal, &format!("{} of {total} found", found.len()));
        });
        ui.add_space(6.0);
        let st = &mut app.ui_state;
        if let Some(i) = widgets::chips(
            ui,
            &pal,
            &["UT and ST items", "Shiny items"],
            shiny as usize,
        ) {
            st.book_shiny = i == 1;
        }
        ui.add_space(8.0);
        if total == 0 {
            widgets::hint(
                ui,
                &pal,
                if shiny {
                    "The shiny items show up here once the pup has read the game files (they're listed there as their own items, labelled shiny)."
                } else {
                    "The collection book's item list is missing from the app."
                },
            );
            return;
        }
        bar(
            ui,
            &pal,
            if shiny {
                "Every shiny UT and ST item"
            } else {
                "Every UT and ST item that drops in bags"
            },
            &format!("{} / {total}", found.len()),
            found.len() as f64 / total as f64,
        );
        ui.add_space(10.0);
        // your newest finds
        let mut recent: Vec<(usize, &Found)> = found
            .iter()
            .filter(|(_, f)| f.times > 0 && f.first < i64::MAX)
            .map(|(i, f)| (*i, f))
            .collect();
        if !recent.is_empty() {
            recent.sort_by_key(|(_, f)| std::cmp::Reverse(f.first));
            ui.label(
                RichText::new("RECENT FINDS")
                    .font(draw::heavy(13.0))
                    .color(pal.ink),
            );
            ui.add_space(4.0);
            for (i, f) in recent.iter().take(6) {
                let it = &list[*i];
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                    ui.painter().rect_filled(r, draw::rr(8.0), pal.lav_soft);
                    picture(app, ui, it.id, true, r.shrink(4.0));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new(&it.name)
                                .font(draw::bold(13.0))
                                .color(pal.ink),
                        );
                        let place = if f.place.is_empty() {
                            String::new()
                        } else {
                            format!(" in {}", runlog::label(&f.place))
                        };
                        let times = if f.times > 1 {
                            format!("  ·  looted {} times", f.times)
                        } else {
                            String::new()
                        };
                        ui.label(
                            RichText::new(format!("First found {}{place}{times}", day(f.first)))
                                .font(draw::text(12.5))
                                .color(pal.muted),
                        );
                    });
                });
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
        }
        let st = &mut app.ui_state;
        ui.horizontal_wrapped(|ui| {
            if let Some(i) = widgets::chips(ui, &pal, &["All", "Missing", "Found"], st.book_show) {
                st.book_show = i;
            }
            ui.add_space(8.0);
            if let Some(i) = widgets::chips(
                ui,
                &pal,
                &["My dungeons", "Every dungeon"],
                st.book_all_places as usize,
            ) {
                st.book_all_places = i == 1;
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut st.book_search)
                    .hint_text("Find an item or dungeon")
                    .desired_width(220.0)
                    .margin(egui::Margin::symmetric(10, 7)),
            );
            share = ui
                .button(RichText::new("Share on Discord").font(draw::bold(12.5)))
                .clicked();
        });
        ui.add_space(14.0);
        let q = norm(&st.book_search);
        let show = st.book_show;
        let mut shown = 0;
        for (p, n) in &order {
            let hit = !q.is_empty() && norm(&p.name).contains(&q);
            let all: Vec<&Item> = book::sorted(p.items.iter().map(|i| &list[*i]).collect());
            let got = all.iter().filter(|it| found_of(it).is_some()).count();
            let items: Vec<&Item> = all
                .iter()
                .copied()
                .filter(|it| {
                    let g = found_of(it).is_some();
                    !(show == 1 && g || show == 2 && !g)
                })
                .filter(|it| q.is_empty() || hit || norm(&it.name).contains(&q))
                .collect();
            if items.is_empty() {
                continue;
            }
            shown += 1;
            let runs = if *n > 0 {
                format!("  ·  {n} {}", if *n == 1 { "run" } else { "runs" })
            } else {
                String::new()
            };
            bar(
                ui,
                &pal,
                &format!("{}{runs}", p.name),
                &format!("{got} / {}", all.len()),
                got as f64 / all.len() as f64,
            );
            ui.add_space(6.0);
            grid(app, ui, &items, &found_of);
            ui.add_space(14.0);
        }
        let st = &app.ui_state;
        if shown == 0 {
            widgets::hint(
                ui,
                &pal,
                &if !q.is_empty() {
                    format!("Nothing matches \"{}\".", st.book_search.trim())
                } else if show == 2 {
                    "Nothing found yet. Items you loot from now on get ticked off here.".into()
                } else if st.book_all_places {
                    "Nothing to show.".into()
                } else {
                    "Run a dungeon (or pick Every dungeon) and its items show up here.".into()
                },
            );
        }
        ui.add_space(6.0);
        widgets::hint(
            ui,
            &pal,
            "Counted from every bag the pup has seen (the Loot tab's log), plus everything it has seen in your vault, your seasonal vault and on your characters (open each vault once, and play each character for a minute). Where items drop comes from the RealmEye wiki, so very new items may be missing. Hover an item for details.",
        );
    });
    if share {
        share_on_discord(app, &b, shiny, &order, list, found, total);
    }
}

/// Posts a picture of your collection to your bag webhook (Java `shareCollection`).
fn share_on_discord(
    app: &mut PupApp,
    b: &Book,
    shiny: bool,
    order: &[(&book::Place, usize)],
    list: &[Item],
    found: &HashMap<usize, Found>,
    total: usize,
) {
    let map: std::collections::HashMap<String, String> =
        app.settings.map.clone().into_iter().collect();
    let url = wbp_post::links::post_url(&map, "", None);
    if !wbp_post::message::is_valid_url(&url) {
        app.note("*tilts head* paste your webhook URL on Settings first, then I can share your collection.".into());
        return;
    }
    let _ = b;
    let files = app.files.clone();
    let mut rows = Vec::new();
    for (p, n) in order {
        let items: Vec<&Item> = book::sorted(p.items.iter().map(|i| &list[*i]).collect());
        let have: Vec<&Item> = items
            .iter()
            .copied()
            .filter(|it| {
                list.iter()
                    .position(|x| std::ptr::eq(x, *it))
                    .is_some_and(|i| found.contains_key(&i))
            })
            .collect();
        if have.is_empty() && *n == 0 {
            continue;
        }
        rows.push(wbp_post::card::CollectionRow {
            place: p.name.clone(),
            have: have.len(),
            of: items.len(),
            icons: have
                .iter()
                .map(|it| {
                    files
                        .get()
                        .and_then(|g| g.sprite(it.id))
                        .map(|s| (*s).clone())
                })
                .collect(),
        });
        if rows.len() >= 12 {
            break;
        }
    }
    let who = app
        .state
        .me
        .get(&app.state.playing)
        .map(|(_, t)| t.name())
        .unwrap_or_default();
    let what = if shiny {
        "shiny collection"
    } else {
        "collection"
    };
    let Some(png) = wbp_post::card::collection_png(&who, what, found.len(), total, &rows) else {
        return;
    };
    let title = format!(
        "\u{1F4D6} {} collection",
        if who.is_empty() {
            "My".to_string()
        } else {
            format!("{who}'s")
        }
    );
    let json = format!(
        "{{\"username\":{},\"allowed_mentions\":{{\"parse\":[]}},\"embeds\":[{{\"title\":{},\"color\":{},\"image\":{{\"url\":\"attachment://collection.png\"}}}}]}}",
        wbp_post::message::json_str(&wbp_core::app_name::get()),
        wbp_post::message::json_str(&title),
        0xFF9EBBu32
    );
    let dir = crate::live::data_dir(&app.settings).join("outbox");
    let say = app.say_handle();
    std::thread::spawn(move || {
        let send =
            wbp_post::send::http(&format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION")));
        let log: wbp_post::send::Log = Arc::new(move |l: String| say(l));
        let poster = wbp_post::send::Poster::new(send, log, &dir);
        poster.post(
            &url,
            &json,
            &[("collection.png".to_string(), png)],
            "collection",
        );
    });
    app.note("*proudly trots off* sharing your collection on Discord~".into());
}

// ------------------------------------------------------------------------------------------------ Shinies

fn ago(at: i64) -> String {
    let m = (chrono::Utc::now().timestamp() - at) / 60;
    if m < 60 {
        return if m < 1 {
            "just now".into()
        } else {
            format!("{m} min ago")
        };
    }
    if m < 60 * 24 {
        return format!("{} h ago", m / 60);
    }
    let d = m / 60 / 24;
    if d == 1 {
        "yesterday".into()
    } else {
        format!("{d} days ago")
    }
}

fn stat(ui: &mut egui::Ui, pal: &Palette, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{label}:"))
                .font(draw::text(13.0))
                .color(pal.muted),
        );
        ui.label(RichText::new(value).font(draw::bold(13.0)).color(pal.ink));
    });
}

fn shinies(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let bags = crate::loot_pages::log(app);
    let files = app.files.clone();
    let shiny = |id: i32| files.get().is_some_and(|g| g.items.is_shiny(id));
    let name = |id: i32| {
        files
            .get()
            .map_or(format!("Item #{id}"), |g| g.items.info(id).name)
    };
    let mut drops: Vec<(i64, String, i32)> = Vec::new();
    for e in bags.iter() {
        for id in &e.items {
            if shiny(*id) {
                drops.push((e.at, e.map.clone(), *id));
            }
        }
    }
    drops.sort_by_key(|d| std::cmp::Reverse(d.0));
    let w = ui.available_width();
    widgets::card(ui, &pal, w, true, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "loot", "Shinies");
            if !drops.is_empty() {
                widgets::hint(
                    ui,
                    &pal,
                    &format!(
                        "{} found",
                        wbp_core::lootlog::count(drops.len()).trim_start_matches('×')
                    ),
                );
            }
        });
        ui.add_space(6.0);
        if drops.is_empty() {
            widgets::hint(ui, &pal, "No shiny items yet. Every shiny that drops in one of your bags while the puppy is watching is counted here, with a sparkle sound and a gold flash on the overlay. Loot > Collection > Items > Shiny items shows which ones you still need.");
            return;
        }
        let kinds: std::collections::HashSet<String> =
            drops.iter().map(|d| norm(&name(d.2))).collect();
        let now = chrono::Utc::now().timestamp();
        let week = drops.iter().filter(|d| d.0 >= now - 7 * 86400).count();
        let month = drops.iter().filter(|d| d.0 >= now - 30 * 86400).count();
        stat(ui, &pal, "Different shinies", &kinds.len().to_string());
        stat(
            ui,
            &pal,
            "This week / this month",
            &format!("{week} / {month}"),
        );
        let every = ((bags.len() as f64 / drops.len() as f64).round() as usize).max(1);
        stat(
            ui,
            &pal,
            "How often",
            &format!("about 1 in every {every} bags"),
        );
        stat(
            ui,
            &pal,
            "Last one",
            &format!("{}, {}", name(drops[0].2), ago(drops[0].0)),
        );
        // where they dropped
        let mut where_: Vec<(String, usize)> = Vec::new();
        for d in &drops {
            let p = if d.1.is_empty() {
                "Somewhere".to_string()
            } else {
                runlog::label(&d.1)
            };
            match where_.iter_mut().find(|(k, _)| *k == p) {
                Some(x) => x.1 += 1,
                None => where_.push((p, 1)),
            }
        }
        where_.sort_by_key(|x| std::cmp::Reverse(x.1));
        ui.add_space(16.0);
        ui.label(
            RichText::new(format!("WHERE THEY DROPPED  {}", where_.len()))
                .font(draw::heavy(13.0))
                .color(pal.ink),
        );
        ui.add_space(4.0);
        for (p, n) in where_.iter().take(10) {
            stat(
                ui,
                &pal,
                p,
                &format!("{n} {}", if *n == 1 { "shiny" } else { "shinies" }),
            );
        }
        if where_.len() > 10 {
            widgets::hint(ui, &pal, &format!("and {} more places", where_.len() - 10));
        }
        ui.add_space(16.0);
        ui.label(
            RichText::new("EVERY SHINY")
                .font(draw::heavy(13.0))
                .color(pal.ink),
        );
        ui.add_space(4.0);
        for (at, map, id) in drops.iter().take(100) {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                ui.painter().rect_filled(r, draw::rr(8.0), pal.lav_soft);
                picture(app, ui, *id, true, r.shrink(4.0));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let place = if map.is_empty() {
                        String::new()
                    } else {
                        format!(" in {}", runlog::label(map))
                    };
                    ui.label(
                        RichText::new(format!("{}{place}", name(*id)))
                            .font(draw::bold(13.0))
                            .color(pal.ink),
                    );
                    let when = chrono::DateTime::from_timestamp(*at, 0)
                        .map(|d| {
                            d.with_timezone(&chrono::Local)
                                .format("%-d %b %Y, %-I:%M %p")
                                .to_string()
                        })
                        .unwrap_or_default();
                    ui.label(RichText::new(when).font(draw::text(12.5)).color(pal.muted));
                });
            });
            ui.add_space(4.0);
        }
        if drops.len() > 100 {
            widgets::hint(ui, &pal, "Showing the newest 100.");
        }
    });
}

// ------------------------------------------------------------------------------------------------ Dungeons

const COL_W: f32 = 214.0;
const LINE: f32 = 24.0;

fn dungeons(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let Some(h) = have(app) else {
        return not_yet(app, ui, "Dungeons");
    };
    let b = h.book.clone();
    let q = norm(&app.ui_state.dungeon_search);
    let mut shown: Vec<&book::Dungeon> = book::dungeons()
        .iter()
        .filter(|d| {
            q.is_empty()
                || norm(&d.name).contains(&q)
                || norm(&d.kind).contains(&q)
                || d.drops.iter().any(|(s, _)| norm(s).contains(&q))
                || d.ut.iter().chain(&d.st).any(|s| norm(s).contains(&q))
        })
        .collect();
    let by_diff = |a: &&book::Dungeon, c: &&book::Dungeon| {
        a.difficulty
            .total_cmp(&c.difficulty)
            .then_with(|| a.name.to_lowercase().cmp(&c.name.to_lowercase()))
    };
    if app.ui_state.dungeon_easiest {
        shown.sort_by(by_diff);
    } else {
        shown.sort_by(|a, c| {
            book::type_index(&a.kind)
                .cmp(&book::type_index(&c.kind))
                .then_with(|| by_diff(a, c))
        });
    }
    let shiny_by_base: HashMap<String, usize> = b
        .shinies
        .iter()
        .enumerate()
        .map(|(i, s)| (norm(&s.name.replace(" (Shiny)", "")), i))
        .collect();
    let w = ui.available_width();
    widgets::card(ui, &pal, w, true, |ui| {
        let st = &mut app.ui_state;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut st.dungeon_search)
                    .hint_text("Find a dungeon, enemy or item")
                    .desired_width(220.0)
                    .margin(egui::Margin::symmetric(10, 7)),
            );
            if let Some(i) = widgets::chips(
                ui,
                &pal,
                &["Group by type", "Easiest first"],
                st.dungeon_easiest as usize,
            ) {
                st.dungeon_easiest = i == 1;
            }
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    shown.len(),
                    if shown.len() == 1 {
                        "dungeon"
                    } else {
                        "dungeons"
                    }
                ))
                .font(draw::bold(12.0))
                .color(pal.ink),
            );
        });
        widgets::hint(ui, &pal, "Hover over an item to see if it's in your collection. Items you have are in colour with a heart.");
        ui.add_space(8.0);
        if shown.is_empty() {
            widgets::hint(
                ui,
                &pal,
                if book::dungeons().is_empty() {
                    "The dungeon list is missing from the app."
                } else {
                    "Nothing matches that."
                },
            );
            return;
        }
        let rows_ut = shown.iter().map(|d| d.ut.len()).max().unwrap_or(0).max(1);
        let rows_st = shown.iter().map(|d| d.st.len()).max().unwrap_or(0).max(1);
        let rows_drops = shown
            .iter()
            .map(|d| d.drops.len())
            .max()
            .unwrap_or(0)
            .max(1);
        let shinies_of = |d: &book::Dungeon| -> Vec<usize> {
            d.ut.iter()
                .chain(&d.st)
                .filter_map(|n| shiny_by_base.get(&norm(n)).copied())
                .collect()
        };
        let rows_shiny = shown
            .iter()
            .map(|d| shinies_of(d).len())
            .max()
            .unwrap_or(0)
            .max(1);
        egui::ScrollArea::horizontal()
            .id_salt("dungeon-table")
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (i, d) in shown.iter().enumerate() {
                        let first =
                            app.ui_state.dungeon_easiest || i == 0 || shown[i - 1].kind != d.kind;
                        ui.vertical(|ui| {
                            ui.set_width(COL_W);
                            column(
                                app,
                                ui,
                                &pal,
                                d,
                                first,
                                &h,
                                &b,
                                &shinies_of(d),
                                [rows_drops, rows_ut, rows_st, rows_shiny],
                            );
                        });
                        let (sep, _) = ui.allocate_exact_size(Vec2::new(1.0, 10.0), Sense::hover());
                        let _ = sep;
                    }
                });
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn column(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    pal: &Palette,
    d: &book::Dungeon,
    first: bool,
    h: &Have,
    b: &Book,
    shinies: &[usize],
    rows: [usize; 4],
) {
    let have_name = |n: &str| b.index_of(n).is_some_and(|i| h.found.contains_key(&i));
    let top = ui.cursor().min;
    let line = |ui: &egui::Ui, y: f32| {
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(top.x, y), Vec2::new(COL_W, 1.0)),
            0.0,
            pal.line,
        );
    };
    // the type (once per group), the name, how much you have
    let (tr, _) = ui.allocate_exact_size(Vec2::new(COL_W, 18.0), Sense::hover());
    if first {
        let f = draw::bold(10.0);
        let t = draw::fit(ui.painter(), &d.kind.to_uppercase(), &f, COL_W - 20.0);
        ui.painter().text(
            Pos2::new(tr.left() + 12.0, tr.center().y),
            Align2::LEFT_CENTER,
            t,
            f,
            pal.muted,
        );
    }
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        let f = draw::bold(15.0);
        ui.label(
            RichText::new(draw::fit(ui.painter(), &d.name, &f, COL_W - 22.0))
                .font(f)
                .color(pal.ink),
        );
    });
    let all: Vec<&String> = d.ut.iter().chain(&d.st).collect();
    let n_have = all.iter().filter(|n| have_name(n)).count();
    let full = !all.is_empty() && n_have == all.len();
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(
            RichText::new(if all.is_empty() {
                "No UT or ST items".to_string()
            } else {
                format!("Collected {n_have} of {}", all.len())
            })
            .font(draw::bold(11.0))
            .color(if full { pal.teal } else { pal.muted }),
        );
    });
    line(ui, ui.cursor().min.y);
    ui.add_space(6.0);
    // difficulty: ten little pips and the number
    let (r, _) = ui.allocate_exact_size(Vec2::new(COL_W, 26.0), Sense::hover());
    if d.difficulty > 0.0 {
        for p in 1..=10 {
            let px = r.left() + 12.0 + (p - 1) as f32 * 10.0;
            let pip = Rect::from_min_size(Pos2::new(px, r.top() + 6.0), Vec2::new(8.0, 11.0));
            ui.painter().rect_filled(pip, 0.0, pal.line);
            if d.difficulty >= p as f64 {
                ui.painter().rect_filled(pip, 0.0, pal.pink);
            } else if d.difficulty >= p as f64 - 0.5 {
                ui.painter().rect_filled(
                    Rect::from_min_size(pip.min, Vec2::new(4.0, 11.0)),
                    0.0,
                    pal.pink,
                );
            }
        }
        let n = if d.difficulty.fract() == 0.0 {
            format!("{}", d.difficulty as i64)
        } else {
            format!("{}", d.difficulty)
        };
        ui.painter().text(
            Pos2::new(r.left() + 120.0, r.center().y),
            Align2::LEFT_CENTER,
            n,
            draw::bold(13.0),
            pal.ink,
        );
    } else {
        ui.painter().text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            "Not rated",
            draw::text(12.0),
            pal.muted,
        );
    }
    line(ui, ui.cursor().min.y);
    // portal drops
    let block = |ui: &mut egui::Ui, n: usize, extra: f32, body: &mut dyn FnMut(&mut egui::Ui)| {
        let start = ui.cursor().min.y;
        ui.add_space(10.0);
        body(ui);
        let want = start + 20.0 + extra + n as f32 * LINE;
        let now = ui.cursor().min.y;
        if want > now {
            ui.add_space(want - now);
        }
    };
    block(ui, rows[0], 0.0, &mut |ui| {
        if d.drops.is_empty() {
            ui.label(
                RichText::new("   Not listed")
                    .font(draw::text(12.0))
                    .color(pal.muted),
            );
        }
        for (s, always) in &d.drops {
            ui.horizontal(|ui| {
                ui.set_height(LINE - 4.0);
                ui.add_space(8.0);
                let f = draw::text(13.0);
                ui.label(
                    RichText::new(draw::fit(
                        ui.painter(),
                        s,
                        &f,
                        COL_W - 24.0 - if *always { 48.0 } else { 0.0 },
                    ))
                    .font(f)
                    .color(pal.ink),
                );
                if *always {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("always")
                            .font(draw::bold(10.0))
                            .color(pal.pink_ink),
                    );
                }
            });
        }
    });
    line(ui, ui.cursor().min.y);
    for (names, tier, n) in [(&d.ut, "UT", rows[1]), (&d.st, "ST", rows[2])] {
        block(ui, n, 24.0, &mut |ui| {
            if names.is_empty() {
                ui.label(
                    RichText::new("   None")
                        .font(draw::text(12.0))
                        .color(pal.muted),
                );
                return;
            }
            let got = names.iter().filter(|n| have_name(n)).count();
            let a = accent(tier);
            chip(
                ui,
                pal,
                &format!("{} {tier}  ·  {got} collected", names.len()),
                a,
                0.25,
            );
            for name in names.iter() {
                let it = b.index_of(name).map(|i| &b.items[i]);
                let f = b.index_of(name).and_then(|i| h.found.get(&i)).cloned();
                entry(
                    app,
                    ui,
                    pal,
                    name,
                    it.map_or(-1, |i| i.id),
                    f.is_some(),
                    a,
                    |ui| match it {
                        None => {
                            ui.label(RichText::new(name).font(draw::bold(13.0)));
                            ui.label(RichText::new("Not in the collection log").italics());
                        }
                        Some(it) => item_tip(ui, it, f.as_ref()),
                    },
                );
            }
        });
        line(ui, ui.cursor().min.y);
    }
    // the shiny versions of its items
    block(ui, rows[3], 24.0, &mut |ui| {
        if b.shinies.is_empty() {
            ui.label(
                RichText::new("   Shows up once the pup has\n   read the game files")
                    .font(draw::text(12.0))
                    .color(pal.muted),
            );
            return;
        }
        if shinies.is_empty() {
            ui.label(
                RichText::new("   None")
                    .font(draw::text(12.0))
                    .color(pal.muted),
            );
            return;
        }
        let got = shinies.iter().filter(|i| h.shiny.contains_key(i)).count();
        chip(
            ui,
            pal,
            &format!("{} shiny  ·  {got} collected", shinies.len()),
            crate::theme::rgb(0xF0B10A),
            0.35,
        );
        for i in shinies {
            let it = &b.shinies[*i];
            let f = h.shiny.get(i).cloned();
            entry(
                app,
                ui,
                pal,
                &it.name.replace(" (Shiny)", ""),
                it.id,
                f.is_some(),
                accent(&it.tier),
                |ui| item_tip(ui, it, f.as_ref()),
            );
        }
    });
    line(ui, ui.cursor().min.y);
}

fn chip(ui: &mut egui::Ui, pal: &Palette, text: &str, a: Color32, dark: f32) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(draw::lerp(pal.sheet, a, 0.16))
            .corner_radius(draw::rr(8.0))
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.label(RichText::new(text).font(draw::bold(11.0)).color(draw::lerp(
                    a,
                    Color32::BLACK,
                    dark,
                )));
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn entry(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    pal: &Palette,
    name: &str,
    id: i32,
    got: bool,
    a: Color32,
    tip: impl FnOnce(&mut egui::Ui),
) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(COL_W, LINE), Sense::click());
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(r.left() + 12.0, r.top() + 3.0),
            Vec2::new(3.0, LINE - 6.0),
        ),
        0.0,
        if got { a } else { pal.line },
    );
    let mut tx = r.left() + 20.0;
    if id > 0
        && picture(
            app,
            ui,
            id,
            got,
            Rect::from_min_size(Pos2::new(tx, r.top() + 2.0), Vec2::splat(20.0)),
        )
    {
        tx += 25.0;
    }
    let f = if got {
        draw::bold(13.0)
    } else {
        draw::text(13.0)
    };
    let s = draw::fit(ui.painter(), name, &f, r.right() - tx - 22.0);
    ui.painter().text(
        Pos2::new(tx, r.center().y),
        Align2::LEFT_CENTER,
        s,
        f,
        if got { pal.ink } else { pal.muted },
    );
    if got {
        heart(
            ui.painter(),
            Pos2::new(r.right() - 20.0, r.top() + 7.0),
            pal,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        ui.ctx()
            .open_url(egui::OpenUrl::new_tab(book::realmeye(name)));
    }
    resp.on_hover_ui(tip);
}

// ------------------------------------------------------------------------------------------------ Holidays

fn holidays(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let Some(h) = have(app) else {
        return not_yet(app, ui, "Holidays");
    };
    let b = h.book.clone();
    let month = chrono::Datelike::month(&chrono::Local::now());
    let mut all: Vec<&book::Event> = book::events().iter().collect();
    all.sort_by_key(|e| e.months_away(month));
    let has = |n: &str| b.index_of(n).is_some_and(|i| h.found.contains_key(&i));
    let total: usize = all.iter().map(|e| e.items.len()).sum();
    let got: usize = all
        .iter()
        .flat_map(|e| &e.items)
        .filter(|(_, n)| has(n))
        .count();
    let w = ui.available_width();
    widgets::card(ui, &pal, w, true, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "loot", "Holidays");
            if total > 0 {
                widgets::hint(ui, &pal, &format!("{got} of {total} event items"));
            }
        });
        if all.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "The holiday item list is missing from this copy of the pup.",
            );
            return;
        }
        widgets::hint(ui, &pal, "Items that only drop during holidays and special events, by event. During an event most bosses drop its items, so the months show when to hunt. Ones you've looted (or have in your vault or on a character) are ticked.");
        ui.add_space(12.0);
        for e in &all {
            let n = e.items.iter().filter(|(_, n)| has(n)).count();
            ui.horizontal(|ui| {
                ui.label(RichText::new(&e.name).font(draw::bold(15.0)).color(pal.ink));
                if e.on_now(month) {
                    egui::Frame::new()
                        .fill(pal.pink)
                        .corner_radius(draw::rr(9.0))
                        .inner_margin(egui::Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("On now")
                                    .font(draw::bold(11.0))
                                    .color(Color32::WHITE),
                            );
                        });
                }
                ui.label(
                    RichText::new(format!("{}  ·  {n} of {}", e.when(), e.items.len()))
                        .font(draw::text(12.0))
                        .color(pal.muted),
                );
            });
            ui.add_space(6.0);
            let mut items: Vec<&(String, String)> = e.items.iter().collect();
            items.sort_by(|a, c| {
                has(&a.1)
                    .cmp(&has(&c.1))
                    .then_with(|| a.1.to_lowercase().cmp(&c.1.to_lowercase()))
            });
            let per = (((ui.available_width() + 8.0) / 188.0).floor() as usize).clamp(1, 3);
            let cw = (ui.available_width() - (per - 1) as f32 * 8.0) / per as f32;
            for row in items.chunks(per) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (tier, name) in row {
                        let idx = b.index_of(name);
                        let f = idx.and_then(|i| h.found.get(&i)).cloned();
                        let got = f.is_some();
                        let a = accent(tier);
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(cw, 40.0), Sense::click());
                        ui.painter().rect_filled(
                            r,
                            draw::rr(10.0),
                            if got {
                                draw::lerp(pal.sheet, a, 0.14)
                            } else {
                                pal.lav_soft
                            },
                        );
                        ui.painter().rect_stroke(
                            r.shrink(1.0),
                            draw::rr(9.0),
                            Stroke::new(2.0, if got { a } else { pal.line }),
                            egui::StrokeKind::Middle,
                        );
                        let mut x = r.left() + 6.0;
                        if let Some(it) = idx.map(|i| &b.items[i]).filter(|it| it.id > 0) {
                            if picture(
                                app,
                                ui,
                                it.id,
                                got,
                                Rect::from_min_size(Pos2::new(x, r.top() + 6.0), Vec2::splat(28.0)),
                            ) {
                                x += 34.0;
                            }
                        }
                        let fnt = if got {
                            draw::bold(12.0)
                        } else {
                            draw::text(12.0)
                        };
                        let s = draw::fit(
                            ui.painter(),
                            name,
                            &fnt,
                            r.right() - x - if got { 22.0 } else { 8.0 },
                        );
                        ui.painter().text(
                            Pos2::new(x, r.center().y),
                            Align2::LEFT_CENTER,
                            s,
                            fnt,
                            if got { pal.ink } else { pal.muted },
                        );
                        if got {
                            heart(
                                ui.painter(),
                                Pos2::new(r.right() - 18.0, r.center().y - 5.0),
                                &pal,
                            );
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab(book::realmeye(name)));
                        }
                        resp.on_hover_ui(|ui| {
                            ui.label(
                                RichText::new(format!("{name} ({tier})")).font(draw::bold(13.0)),
                            );
                            ui.label(
                                f.as_ref()
                                    .map_or("Still needed".to_string(), |f| f.describe()),
                            );
                            ui.label(RichText::new("Click for RealmEye").italics());
                        });
                    }
                });
                ui.add_space(8.0);
            }
            ui.add_space(10.0);
        }
    });
}

// ------------------------------------------------------------------------------------------------ Quest Chests

fn short(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%-d %b, %-I:%M %p")
                .to_string()
        })
        .unwrap_or_default()
}

fn chests(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let dir = crate::live::data_dir(&app.settings);
    let chests = book::read_chests(&dir.join("quest-chests.txt"));
    let bags = crate::loot_pages::log(app);
    let files = app.files.clone();
    let name = |id: i32| {
        files
            .get()
            .map_or(format!("Item #{id}"), |g| g.items.info(id).name)
    };
    let chest_name = |c: i32| {
        let n = name(c);
        if c <= 0 || n.starts_with("Item #") {
            "Reward chest".to_string()
        } else {
            n
        }
    };
    let w = ui.available_width();
    widgets::card(ui, &pal, w, true, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "loot", "Quest chests");
            if !chests.is_empty() {
                widgets::hint(ui, &pal, &format!("{} opened", chests.len()));
            }
        });
        ui.add_space(6.0);
        if chests.is_empty() {
            widgets::hint(ui, &pal, "Open a quest chest (or any reward chest) in your vault and what came out of it shows up here. It's kept in quest-chests.txt next to the app.");
        } else {
            let mut kinds: Vec<(String, usize)> = Vec::new();
            for c in &chests {
                let n = chest_name(c.chest);
                match kinds.iter_mut().find(|(k, _)| *k == n) {
                    Some(x) => x.1 += 1,
                    None => kinds.push((n, 1)),
                }
            }
            widgets::hint(
                ui,
                &pal,
                &kinds
                    .iter()
                    .map(|(k, n)| format!("{k} x{n}"))
                    .collect::<Vec<_>>()
                    .join("   "),
            );
            ui.add_space(10.0);
            for c in chests.iter().rev().take(60) {
                ui.label(
                    RichText::new(format!("{}   {}", chest_name(c.chest), short(c.at)))
                        .font(draw::text(12.5))
                        .color(pal.muted),
                );
                let e = wbp_core::lootlog::Entry {
                    items: c.items.clone(),
                    ..Default::default()
                };
                crate::loot_pages::item_strip(app, ui, &e, usize::MAX);
                widgets::hint(
                    ui,
                    &pal,
                    &c.items
                        .iter()
                        .map(|i| name(*i))
                        .collect::<Vec<_>>()
                        .join(", "),
                );
                ui.add_space(12.0);
            }
        }
        // bags that dropped in your vault
        let vault: Vec<&wbp_core::lootlog::Entry> =
            bags.iter().filter(|e| runlog::is_vault(&e.map)).collect();
        ui.add_space(10.0);
        ui.label(
            RichText::new(format!(
                "BAGS IN YOUR VAULT{}",
                if vault.is_empty() {
                    String::new()
                } else {
                    format!("  {}", vault.len())
                }
            ))
            .font(draw::heavy(13.0))
            .color(pal.ink),
        );
        ui.add_space(6.0);
        if vault.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "Loot bags that drop in your vault show up here too.",
            );
            return;
        }
        for e in vault.iter().rev().take(30) {
            let kind = e.kind.map_or("?", |k| k.name());
            ui.label(
                RichText::new(format!("{kind} bag   {}", short(e.at)))
                    .font(draw::text(12.5))
                    .color(pal.muted),
            );
            crate::loot_pages::item_strip(app, ui, e, usize::MAX);
            ui.add_space(10.0);
        }
    });
}
