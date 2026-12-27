//! Checking for a newer Rust Puppy and updating to it (Java `UpdateCheck` and `Updater`): a minute after opening and
//! every 6 hours after, the newest `rust-` release on GitHub; "Update now" backs up, downloads it, checks its
//! SHA-256, puts it in place of this one and opens it.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wbp_app::update::{self, Found};

use crate::app::PupApp;

const EVERY: Duration = Duration::from_secs(6 * 3600);

/// What the background check or download reports back.
#[derive(Debug, Clone)]
pub enum News {
    /// the check: a newer release, or none (Ok(None)), or why it couldn't tell
    Checked(Result<Option<Found>, String>),
    /// the update is in place: open it
    Ready,
    Failed(String),
}

#[derive(Debug, Default)]
pub struct Updates {
    pub found: Option<Found>,
    /// the last check: when, and what went wrong if it did
    pub checked: Option<(Instant, Option<String>)>,
    pub busy: bool,
    news: Option<Arc<Mutex<Vec<News>>>>,
    told: Option<String>,
}

fn agent() -> String {
    format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION"))
}

/// This build's version (the Cargo one: 3.1.0).
pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn inbox(app: &mut PupApp) -> Arc<Mutex<Vec<News>>> {
    app.ui_state
        .updates
        .news
        .get_or_insert_with(Default::default)
        .clone()
}

/// Checks now, in the background.
pub fn check(app: &mut PupApp) {
    let repo = update::repo(app.settings.get_or("update.repo", ""));
    let out = inbox(app);
    let ctx = app.ctx();
    app.ui_state.updates.checked = Some((Instant::now(), None));
    std::thread::spawn(move || {
        let r = ureq::get(&update::releases_url(&repo))
            .timeout(Duration::from_secs(15))
            .set("User-Agent", &agent())
            .set("Accept", "application/vnd.github+json")
            .call();
        let news = match r {
            Ok(r) => match r.into_string() {
                Ok(body) => News::Checked(Ok(update::pick(&body, current()))),
                Err(e) => News::Checked(Err(e.to_string())),
            },
            Err(ureq::Error::Status(c, _)) => News::Checked(Err(format!("GitHub answered {c}"))),
            Err(e) => News::Checked(Err(format!("couldn't reach GitHub ({e})"))),
        };
        if let Ok(mut v) = out.lock() {
            v.push(news);
        }
        ctx.request_repaint();
    });
}

/// The minute's chores: a check when it's due, and what came back.
pub fn tick(app: &mut PupApp) {
    let news: Vec<News> = app
        .ui_state
        .updates
        .news
        .as_ref()
        .and_then(|n| n.lock().ok().map(|mut v| std::mem::take(&mut *v)))
        .unwrap_or_default();
    for n in news {
        match n {
            News::Checked(Ok(f)) => {
                if let Some(f) = &f {
                    if app.ui_state.updates.told.as_deref() != Some(f.version.as_str()) {
                        app.ui_state.updates.told = Some(f.version.clone());
                        app.note(format!(
                            "*perks up* {} {} is out (you have {}): Settings > This app > Update now.",
                            wbp_core::app_name::get(),
                            f.version,
                            current()
                        ));
                    }
                }
                app.ui_state.updates.found = f;
            }
            News::Checked(Err(e)) => {
                if let Some((_, why)) = app.ui_state.updates.checked.as_mut() {
                    *why = Some(e);
                }
            }
            News::Ready => restart(app),
            News::Failed(e) => {
                app.ui_state.updates.busy = false;
                app.note(format!(
                    "*whimper* couldn't update: {e}. You still have {}.",
                    current()
                ));
            }
        }
    }
    if app.replaying() || app.settings.get_or("update.check", "true") == "false" {
        return;
    }
    let due = match app.ui_state.updates.checked {
        None => app.started().elapsed() >= Duration::from_secs(60),
        Some((at, _)) => at.elapsed() >= EVERY,
    };
    if due {
        check(app);
    }
}

/// "Update now": backs up, downloads, checks and puts the new pup in place (Windows; elsewhere, the release page).
pub fn update_now(app: &mut PupApp) {
    let Some(f) = app.ui_state.updates.found.clone() else {
        return;
    };
    if !cfg!(windows) {
        app.ctx().open_url(eframe::egui::OpenUrl::new_tab(&f.page));
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        app.note("*tilts head* couldn't tell where the pup is, so I can't update it.".into());
        return;
    };
    app.ui_state.updates.busy = true;
    app.save_settings();
    let dir = crate::live::data_dir(&app.settings);
    let out = inbox(app);
    let ctx = app.ctx();
    app.note(format!(
        "*fetches* downloading {} {}...",
        wbp_core::app_name::get(),
        f.version
    ));
    std::thread::spawn(move || {
        let _ = wbp_app::backup::backup_now(&dir, "before-update");
        let got = ureq::get(&f.url)
            .timeout(Duration::from_secs(300))
            .set("User-Agent", &agent())
            .call();
        let news = match got {
            Err(e) => News::Failed(format!("the download didn't work ({e})")),
            Ok(r) => {
                let mut data = Vec::new();
                match std::io::Read::read_to_end(
                    &mut std::io::Read::take(r.into_reader(), 200 * 1024 * 1024),
                    &mut data,
                ) {
                    Err(e) => News::Failed(format!("the download broke off ({e})")),
                    Ok(_) if data.len() < 1024 * 1024 => {
                        News::Failed("the download was too small to be the pup".into())
                    }
                    Ok(_) => match &f.sha256 {
                        Some(want) if update::sha256_hex(&data) != *want => {
                            News::Failed("the download didn't match its SHA-256".into())
                        }
                        _ => match update::swap_in(&exe, &data) {
                            Ok(()) => News::Ready,
                            Err(e) => News::Failed(e),
                        },
                    },
                }
            }
        };
        if let Ok(mut v) = out.lock() {
            v.push(news);
        }
        ctx.request_repaint();
    });
}

/// Opens the new pup and closes this one.
fn restart(app: &mut PupApp) {
    app.note("*wags* updated! Opening the new pup...".into());
    app.save_settings();
    if let Ok(exe) = std::env::current_exe() {
        let args: Vec<String> = std::env::args()
            .skip(1)
            .filter(|a| a != "--startup")
            .collect();
        if std::process::Command::new(exe).args(args).spawn().is_ok() {
            let ctx = app.ctx();
            app.quit(&ctx);
            return;
        }
    }
    app.ui_state.updates.busy = false;
    app.note("*tilts head* the new pup is in place: close this one and open it again.".into());
}

/// For the Connection check.
pub fn doctor_line(app: &PupApp) -> wbp_app::doctor::Line {
    use wbp_app::doctor::{Line, Mark};
    let u = &app.ui_state.updates;
    let name = wbp_core::app_name::get();
    match (&u.found, &u.checked) {
        (Some(f), _) => Line::new(
            Mark::Warn,
            format!("{name} {} is out (you have {})", f.version, current()),
            "Press Update now in Settings > This app.",
        ),
        (None, Some((_, None))) => Line::new(Mark::Ok, format!("Up to date ({})", current()), ""),
        _ => Line::new(
            Mark::Info,
            "Couldn't check for updates yet",
            format!("You have {}.", current()),
        ),
    }
}
