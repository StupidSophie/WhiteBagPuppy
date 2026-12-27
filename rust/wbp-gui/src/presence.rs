//! Discord status (Java `DiscordPresence`): the pipe to the Discord app runs on its own thread; the window hands it
//! what you're doing about once a second, and shows its status. Only the pup doing the posting shows it, so the Java
//! pup and this one don't both set it.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use wbp_app::presence::{self as p, Info};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;

/// The parts that can be switched off: setting ("presence.<part>"), name in Settings.
pub const PARTS: [(&str, &str); 6] = [
    ("name", "Name"),
    ("class", "Class"),
    ("fame", "Fame"),
    ("place", "Dungeon"),
    ("time", "Time there"),
    ("party", "Party"),
];

/// What the window and the pipe's thread share.
#[derive(Debug, Default)]
pub struct Shared {
    info: Info,
    on: bool,
    app_id: String,
    hidden: Vec<String>,
    title: String,
    /// "pup" or a link to your own picture
    picture: String,
    /// what the thread last said ("Showing on Discord"...)
    pub status: String,
    /// a change in Settings: go round again now
    poke: bool,
    started: bool,
    updated: Option<Instant>,
}

pub type Handle = Arc<Mutex<Shared>>;

/// What the account that's playing is doing (Java's `DiscordPresence.start` supplier).
fn info(app: &PupApp) -> Info {
    let a = app.state.playing;
    let Some((_, t)) = app.state.me.get(&a) else {
        return Info::default();
    };
    let name = wbp_core::dps::clean_name(&t.name());
    let in_game = app.state.heard.is_some_and(|h| h.elapsed().as_secs() < 30) && !name.is_empty();
    let w = app.state.accounts.get(a);
    let since = w.and_then(|w| w.entered).map_or(0, |e| {
        chrono::Utc::now().timestamp_millis() - e.elapsed().as_millis() as i64
    });
    let players = app.state.players.get(&a);
    Info {
        name,
        cls: if t.object_type > 0 {
            crate::me::object_name(&app.files, t.object_type, "")
        } else {
            String::new()
        },
        map: w
            .map(|w| wbp_core::runlog::label(&w.map))
            .unwrap_or_default(),
        fame: t
            .int(wbp_core::characters::stat::CURR_FAME)
            .map_or(-1, |f| f as i64),
        party_size: players.map_or(0, |p| p.party as i32),
        party_max: players.map_or(0, |p| p.party_max),
        party_name: players.map(|p| p.party_name.clone()).unwrap_or_default(),
        since,
        in_game,
    }
}

/// About once a second: hands the thread what to show (it starts the thread the first time), and notes a new status in
/// the diary.
pub fn tick(app: &mut PupApp) {
    if app.replay.is_some() {
        return;
    }
    let handle = app.ui_state.presence.clone();
    let Ok(mut s) = handle.lock() else { return };
    if s.updated
        .is_some_and(|u| u.elapsed() < Duration::from_secs(1))
    {
        return;
    }
    s.updated = Some(Instant::now());
    s.info = info(app);
    s.on = app.settings.flag("presence.on", false) && crate::live::keeps_logs(&app.settings);
    s.app_id = p::app_id(app.settings.get_or("presence.appId", ""));
    s.hidden = PARTS
        .iter()
        .filter(|(k, _)| app.settings.get_or(&format!("presence.{k}"), "true") == "false")
        .map(|(k, _)| k.to_string())
        .collect();
    s.title = title(&app.settings);
    s.picture = picture(&app.settings);
    if !s.started {
        s.started = true;
        s.status = "Off".into();
        let h = handle.clone();
        let _ = std::thread::Builder::new()
            .name("discord-status".into())
            .spawn(move || run(h));
    }
    let status = s.status.clone();
    drop(s);
    if app.ui_state.presence_said.as_deref() != Some(status.as_str()) {
        if app.ui_state.presence_said.is_some() {
            app.note(format!("*ears up* Discord status: {status}"));
        }
        app.ui_state.presence_said = Some(status);
    }
}

/// The picture's hover text ("presence.imageText", else "Rust Puppy V1").
pub fn title(s: &wbp_app::Settings) -> String {
    let t = s.get_or("presence.imageText", "").trim().to_string();
    if t.is_empty() {
        format!(
            "{} {}",
            wbp_core::app_name::get(),
            wbp_core::version::shown()
        )
    } else {
        t
    }
}

/// The picture to show now: the pup, one of yours, or yours in turn.
pub fn picture(s: &wbp_app::Settings) -> String {
    let list = p::pictures(s.get_or("presence.pictures", ""));
    let rotate = s
        .get("presence.rotate")
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(0);
    p::picture_now(
        s.get_or("presence.picture", p::PUP_PICTURE),
        &list,
        rotate,
        chrono::Utc::now().timestamp(),
    )
}

/// A change in Settings shows straight away.
pub fn poke(app: &PupApp) {
    if let Ok(mut s) = app.ui_state.presence.lock() {
        s.poke = true;
        s.updated = None;
    }
}

fn set_status(h: &Handle, s: &str) {
    if let Ok(mut x) = h.lock() {
        x.status = s.to_string();
    }
}

/// Waits, waking early when poked.
fn sleep(h: &Handle, ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(250));
        if let Ok(mut x) = h.lock() {
            if std::mem::take(&mut x.poke) {
                return;
            }
        }
    }
}

/// The pipe to Discord.
struct Pipe {
    f: std::fs::File,
    app_id: String,
}

impl Pipe {
    fn send(&mut self, op: u32, json: &str) -> std::io::Result<()> {
        self.f.write_all(&p::frame(op, json))
    }

    /// One answer: its op and body (one pipe handle can't read and write at once, so each message waits for it).
    fn read(&mut self) -> std::io::Result<(u32, String)> {
        let mut h = [0u8; 8];
        self.f.read_exact(&mut h)?;
        let (op, len) = p::head(h).ok_or_else(|| std::io::Error::other("bad frame"))?;
        let mut body = vec![0u8; len];
        self.f.read_exact(&mut body)?;
        Ok((op, String::from_utf8_lossy(&body).into_owned()))
    }

    fn connect(app_id: &str) -> Option<Pipe> {
        for i in 0..10 {
            let name = format!(r"\\.\pipe\discord-ipc-{i}");
            let Ok(f) = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&name)
            else {
                continue;
            };
            let mut pipe = Pipe {
                f,
                app_id: app_id.to_string(),
            };
            if pipe.send(0, &p::handshake(app_id)).is_err() {
                continue;
            }
            match pipe.read() {
                Ok((1, reply)) if reply.contains("READY") => return Some(pipe),
                _ => continue,
            }
        }
        None
    }

    /// Takes the status down.
    fn clear(&mut self) {
        let msg = p::set_activity(
            std::process::id(),
            None,
            chrono::Utc::now().timestamp_millis(),
        );
        if self.send(1, &msg).is_ok() {
            let _ = self.read();
        }
    }
}

fn run(h: Handle) {
    let mut pipe: Option<Pipe> = None;
    let mut last_sent = String::new();
    let mut last_at: Option<Instant> = None;
    loop {
        if !cfg!(windows) {
            set_status(&h, "Only works on Windows");
            sleep(&h, 60_000);
            continue;
        }
        let (on, app_id, info, hidden, title, picture) = match h.lock() {
            Ok(s) => (
                s.on,
                s.app_id.clone(),
                s.info.clone(),
                s.hidden.clone(),
                s.title.clone(),
                s.picture.clone(),
            ),
            Err(_) => return,
        };
        if !on {
            if let Some(mut x) = pipe.take() {
                x.clear();
            }
            last_sent.clear();
            set_status(&h, "Off");
            sleep(&h, 5_000);
            continue;
        }
        if pipe.as_ref().is_none_or(|x| x.app_id != app_id) {
            pipe = Pipe::connect(&app_id);
            last_sent.clear();
            if pipe.is_none() {
                set_status(&h, "Discord isn't open (trying again shortly)");
                sleep(&h, 20_000);
                continue;
            }
        }
        let x = pipe.as_mut().unwrap();
        let show = |part: &str| !hidden.iter().any(|k| k == part);
        let Some(activity) = p::activity(&info, &show, &picture, &title) else {
            // the game's closed: take the status down (once)
            if !last_sent.is_empty() {
                x.clear();
                last_sent.clear();
                last_at = Some(Instant::now());
            }
            set_status(&h, "Connected, waiting for the game");
            sleep(&h, 5_000);
            continue;
        };
        let json = activity.to_string();
        // Discord allows about 5 updates every 20 seconds: send only changes, at most every 5 seconds
        if json != last_sent && last_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
            let msg = p::set_activity(
                std::process::id(),
                Some(&activity),
                chrono::Utc::now().timestamp_millis(),
            );
            let answer = x.send(1, &msg).and_then(|_| x.read());
            match answer {
                Ok((2, _)) | Err(_) => {
                    pipe = None;
                    set_status(&h, "Lost Discord, trying again shortly");
                    sleep(&h, 15_000);
                    continue;
                }
                Ok((_, reply)) => {
                    last_sent = json;
                    last_at = Some(Instant::now());
                    if let Some(why) = p::error_in(&reply) {
                        set_status(&h, &format!("Discord said no: {why}"));
                        sleep(&h, 30_000);
                        continue;
                    }
                }
            }
        }
        set_status(&h, "Showing on Discord");
        sleep(&h, 5_000);
    }
}

/// Settings > Discord status (Java `buildDiscordStatus`).
pub fn card(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "chat", "Discord status");
        widgets::hint(ui, &pal, &format!("Shows \"Playing {}\" on your Discord profile with what you're doing. Needs the Discord app open on this PC.", wbp_core::app_name::get()));
        ui.add_space(6.0);
        let mut on = app.settings.flag("presence.on", false);
        if widgets::switch(ui, &pal, &mut on, "Show my status on Discord") {
            app.settings.set("presence.on", on.to_string());
            app.save_settings();
            poke(app);
            app.note(if on {
                "*wags* showing what you're up to on Discord.".into()
            } else {
                "*nods* not showing anything on Discord any more.".into()
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (k, name) in PARTS {
                let key = format!("presence.{k}");
                let mut shown = app.settings.get_or(&key, "true") != "false";
                if widgets::switch(ui, &pal, &mut shown, name) {
                    app.settings.set(&key, shown.to_string());
                    app.save_settings();
                    poke(app);
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let id = app
                .ui_state
                .presence_id
                .get_or_insert_with(|| app.settings.get_or("presence.appId", "").to_string());
            ui.add(
                egui::TextEdit::singleline(id)
                    .hint_text("Discord application ID (optional)")
                    .desired_width(240.0)
                    .margin(egui::Margin::symmetric(10, 7)),
            );
            if widgets::chips(ui, &pal, &["Save"], 1).is_some() {
                let digits: String = id.chars().filter(|c| c.is_ascii_digit()).collect();
                *id = digits.clone();
                app.settings.set("presence.appId", digits);
                app.save_settings();
                poke(app);
            }
        });
        ui.add_space(8.0);
        crate::presence_pics::picker(app, ui);
        let status = app
            .ui_state
            .presence
            .lock()
            .map(|s| s.status.clone())
            .unwrap_or_default();
        let status = if !crate::live::keeps_logs(&app.settings) {
            "The Java pup shows it (turn on \"Post from this pup\" to have this one do it)"
                .to_string()
        } else if status.is_empty() {
            "Off".into()
        } else {
            status
        };
        ui.label(
            RichText::new(format!("Status: {status}"))
                .font(draw::text(12.5))
                .color(pal.muted),
        );
    });
}
