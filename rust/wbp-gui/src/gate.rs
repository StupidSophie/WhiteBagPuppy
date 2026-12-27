//! The /pup link lock screen (Java 2.34.80, `gateAtStart`, `lockPup`, `tryUnlock`): the window opens to "Pup link
//! needed" until Biscuit knows your /pup link; nothing watches or posts while it's locked. The rules are in
//! `wbp_app::gate`; a recording (`--replay`) is never locked.

use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

use eframe::egui::{self, RichText};
use wbp_app::gate::{self, Answer, Why};

use crate::app::PupApp;
use crate::{draw, live, widgets};

/// Where a check came from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// at start or every 6 hours: quiet unless it locks
    Quiet,
    /// the lock screen is waiting on it
    Lock,
    /// Unlock with a pasted link
    Unlock,
}

#[derive(Default)]
pub struct Gate {
    /// locked, and why; none while open
    pub why: Option<Why>,
    /// the lock screen's words when they're not the usual ones for `why`
    note: Option<String>,
    /// the link box
    field: String,
    /// a check on its way: the link, and Biscuit's answer
    pending: Option<(String, Asked, Receiver<i32>)>,
    /// when to ask again
    next: Option<Instant>,
}

impl Gate {
    pub fn locked(&self) -> bool {
        self.why.is_some()
    }
}

fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

fn user_agent() -> String {
    format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION"))
}

/// The link the gate checks: the Biscuit link in any box.
fn link(app: &PupApp) -> Option<String> {
    wbp_post::links::biscuit_link_in(&live::link_boxes(&app.settings))
}

/// Asks Biscuit about a link in the background.
fn ask(app: &mut PupApp, link: String, from: Asked, ctx: Option<&egui::Context>) {
    let (tx, rx) = channel();
    let (l, ctx) = (link.clone(), ctx.cloned());
    std::thread::Builder::new()
        .name("link check".into())
        .spawn(move || {
            let _ = tx.send(gate::ask(&l, &user_agent()));
            if let Some(c) = ctx {
                c.request_repaint();
            }
        })
        .ok();
    app.gate.pending = Some((link, from, rx));
}

/// At start: no link locks it now; a link that worked lately opens and is checked quietly; else it waits for Biscuit.
/// True if it's locked.
pub fn at_start(app: &mut PupApp) -> bool {
    if app.replay.is_some() {
        return false;
    }
    let l = link(app);
    app.gate.field = l.clone().unwrap_or_default();
    app.gate.next = Some(Instant::now() + gate::RECHECK);
    match gate::at_start(&app.settings, l.as_deref(), now_secs()) {
        None => {
            ask(app, l.unwrap(), Asked::Quiet, None);
            false
        }
        Some(Why::Checking) => {
            app.gate.why = Some(Why::Checking);
            ask(app, l.unwrap(), Asked::Lock, None);
            true
        }
        Some(why) => {
            app.gate.why = Some(why);
            true
        }
    }
}

/// Every frame: answers that came back, a link Biscuit refused on a post, and the 6-hourly check.
pub fn tick(app: &mut PupApp, ctx: &egui::Context) {
    if app.replay.is_some() {
        return;
    }
    if let Some((l, from, rx)) = app.gate.pending.take() {
        match rx.try_recv() {
            Ok(code) => answered(app, &l, code, from),
            Err(std::sync::mpsc::TryRecvError::Empty) => app.gate.pending = Some((l, from, rx)),
            Err(_) => answered(app, &l, -1, from),
        }
    }
    // a link Biscuit turned off (on any post) locks the pup until a new one is pasted
    if wbp_post::health::dead() && !app.gate.locked() {
        gate::forget(&mut app.settings);
        app.save_settings();
        lock(app, Why::Dead);
    }
    if !app.gate.locked()
        && app.gate.pending.is_none()
        && app.gate.next.is_some_and(|t| Instant::now() >= t)
    {
        app.gate.next = Some(Instant::now() + gate::RECHECK);
        if let Some(l) = link(app) {
            ask(app, l, Asked::Quiet, Some(ctx));
        }
    }
    if app.gate.pending.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
}

fn answered(app: &mut PupApp, l: &str, code: i32, from: Asked) {
    let now = now_secs();
    let a = gate::answer_of(code);
    if from == Asked::Unlock {
        if a == Answer::Ok {
            if link(app).as_deref() != Some(l) {
                // the pasted link goes in the main box (the Java's preparePastedLink); an old badges webhook goes
                app.settings.set("webhook.url", l);
                if wbp_post::message::is_discord_webhook(
                    app.settings.get("badges.url").unwrap_or(""),
                ) {
                    app.settings.remove("badges.url");
                }
                wbp_post::health::new_link();
            }
            gate::worked(&mut app.settings, l, now);
            app.save_settings();
            app.posting_changed();
            unlock(app);
        } else {
            lock(
                app,
                if a == Answer::Dead {
                    Why::Dead
                } else {
                    Why::Offline
                },
            );
            if a == Answer::Dead {
                app.gate.note = Some(
                    "Biscuit doesn't know that link (it may be an old one). Type /pup link again and paste the newest link."
                        .into(),
                );
            }
        }
        return;
    }
    match a {
        Answer::Ok => {
            gate::worked(&mut app.settings, l, now);
            app.save_settings();
        }
        Answer::Dead => {
            gate::forget(&mut app.settings);
            app.save_settings();
        }
        Answer::NoAnswer => {}
    }
    let recent = gate::recently_ok(&app.settings, Some(l), now);
    match gate::decide(Some(l), a, recent) {
        None => {
            if a == Answer::NoAnswer {
                app.note("*tilts head* couldn't reach Biscuit to check your /pup link, but it worked lately, so carrying on.".into());
            }
            if app.gate.locked() {
                unlock(app);
            }
        }
        Some(why) => {
            app.note(if why == Why::Dead {
                "*whimper* Biscuit isn't taking your /pup link any more: paste a new one to carry on.".into()
            } else {
                format!(
                    "*whimper* couldn't reach Biscuit to check your /pup link{}.",
                    if code > 0 { format!(" (it answered {code})") } else { String::new() }
                )
            });
            lock(app, why);
        }
    }
}

/// Covers the window with the lock screen, and stops watching.
pub fn lock(app: &mut PupApp, why: Why) {
    app.gate.why = Some(why);
    app.gate.note = None;
    if app.is_watching() {
        app.stop_watching();
    }
}

fn unlock(app: &mut PupApp) {
    app.gate.why = None;
    app.gate.note = None;
    app.note("*happy wiggle* Biscuit knows your /pup link. All unlocked!".into());
    if app.settings.flag("autostart", false) && !app.is_watching() {
        app.start_watching();
    }
}

/// Unlock (or Try again): checks the pasted link with Biscuit, and saves it if it works.
fn try_unlock(app: &mut PupApp, ctx: &egui::Context) {
    let mut u = app.gate.field.trim().to_string();
    if u.is_empty() {
        if let Some(l) = link(app) {
            u = l;
        }
    }
    if !wbp_post::message::is_biscuit_link(&u) {
        app.gate.note = Some(
            "That isn't a /pup link. It looks like https://femcore.gay/pup/post?code=WBP-... Type /pup link in the \
             Femcore Discord and copy the whole link."
                .into(),
        );
        return;
    }
    app.gate.why = Some(Why::Checking);
    app.gate.note = None;
    ask(app, u, Asked::Unlock, Some(ctx));
}

/// The lock screen: what to do, a box for the link, Unlock and Quit.
pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let why = app.gate.why.unwrap_or(Why::None);
    let checking = why == Why::Checking || app.gate.pending.is_some();
    ui.painter().rect_filled(ui.max_rect(), 0.0, pal.page);
    let w = 460.0f32.min(ui.available_width() - 40.0);
    ui.add_space((ui.available_height() * 0.22).max(24.0));
    ui.vertical_centered(|ui| {
        ui.set_max_width(w);
        let mut go = false;
        let text = app
            .gate
            .note
            .clone()
            .unwrap_or_else(|| gate::message(why).to_string());
        let (pics, field) = (&mut app.pics, &mut app.gate.field);
        widgets::card(ui, &pal, w, false, |ui| {
            widgets::card_title(ui, &pal, pics, "heart", "Pup link needed");
            ui.label(RichText::new(text).font(draw::text(13.0)).color(pal.ink));
            ui.add_space(10.0);
            for step in [
                "1. In the Femcore Discord, type /pup link",
                "2. Copy the link Biscuit gives you (only you can see it)",
                "3. Paste it here and press Unlock",
            ] {
                ui.label(RichText::new(step).font(draw::text(13.0)).color(pal.ink));
            }
            ui.add_space(10.0);
            let r = ui.add(
                egui::TextEdit::singleline(field)
                    .hint_text("https://femcore.gay/pup/post?code=...")
                    .desired_width(w - 40.0),
            );
            go = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let label = if why == Why::Offline {
                    "Try again"
                } else {
                    "Unlock"
                };
                if ui
                    .add_enabled(!checking, egui::Button::new(label))
                    .clicked()
                {
                    go = true;
                }
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if checking {
                    ui.spinner();
                }
            });
        });
        if go && !checking {
            let ctx = ui.ctx().clone();
            try_unlock(app, &ctx);
        }
    });
}
