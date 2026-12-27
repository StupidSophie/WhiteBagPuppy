//! The engine on a thread of its own, fed by live capture (or a recording), telling the window what it sees.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui;
use wbp_app::{Engine, Event, PostConfig, Settings, UpeConfig};
use wbp_core::bags::BagKind;

/// What the engine thread tells the window. (Events are most of what goes by, so they aren't boxed.)
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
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

/// What the window asks the engine to do.
#[derive(Debug, Clone)]
pub enum Cmd {
    /// "Use the character I'm on now"
    UpePick,
    /// "Post my contest total"
    UpePostTotal,
    /// Biscuit's count for the contest run (its total, and the character it scored)
    UpeBiscuitTotal(i32, i32),
    /// The settings changed: new posting links and UPE contest settings (none: off).
    Settings(Box<(Option<PostConfig>, Option<UpeConfig>)>),
    /// New enchant alerts.
    Alerts(wbp_app::Alerts),
    /// Whether this pup keeps the counting logs (it does the posting).
    KeepLogs(bool),
    /// The pup's first account ("accounts.legacyOwner"), whose vault is vault.txt.
    LegacyOwner(String),
}

/// The enchant alerts from the shared settings ("enchant.alerts", "enchant.discord"), and the realm events.
pub fn alerts(s: &Settings, events: &wbp_core::realm_events::EventList) -> wbp_app::Alerts {
    wbp_app::Alerts {
        rules: wbp_core::enchant_alerts::parse(s.get_or("enchant.alerts", "")),
        discord: s.flag("enchant.discord", true),
        events: events.clone(),
    }
}

/// The UPE contest, from the shared settings: when it's on and this pup does the posting (so the Java pup and this
/// one don't both count the same bags into `upe-contest.txt`). Its settings come back as `Event::UpeSettings`.
pub fn upe_config(s: &Settings) -> Option<UpeConfig> {
    if !s.flag("contest.on", false) || !s.flag("rust.posting", false) {
        return None;
    }
    let dir = data_dir(s);
    Some(UpeConfig {
        props: s.map.clone(),
        props_file: None,
        run_file: dir.join("upe-contest.txt"),
        pick: false,
    })
}

/// The contest's settings the engine changed, into the shared settings (its own keys only: a "contest." key or
/// nothing).
pub fn merge_upe(s: &mut Settings, changed: &std::collections::BTreeMap<String, Option<String>>) {
    for (k, v) in changed.iter().filter(|(k, _)| k.starts_with("contest.")) {
        match v {
            Some(v) => s.set(k, v.clone()),
            None => s.remove(k),
        }
    }
}

/// The folder the Java pup keeps its files in: the one the settings are in.
/// This pup keeps the counting logs when it does the posting, as with the UPE: running both pups never counts a
/// bag, a run or an hour twice.
pub fn keeps_logs(s: &Settings) -> bool {
    s.flag("rust.posting", false)
}

pub fn data_dir(s: &Settings) -> PathBuf {
    match s.path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    }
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
    let links = link_boxes(s);
    if !links.values().any(|u| wbp_post::message::is_valid_url(u)) {
        return None;
    }
    let kinds = BagKind::ALL
        .into_iter()
        .filter(|k| s.flag(&bag_key(*k), k.default_on()))
        .collect();
    Some(PostConfig {
        url: None,
        deaths_url: None,
        links,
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
        outbox: data_dir(s).join("outbox"),
        online: s.flag("online.on", true),
    })
}

/// The saved link boxes (bags, deaths, badges, UPE) and biscuit.preferWebhooks, tidied as the Java pup tidies them
/// when it opens (Biscuit's new address, https:// where it was left off).
pub fn link_boxes(s: &Settings) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    for k in ["webhook.url", "deaths.url", "badges.url", "contest.webhook"] {
        let v = s.get_or(k, "").trim();
        if !v.is_empty() {
            out.insert(k.to_string(), wbp_post::links::moved_biscuit(v));
        }
    }
    let prefer = s.get_or("biscuit.preferWebhooks", "").trim();
    if !prefer.is_empty() {
        out.insert("biscuit.preferWebhooks".to_string(), prefer.to_string());
    }
    out
}

/// Starts the engine thread. Stops when `stop` is set (or the window's gone).
pub fn start(
    source: Source,
    settings: &Settings,
    files: Arc<OnceLock<wbp_items::GameFiles>>,
    ctx: egui::Context,
    stop: Arc<AtomicBool>,
) -> (Receiver<Msg>, Sender<Cmd>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
    let posting = post_config(settings);
    let upe = upe_config(settings);
    let data_dir = data_dir(settings);
    let events = wbp_core::realm_events::EventList::load(&data_dir.join("events.properties"));
    let _ = cmd_tx.send(Cmd::Alerts(alerts(settings, &events))); // the first thing the engine reads
    let _ = cmd_tx.send(Cmd::KeepLogs(keeps_logs(settings)));
    let _ = cmd_tx.send(Cmd::LegacyOwner(
        settings.get_or("accounts.legacyOwner", "").to_string(),
    ));
    std::thread::Builder::new()
        .name("engine".into())
        .spawn(move || {
            run(
                source,
                (posting, upe, data_dir),
                files,
                ctx,
                tx,
                cmd_rx,
                stop,
            )
        })
        .expect("the engine thread");
    (rx, cmd_tx)
}

fn command(engine: &mut Engine, c: Cmd) {
    match c {
        Cmd::UpePick => {
            engine.upe_pick_now();
        }
        Cmd::UpePostTotal => engine.upe_post_total(),
        Cmd::UpeBiscuitTotal(t, c) => engine.upe_biscuit_total(t, c),
        Cmd::Settings(c) => {
            let (posting, upe) = *c;
            engine.reconfigure(posting, upe);
        }
        Cmd::Alerts(a) => engine.set_alerts(a),
        Cmd::KeepLogs(on) => engine.keep_logs(on),
        Cmd::LegacyOwner(k) => engine.legacy_owner(&k),
    }
}

fn run(
    source: Source,
    (posting, upe, data_dir): (Option<PostConfig>, Option<UpeConfig>, PathBuf),
    files: Arc<OnceLock<wbp_items::GameFiles>>,
    ctx: egui::Context,
    tx: Sender<Msg>,
    cmds: Receiver<Cmd>,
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
    // WBP_GAME: the game's resources.assets, or a folder of its XML (for screenshots where it isn't installed)
    let game = std::env::var_os("WBP_GAME")
        .map(PathBuf::from)
        .or_else(wbp_items::find_game);
    match game {
        _ if read_already => {}
        Some(path) => engine.load_game_files(path, replay),
        None => say(Msg::Event(Event::Note(
            "(game files not found, so items show as numbers)".into(),
        ))),
    }
    if let Some(p) = posting {
        engine.set_posting(p);
    }
    // the Java pup's files (fights, characters, the graveyard), beside the settings
    engine.set_data_dir(data_dir);
    engine.ask_game_server(!replay);
    if let Some(u) = upe {
        engine.set_upe(u);
    }
    // what came before the start (the enchant alerts)
    while let Ok(c) = cmds.try_recv() {
        command(&mut engine, c);
    }
    match source {
        Source::Replay(path) => {
            replay_file(&mut engine, &path, &say);
            // the recording's read: still take the window's asks until it stops watching
            while !stop.load(Ordering::Relaxed) {
                match cmds.recv_timeout(Duration::from_millis(300)) {
                    Ok(c) => command(&mut engine, c),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            engine.finish();
        }
        Source::Live => live(&mut engine, &say, &cmds, &stop),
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
    engine.poll(i64::MAX);
    say(Msg::Replayed(engine.packets()));
}

fn live(engine: &mut Engine, say: &impl Fn(Msg), cmds: &Receiver<Cmd>, stop: &Arc<AtomicBool>) {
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
        while let Ok(c) = cmds.try_recv() {
            command(engine, c);
        }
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
    fn the_upe_runs_only_when_this_pup_posts_and_keeps_its_own_keys() {
        let mut s = Settings::default();
        s.set("contest.on", "true");
        assert!(upe_config(&s).is_none(), "the Java pup may be counting it");
        s.set("rust.posting", "true");
        assert!(upe_config(&s).unwrap().props_file.is_none());
        let mut changed = std::collections::BTreeMap::new();
        changed.insert("contest.total".to_string(), Some("60".to_string()));
        changed.insert("contest.diedTo".to_string(), None);
        changed.insert("theme.dark".to_string(), Some("true".to_string()));
        s.set("contest.diedTo", "Oryx");
        merge_upe(&mut s, &changed);
        assert_eq!(s.get("contest.total"), Some("60"));
        assert_eq!(s.get("contest.diedTo"), None);
        assert_eq!(s.get("theme.dark"), None);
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
            p.links.get("webhook.url").map(String::as_str),
            Some("https://discord.com/api/webhooks/1/x")
        );
        assert!(p.kinds.contains(&BagKind::White) && p.kinds.contains(&BagKind::Red));
        assert!(!p.kinds.contains(&BagKind::Orange));
    }

    #[test]
    fn bags_go_through_a_pup_link_in_any_box() {
        // the /pup link saved only in the deaths box, at Biscuit's old address, and the bag box empty
        let mut s = Settings::default();
        s.set("rust.posting", "true");
        s.set(
            "deaths.url",
            "femcore-production.up.railway.app/pup/post?code=abc&kind=deaths",
        );
        let p = post_config(&s).expect("a /pup link is enough to post");
        let bags = wbp_post::links::post_url(&p.links, "", None);
        assert_eq!(bags, "https://femcore.gay/pup/post?code=abc");
        // and the sender says which channel: Biscuit's loot channels
        let (to, _) = wbp_post::message::post_target(&bags);
        assert!(to.ends_with("&kind=bags"), "{to}");
    }
}
