//! Settings > Accounts (Java `buildAccountMerge`, `mergeAccounts` and the account list): move old data into the
//! account you're playing when the game gives it a new ID, and forget accounts the pup has seen. The Badges page
//! offers the move too, when another account ID has more badges (Java `BadgesPage`).

use eframe::egui::{self, RichText};
use wbp_app::accounts::{self, Found};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;

/// A question or answer about the accounts, shown over the window.
#[derive(Debug, Clone)]
pub enum Ask {
    /// "Move account data": from which account into which (indexes into `all`)
    Merge {
        all: Vec<Found>,
        from: usize,
        into: usize,
        playing: Option<String>,
    },
    /// "Move everything saved under ... into this account?" (from the Badges page)
    MoveHere { from: Found, to: String },
    /// "Forget ...?"
    Forget {
        key: String,
        name: String,
        chars: usize,
    },
    /// A message, with OK
    Say { title: String, text: String },
}

/// Every account ID with data (cached: it reads the loot log).
fn found(app: &mut PupApp) -> Vec<Found> {
    let dir = crate::live::data_dir(&app.settings);
    let mut c = std::mem::take(&mut app.ui_state.accounts_found);
    let v = c
        .get(
            app.state.files_version,
            "",
            std::time::Duration::from_secs(30),
            || accounts::found(&dir),
        )
        .clone();
    app.ui_state.accounts_found = c;
    (*v).clone()
}

/// The account you're playing, or else the one the pup saw most recently.
fn playing(app: &PupApp) -> Option<String> {
    app.state
        .here()
        .map(|w| w.key.clone())
        .filter(|k| !k.is_empty())
        .or_else(|| {
            app.state
                .accounts
                .iter()
                .map(|w| w.key.clone())
                .find(|k| !k.is_empty())
        })
}

fn short(key: &str) -> String {
    format!("#{}", accounts::hash_hex(key))
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let dir = crate::live::data_dir(&app.settings);
    let in_game: Vec<String> = app
        .state
        .accounts
        .iter()
        .map(|w| w.key.clone())
        .filter(|k| !k.is_empty())
        .collect();
    let mut ask = None;
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "me", "Accounts");
        widgets::hint(ui, &pal, "Badges, bags or stats gone after a name change or a fresh start? The pup keeps everything under the game's account ID, and sometimes it starts seeing your account under a new one. This finds the old data and moves it into the account you're playing now (a backup is made first).");
        ui.add_space(8.0);
        if widgets::chips(ui, &pal, &["Find missing badges and data..."], 1).is_some() {
            ask = Some(merge_ask(app));
        }
        ui.add_space(14.0);
        ui.label(
            RichText::new("Accounts the pup has seen")
                .font(draw::bold(14.0))
                .color(pal.ink),
        );
        widgets::hint(ui, &pal, "Forget takes an account's name and its saved characters off the pup (Vault, Characters, recaps). Its old bags and runs stay. If that account plays here again, the pup notices it again.");
        ui.add_space(6.0);
        let mut c = std::mem::take(&mut app.ui_state.accounts_seen);
        let seen = c
            .get(
                app.state.files_version,
                "",
                std::time::Duration::from_secs(10),
                || accounts::seen(&dir),
            )
            .clone();
        app.ui_state.accounts_seen = c;
        if seen.is_empty() {
            widgets::hint(ui, &pal, "None yet.");
        }
        for (key, name, n) in seen.iter() {
            let now = in_game.contains(key);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if name.is_empty() { "No name yet" } else { name })
                                .font(draw::bold(13.5))
                                .color(pal.ink),
                        );
                        if now {
                            ui.label(
                                RichText::new("playing now")
                                    .font(draw::text(12.5))
                                    .color(crate::theme::rgb(0x2E9E68)),
                            );
                        }
                    });
                    ui.label(
                        RichText::new(format!(
                            "{}  ·  {}",
                            match n {
                                0 => "no characters saved".to_string(),
                                1 => "1 character".to_string(),
                                n => format!("{n} characters"),
                            },
                            short(key)
                        ))
                        .font(draw::text(12.0))
                        .color(pal.muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let b = ui
                        .add_enabled_ui(!now, |ui| widgets::chips(ui, &pal, &["Forget"], 1))
                        .inner;
                    if b.is_some() {
                        ask = Some(Ask::Forget {
                            key: key.clone(),
                            name: name.clone(),
                            chars: *n,
                        });
                    }
                });
            });
            ui.add_space(4.0);
        }
    });
    if ask.is_some() {
        app.ui_state.accounts_ask = ask;
    }
}

fn merge_ask(app: &mut PupApp) -> Ask {
    let now = playing(app);
    let mut all = found(app);
    if let Some(k) = &now {
        if !all.iter().any(|f| &f.key == k) {
            let mut f = Found::new(k);
            f.name = app
                .state
                .me
                .get(&app.state.playing)
                .map(|(_, t)| t.name())
                .unwrap_or_default();
            all.insert(0, f);
        }
    }
    if all.len() < 2 {
        return Ask::Say {
            title: "Accounts".into(),
            text: match all.first() {
                None => "The pup hasn't saved any account data yet.".into(),
                Some(f) => format!("There's only one account in the saved data:\n{}\n\nIf the badges are under a new ID, play for a minute with the pup watching (so it sees the new one), then try again.", f.label()),
            },
        };
    }
    // in game: into the account you're on; not: into the one with the fewest badges
    let in_game = app
        .state
        .here()
        .map(|w| w.key.clone())
        .filter(|k| !k.is_empty());
    let (from, into) = accounts::suggest(&all, in_game.as_deref());
    Ask::Merge {
        all,
        from,
        into,
        playing: now,
    }
}

/// The move, then what happened.
fn do_move(
    app: &mut PupApp,
    from: &Found,
    to_key: &str,
    to_label: &str,
    from_badges_page: bool,
) -> Ask {
    let dir = crate::live::data_dir(&app.settings);
    match accounts::move_data(&dir, &from.key, to_key, &mut app.settings) {
        Ok(n) => {
            app.save_settings();
            app.state.files_version += 1;
            let line = if from_badges_page {
                format!("*happy wiggle* moved {n} saved lines into this account: your badges are back! Close and reopen the pup so your bags and stats catch up too.")
            } else {
                format!("*happy wiggle* moved {n} saved lines ({}) into {to_label}. Close and reopen the pup to see them.", from.label())
            };
            app.state.note(line);
            Ask::Say {
                title: if from_badges_page {
                    "Badges"
                } else {
                    "Accounts"
                }
                .into(),
                text: if from_badges_page {
                    "Done! Your badges are back.\nClose and reopen the pup so the bags and stats catch up too.".into()
                } else {
                    format!("Done! Moved {n} saved lines.\nClose and reopen the pup to see the badges and stats.")
                },
            }
        }
        Err(e) => {
            app.state.note(format!("*whimper* couldn't move the account data: {e}. Nothing is lost: there's a backup in the backups folder."));
            Ask::Say {
                title: "Accounts".into(),
                text: format!("Couldn't move the account data: {e}."),
            }
        }
    }
}

/// The question or answer over the window, if there is one (every frame).
pub fn modal(app: &mut PupApp, ctx: &egui::Context) {
    let Some(mut ask) = app.ui_state.accounts_ask.take() else {
        return;
    };
    let pal = app.pal;
    let mut done = false;
    let mut next: Option<Ask> = None;
    let title = match &ask {
        Ask::Merge { .. } => "Move account data",
        Ask::MoveHere { .. } => "Move badges here",
        Ask::Forget { .. } => "Forget an account",
        Ask::Say { title, .. } => title.as_str(),
    }
    .to_string();
    let mut go = false;
    egui::Modal::new(egui::Id::NULL.with("accounts ask")).show(ctx, |ui| {
        ui.set_width(520.0);
        ui.label(RichText::new(&title).font(draw::heavy(18.0)).color(pal.ink));
        ui.add_space(8.0);
        let text = |ui: &mut egui::Ui, t: &str| {
            ui.label(RichText::new(t).font(draw::text(13.5)).color(pal.muted));
        };
        match &mut ask {
            Ask::Merge { all, from, into, playing } => {
                let labels: Vec<String> = all
                    .iter()
                    .map(|f| {
                        format!(
                            "{}{}  {}",
                            f.label(),
                            if Some(&f.key) == playing.as_ref() { "  [playing now]" } else { "" },
                            short(&f.key)
                        )
                    })
                    .collect();
                text(ui, "Move the data from (the old one, with your badges):");
                pick(ui, "merge from", &labels, from);
                ui.add_space(6.0);
                text(ui, "Into (the account you play now):");
                pick(ui, "merge into", &labels, into);
                ui.add_space(8.0);
                text(ui, "Only do this if both are really yours (the same game account). A backup is made first. Afterwards close and reopen the pup.");
            }
            Ask::MoveHere { from, .. } => text(
                ui,
                &format!("Move everything saved under {}\ninto this account?\n\nOnly if it's really yours. A backup is made first.", from.label()),
            ),
            Ask::Forget { key, name, chars } => {
                let who = if name.is_empty() { format!("this account ({})", short(key)) } else { name.clone() };
                text(
                    ui,
                    &format!(
                        "Forget {who}?\n\nIts name{} come off the pup. Its old bags and runs stay.\nIf it plays on this computer again, the pup will notice it again.",
                        match chars {
                            0 => String::new(),
                            1 => " and 1 saved character".into(),
                            n => format!(" and {n} saved characters"),
                        }
                    ),
                );
            }
            Ask::Say { text: t, .. } => text(ui, t),
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if matches!(ask, Ask::Say { .. }) {
                if widgets::big_button(ui, &pal, "OK").clicked() {
                    done = true;
                }
                return;
            }
            let ok = match ask {
                Ask::Forget { .. } => "Forget",
                _ => "Move",
            };
            if widgets::big_button(ui, &pal, ok).clicked() {
                go = true;
            }
            if widgets::chips(ui, &pal, &["Cancel"], 1).is_some() {
                done = true;
            }
        });
    });
    if go {
        done = true;
        next = match &ask {
            Ask::Merge {
                all, from, into, ..
            } => {
                if from == into {
                    Some(Ask::Say {
                        title: "Accounts".into(),
                        text: "Pick two different accounts.".into(),
                    })
                } else {
                    let (f, t) = (all[*from].clone(), all[*into].clone());
                    Some(do_move(app, &f, &t.key, &t.label(), false))
                }
            }
            Ask::MoveHere { from, to } => Some(do_move(app, &from.clone(), &to.clone(), "", true)),
            Ask::Forget { key, name, .. } => {
                let dir = crate::live::data_dir(&app.settings);
                let gone = accounts::forget(&dir, key);
                let who = if name.is_empty() {
                    format!("this account ({})", short(key))
                } else {
                    name.clone()
                };
                app.state.note(format!(
                    "*nods* forgot {who}{}.",
                    match gone {
                        0 => String::new(),
                        1 => " and 1 character".into(),
                        n => format!(" and {n} characters"),
                    }
                ));
                app.state.files_version += 1;
                None
            }
            Ask::Say { .. } => None,
        };
    }
    app.ui_state.accounts_ask = if done { next } else { Some(ask) };
}

fn pick(ui: &mut egui::Ui, id: &str, labels: &[String], i: &mut usize) {
    egui::ComboBox::from_id_salt(id)
        .width(490.0)
        .selected_text(labels.get(*i).cloned().unwrap_or_default())
        .show_ui(ui, |ui| {
            for (k, l) in labels.iter().enumerate() {
                ui.selectable_value(i, k, l);
            }
        });
}

/// On the Badges page with few badges: more saved under another account ID? Offer to move them here.
pub fn badges_prompt(app: &mut PupApp, ui: &mut egui::Ui, key: &str, n: usize) {
    if n >= 20 || key.is_empty() {
        return;
    }
    let pal = app.pal;
    for f in found(app) {
        if f.key == key || f.badges <= n {
            continue;
        }
        widgets::hint(
            ui,
            &pal,
            &format!(
                "{}, but the pup has {} badges saved under another account ID: {}. If that's you (from before a name change, say), move them here.",
                if n == 0 { "No badges on this account yet".to_string() } else { format!("Only {n} badges on this account") },
                f.badges,
                f.label()
            ),
        );
        ui.add_space(4.0);
        let label = format!(
            "Move {} {} badges and stats here",
            if f.name.is_empty() {
                "those".to_string()
            } else {
                format!("{}'s", f.name)
            },
            f.badges
        );
        if widgets::big_button(ui, &pal, &label).clicked() {
            app.ui_state.accounts_ask = Some(Ask::MoveHere {
                from: f.clone(),
                to: key.to_string(),
            });
        }
        ui.add_space(12.0);
    }
}
