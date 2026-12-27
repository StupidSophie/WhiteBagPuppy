//! Loot > Item finder (Java `ItemFinderPage`, 2.34.0): every UT and ST item by what it is. A Category menu (Weapon,
//! Ability and Armor each open their types; Ring is one list), with Tier, Class and a search beside it. Click an
//! item for a big picture, who can wear it, every dungeon it drops in (with your runs and dry streak there), and
//! your own finds.

use std::collections::{BTreeMap, HashSet};

use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;
use wbp_app::collection::{self as book, Item};
use wbp_core::lootbook::norm;

const WEAPONS: [i32; 6] = [1, 2, 3, 8, 17, 24];
const ARMOR: [i32; 3] = [6, 7, 14];
const RING: i32 = 9;

/// What the game's slot type numbers are.
pub fn slot_name(slot: i32) -> String {
    match slot {
        1 => "Sword",
        2 => "Dagger",
        3 => "Bow",
        4 => "Tome",
        5 => "Shield",
        6 => "Leather armor",
        7 => "Heavy armor",
        8 => "Wand",
        9 => "Ring",
        11 => "Spell",
        12 => "Seal",
        13 => "Cloak",
        14 => "Robe",
        15 => "Quiver",
        16 => "Helm",
        17 => "Staff",
        18 => "Poison",
        19 => "Skull",
        20 => "Trap",
        21 => "Orb",
        22 => "Prism",
        23 => "Scepter",
        24 => "Katana",
        25 => "Star",
        27 => "Wakizashi",
        28 => "Lute",
        29 => "Mace",
        30 => "Sheath",
        31 => "Sigil",
        _ => return format!("Type {slot}"),
    }
    .into()
}

/// "weapon", "ability", "armor", "ring", or "" for things that aren't gear.
pub fn group(slot: i32) -> &'static str {
    if slot <= 0 || slot == 10 {
        ""
    } else if slot == RING {
        "ring"
    } else if WEAPONS.contains(&slot) {
        "weapon"
    } else if ARMOR.contains(&slot) {
        "armor"
    } else {
        "ability"
    }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let files = app.files.clone();
    let Some(g) = files.get() else {
        let w = ui.available_width();
        widgets::card(ui, &pal, w, true, |ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "search", "Item finder");
            widgets::hint(
                ui,
                &pal,
                "The item finder needs the game files: they're read when the pup starts watching.",
            );
        });
        return;
    };
    let Some(have) = crate::collection::have_now(app) else {
        return;
    };
    let b = have.book.clone();
    // every item once (items can drop in several places)
    let mut seen = HashSet::new();
    let all: Vec<&Item> = book::sorted(
        b.places
            .iter()
            .flat_map(|p| p.items.iter().copied())
            .filter(|i| seen.insert(*i))
            .map(|i| &b.items[i])
            .collect(),
    );
    let slot_of = |it: &Item| -> i32 {
        if it.id <= 0 {
            return -1;
        }
        g.items
            .object(it.id)
            .and_then(|o| o.slot_type.as_ref())
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(-1)
    };
    let class_slots = |t: i32| -> Option<Vec<i32>> {
        g.items
            .object(t)
            .and_then(|o| o.slot_types.as_ref())
            .map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect())
    };
    let classes = g.items.class_types();
    let found_of = |it: &Item| {
        b.index_of(&it.name)
            .and_then(|i| have.found.get(&i).cloned())
    };
    let st = &app.ui_state;
    let (cat, slot, tier, class) = (
        st.finder_cat.clone(),
        st.finder_slot,
        st.finder_tier,
        st.finder_class,
    );
    let q = norm(&st.finder_search);
    let matches = |it: &Item| {
        let s = slot_of(it);
        if !cat.is_empty() && (group(s) != cat || (slot > 0 && s != slot)) {
            return false;
        }
        if (tier == 1 && it.tier != "UT") || (tier == 2 && it.tier != "ST") {
            return false;
        }
        if class > 0 && s > 0 && s != RING && class_slots(class).is_some_and(|c| !c.contains(&s)) {
            return false;
        }
        q.is_empty()
            || norm(&it.name).contains(&q)
            || it.places.iter().any(|p| norm(p).contains(&q))
    };
    let shown: Vec<&Item> = all.iter().copied().filter(|it| matches(it)).collect();
    let mut selected = st
        .finder_pick
        .clone()
        .filter(|n| shown.iter().any(|it| it.name == *n));
    if selected.is_none() && !shown.is_empty() && (!cat.is_empty() || !q.is_empty()) {
        selected = Some(shown[0].name.clone());
    }
    app.ui_state.finder_pick = selected.clone();
    let label = if cat.is_empty() {
        "Everything".to_string()
    } else if slot > 0 && cat != "ring" {
        format!("{}: {}", cap(&cat), slot_name(slot))
    } else {
        cap(&cat)
    };
    let known = all.iter().any(|it| slot_of(it) > 0);
    let mut per_slot: BTreeMap<i32, usize> = BTreeMap::new();
    for it in &all {
        let s = slot_of(it);
        if s > 0 {
            *per_slot.entry(s).or_default() += 1;
        }
    }
    let w = ui.available_width();
    let mut pick: Option<(String, i32)> = None;
    widgets::card(ui, &pal, w, true, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "search", "Item finder");
            widgets::hint(ui, &pal, &format!("{} UT and ST items", all.len()));
        });
        widgets::hint(ui, &pal, "Pick a category to see every item of that kind, then click one to see where it drops and what you've found.");
        ui.add_space(8.0);
        let st = &mut app.ui_state;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Category")
                    .font(draw::bold(13.0))
                    .color(pal.ink),
            );
            ui.add_enabled_ui(known, |ui| {
                ui.menu_button(
                    RichText::new(format!("{label}  ▾")).font(draw::bold(13.0)),
                    |ui| {
                        if ui.button(format!("Everything   ({})", all.len())).clicked() {
                            pick = Some((String::new(), -1));
                            ui.close();
                        }
                        ui.separator();
                        for gname in ["weapon", "ability", "armor"] {
                            let mut kinds: Vec<(i32, usize)> = per_slot
                                .iter()
                                .filter(|(s, _)| group(**s) == gname)
                                .map(|(s, n)| (*s, *n))
                                .collect();
                            kinds.sort_by_key(|(s, _)| slot_name(*s).to_lowercase());
                            let total: usize = kinds.iter().map(|(_, n)| n).sum();
                            ui.menu_button(cap(gname), |ui| {
                                let all_label = if gname == "armor" {
                                    "All armor".to_string()
                                } else {
                                    format!("All {gname}s")
                                };
                                if ui.button(format!("{all_label}   ({total})")).clicked() {
                                    pick = Some((gname.to_string(), -1));
                                    ui.close();
                                }
                                ui.separator();
                                for (s, n) in kinds {
                                    if ui.button(format!("{}   ({n})", slot_name(s))).clicked() {
                                        pick = Some((gname.to_string(), s));
                                        ui.close();
                                    }
                                }
                            });
                        }
                        if ui
                            .button(format!(
                                "Ring   ({})",
                                per_slot.get(&RING).copied().unwrap_or(0)
                            ))
                            .clicked()
                        {
                            pick = Some(("ring".to_string(), -1));
                            ui.close();
                        }
                    },
                );
            });
            ui.add_space(10.0);
            if let Some(i) = widgets::chips(ui, &pal, &["UT and ST", "UT", "ST"], st.finder_tier) {
                st.finder_tier = i;
            }
            ui.add_space(10.0);
            let name_of = |t: i32| g.items.info(t).name;
            egui::ComboBox::from_id_salt("finder-class")
                .selected_text(if st.finder_class > 0 {
                    name_of(st.finder_class)
                } else {
                    "Any class".into()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.finder_class, -1, "Any class");
                    for t in &classes {
                        ui.selectable_value(&mut st.finder_class, *t, name_of(*t));
                    }
                })
                .response
                .on_hover_text("Only items this class can wear");
            ui.add_space(10.0);
            ui.add(
                egui::TextEdit::singleline(&mut st.finder_search)
                    .hint_text("Item or dungeon")
                    .desired_width(160.0)
                    .margin(egui::Margin::symmetric(10, 7)),
            );
        });
        if !known {
            widgets::hint(ui, &pal, "Categories and classes work once the pup has read the game files. Searching works already.");
        }
        ui.add_space(10.0);
        let wide = ui.available_width() >= 760.0;
        let detail_w = if wide { 360.0 } else { ui.available_width() };
        let grid_w = if wide {
            ui.available_width() - detail_w - 18.0
        } else {
            ui.available_width()
        };
        let mut clicked = None;
        let mut body = |ui: &mut egui::Ui, app: &mut PupApp| {
            ui.vertical(|ui| {
                ui.set_width(grid_w);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(label.to_uppercase())
                            .font(draw::heavy(13.0))
                            .color(pal.ink),
                    );
                    widgets::hint(
                        ui,
                        &pal,
                        &format!(
                            "{} {}",
                            shown.len(),
                            if shown.len() == 1 { "item" } else { "items" }
                        ),
                    );
                });
                ui.add_space(8.0);
                if shown.is_empty() {
                    let st = &app.ui_state;
                    widgets::hint(
                        ui,
                        &pal,
                        &if q.is_empty() {
                            "Nothing in this category with these filters.".to_string()
                        } else {
                            format!("Nothing matches \"{}\".", st.finder_search.trim())
                        },
                    );
                }
                clicked = tiles(app, ui, &shown, grid_w, selected.as_deref(), &found_of);
            });
        };
        let detail = |ui: &mut egui::Ui, app: &mut PupApp| {
            ui.vertical(|ui| {
                ui.set_width(detail_w);
                let Some(it) = selected
                    .as_ref()
                    .and_then(|n| shown.iter().find(|it| it.name == *n))
                else {
                    widgets::hint(ui, &pal, "Click an item to see where it drops.");
                    return;
                };
                let s = slot_of(it);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(76.0), Sense::hover());
                    if !(it.id > 0
                        && crate::collection::picture_at(app, ui, it.id, true, r.shrink(6.0)))
                    {
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            &it.tier,
                            draw::heavy(20.0),
                            pal.muted,
                        );
                    }
                    ui.vertical(|ui| {
                        let c =
                            crate::theme::rgb(if it.tier == "ST" { 0xC98A00 } else { 0x8A4FE0 });
                        let kind = if s > 0 {
                            format!("{} · {}", it.tier, slot_name(s))
                        } else {
                            it.tier.clone()
                        };
                        ui.label(RichText::new(kind).font(draw::bold(13.0)).color(c));
                        ui.label(
                            RichText::new(&it.name)
                                .font(draw::bold(15.0))
                                .color(pal.ink),
                        );
                    });
                });
                ui.add_space(8.0);
                // who can wear it
                let who = if s == RING {
                    "Every class".to_string()
                } else if s <= 0 {
                    String::new()
                } else {
                    classes
                        .iter()
                        .filter(|t| class_slots(**t).is_some_and(|c| c.contains(&s)))
                        .map(|t| g.items.info(*t).name)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let small = |ui: &mut egui::Ui, t: &str| {
                    ui.label(RichText::new(t).font(draw::bold(12.0)).color(pal.ink));
                };
                if !who.is_empty() {
                    small(ui, "Who can wear it");
                    widgets::hint(ui, &pal, &who);
                    ui.add_space(8.0);
                }
                small(
                    ui,
                    &if it.places.len() == 1 {
                        "Drops in".to_string()
                    } else {
                        format!("Drops in {} places", it.places.len())
                    },
                );
                let streaks = {
                    let runs = crate::loot_pages::runs(app);
                    let bags = crate::loot_pages::log(app);
                    wbp_core::drystreak::compute(&runs, &bags, &Default::default())
                };
                for place in it.places.iter().take(12) {
                    let yours = streaks
                        .iter()
                        .find(|s| !s.map.is_empty() && book::same_place(&s.map, place))
                        .map(|s| {
                            format!(
                                "  ·  you've run it {} {}{}",
                                s.runs,
                                if s.runs == 1 { "time" } else { "times" },
                                if wbp_core::drystreak::no_whites(&s.map, &Default::default()) {
                                    String::new()
                                } else {
                                    format!(", {} dry", s.current)
                                }
                            )
                        })
                        .unwrap_or_default();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("• {place}"))
                                .font(draw::bold(13.0))
                                .color(pal.ink),
                        );
                        if !yours.is_empty() {
                            ui.label(RichText::new(yours).font(draw::text(13.0)).color(pal.muted));
                        }
                    });
                }
                if it.places.len() > 12 {
                    widgets::hint(
                        ui,
                        &pal,
                        &format!("and {} more places", it.places.len() - 12),
                    );
                }
                ui.add_space(8.0);
                small(ui, "Your finds");
                widgets::hint(
                    ui,
                    &pal,
                    &found_of(it).map_or("Not found yet.".to_string(), |f| f.describe()),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if widgets::big_button(ui, &pal, "Open on RealmEye").clicked() {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(book::realmeye(&it.name)));
                    }
                    if ui
                        .button(RichText::new("Show in Collection").font(draw::bold(12.5)))
                        .clicked()
                    {
                        let st = &mut app.ui_state;
                        st.loot_tab = crate::pages::LOOT_TABS
                            .iter()
                            .position(|t| *t == "Collection")
                            .unwrap_or(0);
                        st.collection_tab = 0;
                        st.book_shiny = false;
                        st.book_all_places = true;
                        st.book_search = it.name.clone();
                    }
                });
            });
        };
        if wide {
            ui.horizontal_top(|ui| {
                body(ui, app);
                ui.add_space(18.0);
                detail(ui, app);
            });
        } else {
            body(ui, app);
            ui.add_space(14.0);
            detail(ui, app);
        }
        if let Some(n) = clicked {
            app.ui_state.finder_pick = Some(n);
        }
    });
    if let Some((c, s)) = pick {
        let st = &mut app.ui_state;
        st.finder_cat = c;
        st.finder_slot = s;
        st.finder_pick = None;
    }
}

const TILE: f32 = 50.0;
const CELL_W: f32 = 86.0;
const CELL_H: f32 = 90.0;

/// The items as tiles with their pictures and names; gives the one clicked.
fn tiles(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    items: &[&Item],
    width: f32,
    selected: Option<&str>,
    found: &dyn Fn(&Item) -> Option<wbp_app::collection::Found>,
) -> Option<String> {
    let pal = app.pal;
    let per = ((width / CELL_W).floor() as usize).max(1);
    let rows = items.len().div_ceil(per).max(1);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, rows as f32 * CELL_H), Sense::hover());
    let clip = ui.clip_rect();
    let mut out = None;
    for (i, it) in items.iter().enumerate() {
        let cell = Rect::from_min_size(
            rect.min + Vec2::new((i % per) as f32 * CELL_W, (i / per) as f32 * CELL_H),
            Vec2::new(CELL_W, CELL_H),
        );
        if !clip.intersects(cell) {
            continue;
        }
        let sel = selected == Some(it.name.as_str());
        let got = found(it).is_some();
        let a = crate::theme::rgb(if it.tier == "ST" { 0xE0A100 } else { 0xA35BFF });
        let t = Rect::from_min_size(
            Pos2::new(cell.left() + (CELL_W - TILE) / 2.0, cell.top() + 3.0),
            Vec2::splat(TILE),
        );
        let p = ui.painter();
        p.rect_filled(
            t,
            draw::rr(16.0),
            if sel {
                pal.sheet
            } else {
                draw::lerp(pal.sheet, a, if got { 0.12 } else { 0.05 })
            },
        );
        let edge = if sel {
            Stroke::new(3.0, pal.pink)
        } else if got {
            Stroke::new(2.0, a)
        } else {
            Stroke::new(1.3, pal.line)
        };
        p.rect_stroke(
            t.shrink(1.0),
            draw::rr(15.0),
            edge,
            egui::StrokeKind::Middle,
        );
        if !(it.id > 0 && crate::collection::picture_at(app, ui, it.id, true, t.shrink(7.0))) {
            ui.painter().text(
                t.center(),
                Align2::CENTER_CENTER,
                &it.tier,
                draw::bold(12.0),
                pal.muted,
            );
        }
        if got {
            crate::collection::heart_at(
                ui.painter(),
                Pos2::new(t.right() - 14.0, t.top() + 4.0),
                &pal,
            );
        }
        // the name, on up to two lines
        let f = if sel {
            draw::bold(11.0)
        } else {
            draw::text(11.0)
        };
        let lines = wrap(ui.painter(), &it.name, &f, CELL_W - 6.0);
        for (k, l) in lines.iter().take(2).enumerate() {
            let l = if k == 1 && lines.len() > 2 {
                draw::fit(ui.painter(), &format!("{l}…"), &f, CELL_W - 6.0)
            } else {
                l.clone()
            };
            ui.painter().text(
                Pos2::new(cell.center().x, t.bottom() + 4.0 + k as f32 * 13.0),
                Align2::CENTER_TOP,
                l,
                f.clone(),
                pal.ink,
            );
        }
        let resp = ui.interact(
            cell,
            ui.scope_id().with(("finder", i, it.id)),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            out = Some(it.name.clone());
        }
        resp.on_hover_text(&it.name);
    }
    out
}

fn wrap(p: &egui::Painter, s: &str, f: &egui::FontId, w: f32) -> Vec<String> {
    let width = |t: &str| {
        p.layout_no_wrap(t.to_string(), f.clone(), egui::Color32::WHITE)
            .size()
            .x
    };
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in s.split(' ') {
        let next = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if width(&next) <= w || line.is_empty() {
            line = next;
        } else {
            out.push(std::mem::take(&mut line));
            line = word.to_string();
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out.into_iter().map(|l| draw::fit(p, &l, f, w)).collect()
}
