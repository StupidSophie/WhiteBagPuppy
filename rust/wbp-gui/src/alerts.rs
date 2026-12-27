//! Alerts (Java 2.34.63-2.34.80): enchant alerts, the dungeon callout, realm events, and a sound for every alert,
//! one tab each. Everything here is saved in the settings shared with the Java pup.

use eframe::egui::{self, RichText, Sense, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::sound::{self, Sounds};
use crate::squeak::{BUILT_IN, OWN};
use crate::widgets;
use wbp_core::enchant_alerts::{self as ea, Rule};

pub const TABS: [&str; 4] = [
    "Enchant alerts",
    "Dungeon callout",
    "Realm events",
    "Sounds",
];

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let w = ui.available_width();
    let pal = app.pal;
    match app.ui_state.alerts_tab {
        0 => {
            widgets::card(ui, &pal, w, true, |ui| enchant_alerts(app, ui));
            ui.add_space(14.0);
            widgets::card(ui, &pal, w, false, |ui| divine(app, ui));
        }
        1 => widgets::card(ui, &pal, w, true, |ui| crate::callout::show(app, ui)),
        2 => widgets::card(ui, &pal, w, true, |ui| crate::realm_events::show(app, ui)),
        _ => widgets::card(ui, &pal, w, true, |ui| sounds(app, ui)),
    }
}

/// Opens the sounds folder (making it first if it's missing), to drop your own sounds in.
pub fn open_sounds_folder(app: &PupApp) {
    let dir = sound::folder(&crate::live::data_dir(&app.settings));
    let _ = std::fs::create_dir_all(&dir);
    open_path(&dir);
}

/// Opens a folder or file with what the system uses for it.
pub fn open_path(p: &std::path::Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

/// "Sounds folder", a quiet link that opens it.
pub fn folder_link(app: &PupApp, ui: &mut egui::Ui) {
    let r = ui
        .add(
            egui::Label::new(
                RichText::new("Sounds folder")
                    .font(draw::bold(12.5))
                    .color(app.pal.primary)
                    .underline(),
            )
            .sense(Sense::click()),
        )
        .on_hover_text("Open the folder: any .wav you put there shows up in the sound menus");
    if r.clicked() {
        open_sounds_folder(app);
    }
}

/// A sound menu: the pup's own sounds, then every .wav in your sounds folder (looked at again each time it opens).
/// A file picked before stays listed even if it's been moved away (it falls back to the pup's sound). Gives the new
/// choice when one is picked.
pub fn sound_menu(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    built_in: &[&str],
    picked: &str,
    dir: &std::path::Path,
    width: f32,
) -> Option<String> {
    let shown = |v: &str| {
        if sound::is_mine(v) {
            v[..v.rfind('.').unwrap_or(v.len())].to_string()
        } else {
            v.to_string()
        }
    };
    let current = if built_in.contains(&picked) || sound::is_mine(picked) {
        picked.to_string()
    } else {
        built_in[0].to_string()
    };
    let mut out = None;
    egui::ComboBox::from_id_salt(id)
        .width(width)
        .selected_text(shown(&current))
        .show_ui(ui, |ui| {
            let mut all: Vec<String> = built_in.iter().map(|s| s.to_string()).collect();
            for f in sound::mine(dir) {
                if !all.contains(&f) {
                    all.push(f);
                }
            }
            if sound::is_mine(&current) && !all.contains(&current) {
                all.push(current.clone());
            }
            for v in all {
                let r = ui.selectable_label(v == current, shown(&v));
                let r = if sound::is_mine(&v) {
                    r.on_hover_text(format!("{v} in your sounds folder"))
                } else {
                    r
                };
                if r.clicked() && v != current {
                    out = Some(v);
                }
            }
        });
    out
}

fn woof(ui: &mut egui::Ui, tip: &str) -> bool {
    ui.add(egui::Button::new(
        RichText::new("Woof").font(draw::bold(12.5)),
    ))
    .on_hover_text(tip)
    .clicked()
}

fn quiet_link(ui: &mut egui::Ui, pal: &crate::theme::Palette, text: &str, tip: &str) -> bool {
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

/// The enchant families for the picker: every unique enchant, then those in the game files, A to Z.
fn families(app: &PupApp) -> Vec<String> {
    let mut out = vec![ea::ANY_UNIQUE.to_string()];
    if let Some(g) = app.files.get() {
        out.extend(ea::families(
            g.enchant_names.values().map(|(n, _)| n.as_str()),
        ));
    }
    out
}

/// One row per enchant you want pinged for (the enchant, from what tier, which items, which sound, Woof, Remove),
/// Add an enchant, and whether the Discord post says so. Saved as enchant.alerts and enchant.discord.
fn enchant_alerts(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    widgets::card_title(ui, &pal, &mut app.pics, "alerts", "Enchant alerts");
    widgets::hint(
        ui,
        &pal,
        "Ping me when a bag has an item with one of these enchants, each with its own sound.",
    );
    ui.horizontal(|ui| {
        widgets::hint(
            ui,
            &pal,
            "Add .wav files to the sounds folder to pick them as a sound.",
        );
        folder_link(app, ui);
    });
    ui.add_space(8.0);
    let mut rules = ea::parse(app.settings.get_or("enchant.alerts", ""));
    let dir = sound::folder(&crate::live::data_dir(&app.settings));
    let fams = families(app);
    let mut changed = false;
    let mut remove = None;
    let mut hear: Option<String> = None;
    if rules.is_empty() {
        widgets::hint(ui, &pal, "No enchants yet. Press Add an enchant.");
    }
    for (i, r) in rules.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            // the enchant: type to search
            let mut names = fams.clone();
            if !names.contains(&r.family) {
                names.push(r.family.clone()); // one the game files don't list (yet)
            }
            let search = &mut app.ui_state.family_search;
            egui::ComboBox::from_id_salt(("enchant-family", i))
                .width(200.0)
                .selected_text(r.family.clone())
                .show_ui(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(search)
                            .hint_text("Type to search")
                            .desired_width(180.0),
                    );
                    let q = search.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .max_height(280.0)
                        .show(ui, |ui| {
                            for n in names
                                .iter()
                                .filter(|n| q.is_empty() || n.to_lowercase().contains(&q))
                            {
                                if ui.selectable_label(*n == r.family, n).clicked()
                                    && *n != r.family
                                {
                                    r.family = n.clone();
                                    changed = true;
                                }
                            }
                        });
                })
                .response
                .on_hover_text(
                    "Type to search, or pick the enchant (any tier of it) or every unique enchant",
                );
            ui.add_enabled_ui(r.family != ea::ANY_UNIQUE, |ui| {
                egui::ComboBox::from_id_salt(("enchant-tier", i))
                    .width(122.0)
                    .selected_text(ea::TIERS[(r.min_tier as usize).min(ea::TIERS.len() - 1)])
                    .show_ui(ui, |ui| {
                        for (t, name) in ea::TIERS.iter().enumerate() {
                            if ui.selectable_label(r.min_tier == t as i32, *name).clicked() {
                                r.min_tier = t as i32;
                                changed = true;
                            }
                        }
                    });
            });
            egui::ComboBox::from_id_salt(("enchant-kind", i))
                .width(112.0)
                .selected_text(ea::KINDS[r.kind as usize])
                .show_ui(ui, |ui| {
                    for (k, name) in ea::KINDS.iter().enumerate() {
                        if ui.selectable_label(r.kind == k as i32, *name).clicked() {
                            r.kind = k as i32;
                            changed = true;
                        }
                    }
                })
                .response
                .on_hover_text(
                    "Only for this kind of item (Any item: weapons, abilities, armor and rings)",
                );
            if let Some(v) =
                sound_menu(ui, ("enchant-sound", i), &ea::SOUNDS, &r.sound, &dir, 120.0)
            {
                r.sound = v.clone();
                changed = true;
                hear = Some(v);
            }
            if woof(ui, "Hear this one's sound") {
                hear = Some(r.sound.clone());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if quiet_link(ui, &pal, "Remove", "Stop pinging for this enchant") {
                    remove = Some(i);
                }
            });
        });
        ui.add_space(6.0);
    }
    if let Some(i) = remove {
        rules.remove(i);
        changed = true;
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if widgets::big_button(ui, &pal, "Add an enchant").clicked() {
            let fam = if fams.iter().any(|f| f == "Loot Bonus") {
                "Loot Bonus".to_string()
            } else {
                fams.get(1)
                    .cloned()
                    .unwrap_or_else(|| ea::ANY_UNIQUE.to_string())
            };
            rules.push(Rule::new(&fam, 3, "Sparkle", 0));
            changed = true;
        }
        ui.add_space(10.0);
        let mut discord = app.settings.flag("enchant.discord", true);
        if widgets::switch(ui, &pal, &mut discord, "Also say it in the Discord post") {
            app.settings.set("enchant.discord", discord.to_string());
            changed = true;
        }
    });
    if changed {
        app.settings.set("enchant.alerts", ea::format(&rules));
        app.save_settings();
        app.alerts_changed();
    }
    if let Some(s) = hear {
        Sounds::of(&app.settings).preview().enchant(&s);
    }
}

/// Divine items (moved here from Watch in Java 2.34.63; the same setting).
fn divine(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    widgets::card_title(ui, &pal, &mut app.pics, "heart", "Divine items");
    ui.horizontal(|ui| {
        let mut on = app.settings.flag("divine.sound", true);
        if widgets::switch(ui, &pal, &mut on, "Play a sound when a Divine item drops") {
            app.settings.set("divine.sound", on.to_string());
            app.save_settings();
            if on {
                Sounds::of(&app.settings).divine(); // a little preview
            }
        }
        if woof(ui, "Hear the Divine sound (your own divine.wav in the sounds folder plays instead, if you add one)") {
            Sounds::of(&app.settings).preview().divine();
        }
    });
    widgets::hint(
        ui,
        &pal,
        "Any Divine item, in any bag colour, even bags you don't post to Discord.",
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let mut on = app.settings.flag("shiny.sound", true);
        if widgets::switch(ui, &pal, &mut on, "Play a sound when a shiny item drops") {
            app.settings.set("shiny.sound", on.to_string());
            app.save_settings();
            if on {
                Sounds::of(&app.settings).shiny();
            }
        }
        if woof(
            ui,
            "Hear the shiny sound (your own shiny.wav plays instead, if you add one)",
        ) {
            Sounds::of(&app.settings).preview().shiny();
        }
    });
}

/// A sound for every alert in one place (Java 2.34.64): the pup's own (your named file like gold.wav, else its own
/// sound), one of the pup's other sounds, or any file in your sounds folder. Saved as alertsound.<id>.
fn sounds(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    widgets::card_title(ui, &pal, &mut app.pics, "alerts", "Sounds");
    widgets::hint(
        ui,
        &pal,
        "Pick a sound for each alert. Pup's own is its usual sound, or your file named for it, like gold.wav.",
    );
    ui.horizontal(|ui| {
        widgets::hint(
            ui,
            &pal,
            "Add .wav files to the sounds folder to pick them here too.",
        );
        folder_link(app, ui);
    });
    let dir = sound::folder(&crate::live::data_dir(&app.settings));
    let mut choices = vec![OWN];
    choices.extend(BUILT_IN);
    let mut picked: Option<(String, String)> = None;
    let mut hear: Option<String> = None;
    let mut grid = |ui: &mut egui::Ui, rows: &[(&str, &str, u32)], title: &str| {
        ui.add_space(14.0);
        ui.label(RichText::new(title).font(draw::bold(12.0)).color(pal.muted));
        ui.add_space(6.0);
        egui::Grid::new(title)
            .spacing(Vec2::new(12.0, 6.0))
            .show(ui, |ui| {
                for (id, label, colour) in rows {
                    ui.horizontal(|ui| {
                        ui.set_min_width(250.0);
                        if *colour != 0 {
                            let (dot, _) =
                                ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            let p = ui.painter();
                            p.circle_filled(dot.center(), 6.0, crate::theme::rgb(*colour));
                            p.circle_stroke(dot.center(), 6.0, egui::Stroke::new(1.0, pal.line));
                        }
                        ui.label(RichText::new(*label).font(draw::text(13.0)).color(pal.ink));
                    });
                    let now = sound::chosen(&app.settings, id);
                    if let Some(v) =
                        sound_menu(ui, ("alert-sound", *id), &choices, &now, &dir, 160.0)
                    {
                        picked = Some((id.to_string(), v));
                    }
                    if woof(ui, "Hear it") {
                        hear = Some(id.to_string());
                    }
                    ui.end_row();
                }
            });
    };
    grid(ui, &sound::BAG_ALERTS, "Bags");
    let others: Vec<(&str, &str, u32)> = sound::OTHER_ALERTS
        .iter()
        .map(|(i, l)| (*i, *l, 0))
        .collect();
    grid(ui, &others, "Other alerts");
    ui.add_space(8.0);
    widgets::hint(
        ui,
        &pal,
        "Boosted bags use their colour's sound. A bag with its sound switched off on Home stays quiet.",
    );
    if let Some((id, v)) = picked {
        app.settings.set(&format!("alertsound.{id}"), v);
        app.save_settings();
        hear = Some(id);
    }
    if let Some(id) = hear {
        Sounds::of(&app.settings).preview().alert(&id);
    }
}
