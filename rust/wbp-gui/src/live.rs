//! The engine on a thread of its own, fed by live capture (or a recording), telling the window what it sees.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui;
use wbp_app::{Engine, Event, PostConfig, Settings};
use wbp_core::bags::BagKind;

/// What the engine thread tells the window.
#[derive(Debug, Clone)]
pub enum Msg {
    Event(Event),
    /// Watching this many network interfaces for the game.
    Watching(usize),
    /// The game's traffic is on this interface.
    Traffic(String),
    /// Not watching, and why.
    Asleep(String),
    /// A recording has been read to its end: this many game packets.
    Replayed(u64),
}

/// Where the game traffic comes from.
#[derive(Debug, Clone)]
pub enum Source {
    Live,
    Replay(PathBuf),
}

/// The setting for whether a bag colour is posted (the Java's `BagType.settingKey`: "notify.boosted_white").
pub fn bag_key(k: BagKind) -> String {
    let mut s = String::from("notify.");
    for (i, c) in format!("{k:?}").chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            s.push('_');
        }
        s.push(c.to_ascii_lowercase());
    }
    s
}

/// Posting, from the settings. The Rust pup only posts once "rust.posting" is on, so it doesn't post the same bags
/// as the Java pup while both are around.
pub fn post_config(s: &Settings) -> Option<PostConfig> {
    if !s.flag("rust.posting", false) {
        return None;
    }
    let url = s
        .get("webhook.url")
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(wbp_post::message::with_scheme)?;
    let kinds = BagKind::ALL
        .into_iter()
        .filter(|k| s.flag(&bag_key(*k), k.default_on()))
        .collect();
    Some(PostConfig {
        url: Some(url),
        deaths_url: s
            .get("deaths.url")
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(wbp_post::message::with_scheme),
        deaths: s.flag("deaths.on", true),
        screenshot: s.flag("screenshot", false),
        mention: s
            .get("ping.userId")
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(String::from),
        save: None,
        kinds,
        min_rarity: s
            .get("discord.minRarity")
            .and_then(|v| v.trim().parse().ok())
            .filter(|v| *v <= wbp_app::SHINY_ONLY)
            .unwrap_or(0),
        user_agent: format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION")),
        outbox: PathBuf::from("outbox"),
    })
}

/// Starts the engine thread. Stops when `stop` is set (or the window's gone).
pub fn start(
    source: Source,
    settings: &Settings,
    files: Arc<OnceLock<wbp_items::GameFiles>>,
    ctx: egui::Context,
    stop: Arc<AtomicBool>,
) -> Receiver<Msg> {
    let (tx, rx) = std::sync::mpsc::channel();
    let posting = post_config(settings);
    std::thread::Builder::new()
        .name("engine".into())
        .spawn(move || run(source, posting, files, ctx, tx, stop))
        .expect("the engine thread");
    rx
}

fn run(
    source: Source,
    posting: Option<PostConfig>,
    files: Arc<OnceLock<wbp_items::GameFiles>>,
    ctx: egui::Context,
    tx: Sender<Msg>,
    stop: Arc<AtomicBool>,
) {
    let say = {
        let (tx, ctx) = (tx.clone(), ctx.clone());
        move |m: Msg| {
            let _ = tx.send(m);
            ctx.request_repaint();
        }
    };
    let sink = {
        let say = say.clone();
        Arc::new(move |e: Event| say(Msg::Event(e)))
    };
    let read_already = files.get().is_some();
    let mut engine = Engine::with_game_files(sink, files);
    let replay = matches!(source, Source::Replay(_));
    match wbp_items::find_game() {
        _ if read_already => {}
        Some(path) => engine.load_game_files(path, replay),
        None => say(Msg::Event(Event::Note(
            "(game files not found, so items show as numbers)".into(),
        ))),
    }
    if let Some(p) = posting {
        engine.set_posting(p);
    }
    match source {
        Source::Replay(path) => replay_file(&mut engine, &path, &say),
        Source::Live => live(&mut engine, &say, &stop),
    }
}

fn replay_file(engine: &mut Engine, path: &std::path::Path, say: &impl Fn(Msg)) {
    let rec = std::fs::File::open(path)
        .map_err(|e| e.to_string())
        .and_then(|f| {
            wbp_net::pcapfile::Reader::new(std::io::BufReader::new(f)).map_err(|e| e.to_string())
        });
    let mut rec = match rec {
        Ok(r) => r,
        Err(e) => {
            return say(Msg::Asleep(format!(
                "couldn't read {}: {e}",
                path.display()
            )))
        }
    };
    say(Msg::Watching(1));
    say(Msg::Traffic(format!("the recording {}", path.display())));
    let link = rec.link_type;
    while let Ok(Some(r)) = rec.next_record() {
        engine.frame(link, &r.data, r.ts_us);
    }
    engine.finish();
    say(Msg::Replayed(engine.packets()));
}

fn live(engine: &mut Engine, say: &impl Fn(Msg), stop: &Arc<AtomicBool>) {
    let pcap = match wbp_net::live::Pcap::load() {
        Ok(p) => Arc::new(p),
        Err(e) => return say(Msg::Asleep(e)),
    };
    let devices = match pcap.devices() {
        Ok(d) if !d.is_empty() => d,
        Ok(_) => {
            return say(Msg::Asleep(
                "no network interfaces (on Windows, run as administrator; elsewhere, as root)"
                    .into(),
            ))
        }
        Err(e) => return say(Msg::Asleep(e)),
    };
    let (rx, failed, _threads) = match pcap.start(&devices, stop.clone()) {
        Ok(s) => s,
        Err(e) => return say(Msg::Asleep(e)),
    };
    for (name, why) in &failed {
        say(Msg::Event(Event::Note(format!(
            "(not watching {name}: {why})"
        ))));
    }
    say(Msg::Watching(devices.len() - failed.len()));
    let mut chosen: Option<usize> = None;
    // the game's clock: the last frame's time, moved on by the real time since (so bags still come out between
    // packets)
    let mut last: Option<(i64, Instant)> = None;
    while !stop.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(c) => {
                if wbp_net::wire::segment(c.link_type, &c.data).is_err() {
                    continue;
                }
                match chosen {
                    None => {
                        chosen = Some(c.device);
                        let d = &devices[c.device];
                        say(Msg::Traffic(if d.description.trim().is_empty() {
                            d.name.clone()
                        } else {
                            d.description.clone()
                        }));
                    }
                    Some(d) if d != c.device => continue,
                    _ => {}
                }
                last = Some(((c.ts_us / 1000) as i64, Instant::now()));
                engine.frame(c.link_type, &c.data, c.ts_us);
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some((ms, at)) = last {
                    engine.poll(ms + at.elapsed().as_millis() as i64);
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    engine.finish();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bag_keys_are_the_javas() {
        assert_eq!(bag_key(BagKind::White), "notify.white");
        assert_eq!(bag_key(BagKind::BoostedWhite), "notify.boosted_white");
    }

    #[test]
    fn posting_waits_for_its_own_switch() {
        let mut s = Settings::default();
        s.set("webhook.url", "discord.com/api/webhooks/1/x");
        assert!(post_config(&s).is_none());
        s.set("rust.posting", "true");
        s.set("notify.red", "true");
        let p = post_config(&s).unwrap();
        assert_eq!(
            p.url.as_deref(),
            Some("https://discord.com/api/webhooks/1/x")
        );
        assert!(p.kinds.contains(&BagKind::White) && p.kinds.contains(&BagKind::Red));
        assert!(!p.kinds.contains(&BagKind::Orange));
    }
}
