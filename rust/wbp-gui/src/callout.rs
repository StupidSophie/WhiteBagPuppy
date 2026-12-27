//! Alerts > Dungeon callout (Java `DungeonCalloutPanel`, 2.34.63-2.34.80): what goes in the call and a preview of
//! it, and the dungeon sound. The call itself is `wbp_app::callout`.

use eframe::egui::{self, RichText};

use crate::app::PupApp;
use crate::draw;
use crate::sound::Sounds;
use crate::widgets;
use wbp_app::callout::{self as co, Here};

const EXAMPLE_MAP: &str = "Snake Pit";
const EXAMPLE_SERVER: &str = "USEast";
const EXAMPLE_MODS: [&str; 3] = ["MERCA", "RESILIENT_4", "VIGOROUS_1"];

/// The call for where you are, copied (Ctrl+V in game, then Enter), said in the diary, and the little card.
pub fn copy_call(app: &mut PupApp, map: &str, server: &str, here: &Here) {
    let files = app.files.clone();
    let s = &app.settings;
    let get = |k: &str| s.get(k).map(String::from);
    let Some(text) = co::build(&get, map, server, Some(here), files.get().map(|g| &g.mods)) else {
        return;
    };
    app.copy(text.clone());
    let line = format!("*wags* copied your {map} call: {text}  (Ctrl+V in game, then Enter)");
    app.state
        .apply(crate::live::Msg::Event(wbp_app::Event::Note(line)));
    if app.settings.flag("callout.toast", true) {
        app.toast = Some(crate::toast::Toast::new(
            &format!("{map} call copied!  Ctrl+V in game"),
            &text,
            true,
        ));
    }
}

fn switch(app: &mut PupApp, ui: &mut egui::Ui, key: &str, default: bool, label: &str) -> bool {
    let pal = app.pal;
    let mut on = app.settings.flag(key, default);
    if widgets::switch(ui, &pal, &mut on, label) {
        app.settings.set(key, on.to_string());
        app.save_settings();
        return true;
    }
    false
}

fn small(app: &PupApp, ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(draw::bold(12.0))
            .color(app.pal.muted),
    );
}

fn segments(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    key: &str,
    default: &str,
    values: &[&str],
    names: &[&str],
) {
    let pal = app.pal;
    let now = app.settings.get_or(key, default).to_string();
    let at = values.iter().position(|v| *v == now).unwrap_or(0);
    if let Some(i) = widgets::chips(ui, &pal, names, at) {
        app.settings.set(key, values[i]);
        app.save_settings();
    }
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    widgets::card_title(ui, &pal, &mut app.pics, "alerts", "Dungeon callout");
    switch(
        app,
        ui,
        "callout.on",
        false,
        "Copy a call when I enter a dungeon",
    );
    switch(
        app,
        ui,
        "callout.toast",
        true,
        "Show a pop-up when it's copied",
    );
    // 2.34.80: a sound as you load into a dungeon (works with the call off too)
    if switch(
        app,
        ui,
        "dungeon.sound",
        false,
        "Play a sound when you load into a dungeon",
    ) && app.settings.flag("dungeon.sound", false)
    {
        Sounds::of(&app.settings).dungeon();
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new("Its volume").font(draw::bold(12.5)).color(pal.muted));
        let mut v: i32 = app
            .settings
            .get("dungeon.volume")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(100)
            .clamp(0, 200);
        let r = ui
            .add(egui::Slider::new(&mut v, 0..=200).suffix("%"))
            .on_hover_text("How loud the dungeon sound is: 100% is the same as your other sounds, up to twice as loud");
        if r.changed() {
            app.settings.set("dungeon.volume", v.to_string());
        }
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            app.save_settings();
            Sounds::of(&app.settings).preview().dungeon(); // a preview
        }
    });
    widgets::hint(
        ui,
        &pal,
        "Pick the sound in Alerts > Sounds, or add dungeon.wav to the sounds folder.",
    );
    ui.add_space(4.0);
    widgets::hint(
        ui,
        &pal,
        "The pup copies the call: paste it in game with Ctrl+V and press Enter yourself.",
    );
    widgets::hint(
        ui,
        &pal,
        "It replaces whatever you had copied, so it's off until you turn it on.",
    );
    ui.add_space(10.0);
    small(app, ui, "Send to");
    segments(
        app,
        ui,
        "callout.to",
        "p",
        &["p", "g", "none"],
        &["Party  /p", "Guild  /g", "Nearby"],
    );
    ui.add_space(10.0);
    small(app, ui, "Dungeon name");
    segments(
        app,
        ui,
        "callout.name",
        "short",
        &["short", "full", "none"],
        &["Short (snake)", "Full (Snake Pit)", "Leave out"],
    );
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        switch(app, ui, "callout.join", true, "Say Join");
        switch(app, ui, "callout.server", false, "Server (USE)");
        switch(app, ui, "callout.loot", true, "Loot boost (lb)");
        switch(app, ui, "callout.dust", false, "Dust boost (db)");
    });
    ui.add_space(8.0);
    // 2.34.78: which server to call: the pup knows each server's Nexus by its address; pick one if it gets it wrong
    ui.horizontal(|ui| {
        small(app, ui, "Your server");
        let picked = app.settings.get_or("callout.serverName", "").trim().to_string();
        let shown = if picked.is_empty() { co::WORK_IT_OUT.to_string() } else { picked.clone() };
        let mut all: Vec<String> = std::iter::once(co::WORK_IT_OUT).chain(co::SERVERS).map(String::from).collect();
        if !picked.is_empty() && !all.contains(&picked) {
            all.push(picked.clone());
        }
        let mut choice = None;
        egui::ComboBox::from_id_salt("callout-server")
            .width(170.0)
            .selected_text(shown.clone())
            .show_ui(ui, |ui| {
                for s in &all {
                    if ui.selectable_label(*s == shown, s).clicked() {
                        choice = Some(s.clone());
                    }
                }
            });
        if let Some(c) = choice {
            app.settings.set("callout.serverName", if c == co::WORK_IT_OUT { String::new() } else { c });
            app.save_settings();
        }
        widgets::hint(ui, &pal, "Work it out knows each server's Nexus by its address; pick one only if it gets it wrong");
    });
    widgets::hint(
        ui,
        &pal,
        "Party joined someone on another server? Type /server in the dungeon: the pup copies the call again with the right server.",
    );
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        switch(app, ui, "callout.mods", true, "Modifier calls (synd)");
        switch(
            app,
            ui,
            "callout.modnames",
            true,
            "Modifier names (Resilient IV)",
        );
    });
    ui.add_space(10.0);
    small(app, ui, "Only call loot or dust boost from");
    ui.horizontal(|ui| {
        segments(
            app,
            ui,
            "callout.min",
            "10",
            &["0", "5", "10", "25", "50"],
            &["Any", "5%", "10%", "25%", "50%"],
        );
        widgets::hint(ui, &pal, "smaller boosts are left out of the call");
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        switch(app, ui, "callout.puppy", true, "Add a random puppy line");
        widgets::hint(
            ui,
            &pal,
            &format!("{} lines, like \"{}\"", co::PUPPY.len(), co::PUPPY[0]),
        );
    });
    ui.add_space(12.0);
    small(
        app,
        ui,
        "Preview (an example: Snake Pit on USEast, Syndicate, Resilient IV, Vigorous I, 25% loot, 10% dust)",
    );
    ui.add_space(4.0);
    let tokens: Vec<String> = EXAMPLE_MODS.iter().map(|s| s.to_string()).collect();
    let files = app.files.clone();
    let s = &app.settings;
    let get = |k: &str| s.get(k).map(String::from);
    let built = co::call(
        &get,
        EXAMPLE_MAP,
        EXAMPLE_SERVER,
        &tokens,
        25,
        10,
        files.get().map(|g| &g.mods),
    );
    let preview = match &built {
        None => String::new(),
        Some(b) if app.settings.get("callout.puppy") == Some("false") => b.clone(),
        Some(b) => {
            let p = &mut app.ui_state.callout_puppy;
            if p.is_empty() || b.chars().count() + 1 + p.chars().count() > co::MAX {
                *p = co::puppy_line(b);
            }
            if p.is_empty() {
                b.clone()
            } else {
                format!("{b} {p}")
            }
        }
    };
    let w = ui.available_width();
    egui::Frame::new()
        .fill(pal.lav_soft)
        .stroke(egui::Stroke::new(1.0, pal.lav))
        .corner_radius(draw::rr(14.0))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(w - 30.0);
            ui.horizontal(|ui| {
                if preview.is_empty() {
                    ui.label(
                        RichText::new("Nothing to call: turn on the dungeon name or an extra.")
                            .font(draw::text(13.0))
                            .color(pal.muted),
                    );
                } else {
                    let head = built.clone().unwrap_or_default();
                    let tail: String = preview.chars().skip(head.chars().count()).collect();
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(
                        RichText::new(head)
                            .monospace()
                            .strong()
                            .size(14.0)
                            .color(pal.ink),
                    );
                    ui.label(
                        RichText::new(tail)
                            .monospace()
                            .strong()
                            .size(14.0)
                            .color(pal.pink_ink),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{} / {}", preview.chars().count(), co::MAX))
                            .font(draw::text(11.0))
                            .color(pal.muted),
                    );
                });
            });
        });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui
            .button(RichText::new("Copy it now").font(draw::bold(12.5)))
            .on_hover_text("Copy this preview, to see how it looks in game chat")
            .clicked()
        {
            app.copy(preview.clone());
        }
        if ui
            .button(RichText::new("Another puppy line").font(draw::bold(12.5)))
            .clicked()
        {
            app.ui_state.callout_puppy.clear(); // a new one
        }
    });
}
