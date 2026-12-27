//! Settings > This app: backups (Java's Home > Backups) and opening the pup when Windows starts.

use eframe::egui::{self, RichText};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let dir = crate::live::data_dir(&app.settings);
    let mut said: Option<String> = None;
    let mut made_one = false;
    let mut restore: Option<std::path::PathBuf> = None;
    let mut weekly = app.settings.get_or("backup.weekly", "true") != "false";
    let weekly_was = weekly;
    let mut startup = crate::startup::is_on();
    let startup_was = startup;
    let close_now = app.settings.get_or("close.action", "ask").to_string();
    // the backups folder, looked at every few seconds (and after a backup)
    let list = app.ui_state.backups_cache.get(
        app.state.files_version,
        "",
        std::time::Duration::from_secs(3),
        || wbp_app::backup::all(&dir),
    );
    let updates = std::mem::take(&mut app.ui_state.updates);
    let (mut do_update, mut check_now) = (false, false);
    let mut close_to: Option<&str> = None;
    let pics = &mut app.pics;
    let asked = &mut app.ui_state.restore_asked;
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, pics, "settings", "This app");
        // a newer pup
        match &updates.found {
            Some(f) => {
                ui.label(
                    RichText::new(format!(
                        "{} {} is out (you have {})",
                        wbp_core::app_name::get(),
                        f.version,
                        crate::updater::current()
                    ))
                    .font(draw::bold(14.0))
                    .color(pal.pink_ink),
                );
                ui.horizontal(|ui| {
                    if updates.busy {
                        widgets::hint(ui, &pal, "Updating...");
                    } else if widgets::big_button(
                        ui,
                        &pal,
                        if cfg!(windows) {
                            "Update now"
                        } else {
                            "Get it"
                        },
                    )
                    .clicked()
                    {
                        do_update = true;
                    }
                    if !f.page.is_empty() && widgets::chips(ui, &pal, &["What's new"], 1).is_some()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&f.page));
                    }
                });
                if cfg!(windows) {
                    widgets::hint(
                        ui,
                        &pal,
                        "Backs up first, then puts the new pup in place of this one and opens it.",
                    );
                }
            }
            None => {
                let line = match &updates.checked {
                    Some((_, None)) => format!("Up to date ({}).", crate::updater::current()),
                    Some((_, Some(why))) => format!("Couldn't check for updates: {why}."),
                    None => format!("You have {}.", crate::updater::current()),
                };
                ui.horizontal(|ui| {
                    widgets::hint(ui, &pal, &line);
                    if widgets::chips(ui, &pal, &["Check now"], 1).is_some() {
                        check_now = true;
                    }
                });
            }
        }
        ui.add_space(10.0);
        if crate::startup::supported() {
            widgets::switch(
                ui,
                &pal,
                &mut startup,
                "Open the pup when Windows starts (it goes straight to the tray)",
            );
            ui.add_space(10.0);
        }
        if crate::tray::supported() {
            const ACTIONS: [&str; 3] = ["tray", "quit", "ask"];
            ui.label(
                RichText::new("When I close the window")
                    .font(draw::bold(13.0))
                    .color(pal.ink),
            );
            let now = ACTIONS.iter().position(|a| *a == close_now).unwrap_or(2);
            if let Some(i) = widgets::segments(
                ui,
                &pal,
                &["Keep it in the tray", "Quit the pup", "Ask me"],
                now,
            ) {
                close_to = Some(ACTIONS[i]);
            }
            ui.add_space(10.0);
        }
        let r = ui.label(
            RichText::new("Backups")
                .font(draw::bold(14.0))
                .color(pal.ink),
        );
        crate::search::note(ui, r.rect, "backups", false);
        widgets::hint(ui, &pal, &format!("Your logs, badges, settings and sounds, zipped into the backups folder (the last {} are kept). The Java pup's backups are the same, so either can restore the other's.", wbp_app::backup::KEEP));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if widgets::chips(ui, &pal, &["Back up now"], 1).is_some() {
                made_one = true;
                said = Some(match wbp_app::backup::backup_now(&dir, "") {
                    Ok(b) => format!(
                        "*buries a bone* backup saved: backups/{}",
                        b.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    Err(e) => format!("*whimper* couldn't make a backup: {e}"),
                });
            }
            if widgets::chips(ui, &pal, &["Open folder"], 1).is_some() {
                let f = wbp_app::backup::folder(&dir);
                let _ = std::fs::create_dir_all(&f);
                crate::alerts::open_path(&f);
            }
        });
        ui.add_space(6.0);
        widgets::switch(ui, &pal, &mut weekly, "Back up by itself once a week");
        if !list.is_empty() {
            ui.add_space(8.0);
            widgets::hint(ui, &pal, "Restoring backs up what's there now first, then closes the pup: open it again to load the restored files.");
            for b in list.iter() {
                let name = b
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&name).font(draw::text(12.5)).color(pal.ink));
                    let sure = asked.as_deref() == Some(name.as_str());
                    if widgets::chips(
                        ui,
                        &pal,
                        &[if sure { "Yes, restore it" } else { "Restore" }],
                        1,
                    )
                    .is_some()
                    {
                        if sure {
                            restore = Some(b.clone());
                        } else {
                            *asked = Some(name.clone());
                        }
                    }
                });
            }
        }
    });
    if startup != startup_was {
        if let Some(e) = crate::startup::set(startup) {
            said = Some(format!("*tilts head* couldn't change that: {e}"));
        }
    }
    app.ui_state.updates = updates;
    if do_update {
        crate::updater::update_now(app);
    }
    if check_now {
        crate::updater::check(app);
    }
    if let Some(c) = close_to {
        app.settings.set("close.action", c);
        app.save_settings();
    }
    if weekly != weekly_was {
        app.settings.set("backup.weekly", weekly.to_string());
        app.save_settings();
    }
    if let Some(b) = restore {
        app.save_settings();
        match wbp_app::backup::restore(&dir, &b) {
            // closes straight away, so the restored files aren't written over on the way out
            Ok(_) => std::process::exit(0),
            Err(e) => said = Some(format!("*whimper* couldn't restore that backup: {e}. Your files were backed up first (see the backups folder).")),
        }
    }
    if made_one {
        app.state.files_version += 1; // the list shows it straight away
    }
    if let Some(s) = said {
        app.note(s);
    }
}

/// The weekly backup, when it's due (checked now and then).
pub fn weekly(app: &mut PupApp) {
    let now = chrono::Utc::now().timestamp_millis();
    if !wbp_app::backup::weekly_due(
        app.settings.get_or("backup.weekly", ""),
        app.settings.get_or("backup.last", "0"),
        now,
    ) {
        return;
    }
    let dir = crate::live::data_dir(&app.settings);
    if let Ok(b) = wbp_app::backup::backup_now(&dir, "weekly") {
        app.note(format!(
            "*buries a bone* weekly backup saved: backups/{}",
            b.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    app.settings.set("backup.last", now.to_string());
    app.save_settings();
}
