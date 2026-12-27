//! Settings > Recaps (Java's Home > Recaps): daily and weekly recaps posted through the Biscuit link, which bags go
//! in them, "post now", and the friends leaderboard. The minute's chores post the recaps that are due and send the
//! leaderboard's totals now and then, only in the pup that does the posting (so running both doesn't post twice).

use eframe::egui::{self, RichText};
use std::sync::Arc;
use wbp_app::recap::{self, Period, COLOURS};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;

const MODES: [&str; 4] = ["off", "daily", "weekly", "both"];
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn hour_name(h: i64) -> String {
    format!(
        "{} {}",
        if h % 12 == 0 { 12 } else { h % 12 },
        if h < 12 { "am" } else { "pm" }
    )
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let s = app.settings.map.clone();
    let mut changed: Vec<(String, Option<String>)> = Vec::new();
    let mut post_now: Option<Period> = None;
    let mut send_board = false;
    let pics = &mut app.pics;
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, pics, "chat", "Recaps");
        widgets::hint(ui, &pal, "A daily or weekly summary for each account (your name and classes, bags, runs, fame and time played), with pictures of the loot in one post. Only what happened while a pup was running counts; if it's closed when one is due, it's posted next time you open it.");
        widgets::hint(ui, &pal, "Recaps go through your Biscuit link (Settings > Discord). No link yet? Type /pup link in Discord.");
        if !crate::live::keeps_logs(&app.settings) {
            widgets::hint(ui, &pal, "This pup isn't doing the posting (the Java pup is), so the Java pup sends the recaps and the leaderboard.");
        }
        ui.add_space(8.0);
        let m = MODES
            .iter()
            .position(|x| *x == recap::mode(&s))
            .unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Post").font(draw::bold(13.0)).color(pal.ink));
            if let Some(i) =
                widgets::segments(ui, &pal, &["Off", "Daily", "Weekly", "Daily and weekly"], m)
            {
                changed.push(("recap.mode".into(), Some(MODES[i].into())));
                changed.push(("recap.last.daily".into(), None));
                changed.push(("recap.last.weekly".into(), None));
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Weekly on")
                    .font(draw::bold(13.0))
                    .color(pal.ink),
            );
            let (mut d, mut h) = (recap::day(&s) as usize - 1, recap::hour(&s));
            let (d0, h0) = (d, h);
            egui::ComboBox::from_id_salt("recap-day")
                .selected_text(DAYS[d])
                .show_ui(ui, |ui| {
                    for (k, n) in DAYS.iter().enumerate() {
                        ui.selectable_value(&mut d, k, *n);
                    }
                });
            ui.label(RichText::new("at").font(draw::bold(13.0)).color(pal.ink));
            egui::ComboBox::from_id_salt("recap-hour")
                .selected_text(hour_name(h))
                .show_ui(ui, |ui| {
                    for k in 0..24 {
                        ui.selectable_value(&mut h, k, hour_name(k));
                    }
                });
            widgets::hint(ui, &pal, "(daily: same time)");
            if (d, h) != (d0, h0) {
                changed.push(("recap.day".into(), Some((d + 1).to_string())));
                changed.push(("recap.hour".into(), Some(h.to_string())));
                changed.push(("recap.last.daily".into(), None));
                changed.push(("recap.last.weekly".into(), None));
            }
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new("Bags in recap")
                .font(draw::bold(13.0))
                .color(pal.ink),
        );
        let mut on = recap::bag_filter(&s);
        ui.horizontal_wrapped(|ui| {
            for c in COLOURS {
                let mut b = on.contains(&c);
                if ui.checkbox(&mut b, c.name()).changed() {
                    if b {
                        on.push(c);
                    } else {
                        on.retain(|x| *x != c);
                    }
                    let mut tmp = s.clone();
                    recap::set_bag_filter(&mut tmp, &on);
                    changed.push(("recap.bags".into(), tmp.get("recap.bags").cloned()));
                }
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for p in Period::ALL {
                if widgets::chips(
                    ui,
                    &pal,
                    &[&format!("Post {} recap now", p.label().to_lowercase())],
                    1,
                )
                .is_some()
                {
                    post_now = Some(p);
                }
            }
        });
        ui.add_space(10.0);
        let mut join = s
            .get("leaderboard.join")
            .is_none_or(|v| v.trim() != "false");
        if widgets::switch(ui, &pal, &mut join, "Join the friends leaderboard") {
            changed.push(("leaderboard.join".into(), Some(join.to_string())));
            send_board = join;
        }
        widgets::hint(ui, &pal, "Sends your in-game name and counts (bags, runs, kills, fame, time played) to the bot behind your Biscuit link, which keeps a leaderboard for your friends. Nothing else.");
    });
    if !changed.is_empty() {
        for (k, v) in changed {
            match v {
                Some(v) => app.settings.set(&k, v),
                None => {
                    app.settings.map.remove(&k);
                }
            }
        }
        app.save_settings();
    }
    if let Some(p) = post_now {
        if recap::link(&app.settings.map).is_empty() {
            app.note("*tilts head* recaps need your Biscuit link: type /pup link in Discord and paste it in Settings.".into());
        } else {
            send(app, vec![(p, chrono::Utc::now().timestamp())], true);
        }
    }
    if send_board {
        board(app, true);
    }
}

/// Builds and posts these recaps in the background.
fn send(app: &mut PupApp, which: Vec<(Period, i64)>, now: bool) {
    let s = app.settings.map.clone();
    let url = recap::link(&s);
    let dir = crate::live::data_dir(&app.settings);
    let files = app.files.clone();
    let say = app.say_handle();
    std::thread::spawn(move || {
        let send =
            wbp_post::send::http(&format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION")));
        let s2 = say.clone();
        let log: wbp_post::send::Log = Arc::new(move |l: String| s2(l));
        let poster = wbp_post::send::Poster::new(send, log, &dir.join("outbox"));
        for (p, end) in which {
            let posts = recap::posts(p, end, &s, &dir, files.get());
            let what = format!("{} recap", p.label().to_lowercase());
            for (json, pics) in &posts {
                poster.post(&url, json, pics, &what);
            }
            let n = posts.len();
            say(match (n, now) {
                (0, true) => format!(
                    "*sniffs around* nothing to recap for the last {} yet.",
                    if p == Period::Daily { "day" } else { "week" }
                ),
                (0, false) => format!("*yawns* nothing to put in the {what} this time."),
                (1, _) => format!("*trots off to Discord* posted the {what}!"),
                _ => format!("*trots off to Discord* posted the {what}s ({n} accounts)!"),
            });
        }
    });
}

/// Sends the leaderboard's totals for the account being played, if they changed (or `force`).
fn board(app: &mut PupApp, force: bool) {
    let s = &app.settings.map;
    if s.get("leaderboard.join")
        .is_some_and(|v| v.trim() == "false")
    {
        return;
    }
    let Some(url) = wbp_app::leaderboard::stats_url(&recap::bot_link(s)) else {
        if force {
            app.note("*tilts head* the friends leaderboard will start once there's a Biscuit link: type /pup link in Discord and paste it in Settings.".into());
        }
        return;
    };
    let key = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    if key.is_empty() {
        return;
    }
    let legacy = app.settings.get_or("accounts.legacyOwner", "").to_string();
    let dir = crate::live::data_dir(&app.settings);
    let files = app.files.clone();
    let say = app.say_handle();
    let last = app.ui_state.board_sent.clone();
    let sent = Arc::new(std::sync::Mutex::new(None::<(String, i64)>));
    let out = sent.clone();
    app.ui_state.board_result = Some(sent);
    std::thread::spawn(move || {
        let l = wbp_app::badges::Logs::read(&dir);
        let g = files.get();
        let book = g.map(|g| wbp_app::collection::Book::of(&g.items));
        let names = wbp_core::history::read_names(&dir.join("names.txt"));
        let (name, titled) = match names.iter().find(|n| n.0 == key) {
            Some((_, raw, codes)) => {
                let n = wbp_core::history::clean_name(raw);
                let t = g
                    .map(|g| wbp_app::titles::titled(&n, codes, &g.items))
                    .unwrap_or_else(|| n.clone());
                (n, t)
            }
            None => return,
        };
        let x = wbp_app::leaderboard::Extra {
            name,
            titled,
            items: g.map(|g| &g.items),
            book: book.as_ref(),
            chars: wbp_core::characters::read_chars(&dir.join("character-items.txt")),
            version: wbp_core::version::VERSION.to_string(),
            now: chrono::Utc::now().timestamp(),
        };
        let mine = |a: &str| a == key || (a.is_empty() && key == legacy);
        let Some(body) = wbp_app::leaderboard::payload(&key, &mine, &l, &x) else {
            return;
        };
        let now = chrono::Utc::now().timestamp();
        if !force
            && last
                .as_ref()
                .is_some_and(|(b, at)| *b == body && now - at < 3600)
        {
            return;
        }
        let r = ureq::post(&url)
            .timeout(std::time::Duration::from_secs(15))
            .set("Content-Type", "application/json; charset=utf-8")
            .set(
                "User-Agent",
                &format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION")),
            )
            .send_string(&body);
        let problem = match r {
            Ok(_) => None,
            Err(ureq::Error::Status(404, _)) => Some(
                "the bot doesn't have the leaderboard yet (update the Femcore bot)".to_string(),
            ),
            Err(ureq::Error::Status(401, _)) => {
                Some("the bot didn't accept the recap key".to_string())
            }
            Err(ureq::Error::Status(c, _)) => Some(format!("the bot answered HTTP {c}")),
            Err(e) => Some(format!("couldn't reach the bot ({e})")),
        };
        match problem {
            None => {
                if let Ok(mut o) = out.lock() {
                    *o = Some((body, now));
                }
                if force {
                    say("*wags* sent your totals to the friends leaderboard!".into());
                }
            }
            Some(p) => say(format!("*tilts head* friends leaderboard: {p}.")),
        }
    });
}

/// The minute's chores: recaps that are due, and the leaderboard every 10 minutes.
pub fn tick(app: &mut PupApp) {
    if let Some(r) = app
        .ui_state
        .board_result
        .as_ref()
        .and_then(|r| r.lock().ok().and_then(|mut v| v.take()))
    {
        app.ui_state.board_sent = Some(r);
    }
    if !crate::live::keeps_logs(&app.settings) {
        return;
    }
    let mut s = app.settings.map.clone();
    let due = recap::due(&mut s, chrono::Local::now());
    if s != app.settings.map {
        app.settings.map = s;
        app.save_settings();
    }
    if !due.is_empty() {
        send(app, due, false);
    }
    app.ui_state.board_ticks += 1;
    if app.ui_state.board_ticks % 10 == 1 {
        board(app, false);
    }
}
