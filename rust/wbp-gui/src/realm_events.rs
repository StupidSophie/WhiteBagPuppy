//! Alerts > Realm events (Java `RealmEventsPanel` and `EventSearch`, 2.34.63): which events ping you, the sound, a
//! pop-up, and what's been seen in the realm you're in. Settings: realm.events.on, realm.events.toast,
//! realm.events.sound; which events ping is the events.properties list.

use eframe::egui::{self, Align2, Rect, RichText, Sense, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::sound::Sounds;
use crate::widgets;
use wbp_core::realm_events::{norm, EventList, DEFAULT_EVENTS};

pub const SOUNDS: [&str; 6] = ["Howl", "Sparkle", "Chime", "Ding", "Bark", "Fanfare"];

/// Where the events list is kept.
pub fn file(app: &PupApp) -> std::path::PathBuf {
    crate::live::data_dir(&app.settings).join("events.properties")
}

/// The chosen sound for an event: Howl is the pup's own event sound (or your file for it).
pub fn play(s: &Sounds, sound: &str, event: &str) {
    if crate::sound::is_mine(sound) && s.play_mine(sound) {
        return;
    }
    if sound == "Howl" || sound.is_empty() || crate::sound::is_mine(sound) {
        s.event(event, "event");
        return;
    }
    if !s.built_in(sound) {
        s.built_in("Sparkle");
    }
}

/// A name you typed, tidied: single spaces, and capitals if you typed it all in small letters.
pub fn tidy_name(typed: &str) -> String {
    let t = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    if t != t.to_lowercase() {
        return t;
    }
    t.split(' ')
        .enumerate()
        .map(|(i, w)| {
            let small = i > 0 && matches!(w, "of" | "the" | "and" | "a");
            if small || w.is_empty() {
                w.to_string()
            } else {
                let mut c = w.chars();
                c.next().map_or(String::new(), |f| {
                    f.to_uppercase().collect::<String>() + c.as_str()
                })
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every monster's name in the game files (seasonal bosses too), A to Z, for the search.
pub fn game_monsters(app: &PupApp) -> Vec<String> {
    let Some(g) = app.files.get() else {
        return vec![];
    };
    let mut by: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for id in g.items.ids_of_class("Character") {
        let Some(o) = g.items.object(id) else {
            continue;
        };
        let mut name = if o.display.is_empty() || o.display.starts_with('{') {
            o.id_name.clone()
        } else {
            o.display.clone()
        };
        name = name
            .replace('_', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let n = name.chars().count();
        if !(3..=48).contains(&n)
            || name.contains('{')
            || name.contains(',')
            || !name.chars().any(|c| c.is_ascii_alphabetic())
        {
            continue;
        }
        by.entry(norm(&name)).or_insert(name);
    }
    let mut out: Vec<String> = by.into_values().collect();
    out.sort_by_key(|n| n.to_lowercase());
    out
}

/// Names that match what's typed: those starting with it first, then those with a word starting with it, then any.
fn matches(list: &[String], q: &str) -> Vec<String> {
    let q = q.to_lowercase();
    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut c = Vec::new();
    for n in list {
        let l = n.to_lowercase();
        if l.starts_with(&q) {
            a.push(n.clone());
        } else if l.split(' ').any(|w| w.starts_with(&q)) {
            b.push(n.clone());
        } else if l.contains(&q) {
            c.push(n.clone());
        }
    }
    a.extend(b);
    a.extend(c);
    a
}

/// What to suggest for what you typed: (name, kind). The usual realm events and ones you added first, then monsters
/// from the game files, at most 9; then your own words if they aren't one of those exactly. Ones already on last.
pub fn suggest(text: &str, list: &EventList, game: &[String]) -> Vec<(String, &'static str)> {
    let q = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: Vec<(String, &'static str)> = Vec::new();
    if q.is_empty() {
        return out;
    }
    let on: std::collections::HashSet<String> = list.enabled().iter().map(|e| norm(e)).collect();
    let mut known: Vec<String> = DEFAULT_EVENTS.iter().map(|s| s.to_string()).collect();
    for e in &list.events {
        if !known.contains(e) {
            known.push(e.clone());
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut exact = false;
    for (pool, kind) in [
        (&known, "realm event"),
        (&game.to_vec(), "in the game files"),
    ] {
        for n in matches(pool, &q) {
            let k = norm(&n);
            if k == norm(&q) {
                exact = true;
            }
            if out.len() < 9 && seen.insert(k.clone()) {
                out.push((n, if on.contains(&k) { "already on" } else { kind }));
            }
        }
    }
    if !exact
        && !on.contains(&norm(&q))
        && (3..=80).contains(&q.chars().count())
        && !q.contains(',')
    {
        out.push((tidy_name(&q), "add your own"));
    }
    let (mut can, already): (Vec<_>, Vec<_>) = out.into_iter().partition(|x| x.1 != "already on");
    can.extend(already);
    can
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    widgets::card_title(ui, &pal, &mut app.pics, "alerts", "Realm events");
    ui.horizontal(|ui| {
        for (key, label) in [
            ("realm.events.on", "Tell me about realm events"),
            ("realm.events.toast", "Show a pop-up"),
        ] {
            let mut on = app.settings.flag(key, true);
            if widgets::switch(ui, &pal, &mut on, label) {
                app.settings.set(key, on.to_string());
                app.save_settings();
            }
            ui.add_space(10.0);
        }
    });
    widgets::hint(
        ui,
        &pal,
        "From what the game shows you: your quest arrow, bosses in view, and Oryx's announcements.",
    );
    widgets::hint(
        ui,
        &pal,
        "The game doesn't list every event that's up, so it's the ones near you or called after you join.",
    );
    ui.add_space(10.0);
    let dir = crate::sound::folder(&crate::live::data_dir(&app.settings));
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Sound")
                .font(draw::bold(12.0))
                .color(pal.muted),
        );
        let now = app
            .settings
            .get_or("realm.events.sound", "Howl")
            .to_string();
        let mut hear = None;
        if let Some(v) = crate::alerts::sound_menu(ui, "realm-sound", &SOUNDS, &now, &dir, 150.0) {
            app.settings.set("realm.events.sound", v.clone());
            app.save_settings();
            hear = Some(v);
        }
        if ui
            .button(RichText::new("Woof").font(draw::bold(12.5)))
            .clicked()
        {
            hear = Some(now);
        }
        if let Some(v) = hear {
            play(&Sounds::of(&app.settings).preview(), &v, "Cube God");
        }
        crate::alerts::folder_link(app, ui);
    });
    ui.add_space(12.0);
    let mut list = app.events.clone();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Alert me for")
                .font(draw::bold(12.0))
                .color(pal.muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if link(ui, &pal, "Clear all", "Stop alerting for every event") {
                for e in list.enabled() {
                    list.disable(&e);
                }
                changed = true;
            }
            ui.add_space(14.0);
            if link(
                ui,
                &pal,
                "Add the usual ones",
                "Turn on the pup's usual realm events",
            ) {
                for e in DEFAULT_EVENTS {
                    list.enable(e);
                }
                changed = true;
            }
        });
    });
    ui.add_space(8.0);
    // the search: suggestions under it while typing; Enter or a click adds one
    let r = ui.add(
        egui::TextEdit::singleline(&mut app.ui_state.event_search)
            .hint_text(
                "Type part of an event's name, like \"cube\", \"calbrik\" or a seasonal boss",
            )
            .desired_width(380.0),
    );
    let game = game_monsters(app);
    let hits = suggest(&app.ui_state.event_search, &list, &game);
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut pick: Option<(String, &str)> = None;
    if enter {
        pick = hits.first().cloned();
    }
    if !hits.is_empty() {
        ui.add_space(4.0);
        for (name, kind) in &hits {
            ui.horizontal(|ui| {
                let r = ui.selectable_label(
                    false,
                    RichText::new(name).font(draw::text(13.0)).color(pal.ink),
                );
                ui.label(RichText::new(*kind).font(draw::text(11.5)).color(pal.muted));
                if r.clicked() {
                    pick = Some((name.clone(), kind));
                }
            });
        }
    }
    if let Some((name, kind)) = pick {
        app.ui_state.event_search.clear();
        if kind != "already on" {
            list.enable(&name);
            changed = true;
        }
    }
    ui.add_space(10.0);
    let on = list.enabled();
    if on.is_empty() {
        widgets::hint(
            ui,
            &pal,
            "No events yet. Search above to add one, or press Add the usual ones.",
        );
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        for e in &on {
            let r = ui
                .add(
                    egui::Button::new(RichText::new(format!("{e}  ×")).font(draw::bold(12.5)))
                        .corner_radius(draw::rr(12.0)),
                )
                .on_hover_text("Stop alerting for this one");
            if r.clicked() {
                list.disable(e);
                changed = true;
            }
        }
    });
    if changed {
        let _ = list.save(&file(app));
        app.events = list;
        app.alerts_changed();
    }
    ui.add_space(16.0);
    seen(app, ui);
}

fn link(ui: &mut egui::Ui, pal: &crate::theme::Palette, text: &str, tip: &str) -> bool {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(draw::bold(12.5))
                .color(pal.muted)
                .underline(),
        )
        .sense(Sense::click()),
    )
    .on_hover_text(tip)
    .clicked()
}

/// "Seen in this realm": the events spotted where you are, newest first, Up now or Defeated.
fn seen(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let (map, entries) = app
        .state
        .realm_events
        .get(&app.state.playing)
        .cloned()
        .unwrap_or_default();
    let realm = map.to_lowercase().starts_with("realm");
    let title = if realm {
        let short = map
            .strip_prefix("Realm of the Mad God")
            .map_or(map.clone(), |r| format!("Realm{r}"));
        format!("Seen in this realm  ·  {}", short.trim())
    } else {
        "Seen in this realm".to_string()
    };
    ui.label(RichText::new(title).font(draw::bold(12.0)).color(pal.muted));
    ui.add_space(6.0);
    let here: Vec<_> = if realm {
        entries.iter().rev().filter(|e| e.map == map).collect()
    } else {
        vec![]
    };
    if here.is_empty() {
        widgets::hint(
            ui,
            &pal,
            if realm {
                "No events spotted here yet."
            } else {
                "Go into a realm and the events the pup spots there show up here."
            },
        );
    }
    let now = chrono::Utc::now().timestamp_millis();
    let w = ui.available_width();
    for e in here {
        let mins = (now - e.first_ms) / 60_000;
        let when = if mins < 1 {
            "just now".to_string()
        } else {
            format!("{mins} min ago")
        };
        let line = format!("{} · {when}", e.how.join(", "));
        let up = !e.defeated;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 42.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, draw::rr(14.0), pal.lav_soft);
        let tile = Rect::from_min_size(rect.min + Vec2::new(8.0, 7.0), Vec2::splat(28.0));
        p.rect_filled(
            tile,
            draw::rr(9.0),
            if up { pal.pink_soft } else { pal.line },
        );
        p.text(
            tile.center(),
            Align2::CENTER_CENTER,
            "🐾",
            draw::text(13.0),
            if up { pal.pink } else { pal.muted },
        );
        p.text(
            rect.min + Vec2::new(46.0, 6.0),
            Align2::LEFT_TOP,
            &e.name,
            draw::heavy(14.0),
            pal.ink,
        );
        p.text(
            rect.min + Vec2::new(46.0, 24.0),
            Align2::LEFT_TOP,
            line,
            draw::text(12.0),
            pal.muted,
        );
        let tag = if up { "UP NOW" } else { "DEFEATED" };
        let font = draw::bold(10.0);
        let tw = p
            .layout_no_wrap(tag.to_string(), font.clone(), pal.ink)
            .size()
            .x
            + 16.0;
        let pill = Rect::from_min_size(
            egui::pos2(rect.right() - tw - 12.0, rect.top() + 12.0),
            Vec2::new(tw, 18.0),
        );
        p.rect_filled(
            pill,
            draw::rr(9.0),
            if up { pal.mint_soft } else { pal.line },
        );
        p.text(
            pill.center(),
            Align2::CENTER_CENTER,
            tag,
            font,
            if up { pal.mint_ink } else { pal.muted },
        );
        ui.add_space(6.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions() {
        let list = EventList::default();
        let game = vec!["Cube Overseer".to_string(), "Pumpkin King".to_string()];
        let s = suggest("cube", &list, &game);
        assert_eq!(s[0], ("Cube Overseer".to_string(), "in the game files"));
        assert_eq!(s[1], ("Cube".to_string(), "add your own"));
        assert_eq!(
            s[2],
            ("Cube God".to_string(), "already on"),
            "ones already on go last"
        );
        let s = suggest("pump", &list, &game);
        assert_eq!(s[0], ("Pumpkin King".to_string(), "in the game files"));
        assert_eq!(s[1], ("Pump".to_string(), "add your own"));
        assert_eq!(
            tidy_name("lord of the  lost lands"),
            "Lord of the Lost Lands"
        );
        assert_eq!(tidy_name("UFO"), "UFO");
    }
}
