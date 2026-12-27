//! Me > Vault (Java `TreasuryPage`): everything you own in one place (your vault, potion storage, gift chest,
//! seasonal spoils and every character the pup has seen) with a search: "where's my Doom Bow?".

use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Vec2};
use wbp_app::vault::{self, Copy};
use wbp_core::characters::Char;

use crate::app::PupApp;
use crate::draw;
use crate::me::{header, item_name, items, object_name};
use crate::widgets::{self, Tone};

const KINDS: [&str; 7] = [
    "Everything",
    "Weapons",
    "Abilities",
    "Armor",
    "Rings",
    "Potions",
    "Other",
];
const STATS: [&str; 8] = [
    "Life",
    "Mana",
    "Attack",
    "Defense",
    "Speed",
    "Dexterity",
    "Vitality",
    "Wisdom",
];
const SHORT: [&str; 8] = ["LIFE", "MANA", "ATT", "DEF", "SPD", "DEX", "VIT", "WIS"];

/// A search hit: the item's name, one id of it, and where it is (place, how many).
type Found = (String, i32, Vec<(String, usize)>);

/// One place things are kept.
struct Place {
    name: String,
    sub: String,
    items: Vec<i32>,
    /// the vault, gift chest and spoils: every slot in order (empty ones -1), drawn as 8-slot chests
    slots: Option<Vec<i32>>,
    /// a character
    who: Option<Char>,
}

/// Which of the KINDS an item is: 1 weapons, 2 abilities, 3 armor, 4 rings, 5 potions and consumables, 6 other.
fn kind_of(items: Option<&wbp_items::Items>, id: i32) -> usize {
    let Some(o) = items.and_then(|i| i.object(id)) else {
        return 6;
    };
    let slot = o.slot();
    if o.potion || o.consumable || slot == 10 {
        5
    } else if wbp_app::weapon::WEAPON_SLOTS.contains(&slot) {
        1
    } else if [6, 7, 14].contains(&slot) {
        3
    } else if slot == 9 {
        4
    } else if slot > 0 {
        2
    } else {
        6
    }
}

fn when(secs: i64, fmt: &str) -> String {
    if secs <= 0 {
        return String::new();
    }
    chrono::DateTime::from_timestamp(secs, 0)
        .map(|t| t.with_timezone(&chrono::Local).format(fmt).to_string())
        .unwrap_or_default()
}

/// The account's vault as last seen (from its file), and the characters.
fn load(app: &mut PupApp) -> (vault::Store, Vec<Char>) {
    let dir = crate::live::data_dir(&app.settings);
    let legacy = app.settings.get_or("accounts.legacyOwner", "").to_string();
    let key = app
        .state
        .here()
        .map(|w| w.key.clone())
        .filter(|k| !k.is_empty())
        .unwrap_or_else(|| legacy.clone());
    let store = if key.is_empty() {
        vault::Store::default()
    } else {
        vault::Store::load(&dir.join(vault::file_name(&key, &legacy)))
    };
    let mut chars = wbp_core::characters::read_chars(&dir.join("character-items.txt"));
    chars.sort_by_key(|c| std::cmp::Reverse(c.at));
    (store, chars)
}

fn places(
    store: &vault::Store,
    chars: &[Char],
    seasonal: bool,
    files: &crate::me::Files,
) -> Vec<Place> {
    let c: &Copy = if seasonal {
        &store.seasonal
    } else {
        &store.regular
    };
    let seen = if c.at > 0 {
        format!("seen {}", when(c.at / 1000, "%-d %b, %-I:%M %p"))
    } else {
        String::new()
    };
    let mut out = Vec::new();
    let mut add = |name: &str, sub: String, ids: &[i32], chests: bool| {
        out.push(Place {
            name: name.into(),
            sub,
            items: ids.iter().copied().filter(|i| *i > 0).collect(),
            slots: chests.then(|| ids.to_vec()),
            who: None,
        });
    };
    let used = vault::count(&c.vault);
    let empty = if c.vault.len() > used {
        format!("{} empty slots  ·  ", c.vault.len() - used)
    } else {
        String::new()
    };
    add(
        if seasonal { "Seasonal vault" } else { "Vault" },
        format!("{empty}{seen}"),
        &c.vault,
        true,
    );
    let pots = if c.potion_max > 0 {
        format!("{} / {}  ·  ", vault::count(&c.potions), c.potion_max)
    } else {
        String::new()
    };
    add("Potion storage", format!("{pots}{seen}"), &c.potions, false);
    add("Gift chest", seen.clone(), &c.gifts, true);
    add("Seasonal spoils", seen, &c.spoils, true);
    for ch in chars.iter().filter(|ch| ch.seasonal == seasonal) {
        let cls = object_name(files, ch.class_type, "Character");
        out.push(Place {
            name: if ch.name.is_empty() {
                cls.clone()
            } else {
                format!("{}'s {cls}", ch.name)
            },
            sub: format!(
                "#{}  ·  seen {}",
                ch.char_id,
                when(ch.at, "%-d %b, %-I:%M %p")
            ),
            items: ch
                .gear
                .iter()
                .chain(&ch.bags)
                .copied()
                .filter(|i| *i > 0)
                .collect(),
            slots: None,
            who: Some(ch.clone()),
        });
    }
    out
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let files = app.files.clone();
    // read again when a file changes (a vault visit, a character seen), or every few seconds
    let mut cache = std::mem::take(&mut app.ui_state.vault_cache);
    let key = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    let got = cache.get(
        app.state.files_version,
        &key,
        std::time::Duration::from_secs(5),
        || load(app),
    );
    app.ui_state.vault_cache = cache;
    let (store, chars) = (&got.0, &got.1);
    let st = &mut app.ui_state;
    // the side, the search boxes and the kinds
    ui.horizontal_wrapped(|ui| {
        if let Some(i) = widgets::segments(
            ui,
            &pal,
            &["Regular", "Seasonal"],
            st.vault_seasonal as usize,
        ) {
            st.vault_seasonal = i == 1;
        }
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut st.vault_search)
                .hint_text("Search your items (e.g. doom bow)")
                .desired_width(230.0)
                .margin(egui::Margin::symmetric(10, 7)),
        );
        ui.add(
            egui::TextEdit::singleline(&mut st.vault_dungeon)
                .hint_text("From dungeon (e.g. shatters)")
                .desired_width(190.0)
                .margin(egui::Margin::symmetric(10, 7)),
        );
    });
    ui.add_space(8.0);
    if let Some(i) = widgets::chips(ui, &pal, &KINDS, st.vault_kind) {
        st.vault_kind = i;
    }
    ui.add_space(12.0);
    let (seasonal, kind) = (st.vault_seasonal, st.vault_kind);
    let q = st.vault_search.trim().to_lowercase();
    let dq = st.vault_dungeon.trim().to_lowercase();
    let dq_shown = st.vault_dungeon.trim().to_string();
    let q_shown = st.vault_search.trim().to_string();
    let all = places(store, chars, seasonal, &files);
    let w = ui.available_width();
    let g = files.get();
    let item_db = g.map(|g| &g.items);

    // ---- the kind and dungeon filters: only what matches, place by place, with totals
    if kind != 0 || !dq.is_empty() {
        let book = if dq.is_empty() {
            None
        } else {
            crate::collection::have_now(app).map(|h| h.book.clone())
        };
        let from = |id: i32| -> bool {
            let Some(b) = &book else { return false };
            b.by_name(&item_name(&files, id))
                .is_some_and(|it| it.places.iter().any(|p| p.to_lowercase().contains(&dq)))
        };
        let mut per = [0usize; 7];
        let mut kept: Vec<Place> = Vec::new();
        for p in &all {
            let mut ids = Vec::new();
            for &id in &p.items {
                let k = kind_of(item_db, id);
                if !dq.is_empty() && !from(id) {
                    continue;
                }
                per[k] += 1;
                if kind == 0 || k == kind {
                    ids.push(id);
                }
            }
            if !ids.is_empty() {
                kept.push(Place {
                    name: p.name.clone(),
                    sub: p.sub.clone(),
                    items: ids,
                    slots: None,
                    who: p.who.clone(),
                });
            }
        }
        let n: usize = kept.iter().map(|p| p.items.len()).sum();
        let title = if dq.is_empty() {
            KINDS[kind].to_lowercase()
        } else {
            format!("from \"{dq_shown}\"")
        };
        heading(
            ui,
            &pal,
            &title,
            Some(&format!("{} items", crate::fights::thousands(n as i64))),
        );
        let totals: Vec<String> = (1..7)
            .filter(|k| per[*k] > 0)
            .map(|k| format!("{} {}", KINDS[k], per[k]))
            .collect();
        if !totals.is_empty() {
            widgets::hint(ui, &pal, &totals.join("   ·   "));
        }
        ui.add_space(10.0);
        if kept.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "Nothing like that in the places the puppy has seen.",
            );
            return;
        }
        for p in &kept {
            block(app, ui, p, w, false);
            ui.add_space(12.0);
        }
        return;
    }

    // ---- search: where each matching item is, and how many
    if !q.is_empty() {
        let mut found: Vec<Found> = Vec::new();
        for p in &all {
            for &id in &p.items {
                let n = item_name(&files, id);
                if !n.to_lowercase().contains(&q) {
                    continue;
                }
                let at = match found.iter().position(|f| f.0 == n) {
                    Some(i) => i,
                    None => {
                        found.push((n, id, Vec::new()));
                        found.len() - 1
                    }
                };
                let wh = &mut found[at].2;
                match wh.iter_mut().find(|(pl, _)| *pl == p.name) {
                    Some((_, k)) => *k += 1,
                    None => wh.push((p.name.clone(), 1)),
                }
            }
        }
        let count = (!found.is_empty()).then(|| {
            format!(
                "{} item{}",
                found.len(),
                if found.len() == 1 { "" } else { "s" }
            )
        });
        heading(ui, &pal, "search", count.as_deref());
        ui.add_space(8.0);
        if found.is_empty() {
            widgets::hint(ui, &pal, &format!("You don't have anything called \"{q_shown}\" in the places the pup has seen. It only knows your vault from the last time you opened it, and characters you've played while it was watching."));
            return;
        }
        widgets::card(ui, &pal, w, false, |ui| {
            for (name, id, wh) in &found {
                let n: usize = wh.iter().map(|x| x.1).sum();
                ui.horizontal(|ui| {
                    items(ui, &pal, &mut app.pics, &files, &[*id], None);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{name}{}",
                                if n > 1 {
                                    format!("  ×{n}")
                                } else {
                                    String::new()
                                }
                            ))
                            .font(draw::bold(13.0))
                            .color(pal.ink),
                        );
                        let where_: Vec<String> = wh
                            .iter()
                            .map(|(p, k)| {
                                if *k > 1 {
                                    format!("{p} ×{k}")
                                } else {
                                    p.clone()
                                }
                            })
                            .collect();
                        ui.label(
                            RichText::new(where_.join(",  "))
                                .font(draw::text(12.5))
                                .color(pal.muted),
                        );
                    });
                });
                ui.add_space(6.0);
            }
        });
        return;
    }

    // ---- everything, place by place
    let c = if seasonal {
        &store.seasonal
    } else {
        &store.regular
    };
    let total: usize = all.iter().map(|p| p.items.len()).sum();
    let (mut chars_n, mut char_items) = (0, 0);
    for p in all.iter().filter(|p| p.who.is_some()) {
        chars_n += 1;
        char_items += p.items.len();
    }
    heading(
        ui,
        &pal,
        if seasonal { "seasonal" } else { "vault" },
        (total > 0)
            .then(|| format!("{} items", crate::fights::thousands(total as i64)))
            .as_deref(),
    );
    widgets::hint(
        ui,
        &pal,
        if seasonal {
            "Your seasonal characters and their own vault (it's separate from your regular one). Go into the vault on a seasonal character and it shows up here."
        } else {
            "Everything you own, from what the puppy has seen: your vault the last time you went in, and each character the last time you played it while the puppy was watching."
        },
    );
    ui.add_space(12.0);
    // the numbers at a glance
    let (mut normal, mut greater) = ([0usize; 8], [0usize; 8]);
    for &id in c
        .vault
        .iter()
        .chain(&c.potions)
        .chain(&c.gifts)
        .filter(|i| **i > 0)
    {
        let n = item_name(&files, id).to_lowercase();
        for k in 0..8 {
            if n == format!("potion of {}", STATS[k].to_lowercase()) {
                normal[k] += 1;
            } else if n == format!("greater potion of {}", STATS[k].to_lowercase()) {
                greater[k] += 1;
            }
        }
    }
    let (pots, greats): (usize, usize) = (normal.iter().sum(), greater.iter().sum());
    let empty = c.vault.len() - vault::count(&c.vault);
    let tw = (w - 2.0 * 12.0) / 3.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let v = if c.at > 0 {
            crate::fights::thousands(vault::count(&c.vault) as i64)
        } else {
            "-".into()
        };
        let under = if c.at == 0 {
            "In the vault  ·  not seen yet".to_string()
        } else if empty > 0 {
            format!("In the vault  ·  {empty} empty slots")
        } else {
            "In the vault  ·  full!".into()
        };
        widgets::number_tile(
            ui,
            &pal,
            &mut app.pics,
            Tone::Lavender,
            "gift",
            (&v, &under),
            tw,
        );
        let under = if greats > 0 {
            format!("Stat potions  ·  {greats} greater")
        } else {
            "Stat potions".into()
        };
        widgets::number_tile(
            ui,
            &pal,
            &mut app.pics,
            Tone::Peach,
            "heart",
            (&(pots + greats).to_string(), &under),
            tw,
        );
        let under = format!("On characters  ·  {chars_n}");
        widgets::number_tile(
            ui,
            &pal,
            &mut app.pics,
            Tone::Mint,
            "me",
            (&crate::fights::thousands(char_items as i64), &under),
            tw,
        );
    });
    ui.add_space(14.0);
    if c.at > 0 && pots + greats > 0 {
        potion_grid(ui, &pal, w, &normal, &greater);
        ui.add_space(14.0);
    }
    let mut any = false;
    for p in all
        .iter()
        .filter(|p| p.who.is_none() && !p.items.is_empty())
    {
        any = true;
        block(app, ui, p, w, true);
        ui.add_space(14.0);
    }
    let people: Vec<&Place> = all
        .iter()
        .filter(|p| p.who.is_some() && !p.items.is_empty())
        .collect();
    if !people.is_empty() {
        any = true;
        heading(
            ui,
            &pal,
            if seasonal {
                "seasonal characters"
            } else {
                "characters"
            },
            Some(&people.len().to_string()),
        );
        ui.add_space(8.0);
        let cols = if w >= 760.0 { 2 } else { 1 };
        let cw = (w - (cols - 1) as f32 * 14.0) / cols as f32;
        for pair in people.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for p in pair {
                    ui.vertical(|ui| block(app, ui, p, cw, false));
                }
            });
            ui.add_space(14.0);
        }
    }
    if !any {
        widgets::card(ui, &pal, w, true, |ui| {
            widgets::hint(
                ui,
                &pal,
                if seasonal {
                    "Nothing seasonal yet. Load in on a seasonal character, or go into the vault on one, and it shows up here."
                } else {
                    "Open your vault in game, or load in on a character, and your things show up here."
                },
            );
        });
    }
}

fn heading(ui: &mut egui::Ui, pal: &crate::theme::Palette, t: &str, right: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t.to_uppercase())
                .font(draw::heavy(15.0))
                .color(pal.ink),
        );
        if let Some(r) = right {
            widgets::hint(ui, pal, r);
        }
    });
    ui.add_space(4.0);
}

/// One place as a card: its name, how many and when it was seen, then its chests or items.
fn block(app: &mut PupApp, ui: &mut egui::Ui, p: &Place, w: f32, as_chests: bool) {
    let pal = app.pal;
    let files = app.files.clone();
    let mut forget = false;
    widgets::card(ui, &pal, w, false, |ui| {
        let count = format!(
            "{} item{}",
            p.items.len(),
            if p.items.len() == 1 { "" } else { "s" }
        );
        match &p.who {
            Some(c) => {
                let look = if c.skin > 0 { c.skin } else { c.class_type };
                header(
                    ui,
                    &pal,
                    &mut app.pics,
                    &files,
                    look,
                    &p.name,
                    c.seasonal,
                    &format!("{}  ·  {count}", p.sub),
                    -1,
                );
            }
            None => {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&p.name)
                                .font(draw::heavy(16.0))
                                .color(pal.ink),
                        );
                        widgets::hint(ui, &pal, if p.sub.is_empty() { &count } else { &p.sub });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("items")
                                .font(draw::bold(11.5))
                                .color(pal.muted),
                        );
                        ui.label(
                            RichText::new(p.items.len().to_string())
                                .font(draw::heavy(20.0))
                                .color(pal.ink),
                        );
                    });
                });
            }
        }
        ui.add_space(10.0);
        match (&p.slots, as_chests) {
            (Some(slots), true) if !slots.is_empty() => chests(app, ui, slots),
            _ => items(ui, &pal, &mut app.pics, &files, &p.items, None),
        }
        if p.who.is_some() {
            ui.add_space(6.0);
            forget = widgets::chips(ui, &pal, &["Forget"], 1).is_some();
            ui.label(
                RichText::new(
                    "Takes this character off the pup (if it isn't yours, or you deleted it)",
                )
                .font(draw::text(11.0))
                .color(pal.muted),
            );
        }
    });
    if forget {
        if let Some(c) = &p.who {
            let dir = crate::live::data_dir(&app.settings);
            wbp_core::characters::forget_char(
                &dir.join("character-items.txt"),
                &c.account,
                c.char_id,
            );
            app.state.files_version += 1;
        }
    }
}

/// Slots drawn like the game's storage chests: boxes of 8 (two rows of 4), numbered, side by side.
fn chests(app: &mut PupApp, ui: &mut egui::Ui, slots: &[i32]) {
    let pal = app.pal;
    let files = app.files.clone();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(14.0, 12.0);
        for (c, chest) in slots.chunks(8).enumerate() {
            let mut eight = chest.to_vec();
            eight.resize(8, -1);
            let free = eight.iter().filter(|i| **i <= 0).count();
            ui.allocate_ui(Vec2::new(4.0 * 50.0, 120.0), |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for row in eight.chunks(4) {
                        ui.allocate_ui(Vec2::new(4.0 * 50.0, 44.0), |ui| {
                            items(ui, &pal, &mut app.pics, &files, row, None)
                        });
                    }
                    let tail = if free == 8 {
                        "  ·  empty".to_string()
                    } else if free > 0 {
                        format!("  ·  {free} free")
                    } else {
                        String::new()
                    };
                    ui.label(
                        RichText::new(format!("Chest {}{tail}", c + 1))
                            .font(draw::text(11.0))
                            .color(pal.muted),
                    );
                });
            });
        }
    });
}

/// The eight stat potions as little tiles: how many normal, and greater.
fn potion_grid(
    ui: &mut egui::Ui,
    pal: &crate::theme::Palette,
    w: f32,
    normal: &[usize; 8],
    greater: &[usize; 8],
) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 2.0 * 50.0 + 8.0), Sense::hover());
    let cw = (w - 3.0 * 8.0) / 4.0;
    let p = ui.painter();
    for k in 0..8 {
        let at = Pos2::new(
            r.left() + (k % 4) as f32 * (cw + 8.0),
            r.top() + (k / 4) as f32 * 58.0,
        );
        p.rect_filled(
            Rect::from_min_size(at, Vec2::new(cw, 50.0)),
            draw::rr(12.0),
            pal.page,
        );
        p.text(
            at + Vec2::new(12.0, 8.0),
            Align2::LEFT_TOP,
            SHORT[k],
            draw::bold(11.0),
            pal.muted,
        );
        let ink = if normal[k] + greater[k] == 0 {
            pal.muted
        } else {
            pal.ink
        };
        let n = normal[k].to_string();
        let g = p.text(
            at + Vec2::new(12.0, 42.0),
            Align2::LEFT_BOTTOM,
            &n,
            draw::heavy(16.0),
            ink,
        );
        if greater[k] > 0 {
            p.text(
                Pos2::new(g.right() + 6.0, at.y + 40.0),
                Align2::LEFT_BOTTOM,
                format!("+{} greater", greater[k]),
                draw::bold(11.5),
                pal.pink_ink,
            );
        }
    }
    resp.on_hover_text("Stat potions in the vault, potion storage and gift chest");
}
