//! Your pet, on Me > Characters > This character (Java `AboutMe`'s pet part): what it is, its abilities with their
//! levels, and a feeding planner (how many feeds, and how much fame, to max each ability).

use eframe::egui::{self, RichText};
use wbp_app::pets::{self, Cache, Pet};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;

fn cache(app: &mut PupApp) -> Cache {
    let file = crate::live::data_dir(&app.settings).join(pets::CACHE);
    let mut c = std::mem::take(&mut app.ui_state.pet_cache);
    let v = c.get(
        app.state.files_version,
        "",
        std::time::Duration::from_secs(20),
        || Cache::load(&file),
    );
    app.ui_state.pet_cache = c;
    (*v).clone()
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let a = app.state.playing;
    let Some((char_id, me)) = app.state.me.get(&a).cloned() else {
        return;
    };
    let key = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    let seen = app.state.pets.get(&a).cloned().flatten();
    let note = app.state.pet_note.get(&a).cloned().unwrap_or_default();
    let c = cache(app);
    // what's known about this character's pet: from your character list, or the pet in view seen with full details
    let info: Option<Pet> = c
        .of(&key, char_id)
        .or_else(|| seen.as_ref().and_then(|s| c.pets.get(&s.instance_id)))
        .cloned();
    let files = app.files.clone();
    let w = ui.available_width();
    ui.add_space(14.0);
    let mut feed: Option<i32> = None;
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "heart", "Pet");
        if seen.is_none() && info.is_none() {
            let _ = &me;
            widgets::hint(
                ui,
                &pal,
                "Your pet shows up here when it's out and in view next to you.",
            );
            return;
        }
        // what the pet looks like (its skin, "Lil' Forest Harpy"); else its base type
        let skin = info
            .as_ref()
            .map(|p| p.skin)
            .filter(|s| *s > 0)
            .or(seen.as_ref().map(|s| s.skin))
            .unwrap_or(-1);
        let base = info
            .as_ref()
            .map(|p| p.kind)
            .filter(|k| *k > 0)
            .or(seen.as_ref().map(|s| s.kind))
            .unwrap_or(-1);
        let look = if skin > 0 && !crate::me::object_name(&files, skin, "").is_empty() {
            skin
        } else {
            base
        };
        let kind = crate::me::object_name(&files, look, "Pet");
        let rarity = pets::rarity_name(
            info.as_ref()
                .map(|p| p.rarity)
                .filter(|r| *r >= 0)
                .or(seen.as_ref().map(|s| s.rarity))
                .unwrap_or(-1),
        );
        let max = info
            .as_ref()
            .map(|p| p.max_level)
            .filter(|m| *m > 0)
            .or(seen.as_ref().map(|s| s.max_level))
            .unwrap_or(-1);
        let line = format!(
            "{}{}",
            if rarity.is_empty() {
                "Pet".to_string()
            } else {
                rarity.to_string()
            },
            if max > 0 {
                format!("  ·  max ability level {max}")
            } else {
                String::new()
            }
        );
        crate::me::header(
            ui,
            &pal,
            &mut app.pics,
            &files,
            look,
            &kind,
            false,
            &line,
            -1,
        );
        let Some(p) = info.filter(|p| p.has_abilities()) else {
            ui.add_space(8.0);
            widgets::hint(ui, &pal, "The game doesn't send your own pet's abilities while you play. Visit the Daily Quest Room (where the Tinkerer is) or the Pet Yard once and they'll show up here, and be remembered after that.");
            if !note.is_empty() {
                widgets::hint(ui, &pal, &note);
            }
            return;
        };
        ui.add_space(10.0);
        for k in 0..3 {
            let lvl = p.ability_level[k];
            if lvl < 0 {
                continue;
            }
            let text = if max > 0 && lvl >= max {
                "Lvl Max".to_string()
            } else if max > 0 {
                format!("Lvl {lvl}/{max}")
            } else {
                format!("Lvl {lvl}")
            };
            crate::badges_page::bar(
                ui,
                &pal,
                &pets::ability_name(p.ability_type[k], k),
                &text,
                if max > 0 {
                    (lvl as f64 / max as f64).min(1.0)
                } else {
                    0.0
                },
            );
            ui.add_space(6.0);
        }
        // the feeding planner (maths from Puppy)
        let fame_each = pets::feed_fame(p.max_level);
        let mut header = false;
        for k in 0..3 {
            if !p.unlocked(k) || p.ability_level[k] < 0 || p.ability_level[k] >= p.max_level {
                continue;
            }
            let Some(need) = p.feed_points_to_max(k) else {
                continue;
            };
            if !header {
                header = true;
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Feeding planner")
                        .font(draw::bold(13.0))
                        .color(pal.ink),
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Feed power of your food").color(pal.ink));
                    let t = app.ui_state.feed_text.get_or_insert_with(|| c.feed_power.to_string());
                    let r = ui
                        .add(egui::TextEdit::singleline(t).desired_width(70.0).margin(egui::Margin::symmetric(8, 5)))
                        .on_hover_text("The feed power of the food you give your pet (it shows when you hover the item in game)");
                    if r.changed() {
                        if let Ok(v) = t.trim().parse::<i32>() {
                            if v > 0 && v != c.feed_power {
                                feed = Some(v);
                            }
                        }
                    }
                });
                ui.add_space(4.0);
            }
            let power = feed.unwrap_or(c.feed_power).max(1) as i64;
            let feeds = (need + power - 1) / power;
            let fame = fame_each.map_or(String::new(), |f| {
                format!(", {} fame to feed", crate::fights::thousands(feeds * f))
            });
            widgets::hint(
                ui,
                &pal,
                &format!(
                    "{} to {}: {} feed points, about {} feeds{fame}.",
                    pets::ability_name(p.ability_type[k], k),
                    p.max_level,
                    crate::fights::thousands(need),
                    crate::fights::thousands(feeds)
                ),
            );
        }
        let when = chrono::DateTime::from_timestamp_millis(p.learned_at)
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%-d %b, %-I:%M %p")
                    .to_string()
            })
            .unwrap_or_default();
        ui.add_space(4.0);
        widgets::hint(ui, &pal, &format!("Abilities as of {when}. They refresh when you visit the Daily Quest Room or the Pet Yard."));
        if !note.is_empty() {
            widgets::hint(ui, &pal, &note);
        }
    });
    if let Some(v) = feed {
        let file = crate::live::data_dir(&app.settings).join(pets::CACHE);
        pets::update_file(&file, |c| {
            c.feed_power = v;
            true
        });
        app.state.files_version += 1;
    }
}
