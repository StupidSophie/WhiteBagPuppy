//! Settings > Something not working? (Java `Doctor`): the Connection check and Copy debug info.

use eframe::egui::{self, RichText};
use std::sync::{Arc, Mutex};
use wbp_app::doctor::{self, Line, Mark};

use crate::app::PupApp;
use crate::draw;
use crate::state::Watch;
use crate::theme::rgb;
use crate::widgets;

/// The check running in the background, and its answer.
pub type Check = Arc<Mutex<Option<Vec<Line>>>>;

/// The check running, and its answer once back (with when).
pub type Doctor = (Check, Option<(Vec<Line>, std::time::Instant)>);

fn biscuit_link(app: &PupApp) -> Option<String> {
    let h: std::collections::HashMap<String, String> = app
        .settings
        .map
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    wbp_post::links::biscuit_link_in(&h)
}

fn webhook(app: &PupApp) -> Option<String> {
    let u = app.settings.get_or("webhook.url", "").trim().to_string();
    wbp_post::message::is_discord_webhook(&u).then_some(u)
}

/// The checks that need nothing from the internet.
fn local_lines(app: &PupApp) -> Vec<Line> {
    let mut out = Vec::new();
    // the friends leaderboard
    let joined = app.settings.get_or("leaderboard.join", "true") != "false";
    if !joined {
        out.push(Line::new(
            Mark::Info,
            "You're not on the friends leaderboard",
            "Turn on \"Join the friends leaderboard\" in Settings > Recaps to be on femcore.gay.",
        ));
    } else if let Some((_, at)) = &app.ui_state.board_sent {
        out.push(Line::new(
            Mark::Ok,
            format!(
                "Friends leaderboard got your totals {}",
                doctor::ago(chrono::Utc::now().timestamp() - at)
            ),
            "",
        ));
    } else if biscuit_link(app).is_none() {
        out.push(Line::new(
            Mark::Warn,
            "The friends leaderboard needs a Biscuit link",
            "Type /pup link in Discord.",
        ));
    } else if !crate::live::keeps_logs(&app.settings) {
        out.push(Line::new(
            Mark::Info,
            "The Java pup sends your leaderboard totals",
            "This pup isn't doing the posting.",
        ));
    } else {
        out.push(Line::new(
            Mark::Info,
            "Nothing sent to the friends leaderboard yet",
            "It sends once you've played a bit with the pup watching.",
        ));
    }
    // posts waiting
    let waiting =
        wbp_post::send::Outbox::new(&crate::live::data_dir(&app.settings).join("outbox")).waiting();
    out.push(if waiting > 0 {
        Line::new(
            Mark::Warn,
            format!("{waiting} {} waiting to send", if waiting == 1 { "post is" } else { "posts are" }),
            "Biscuit didn't answer when they were made. They send by themselves once it does (kept for 2 days).",
        )
    } else {
        Line::new(Mark::Ok, "No posts stuck waiting", "")
    });
    // the game
    if !doctor::npcap_installed() {
        out.push(Line::new(Mark::Bad, "Npcap isn't installed", "The pup needs it to see the game. Get it from npcap.com and tick \"WinPcap API-compatible mode\", then restart your PC."));
    } else if !matches!(
        app.state.watch,
        Some(Watch::Watching { .. }) | Some(Watch::Replayed { .. })
    ) {
        out.push(Line::new(
            Mark::Warn,
            "The pup isn't watching",
            "Press Start watching on Home.",
        ));
    } else {
        match app.state.heard.map(|t| t.elapsed().as_secs() as i64) {
            Some(s) if s < 90 => out.push(Line::new(
                Mark::Ok,
                "The pup can see the game",
                format!("Last heard from it {}.", doctor::ago(s)),
            )),
            Some(s) => out.push(Line::new(
                Mark::Bad,
                format!("The pup hasn't seen the game since {}", doctor::ago(s)),
                "Log in to a character, change area once (the Nexus works), then check again.",
            )),
            None => out.push(Line::new(
                Mark::Bad,
                "The pup can't see the game yet",
                "Log in to a character, change area once (the Nexus works), then check again.",
            )),
        }
    }
    out.push(crate::updater::doctor_line(app));
    if let Some((total, free)) = memory() {
        out.push(doctor::memory_line(total, free));
    }
    out.push(doctor::folder(&crate::live::data_dir(&app.settings)));
    out
}

/// The PC's memory: total and available bytes, if the system says.
#[cfg(windows)]
pub fn memory() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a zeroed MEMORYSTATUSEX with its length set is what the call asks for
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut m) != 0 && m.ullTotalPhys > 0)
            .then_some((m.ullTotalPhys, m.ullAvailPhys))
    }
}

#[cfg(not(windows))]
pub fn memory() -> Option<(u64, u64)> {
    doctor::meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

fn get(url: &str) -> (i32, String) {
    match ureq::get(url)
        .timeout(std::time::Duration::from_secs(10))
        .set(
            "User-Agent",
            &format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION")),
        )
        .call()
    {
        Ok(r) => {
            let code = r.status() as i32;
            let mut body = String::new();
            let _ = std::io::Read::read_to_string(
                &mut std::io::Read::take(r.into_reader(), 20_000),
                &mut body,
            );
            (code, body)
        }
        Err(ureq::Error::Status(c, _)) => (c as i32, String::new()),
        Err(_) => (-1, String::new()),
    }
}

/// Starts the check (Biscuit first, in the background, then everything else).
fn run(app: &mut PupApp) {
    let link = biscuit_link(app);
    let hook = webhook(app);
    let local = local_lines(app);
    let out: Check = Arc::new(Mutex::new(None));
    let o = out.clone();
    app.ui_state.doctor = Some((out, None));
    std::thread::spawn(move || {
        let mut lines = vec![doctor::biscuit(link.as_deref(), hook.as_deref(), &get)];
        lines.extend(local);
        // can't see the game: why, from Windows' lists of programs and connections
        if let Some(l) = lines.iter_mut().find(|l| {
            l.mark == Mark::Bad
                && (l.title.starts_with("The pup hasn't seen")
                    || l.title.starts_with("The pup can't see"))
        }) {
            if cfg!(windows) {
                let why = wbp_app::netcheck::run().join(" ");
                let mut c = why.chars();
                if let Some(f) = c.next() {
                    l.detail = f.to_uppercase().chain(c).collect();
                }
            }
        }
        if let Ok(mut v) = o.lock() {
            *v = Some(lines);
        }
    });
}

fn debug_info(app: &PupApp) -> String {
    let home = wbp_post::diary::home_dir();
    let r = |s: &str| doctor::redact(s, &home);
    let mut b = String::new();
    b += &format!(
        "{} debug info ({})\n",
        wbp_core::app_name::get(),
        chrono::Local::now().format("%Y-%m-%d %H:%M")
    );
    b += &format!(
        "Version: {} {}, {:?}{}\n",
        wbp_core::app_name::get(),
        wbp_core::version::shown(),
        app.pal.look,
        if app.settings.flag("dark", false) {
            ", dark"
        } else {
            ", light"
        }
    );
    b += &format!(
        "System: {} ({})\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    b += &format!(
        "Running from: {}\n",
        r(&std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default())
    );
    b += &format!(
        "Npcap: {}\n",
        if doctor::npcap_installed() {
            "installed"
        } else {
            "NOT found"
        }
    );
    let watching = matches!(app.state.watch, Some(Watch::Watching { .. }));
    let seen = app.state.heard.map_or("never".to_string(), |t| {
        doctor::ago(t.elapsed().as_secs() as i64)
    });
    b += &format!(
        "Watching: {}, game last seen: {seen}\n",
        if watching { "yes" } else { "no" }
    );
    let link = biscuit_link(app);
    b += &format!(
        "Posts: {}, this pup posts: {}\n",
        match (&link, webhook(app)) {
            (Some(l), _) => format!("Biscuit link ({})", doctor::host(l)),
            (None, Some(_)) => "Discord webhook".into(),
            _ => "nowhere (no link)".into(),
        },
        if crate::live::keeps_logs(&app.settings) {
            "yes"
        } else {
            "no (the Java pup does)"
        }
    );
    b += &format!(
        "Posts waiting: {}\n",
        wbp_post::send::Outbox::new(&crate::live::data_dir(&app.settings).join("outbox")).waiting()
    );
    if let Some((total, free)) = memory() {
        let (used, text) = doctor::memory_use(total, free);
        b += &format!("PC memory: {used}% used ({text})\n");
    }
    if let Some((_, Some((lines, at)))) = &app.ui_state.doctor {
        b += &format!(
            "\nConnection check ({}):\n",
            doctor::ago(at.elapsed().as_secs() as i64)
        );
        for l in lines {
            b += &format!("  {}\n", r(&l.to_string()));
        }
    }
    b += "\nSettings (links and ids hidden):\n";
    for l in doctor::settings_lines(&app.settings.map, &home) {
        b += &l;
        b.push('\n');
    }
    // the diary is newest first: the last 80 lines, oldest first
    let log: Vec<&(String, String)> = app.state.diary.iter().take(80).collect();
    b += &format!("\nLog (last {} lines):\n", log.len());
    for (at, line) in log.iter().rev() {
        b += &format!("{at}  {}\n", r(line));
    }
    b
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    // the check's answer, once it's back
    if let Some((c, done)) = app.ui_state.doctor.as_mut() {
        if done.is_none() {
            if let Some(lines) = c.lock().ok().and_then(|mut v| v.take()) {
                let sum = doctor::summary(&lines);
                *done = Some((lines, std::time::Instant::now()));
                app.note(format!("*sniffs around* connection check: {sum}"));
            }
        }
    }
    let mut check = false;
    let mut copy = false;
    let pics = &mut app.pics;
    let state = app.ui_state.doctor.clone();
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, pics, "search", "Something not working?");
        widgets::hint(ui, &pal, "The Connection check asks Biscuit about your link and looks at whether the pup can see the game and save its files. Copy debug info puts a summary on your clipboard to send to Sophie, with links, codes, Discord ids and your user name hidden. Neither posts anything.");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let running = matches!(&state, Some((_, None)));
            if widgets::chips(
                ui,
                &pal,
                &[if running {
                    "Checking..."
                } else {
                    "Connection check"
                }],
                1,
            )
            .is_some()
                && !running
            {
                check = true;
            }
            if widgets::chips(ui, &pal, &["Copy debug info"], 1).is_some() {
                copy = true;
            }
        });
        if let Some((_, Some((lines, _)))) = &state {
            ui.add_space(8.0);
            for l in lines {
                let (sign, c) = match l.mark {
                    Mark::Ok => ("✔", rgb(0x3E9E68)),
                    Mark::Warn => ("!", rgb(0xC98A14)),
                    Mark::Bad => ("✖", rgb(0xD6455F)),
                    Mark::Info => ("•", rgb(0x8A7FA0)),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(sign).font(draw::bold(13.0)).color(c));
                    ui.label(
                        RichText::new(&l.title)
                            .font(draw::bold(13.0))
                            .color(pal.ink),
                    );
                });
                if !l.detail.is_empty() {
                    widgets::hint(ui, &pal, &l.detail);
                }
                ui.add_space(4.0);
            }
        }
    });
    if check {
        run(app);
    }
    if copy {
        let t = debug_info(app);
        ui.ctx().copy_text(t);
        app.note(
            "*wags* debug info copied: paste it to Sophie (links, codes and ids are hidden)."
                .into(),
        );
    }
}
