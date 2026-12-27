//! The pup's engine: captured frames in, [`Event`]s out. It keeps each game account apart, follows bags, upgrades,
//! Forge crafts and deaths, runs the UPE contest, and posts (or saves) what's set to be posted, on its own thread.
//! Time is passed in, so a recording replays exactly.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use wbp_core::bags::{BagDrop, BagKind, BagTracker, Delivery};
use wbp_core::deaths;
use wbp_core::enchant::Rarity;
use wbp_core::players::{stat, Me, Players, Thing};
use wbp_core::router::{Routed, Router};
use wbp_core::upgrades::MyUpgrades;
use wbp_items::GameFiles;
use wbp_net::{wire, NetEvent, Tracker};
use wbp_proto::packets::Packet;
use wbp_proto::stream::Event as StreamEvent;

use crate::event::{Account, Event, ItemLine};

/// Where events go. Called from the thread feeding the engine, and from the posting and game-file threads.
pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

/// What to post, and where.
#[derive(Debug, Clone, Default)]
pub struct PostConfig {
    /// the Discord webhook or Biscuit link bags go to
    pub url: Option<String>,
    /// where deaths go, if not `url`
    pub deaths_url: Option<String>,
    /// post deaths (yours and your guild's)
    pub deaths: bool,
    /// a picture of the game under bag posts (Windows; live only)
    pub screenshot: bool,
    /// your Discord id, to be pinged
    pub mention: Option<String>,
    /// also save each post (its message and pictures) to this folder
    pub save: Option<PathBuf>,
    /// the bag colours posted
    pub kinds: HashSet<BagKind>,
    /// only post a bag with an item at least this rare: 0 any, 1 uncommon ... 4 divine, 5 ([`SHINY_ONLY`]) only bags
    /// with a shiny item, from every bag colour ("discord.minRarity")
    pub min_rarity: u8,
    /// every saved link box ("webhook.url", "deaths.url", "badges.url", "contest.webhook") and
    /// "biscuit.preferWebhooks": where each kind of post goes is worked out from them as the Java's `postUrl` does
    /// (the /pup link in any box wins, with `&kind=` saying which channel)
    pub links: HashMap<String, String>,
    /// what the posts say they're from
    pub user_agent: String,
    /// where posts wait while Biscuit is restarting
    pub outbox: PathBuf,
    /// tell the guild's Biscuit who's on, for /online and the player pages ("online.on")
    pub online: bool,
}

/// Enchant alerts: the rules ("enchant.alerts") and whether a bag's post says so ("enchant.discord").
#[derive(Debug, Clone, Default)]
pub struct Alerts {
    pub rules: Vec<wbp_core::enchant_alerts::Rule>,
    pub discord: bool,
    /// the realm events watched, and which ones alert you (events.properties)
    pub events: wbp_core::realm_events::EventList,
}

/// [`PostConfig::min_rarity`]: only bags with a shiny item.
pub const SHINY_ONLY: u8 = 5;

impl PostConfig {
    /// White bags, as the pup posts by default.
    pub fn default_kinds() -> HashSet<BagKind> {
        BagKind::ALL
            .into_iter()
            .filter(|k| k.default_on())
            .collect()
    }
}

/// The UPE contest's files, and whether the character being played becomes the UPE character.
#[derive(Debug, Clone)]
pub struct UpeConfig {
    pub props: wbp_upe::Props,
    /// where its settings are kept; none: they're reported as [`Event::UpeSettings`] instead (the window keeps them
    /// in the settings it shares with the Java pup)
    pub props_file: Option<PathBuf>,
    /// the run (as the Java pup's `upe-contest.txt`)
    pub run_file: PathBuf,
    pub pick: bool,
}

/// One of the pup's accounts: its bags, its character's upgrades, and where it is.
struct Pup {
    bags: BagTracker,
    /// the map you're in and when you came in (wall ms), for runs-log.txt
    visit: Option<(String, i64)>,
    /// fame per visit and play time (fame-log.txt, play-log.txt), and the name last put in names.txt
    history: wbp_core::history::Tracker,
    named: String,
    /// the trade window (trade-log.txt)
    trade: wbp_core::tradelog::Window,
    /// the vault as last seen, and the account it was loaded for; the reward chest just used (item, wall ms)
    vault: crate::vault::Store,
    vault_key: Option<String>,
    chest: (i32, i64),
    /// a dungeon boss's Mark dropped for you here (it proves the boss died), and the last run ticked for the fame
    /// bonuses (map, start)
    mark_map: Option<String>,
    ticked: Option<(String, i64)>,
    /// the character label last put in fame-dungeons.txt (character, label)
    fame_label: (i32, String),
    /// the Shatters' Puzzle Room, read from the towers in view
    puzzle: wbp_core::puzzle::Reader,
    /// close calls and the last hits you took (Java `CloseCalls`)
    close: wbp_core::close_calls::Tracker,
    /// what's killed or nearly killed this account (worked out again after a new one), and who's been warned
    /// about on this map
    killers: Option<HashMap<String, usize>>,
    nearly: Option<HashMap<String, usize>>,
    warned: std::collections::HashSet<String>,
    /// how far behind the game the pup reads (Java `MeTracker.noteBehind`): the smallest gap between the PC's clock
    /// and the game's tick time in this area, when it was last sent to the window, and last said in the diary
    on_time_gap: i64,
    behind_sent: i64,
    behind_said: i64,
    /// the pets in view (which is yours), the one last sent to the window, and why its abilities aren't known
    pets: crate::pets::Watch,
    pet_sent: Option<Option<crate::PetSeen>>,
    me: MyUpgrades,
    name: String,
    /// your character's stats, and the other players in view (for death posts)
    you: Me,
    players: Players,
    /// a Forge request sent: Soul Fire offered, the item asked for, your slots before
    forge_ask: Option<(bool, i32, Vec<i32>)>,
    /// a craft made, waiting for its rarity: item, slot, Soul Fire, slots before, next check, checks so far
    forge_wait: Option<(i32, i32, bool, Vec<i32>, i64, u32)>,
    /// damage leaderboards
    dps: wbp_core::dps::DpsTracker,
    /// the players in view
    roster: wbp_core::roster::Roster,
    /// when the window was last sent each snapshot: fights, players, you
    sent: [i64; 3],
    /// you changed since the last snapshot
    me_changed: bool,
    /// finished runs' boards, worked out once (by when the run started)
    finished: HashMap<i64, Arc<crate::FightRun>>,
    /// proc cooldowns (Protective Matrix, Amulet of Restoration)
    procs: wbp_core::procs::ProcWatch,
    /// each class's exaltation progress (HP, MP, ATT, DEF, SPD, DEX, VIT, WIS), from the game
    exalts: HashMap<i32, [i32; 8]>,
    /// what your shots' damage was last worked out from: class, its exaltations, your weapon's item data
    kit: Option<(i32, Option<[i32; 8]>, Option<String>)>,
    /// the proc rows last sent to the window, when, and the last-seen time sent with them
    procs_sent: (Vec<wbp_core::procs::Row>, i64, i64),
    /// shiny gear sent to Biscuit (Java 2.34.75)
    shiny: wbp_core::shiny::ShinyWatch,
    /// the game's last tick (you're in game while they come)
    last_tick: Option<i64>,
    /// realm events seen (Java `EventTracker`)
    events: wbp_core::realm_events::EventTracker,
    /// the game server's address now, and where you are: which server, the place before (its address and when you
    /// arrived, wall clock), whether it's the Nexus, the dungeon's modifiers, and a map waiting for its first tick
    ip: String,
    server: String,
    last_map: Option<(String, i64)>,
    area_nexus: bool,
    area_realm: bool,
    here: Option<crate::callout::Here>,
    pending_load: Option<String>,
}

impl Pup {
    /// With the game files (once read) saying which objects are players.
    fn with_files(files: &Arc<OnceLock<GameFiles>>) -> Pup {
        let mut bags = BagTracker::new();
        bags.watched = BagKind::ALL.into(); // every bag is reported; posting picks the colours
        let mut p = Pup {
            bags,
            me: MyUpgrades::new(),
            name: String::new(),
            you: Me::new(),
            players: Players::new(),
            forge_ask: None,
            forge_wait: None,
            dps: wbp_core::dps::DpsTracker::new(),
            roster: wbp_core::roster::Roster::new(),
            sent: [i64::MIN; 3],
            me_changed: false,
            finished: HashMap::new(),
            procs: wbp_core::procs::ProcWatch::new(),
            exalts: HashMap::new(),
            kit: None,
            procs_sent: (Vec::new(), i64::MIN, 0),
            shiny: wbp_core::shiny::ShinyWatch::new(),
            last_tick: None,
            events: wbp_core::realm_events::EventTracker::new(),
            ip: String::new(),
            server: String::new(),
            last_map: None,
            area_nexus: false,
            area_realm: false,
            here: None,
            pending_load: None,
            visit: None,
            history: wbp_core::history::Tracker::new(),
            named: String::new(),
            trade: wbp_core::tradelog::Window::new(),
            vault: crate::vault::Store::default(),
            vault_key: None,
            chest: (0, 0),
            mark_map: None,
            ticked: None,
            fame_label: (-1, String::new()),
            puzzle: wbp_core::puzzle::Reader::new(),
            close: Default::default(),
            killers: None,
            nearly: None,
            warned: Default::default(),
            on_time_gap: i64::MAX,
            behind_sent: i64::MIN,
            behind_said: i64::MIN,
            pets: Default::default(),
            pet_sent: None,
        };
        let files = files.clone();
        p.players.is_player =
            Box::new(move |t| match files.get().and_then(|g| g.items.object(t)) {
                Some(o) if !o.class.is_empty() => o.class.eq_ignore_ascii_case("Player"),
                _ => wbp_core::players::CLASSES.contains(&t),
            });
        p
    }
}

/// The UPE contest: its settings and run.
struct Upe {
    contest: Option<wbp_upe::Contest>,
    props: wbp_upe::Props,
    props_file: Option<PathBuf>,
    run_file: PathBuf,
    /// make the character being played the UPE character once it loads
    pick: bool,
    /// the contest's settings as last saved (to report only what changed)
    saved: wbp_upe::Props,
}

/// Posting: the settings, and the thread that sends.
struct Posting {
    cfg: PostConfig,
    /// the links, as the pup's settings ("webhook.url", "deaths.url")
    settings: HashMap<String, String>,
    jobs: std::sync::mpsc::Sender<wbp_post::send::Job>,
    thread: std::thread::JoinHandle<()>,
    saved: Arc<AtomicUsize>,
}

/// The links, as the pup's settings ("webhook.url", "deaths.url" and the other boxes).
fn link_settings(cfg: &PostConfig) -> HashMap<String, String> {
    let mut settings = cfg.links.clone();
    if let Some(u) = &cfg.url {
        settings.insert("webhook.url".to_string(), u.clone());
    }
    if let Some(u) = &cfg.deaths_url {
        settings.insert("deaths.url".to_string(), u.clone());
    }
    settings
}

/// The engine.
pub struct Engine {
    sink: Sink,
    tracker: Tracker,
    net: Vec<NetEvent>,
    router: Router,
    pups: Vec<Pup>,
    /// each connection's game server
    servers: HashMap<u32, String>,
    packets: u64,
    /// the game's items and sprites, once read (in the background, so watching starts straight away)
    items: Arc<OnceLock<GameFiles>>,
    posting: Option<Posting>,
    /// posting turned off while watching: kept, so turning it back on doesn't start a second outbox
    parked: Option<Posting>,
    /// deaths already posted (name -> when), so the same death isn't posted twice
    deaths_posted: HashMap<String, i64>,
    /// enchant alerts (Java 2.34.63): the rules, and whether bag posts say so
    alerts: Alerts,
    /// what's been learned of the game's addresses (which server you're on)
    servers_known: crate::servers::Servers,
    /// the /online reports (Java `GuildOnline`), shared with the posting thread that sends them
    online: Arc<Mutex<crate::online::Online>>,
    upe: Option<Upe>,
    /// the account played last
    last_account: usize,
    /// where the files the Java pup keeps are written (fights, characters, the graveyard); none: not written
    data_dir: Option<PathBuf>,
    /// this pup keeps the counting logs (loot, runs, fights, fame, play time): only the one that posts does, so
    /// running both pups doesn't count everything twice
    keep_logs: bool,
    /// may ask the game's own server for your character list (pets): only when watching the game live, never for a
    /// recording or a test (the recorded login token isn't sent anywhere)
    ask_game_server: bool,
    /// the app is closing: the history in progress is saved
    closing: bool,
    /// the pup's first account ("accounts.legacyOwner"), whose vault is vault.txt; none: not known yet
    legacy_owner: Option<String>,
}

impl Engine {
    pub fn new(sink: Sink) -> Engine {
        Engine::with_game_files(sink, Arc::new(OnceLock::new()))
    }

    /// With the game files kept in `items` (shared with a window that shows sprites).
    pub fn with_game_files(sink: Sink, items: Arc<OnceLock<GameFiles>>) -> Engine {
        Engine {
            sink,
            tracker: Tracker::new(),
            net: Vec::new(),
            router: Router::default(),
            pups: vec![Pup::with_files(&items)],
            servers: HashMap::new(),
            packets: 0,
            items,
            posting: None,
            parked: None,
            deaths_posted: HashMap::new(),
            online: Arc::new(Mutex::new(crate::online::Online::new())),
            alerts: Alerts::default(),
            servers_known: crate::servers::Servers::new(None),
            upe: None,
            last_account: 0,
            data_dir: None,
            keep_logs: true,
            ask_game_server: false,
            closing: false,
            legacy_owner: None,
        }
    }

    fn emit(&self, e: Event) {
        (self.sink)(e)
    }

    fn note(&self, s: impl Into<String>) {
        self.emit(Event::Note(s.into()))
    }

    /// Writes the files the Java pup keeps (`fights-log.txt`, `dps-log.txt`, `character-items.txt`, `deaths.txt`)
    /// in this folder, so both pups share them.
    /// Whether this pup keeps the counting logs (loot-log, runs-log, dps-log, fame-log, play-log, exalt-log).
    /// The pup's first account, from the settings ("" if none yet: the first account seen becomes it, reported as
    /// [`Event::LegacyOwner`]).
    pub fn legacy_owner(&mut self, key: &str) {
        self.legacy_owner = Some(key.to_string());
    }

    /// Watching the game live: the pup may ask the game's own server for your character list (your pets).
    pub fn ask_game_server(&mut self, on: bool) {
        self.ask_game_server = on;
    }

    pub fn keep_logs(&mut self, on: bool) {
        self.keep_logs = on;
    }

    /// The folder for the counting logs, when this pup keeps them.
    fn log_dir(&self) -> Option<PathBuf> {
        self.data_dir.clone().filter(|_| self.keep_logs)
    }

    pub fn set_data_dir(&mut self, dir: PathBuf) {
        self.servers_known = crate::servers::Servers::new(Some(dir.clone()));
        self.data_dir = Some(dir);
    }

    /// Game packets read so far.
    pub fn packets(&self) -> u64 {
        self.packets
    }

    /// The game's items and sprites, once read.
    pub fn game_files(&self) -> Option<&GameFiles> {
        self.items.get()
    }

    /// The shared cell the game files go in (for pages that show sprites).
    pub fn game_files_cell(&self) -> Arc<OnceLock<GameFiles>> {
        self.items.clone()
    }

    /// Game accounts seen so far.
    pub fn accounts(&self) -> usize {
        self.pups.len()
    }

    /// Reads the game files on a thread of their own, so watching starts straight away; `wait` waits for them (a
    /// recording isn't live, so its bags should get their item names).
    pub fn load_game_files(&self, path: PathBuf, wait: bool) {
        let (cell, sink) = (self.items.clone(), self.sink.clone());
        let load = std::thread::spawn(move || {
            let t = Instant::now();
            match GameFiles::open(&path) {
                Ok(game) => {
                    let items = game.items.item_ids().len();
                    let sheets: Vec<String> = game
                        .sprites
                        .atlases()
                        .iter()
                        .map(|s| s.to_string())
                        .collect();
                    sink(Event::Note(format!(
                        "(read {items} items and the sprite sheets {sheets:?} from the game files in {:.2?})",
                        t.elapsed()
                    )));
                    let _ = cell.set(game);
                    sink(Event::GameFiles { items, sheets });
                }
                Err(e) => sink(Event::Note(format!(
                    "(couldn't read the game files at {}: {e}; items show as numbers)",
                    path.display()
                ))),
            }
        });
        if wait {
            let _ = load.join();
        }
    }

    /// Starts posting (on a thread of its own).
    pub fn set_posting(&mut self, cfg: PostConfig) {
        let send = wbp_post::send::http(&cfg.user_agent);
        self.set_posting_with(cfg, send);
    }

    /// Starts posting through this transport (a made-up one for tests).
    pub fn set_posting_with(&mut self, cfg: PostConfig, send: wbp_post::send::Transport) {
        if let Some(d) = &cfg.save {
            let _ = std::fs::create_dir_all(d);
        }
        let sink = self.sink.clone();
        let log: wbp_post::send::Log =
            Arc::new(move |s: String| sink(Event::Note(format!("({s})"))));
        let poster = wbp_post::send::Poster::new(send, log, &cfg.outbox);
        let (jobs, thread) = poster.spawn();
        self.posting = Some(Posting {
            settings: link_settings(&cfg),
            cfg,
            jobs,
            thread,
            saved: Arc::new(AtomicUsize::new(0)),
        });
    }

    /// New settings while watching. Posting and the UPE contest change in place, so the area and character already
    /// seen are kept (starting over would forget them until the next area, and bags would say "somewhere~").
    pub fn reconfigure(&mut self, posting: Option<PostConfig>, upe: Option<UpeConfig>) {
        // stopped telling Biscuit who's on (or posting): say you've gone, through the old link
        let new_url = posting.as_ref().filter(|c| c.online).and_then(|c| {
            crate::online::url_for(&wbp_post::links::biscuit_link_in(&link_settings(c))?)
        });
        if self.online_url().is_some() && self.online_url() != new_url {
            self.say_offline();
            self.online.lock().unwrap().next_at = None;
        }
        match posting {
            Some(cfg) => match self.posting.take().or_else(|| self.parked.take()) {
                // the same posting thread and outbox carry on, with the new links
                Some(mut p) => {
                    if let Some(d) = &cfg.save {
                        let _ = std::fs::create_dir_all(d);
                    }
                    p.settings = link_settings(&cfg);
                    p.cfg = cfg;
                    self.posting = Some(p);
                }
                None => self.set_posting(cfg),
            },
            None => {
                if let Some(p) = self.posting.take() {
                    self.parked = Some(p);
                }
            }
        }
        match upe {
            Some(u) => match self.upe.as_mut() {
                Some(x) if x.props == u.props && x.run_file == u.run_file => x.pick |= u.pick,
                _ => self.set_upe(u),
            },
            None => self.upe = None,
        }
    }

    /// Turns the UPE contest on (its settings saved straight away).
    pub fn set_upe(&mut self, cfg: UpeConfig) {
        let upe = Upe {
            contest: None,
            saved: cfg.props.clone(),
            props: cfg.props,
            props_file: cfg.props_file,
            run_file: cfg.run_file,
            pick: cfg.pick,
        };
        self.upe = Some(upe);
        self.save_upe();
    }

    /// The account played last.
    pub fn playing(&self) -> usize {
        self.last_account
    }

    /// "Use the character I'm on now": the character being played becomes the UPE character, now if it's known,
    /// else once it loads. True if it was picked now.
    pub fn upe_pick_now(&mut self) -> bool {
        let Some(u) = self.upe.as_mut() else {
            return false;
        };
        u.pick = true;
        let a = self.last_account;
        self.upe_pick(a);
        let waiting = self.upe.as_ref().is_some_and(|u| u.pick);
        if waiting {
            self.emit(Event::Upe(
                "UPE: the character you're on becomes the UPE character once it loads (change area once if you're already in game)".into(),
            ));
        }
        !waiting
    }

    /// Biscuit's count for this run (Java `askUpeRankLater`): it's the one the guild's leaderboard uses (hand-added
    /// items, removals and fixes), so it's taken when the pup's own count has drifted, unless the pup changed its own
    /// in the last 45 seconds (Biscuit may not have read the newest post yet).
    pub fn upe_biscuit_total(&mut self, total: i32, char_id: i32) {
        let Some(c) = self.contest() else { return };
        if !c.on() || char_id < 0 || c.char_id() != char_id {
            return;
        }
        let old = c.match_biscuit(total);
        if old < 0 {
            return;
        }
        self.upe_lines(&[format!(
            "*tilts head* UPE: Biscuit counts {total} points for this run and I had {old}, so I'm using Biscuit's total now."
        )]);
        self.save_upe();
        self.emit(Event::UpeTotal { points: total });
    }

    /// "Post my contest total": the run's total, to the UPE link (with a picture of the game where it can).
    pub fn upe_post_total(&mut self) {
        let Some(url) = self.upe_url() else {
            self.note("(UPE: nowhere to post the total: turn posting on, and add a link)");
            return;
        };
        let Some(c) = self.contest() else { return };
        let total = c.total();
        let c = self.upe.as_ref().unwrap().contest.as_ref().unwrap();
        let shot = wbp_post::shot::capture().ok();
        let json = c.summary_json(false, shot.is_some());
        let files = shot
            .map(|s| vec![("game.jpg".to_string(), s)])
            .unwrap_or_default();
        self.send_json(url, json, files, "contest total");
        self.emit(Event::Upe(format!(
            "UPE: posted the total ({total} points)"
        )));
    }

    /// The UPE contest, if it's on and the game files are read.
    pub fn contest(&mut self) -> Option<&mut wbp_upe::Contest> {
        let upe = self.upe.as_mut()?;
        if upe.contest.is_none() {
            let g = self.items.get()?;
            let c =
                wbp_upe::Contest::new(upe.props.clone(), &upe.run_file, Arc::new(g.items.clone()));
            upe.contest = Some(c);
        }
        upe.contest.as_mut()
    }

    /// One captured frame (`link_type` as pcap's), at `ts_us` microseconds.
    pub fn frame(&mut self, link_type: u32, data: &[u8], ts_us: u64) {
        let Ok(seg) = wire::segment(link_type, data) else {
            return;
        };
        let mut net = std::mem::take(&mut self.net);
        self.tracker.segment(&seg, |e| net.push(e));
        let now = (ts_us / 1000) as i64;
        for e in net.drain(..) {
            self.net_event(e, now);
        }
        self.net = net;
    }

    /// What the connection tracker found.
    pub fn net_event(&mut self, e: NetEvent, now: i64) {
        match e {
            NetEvent::Opened {
                conn,
                fresh,
                server,
            } => {
                let ip = format!("{}.{}.{}.{}", server[0], server[1], server[2], server[3]);
                self.emit(Event::Opened {
                    conn,
                    server: ip.clone(),
                    fresh,
                });
                self.servers.insert(conn, ip);
            }
            NetEvent::Stream {
                conn,
                incoming,
                event,
            } => match event {
                StreamEvent::Synced { offset, tick } => self.emit(Event::Synced {
                    conn,
                    incoming,
                    offset,
                    tick,
                }),
                other => self.note(format!(
                    "[connection {conn}] {} side: {other:?}",
                    if incoming { "server" } else { "client" }
                )),
            },
            NetEvent::Gap {
                conn,
                incoming,
                gap,
            } => self.emit(Event::Lost {
                conn,
                incoming,
                bytes: gap.missing,
            }),
            NetEvent::Closed { conn } => {
                self.emit(Event::Closed { conn });
                self.router.closed(conn);
                self.servers.remove(&conn);
            }
            NetEvent::Packet {
                conn,
                incoming,
                frame,
            } => self.packet(conn, incoming, frame.kind, &frame.payload, now),
        }
    }

    /// One game packet on a connection.
    pub fn packet(&mut self, conn: u32, incoming: bool, kind: u8, payload: &[u8], now: i64) {
        self.packets += 1;
        let p = match Packet::decode(kind, payload) {
            Ok(Packet::Other(_)) => return,
            Ok(p) => p,
            Err(e) => {
                if incoming {
                    self.note(format!("  couldn't read a type {kind} packet: {e}"));
                }
                return;
            }
        };
        self.decoded(conn, p, now);
    }

    /// A packet already read (as [`Engine::packet`] does after reading it).
    pub fn decoded(&mut self, conn: u32, p: Packet, now: i64) {
        let ip = self.servers.get(&conn).cloned().unwrap_or_default();
        for r in self.router.packet(conn, &ip, p) {
            match r {
                Routed::NewAccount(_) => self.pups.push(Pup::with_files(&self.items)),
                Routed::Playing(a) => {
                    if self.pups.len() > 1 || a > 0 {
                        let label = self.router.accounts[a].label.clone().unwrap_or_default();
                        let account = self.account(a);
                        self.emit(Event::Playing { account, label });
                    }
                }
                Routed::Log(l) => self.note(format!("({l})")),
                Routed::Packet {
                    account, packet, ..
                } => {
                    if let Some(p) = self.pups.get_mut(account) {
                        p.ip = ip.clone();
                    }
                    self.handle(account, &packet, now)
                }
            }
        }
        self.poll(now);
    }

    fn account(&self, a: usize) -> Account {
        Account {
            index: a,
            of: self.pups.len(),
        }
    }

    /// An item as shown, with its name once the game files are read.
    pub fn item(&self, id: i32, rarity: Rarity) -> ItemLine {
        match self.items.get().map(|g| &g.items) {
            Some(k) => {
                let info = k.info(id);
                ItemLine {
                    id,
                    name: Some(info.name),
                    badge: info.badge,
                    shiny: k.is_shiny(id),
                    rarity,
                    key: String::new(),
                }
            }
            None => ItemLine {
                id,
                name: None,
                badge: String::new(),
                shiny: false,
                rarity,
                key: String::new(),
            },
        }
    }

    /// A key's grade and modifiers from its code (Java 2.34.67), with the modifiers' names once the game files are read.
    pub fn key_text(&self, code: &str) -> String {
        let mods = self.items.get().map(|g| &g.mods);
        wbp_core::enchant::key_text(wbp_core::enchant::read(code).as_ref(), |t| {
            mods.and_then(|m| m.get(&t).cloned())
        })
    }

    fn handle(&mut self, a: usize, p: &Packet, now: i64) {
        self.track(a, p, now);
        self.track_shot_bonus(a, p);
        self.track_procs(a, p, now);
        self.handle_bags(a, p, now);
        self.track_shiny(a, p, now);
        self.track_events(a, p, now);
        self.track_place(a, p);
        self.track_history(a, p);
        self.track_vault(a, p);
        self.track_puzzle(a, p, now);
        self.track_close_calls(a, p, now);
        self.track_behind(a, p);
        self.track_pets(a, p);
        self.snapshots(a, now, false);
    }

    /// Your pet (Java `MeTracker`'s pets and `PetInfo`): which pet in view is yours, pets with full details in the Pet
    /// Yard (every pet there is yours) into pet-cache.txt, and your character list from the game's server in the Pet
    /// Yard or the Daily Quest Room (it has every character's pet with its abilities).
    fn track_pets(&mut self, a: usize, p: &Packet) {
        use wbp_core::dps::GameInfo;
        let files = self.items.clone();
        let info = crate::info::Info(files.get());
        let is_pet = |t: i32| info.class(t).eq_ignore_ascii_case("Pet");
        let map = self.pups[a].bags.map_name().to_string();
        let cache = self.data_dir.as_ref().map(|d| d.join(crate::pets::CACHE));
        let pup = &mut self.pups[a];
        let mut learned = Vec::new();
        match p {
            Packet::MapInfo(_) => pup.pets.map_info(),
            Packet::ActivePet(x) => pup.pets.active_instance = Some(x.instance_id),
            Packet::Update(u) => {
                learned = pup
                    .pets
                    .update(u, pup.you.my_id, &is_pet, map == "Pet Yard", wall_ms());
            }
            Packet::NewTick(t) => {
                let me = pup.you.me.as_ref().map(|m| (m.x, m.y));
                pup.pets.new_tick(t, me);
            }
            Packet::CreateSuccess(_) if crate::pets::list_place(&map) && self.ask_game_server => {
                // the game's server only hands out the character list (with your pet's abilities) in these places
                let (Some(token), Some(key), Some(file)) = (
                    self.router.token_of(a),
                    self.router.accounts[a].key.clone(),
                    cache.clone(),
                ) else {
                    return;
                };
                let (sink, account) = (self.sink.clone(), self.account(a));
                std::thread::spawn(move || {
                    let got = crate::pets::fetch_char_list(&token).map(|xml| {
                        let mut n = 0;
                        crate::pets::update_file(&file, |c| {
                            n = crate::pets::read_char_list(&xml, &key, wall_ms(), c);
                            n > 0
                        });
                        n
                    });
                    match got {
                        Some(n) if n > 0 => {
                            sink(Event::PetNote {
                                account,
                                note: String::new(),
                            });
                            sink(Event::Saved("pets"));
                        }
                        _ => sink(Event::PetNote {
                            account,
                            note:
                                "Couldn't get your pet's abilities from the game server just now."
                                    .into(),
                        }),
                    }
                });
                return;
            }
            _ => return,
        }
        if !learned.is_empty() {
            if let Some(file) = &cache {
                crate::pets::update_file(file, |c| {
                    learned.into_iter().fold(false, |ch, p| c.remember(p) | ch)
                });
                self.emit(Event::Saved("pets"));
            }
        }
        // your pet as seen now, to the window when it changes
        let pup = &mut self.pups[a];
        let account_id = pup
            .you
            .me
            .as_ref()
            .map(|m| m.text(crate::pets::stat::ACCOUNT_ID).to_string())
            .unwrap_or_default();
        let seen = pup.pets.pet(&account_id, &is_pet).map(|t| {
            let i = |s: u8| t.int(s).unwrap_or(-1);
            crate::PetSeen {
                instance_id: i(crate::pets::stat::INSTANCE_ID),
                kind: t.object_type,
                skin: i(crate::pets::stat::SKIN),
                rarity: i(crate::pets::stat::RARITY),
                max_level: i(crate::pets::stat::MAX_ABILITY_POWER),
            }
        });
        if pup.pet_sent.as_ref() != Some(&seen) {
            pup.pet_sent = Some(seen.clone());
            let account = self.account(a);
            self.emit(Event::Pet { account, seen });
        }
    }

    /// How far behind the game the pup is reading: the gap between the PC's clock and the game's own tick time, minus
    /// the smallest gap seen in this area (the clocks' difference plus the network). Several seconds means the pup is
    /// busy catching up, usually because the PC is short of memory or CPU (Java `MeTracker.noteBehind`).
    fn track_behind(&mut self, a: usize, p: &Packet) {
        let pup = &mut self.pups[a];
        let t = match p {
            Packet::MapInfo(_) => {
                pup.on_time_gap = i64::MAX; // a new area can be another server, with its own clock
                return;
            }
            Packet::NewTick(t) if t.server_real_time_ms > 0 => t,
            _ => return,
        };
        let now = wall_ms();
        let gap = now - t.server_real_time_ms as i64;
        pup.on_time_gap = pup.on_time_gap.min(gap);
        let behind = gap - pup.on_time_gap;
        let say =
            behind >= 5000 && (pup.behind_said == i64::MIN || now - pup.behind_said > 10 * 60_000);
        if say {
            pup.behind_said = now;
        }
        let send = pup.behind_sent == i64::MIN || now - pup.behind_sent >= 1000;
        if send {
            pup.behind_sent = now;
        }
        if say {
            self.emit(Event::BehindNote(behind));
        }
        if send {
            let account = self.account(a);
            self.emit(Event::Behind {
                account,
                ms: behind,
            });
        }
    }

    /// Close calls (your HP dropped to 20% or less and you lived), the hits you took, and danger warnings: something
    /// that's killed or nearly killed you came into view (Java `CloseCalls` and `Account`'s danger watch).
    fn track_close_calls(&mut self, a: usize, p: &Packet, now: i64) {
        use wbp_core::close_calls::Outcome;
        use wbp_core::dps::GameInfo;
        let files = self.items.clone();
        let info = crate::info::Info(files.get());
        let name = |t: i32| info.name(t);
        let map = self.pups[a].bags.map_name().to_string();
        let at_s = wall_ms() / 1000;
        if let Packet::Update(u) = p {
            self.danger(a, u, &info);
        }
        let pup = &mut self.pups[a];
        let out = match p {
            Packet::CreateSuccess(c) => {
                pup.close.create_success(c.object_id);
                Outcome::Nothing
            }
            Packet::MapInfo(_) => {
                pup.warned.clear();
                pup.close
                    .map_info(now)
                    .map_or(Outcome::Nothing, Outcome::Call)
            }
            Packet::Death(_) => {
                pup.close.death();
                Outcome::Nothing
            }
            Packet::PlayerHit(h) => {
                pup.close.player_hit(h.object_id, now, &name);
                Outcome::Nothing
            }
            Packet::Aoe(x) => {
                pup.close.aoe(x.orig_type as i32, now, &name);
                Outcome::Nothing
            }
            Packet::GroundDamage(_) => {
                pup.close.ground_damage(now);
                Outcome::Nothing
            }
            Packet::Update(u) => pup.close.update(u, now, at_s, &map),
            Packet::NewTick(t) => pup.close.new_tick(t, now, at_s, &map),
            _ => return,
        };
        match out {
            Outcome::Nothing => {}
            // your HP went to 0: a death, even if the game's death message is missed (the UPE run ends)
            Outcome::Zero => {
                let playing = self.pups[a].you.char_id;
                self.upe_died(playing, playing, "");
            }
            Outcome::Call(mut c) => {
                let Some(key) = self.router.accounts[a].key.clone() else {
                    return;
                };
                let pup = &mut self.pups[a];
                c.account = key;
                c.char_id = pup.you.char_id;
                if let Some(t) = &pup.you.me {
                    c.class_type = t.object_type;
                    c.name = wbp_core::dps::clean_name(&t.name());
                }
                pup.nearly = None; // counted for danger warnings from now on
                if let Some(dir) = self.log_dir() {
                    wbp_core::close_calls::add(&dir.join("close-calls.txt"), &c);
                    self.emit(Event::Saved("close calls"));
                }
                let account = self.account(a);
                self.emit(Event::CloseCall { account, call: c });
            }
        }
    }

    /// Enemies that killed or nearly killed this account's characters coming into view: one warning each per map.
    fn danger(&mut self, a: usize, u: &wbp_proto::packets::Update, info: &crate::info::Info) {
        use wbp_core::dps::GameInfo;
        if u.new_objects.is_empty() {
            return;
        }
        let (Some(key), Some(dir)) = (self.router.accounts[a].key.clone(), self.data_dir.clone())
        else {
            return;
        };
        let pup = &mut self.pups[a];
        let killers = pup.killers.get_or_insert_with(|| {
            wbp_core::close_calls::killers(
                &wbp_core::characters::read_deaths(&dir.join("deaths.txt")),
                &key,
            )
        });
        let nearly = pup.nearly.get_or_insert_with(|| {
            wbp_core::close_calls::nearly(
                &wbp_core::close_calls::read(&dir.join("close-calls.txt")),
                &key,
            )
        });
        if killers.is_empty() && nearly.is_empty() {
            return;
        }
        let mut found = Vec::new();
        for o in &u.new_objects {
            let t = o.kind as i32;
            let class = info.class(t);
            // not a pet named after a boss, say
            if !(class.is_empty() || class.eq_ignore_ascii_case("Character")) {
                continue;
            }
            let name = info
                .name(t)
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| format!("Enemy #{t}"));
            let nk = wbp_core::close_calls::key(&name);
            let (d, n) = (
                killers.get(&nk).copied().unwrap_or(0),
                nearly.get(&nk).copied().unwrap_or(0),
            );
            if d + n == 0 || !pup.warned.insert(nk) {
                continue;
            }
            found.push((wbp_core::dps::clean_name(&name), d, n));
        }
        let account = self.account(a);
        for (enemy, deaths, nearly) in found {
            self.emit(Event::Danger {
                account,
                enemy,
                deaths,
                nearly,
            });
        }
    }

    /// The Shatters' Puzzle Room: the board, once it settles after a shot (Java `ShattersPuzzle`).
    fn track_puzzle(&mut self, a: usize, p: &Packet, now: i64) {
        let files = self.items.clone();
        let name = |t: i32| -> String {
            let Some(o) = files.get().and_then(|g| g.items.object(t)) else {
                return String::new();
            };
            let shown = if o.display.is_empty() || o.display.starts_with('{') {
                o.id_name.clone()
            } else {
                o.display.clone()
            };
            if !o.id_name.is_empty() && shown != o.id_name {
                format!("{shown} / {}", o.id_name)
            } else {
                shown
            }
        };
        let pup = &mut self.pups[a];
        match p {
            Packet::MapInfo(_) => {
                let map = pup.bags.map_name().to_string();
                pup.puzzle.map(&map);
            }
            Packet::Update(u) if pup.puzzle.active() => {
                let new: Vec<(i32, i32, String, f32, f32)> = u
                    .new_objects
                    .iter()
                    .map(|o| {
                        (
                            o.status.id,
                            o.kind as i32,
                            name(o.kind as i32),
                            o.status.pos.x,
                            o.status.pos.y,
                        )
                    })
                    .collect();
                pup.puzzle.update(&new, &u.drops, now);
            }
            Packet::NewTick(_) => {
                if let Some(green) = pup.puzzle.tick(now) {
                    let types = pup.puzzle.types;
                    let account = self.account(a);
                    self.emit(Event::Puzzle {
                        account,
                        green,
                        types,
                    });
                }
            }
            _ => {}
        }
    }

    /// Your vault (vault.txt, Java `VaultStore`), reward chests (quest-chests.txt, Java `ChestLog`), and what you own
    /// (owned-items.txt, for the Collection and the badges).
    fn track_vault(&mut self, a: usize, p: &Packet) {
        let Some(key) = self.router.accounts[a].key.clone() else {
            return;
        };
        let Some(dir) = self.data_dir.clone() else {
            return;
        };
        let owned = dir.join("owned-items.txt");
        let now = wall_ms();
        // the account's saved vault, once it's known whose it is
        if self.pups[a].vault_key.as_deref() != Some(key.as_str()) {
            let owner = match self.legacy_owner.clone().filter(|o| !o.is_empty()) {
                Some(o) => o,
                None => {
                    self.legacy_owner = Some(key.clone());
                    self.emit(Event::LegacyOwner(key.clone()));
                    key.clone()
                }
            };
            let store = crate::vault::Store::load(&dir.join(crate::vault::file_name(&key, &owner)));
            let pup = &mut self.pups[a];
            pup.vault_key = Some(key.clone());
            if store.regular.at > 0 {
                let c = &store.regular;
                let n = crate::collection::note_owned(&owned, &key, "vault", &c.vault, now / 1000)
                    + crate::collection::note_owned(
                        &owned,
                        &key,
                        "gift chest",
                        &c.gifts,
                        now / 1000,
                    )
                    + crate::collection::note_owned(
                        &owned,
                        &key,
                        "seasonal spoils",
                        &c.spoils,
                        now / 1000,
                    );
                if n > 0 {
                    self.emit(Event::Saved("owned"));
                }
            }
            self.pups[a].vault = store;
        }
        let seasonal = self.pups[a]
            .you
            .me
            .as_ref()
            .is_some_and(|t| t.int(wbp_core::characters::stat::SEASONAL).unwrap_or(0) != 0);
        match p {
            Packet::VaultContent(v) => {
                let Some((c, s)) = self.pups[a].vault.piece(v, seasonal, now) else {
                    return;
                };
                let owner = self.legacy_owner.clone().unwrap_or_default();
                self.pups[a]
                    .vault
                    .save(&dir.join(crate::vault::file_name(&key, &owner)));
                let place = if s { "seasonal vault" } else { "vault" };
                crate::collection::note_owned(&owned, &key, place, &c.vault, now / 1000);
                crate::collection::note_owned(&owned, &key, "gift chest", &c.gifts, now / 1000);
                crate::collection::note_owned(
                    &owned,
                    &key,
                    "seasonal spoils",
                    &c.spoils,
                    now / 1000,
                );
                self.note(crate::vault::read_note(&c, s));
                self.emit(Event::Saved("vault"));
            }
            // the Tinkerer's quests, sent when you open his window: kept for the Quests tab
            Packet::QuestFetchResponse(q) => {
                let list: Vec<crate::quests::Quest> =
                    q.quests.iter().map(crate::quests::Quest::of).collect();
                crate::quests::save(&dir.join("tinker-quests.txt"), &key, now, &list);
                self.emit(Event::Saved("quests"));
            }
            // the game's own dungeon completions for this character, sent when you load in
            Packet::CreateSuccess(c) if !c.text.is_empty() && c.char_id >= 0 => {
                let f = dir.join("fame-dungeons.txt");
                let first =
                    crate::fame_dungeons::get(&f, &key, c.char_id).is_none_or(|x| !x.from_game());
                let n = crate::fame_dungeons::from_game(&f, &key, c.char_id, &c.text, now / 1000);
                if first && n > 0 {
                    self.note(format!("*sniff sniff* read this character's dungeon completions from the game: {n} dungeons so far (Me > Fame > Fame Bonuses)."));
                }
                self.emit(Event::Saved("fame dungeons"));
            }
            Packet::ClaimChestReward(c) if c.accepted && c.slot_object_data.object_type > 0 => {
                self.pups[a].chest = (c.slot_object_data.object_type, now);
            }
            Packet::ChestRewardResult(r) => {
                let items: Vec<i32> = r.contents.iter().copied().filter(|i| *i > 0).collect();
                let (chest, at) = std::mem::take(&mut self.pups[a].chest);
                if items.is_empty() {
                    return;
                }
                let chest = if now - at < 60_000 { chest } else { 0 };
                if let Some(logs) = self.log_dir() {
                    use std::io::Write;
                    let line = format!(
                        "{}|{}|{chest}|{}",
                        now / 1000,
                        key.replace('|', "/"),
                        items
                            .iter()
                            .map(|i| i.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    );
                    if let Ok(mut f) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(logs.join("quest-chests.txt"))
                    {
                        let _ = writeln!(f, "{line}");
                    }
                    self.emit(Event::Saved("chests"));
                }
                let names = self
                    .items
                    .get()
                    .map(|g| {
                        let name = |i: i32| g.items.info(i).name;
                        let chest = Some(name(chest))
                            .filter(|n| chest > 0 && !n.is_empty() && !n.starts_with("Item #"))
                            .unwrap_or_else(|| "Reward chest".into());
                        (
                            chest,
                            items
                                .iter()
                                .map(|&i| name(i))
                                .collect::<Vec<_>>()
                                .join(", "),
                        )
                    })
                    .unwrap_or_else(|| ("Reward chest".into(), format!("{} items", items.len())));
                self.note(format!(
                    "*sniff sniff* opened a {}: {}!",
                    names.0.to_lowercase(),
                    names.1
                ));
                // they're yours now
                if crate::collection::note_owned(&owned, &key, "vault", &items, now / 1000) > 0 {
                    self.emit(Event::Saved("owned"));
                }
            }
            _ => {}
        }
    }

    /// Fame per visit, play time, exaltations and your name, into the files both pups share (Java `MeTracker` and
    /// `History`): the badges, the Fame page and the recaps read them.
    fn track_history(&mut self, a: usize, p: &Packet) {
        let Some(key) = self.router.accounts[a].key.clone() else {
            return;
        };
        let dir = self.data_dir.clone();
        let logs = self.log_dir();
        let now = wall_ms();
        let files = self.items.clone();
        let pup = &mut self.pups[a];
        let me = pup.you.me.clone();
        let class = me
            .as_ref()
            .and_then(|t| files.get().map(|g| g.items.info(t.object_type).name))
            .unwrap_or_default();
        let raw_name = me
            .as_ref()
            .map(|t| t.text(wbp_core::characters::stat::NAME).to_string())
            .unwrap_or_default();
        let name = wbp_core::history::clean_name(&raw_name);
        let mut out = wbp_core::history::Out::default();
        match p {
            Packet::MapInfo(_) => pup.history.new_area(&key, &name, &class, now, &mut out),
            Packet::NewTick(_) if me.is_some() => {
                pup.history.tick(&key, &class, now, &mut out);
                let fame = me
                    .as_ref()
                    .and_then(|t| t.int(wbp_core::characters::stat::CURR_FAME))
                    .map_or(-1, i64::from);
                let area = pup.bags.map_name().to_string();
                pup.history.fame(
                    &key,
                    &name,
                    &class,
                    &area,
                    pup.you.char_id,
                    fame,
                    now,
                    &mut out,
                );
            }
            Packet::Update(_) if me.is_some() => {
                let fame = me
                    .as_ref()
                    .and_then(|t| t.int(wbp_core::characters::stat::CURR_FAME))
                    .map_or(-1, i64::from);
                let area = pup.bags.map_name().to_string();
                pup.history.fame(
                    &key,
                    &name,
                    &class,
                    &area,
                    pup.you.char_id,
                    fame,
                    now,
                    &mut out,
                );
            }
            Packet::ExaltationUpdate(x) => {
                if let Some(dir) = &logs {
                    let v = [
                        x.health_progress,
                        x.mana_progress,
                        x.attack_progress,
                        x.defense_progress,
                        x.speed_progress,
                        x.dexterity_progress,
                        x.vitality_progress,
                        x.wisdom_progress,
                    ];
                    wbp_core::history::add_exalt(
                        &dir.join("exalt-log.txt"),
                        &key,
                        x.obj_type as i32,
                        v,
                        now / 1000,
                    );
                }
            }
            Packet::TradeStart(t) => {
                let side = |v: &[wbp_proto::game::TradeItem]| {
                    v.iter().map(|i| (i.item, i.unique_data.clone())).collect()
                };
                pup.trade.start(
                    side(&t.client_items),
                    side(&t.partner_items),
                    &t.partner_name,
                );
            }
            Packet::ChangeTrade(c) => pup.trade.mine_changed(c.offer.clone()),
            Packet::TradeChanged(c) => pup.trade.theirs_changed(c.offer.clone()),
            Packet::TradeAccepted(t) => pup
                .trade
                .accepted(t.client_offer.clone(), t.partner_offer.clone()),
            Packet::TradeDone(d) => {
                if let (Some(t), Some(dir)) = (pup.trade.done(d.code, &key, now / 1000), &logs) {
                    wbp_core::tradelog::add(&dir.join("trade-log.txt"), &t);
                    self.emit(Event::Saved("trades"));
                    return self.track_name(a, &key, &raw_name);
                }
            }
            _ if self.closing => pup.history.flush(&key, &name, &class, now, &mut out),
            _ => {}
        }
        if let Some(dir) = &logs {
            if wbp_core::history::write(dir, &out) {
                self.emit(Event::Saved("history"));
            }
        }
        let _ = dir;
        self.track_name(a, &key, &raw_name);
    }

    /// The name (and title codes) into names.txt, once each time they change.
    fn track_name(&mut self, a: usize, key: &str, raw: &str) {
        let pup = &mut self.pups[a];
        if raw.is_empty() || raw == pup.named {
            return;
        }
        pup.named = raw.to_string();
        if let Some(dir) = &self.data_dir {
            wbp_core::history::remember_name(&dir.join("names.txt"), key, raw);
            let codes = wbp_core::history::title_codes(raw);
            wbp_core::history::note_worn(
                &dir.join("titles-worn.txt"),
                key,
                &codes,
                wall_ms() / 1000,
            );
        }
    }

    /// Which server you're on, the dungeon's modifiers, and the dungeon callout (Java `Account`'s MapInfo and /server
    /// handlers, 2.34.63-2.34.80): the window builds the call and copies it.
    fn track_place(&mut self, a: usize, p: &Packet) {
        let account = self.account(a);
        let prefix = self.prefix(a);
        match p {
            Packet::MapInfo(m) => {
                let wall = wall_ms();
                let pup = &mut self.pups[a];
                let area = pup.bags.map_name().to_string();
                let (ip, was) = (pup.ip.clone(), pup.server.clone());
                let recent = pup
                    .last_map
                    .as_ref()
                    .is_some_and(|(_, at)| wall - at < 10 * 60_000);
                // 2.34.79: only the realm itself is a realm (the game gives the Nexus and dungeons realm names too)
                let nexus = area.eq_ignore_ascii_case("Nexus");
                let realm = area.eq_ignore_ascii_case("Realm of the Mad God");
                let server = self
                    .servers_known
                    .arrived(&ip, &was, recent, nexus, realm, wall);
                let pup = &mut self.pups[a];
                pup.server = server.clone();
                pup.area_nexus = nexus;
                pup.area_realm = realm;
                pup.last_map = Some((ip, wall));
                pup.pending_load = Some(area.clone());
                // the visit that just ended, into runs-log.txt (Java `RunLog.add`)
                let ended = pup.visit.replace((area.clone(), wall));
                if let (Some((map, at)), Some(dir)) = (ended, &self.log_dir()) {
                    let key = self.router.accounts[a].key.clone().unwrap_or_default();
                    if let Some(r) = wbp_core::runlog::visit(&map, &key, at, wall) {
                        wbp_core::runlog::add(&dir.join("runs-log.txt"), &r);
                        self.emit(Event::Saved("runs"));
                    }
                }
                let (mods, grade) = m.modifier_parts();
                let lists: Vec<String> = mods
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect();
                let files = self.items.clone();
                let here = crate::callout::Here::of(
                    &area,
                    &lists,
                    grade.as_deref(),
                    files.get().map(|g| &g.mods),
                );
                self.pups[a].here = Some(here.clone());
                if !server.is_empty() && server != was {
                    self.note(format!("{prefix}*sniffs the air* you're on {server}."));
                }
                if !here.mods.is_empty() {
                    self.note(format!(
                        "{prefix}*sniff sniff* {} mods: {}",
                        here.map,
                        here.diary()
                    ));
                }
                if crate::callout::is_dungeon(&area) {
                    self.emit(Event::Dungeon {
                        account,
                        map: area,
                        server,
                        here,
                    });
                }
            }
            Packet::NewTick(_) => {
                // the first tick in a new map: you're in (2.34.80, for the dungeon sound)
                if let Some(map) = self.pups[a].pending_load.take() {
                    self.emit(Event::LoadedIn { account, map });
                }
            }
            Packet::Text(t) => {
                // 2.34.79: the game's reply when you type /server ("USWest4 Nexus") says your server for sure
                let Some(said) =
                    crate::servers::server_reply(&t.name, t.object_id, &t.recipient, &t.text)
                else {
                    return;
                };
                let pup = &self.pups[a];
                let (ip, map) = (pup.ip.clone(), pup.bags.map_name().to_string());
                let dungeon = !pup.area_nexus && !pup.area_realm && !map.is_empty();
                let nexus = pup.area_nexus;
                self.servers_known.told(&ip, &said, nexus, dungeon);
                if said == self.pups[a].server {
                    self.note(format!("{prefix}*nods* yep, you're on {said}."));
                    return;
                }
                self.pups[a].server = said.clone();
                self.note(format!(
                    "{prefix}*sniffs the air* you're on {said} (the game says so)."
                ));
                if dungeon && crate::callout::is_dungeon(&map) {
                    // the call for this dungeon, with the right server
                    let here = self.pups[a].here.clone().unwrap_or_default();
                    self.emit(Event::Dungeon {
                        account,
                        map,
                        server: said,
                        here,
                    });
                }
            }
            _ => {}
        }
    }

    /// "[Account 2] " in the diary when more than one account is open.
    fn prefix(&self, a: usize) -> String {
        if self.pups.len() < 2 {
            return String::new();
        }
        let label = self.router.accounts[a].label.clone().unwrap_or_default();
        if label.is_empty() {
            String::new()
        } else {
            format!("[{label}] ")
        }
    }

    /// Realm events from what the game shows you (Java `EventTracker`): new ones that alert you go to the window,
    /// and what's been seen in this realm when it changes.
    fn track_events(&mut self, a: usize, p: &Packet, now: i64) {
        struct Names<'a>(Option<&'a GameFiles>);
        impl wbp_core::realm_events::Names for Names<'_> {
            fn names(&self, t: i32) -> Vec<String> {
                self.0
                    .and_then(|g| g.items.object(t))
                    .map(|o| vec![o.display.clone(), o.id_name.clone()])
                    .unwrap_or_default()
            }
        }
        let files = self.items.clone();
        let names = Names(files.get());
        let list = &self.alerts.events;
        let pup = &mut self.pups[a];
        let t = &mut pup.events;
        match p {
            Packet::MapInfo(m) => {
                t.map_info(m, pup.bags.map_name());
                t.changed = true;
            }
            Packet::Update(u) => t.update(u, list, &names, now),
            Packet::QuestObjectId(q) => t.quest(q, list, &names, now),
            Packet::Text(x) => t.text(x, list, now),
            Packet::Notification(n) => t.notification(n, list, now),
            Packet::GlobalNotification(g) => t.global(g, list, now),
            _ => return,
        }
        let fresh = std::mem::take(&mut t.fresh);
        let changed = std::mem::take(&mut t.changed);
        let (map, entries) = (t.map.clone(), t.entries.clone());
        let account = self.account(a);
        for e in fresh
            .into_iter()
            .filter(|e| self.alerts.events.pings(&e.name))
        {
            self.emit(Event::RealmEvent { account, entry: e });
        }
        if changed {
            self.emit(Event::RealmEvents {
                account,
                map,
                entries,
            });
        }
    }

    /// Shiny gear for Biscuit (Java 2.34.75): a shiny you put on, and guildmates' in view (every 3 s), each once.
    /// Only with a Biscuit link, and only when this pup posts.
    fn track_shiny(&mut self, a: usize, p: &Packet, now: i64) {
        // watched without a link too, so one pasted later doesn't send what you put on before
        let link = self
            .posting
            .as_ref()
            .and_then(|p| wbp_post::links::biscuit_link_in(&p.settings));
        let files = self.items.clone();
        let is_shiny = |id: i32| files.get().is_some_and(|g| g.items.is_shiny(id));
        let pup = &mut self.pups[a];
        let mut notes = Vec::new();
        match p {
            Packet::CreateSuccess(_) => pup.shiny.loaded(),
            Packet::Update(_) | Packet::NewTick(_) => {
                if let Some(t) = pup.you.me.clone() {
                    let cid = pup.you.char_id;
                    let gear = t.gear();
                    let data = t.gear_data().unwrap_or_default();
                    for slot in pup.shiny.look(cid, gear, is_shiny) {
                        let rarity = wbp_core::shiny::rarity_of(data.get(slot).map(String::as_str));
                        notes.push((
                            false,
                            t.name(),
                            cid,
                            t.object_type,
                            gear[slot],
                            slot,
                            rarity,
                        ));
                    }
                }
                if matches!(p, Packet::NewTick(_))
                    && pup.shiny.guild_at.is_none_or(|t| now - t >= 3000)
                {
                    pup.shiny.guild_at = Some(now);
                    let guild = pup.you.guild().trim().to_string();
                    let mine = pup.you.name();
                    if !guild.is_empty() {
                        let mates: Vec<wbp_core::players::Thing> = pup
                            .players
                            .in_view()
                            .filter(|t| {
                                let n = t.name();
                                !n.is_empty()
                                    && !n.eq_ignore_ascii_case(&mine)
                                    && t.text(stat::GUILD).trim() == guild
                            })
                            .cloned()
                            .collect();
                        for t in mates {
                            let n = t.name();
                            for (item, slot, rarity) in pup.shiny.guildmate(&n, &t, is_shiny) {
                                notes.push((
                                    true,
                                    n.clone(),
                                    -1,
                                    t.object_type,
                                    item,
                                    slot,
                                    rarity,
                                ));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        let Some(link) = link else { return };
        for (seen, player, cid, class_type, item, slot, rarity) in notes {
            let class = files
                .get()
                .and_then(|g| g.items.object(class_type))
                .map(|o| {
                    if o.display.is_empty() {
                        o.id_name.clone()
                    } else {
                        o.display.clone()
                    }
                })
                .unwrap_or_default();
            let at = wall_ms();
            let enc = wbp_post::links::url_encode;
            let event = if seen {
                format!("seen-{}-{item}", player.to_lowercase())
            } else {
                format!("shiny-{cid}-{item}") // the same every time, so Biscuit posts it once
            };
            let url = format!(
                "{}{}&player={}&character={cid}&class={}&item={item}&slot={slot}&rarity={rarity}&at={at}&event={}",
                wbp_post::message::for_kind(&link, "shiny_equips"),
                if seen { "&seen=1" } else { "" },
                enc(&player),
                enc(&class),
                enc(&event)
            );
            let (json, what) = if seen {
                (
                    "{\"content\":\"A guild member is wearing a shiny item.\"}",
                    "guildmate shiny",
                )
            } else {
                (
                    "{\"content\":\"A guild member equipped a shiny item.\"}",
                    "shiny equipment",
                )
            };
            self.send_biscuit(url, json.to_string(), what);
        }
    }

    /// A note for Biscuit with its details in the link (shiny gear...), queued like the other posts.
    fn send_biscuit(&self, url: String, json: String, what: &'static str) {
        let Some(p) = &self.posting else { return };
        let (save, saved) = (p.cfg.save.clone(), p.saved.clone());
        let _ = p
            .jobs
            .send(Box::new(move |poster: &wbp_post::send::Poster| {
                if let Some(dir) = save {
                    let n = saved.fetch_add(1, Ordering::Relaxed) + 1;
                    let _ = std::fs::write(dir.join(format!("{n:03} {what}.json")), &json);
                    let _ = std::fs::write(dir.join(format!("{n:03} {what}.url.txt")), &url);
                }
                if wbp_post::message::post_target(&url).1 == wbp_post::message::Target::Biscuit {
                    poster.post(&url, &json, &[], what);
                }
            }));
    }

    /// Damage leaderboards, the players in view, chat and your character.
    /// Your shots' damage scaling (Java 2.34.76): Exaltation Mastery from your class's exaltations, and your weapon's
    /// damage enchants, worked out again whenever either changes (the Java's `meChanged`).
    fn track_shot_bonus(&mut self, a: usize, p: &Packet) {
        let pup = &mut self.pups[a];
        match p {
            Packet::ExaltationUpdate(x) => {
                pup.exalts.insert(
                    x.obj_type as i32,
                    [
                        x.health_progress,
                        x.mana_progress,
                        x.attack_progress,
                        x.defense_progress,
                        x.speed_progress,
                        x.dexterity_progress,
                        x.vitality_progress,
                        x.wisdom_progress,
                    ],
                );
            }
            Packet::Update(_) | Packet::NewTick(_) | Packet::CreateSuccess(_) => {}
            _ => return,
        }
        let Some(t) = pup.you.me.as_ref() else {
            if pup.kit.take().is_some() {
                pup.dps.set_mastery(1.0);
                pup.dps.set_weapon_bonus(Default::default());
            }
            return;
        };
        let key = (
            t.object_type,
            pup.exalts.get(&t.object_type).copied(),
            t.gear_data().and_then(|d| d.into_iter().next()),
        );
        if pup.kit.as_ref() == Some(&key) {
            return;
        }
        pup.dps.set_mastery(wbp_core::dps::mastery_multiplier(
            key.1.as_ref().map(|e| &e[..]),
        ));
        let mut bonus = wbp_core::dps::ShotBonus::default();
        if let (Some(g), Some(data)) = (self.items.get(), key.2.as_deref()) {
            if !data.trim().is_empty() {
                for id in wbp_core::enchant::slots(Some(data)).unwrap_or_default() {
                    if let Some(m) = (id >= 0).then(|| g.enchants.get(&id)).flatten() {
                        bonus.add(&m.min, &m.max, m.rate);
                    }
                }
            }
        }
        pup.dps.set_weapon_bonus(bonus);
        pup.kit = Some(key);
    }

    /// Proc cooldowns (Java 2.34.50): the sounds when something procs or is ready again, and the rows for the overlay
    /// when they change (and about once a second while you wear a proc item, so the window knows the game's still on).
    fn track_procs(&mut self, a: usize, p: &Packet, now: i64) {
        let files = self.items.clone();
        let info = crate::info::Info(files.get());
        let pup = &mut self.pups[a];
        let said = match p {
            Packet::MapInfo(_) => {
                pup.procs.area_changed();
                Vec::new()
            }
            Packet::CreateSuccess(c) => {
                // per account and character, as the Java's key
                pup.procs.set_character(Some(format!("{a}.{}", c.char_id)));
                pup.procs.create_success(c.object_id);
                Vec::new()
            }
            Packet::Update(u) => pup.procs.update(u, now, &info),
            Packet::NewTick(t) => pup.procs.new_tick(t, now, &info),
            // 2.34.70: a drink you used (the Coral Juice Refinery)
            Packet::UseItem(u) => {
                pup.procs.used(u.slot_object.object_type, now, &info);
                Vec::new()
            }
            _ => return,
        };
        let rows = pup.procs.rows(&info);
        let seen = pup.procs.last_seen();
        let (last, at, seen_sent) = &pup.procs_sent;
        let due = rows != *last
            || (!rows.is_empty() && seen != *seen_sent && now.saturating_sub(*at) >= 1000);
        if due {
            pup.procs_sent = (rows.clone(), now, seen);
        }
        let account = self.account(a);
        for s in said {
            let (family, ready) = match s {
                wbp_core::procs::Signal::Proc(f) => (f, false),
                wbp_core::procs::Signal::Ready(f) => (f, true),
            };
            self.emit(Event::Proc {
                account,
                family,
                ready,
            });
        }
        if due {
            self.emit(Event::Procs {
                account,
                rows,
                now,
                last_seen: seen,
            });
        }
    }

    fn track(&mut self, a: usize, p: &Packet, now: i64) {
        let files = self.items.clone();
        let info = crate::info::Info(files.get());
        let account = self.account(a);
        let pup = &mut self.pups[a];
        match p {
            Packet::MapInfo(m) => {
                pup.dps.map_info(m, now, &info);
                pup.roster.map_info(m);
                pup.sent = [i64::MIN; 3];
            }
            Packet::CreateSuccess(c) => {
                pup.dps.create_success(c);
                pup.roster.create_success(c);
            }
            Packet::Update(u) => {
                pup.dps.update(u, now, &info);
                pup.roster.update(u, now, &info);
                pup.me_changed |= u.new_objects.iter().any(|o| o.status.id == pup.you.my_id);
            }
            Packet::NewTick(t) => {
                pup.dps.new_tick(t, now);
                pup.roster.new_tick(t, now, &info);
                pup.me_changed |= t
                    .statuses
                    .iter()
                    .any(|s| s.id == pup.you.my_id && !s.stats.is_empty());
            }
            Packet::Damage(d) => pup.dps.damage(d, now, &info),
            Packet::EnemyHit(h) => pup.dps.enemy_hit(h, now, &info),
            Packet::ServerPlayerShoot(s) => pup.dps.server_player_shoot(s, &info),
            Packet::PlayerShoot(s) => pup.dps.player_shoot(s, &info),
            Packet::PlayerHit(_) => pup.dps.got_hit(now),
            Packet::Move(m) => pup.roster.moved(m, now),
            Packet::PartyMemberAdded(m) => pup.roster.party_member_added(m),
            Packet::IncomingPartyMemberInfo(m) => pup.roster.party_info(m),
            Packet::GlobalNotification(n) => pup.dps.global_notification(n, now),
            Packet::Notification(n) => pup.dps.notification(n, now, &info),
            Packet::Text(t) => {
                pup.dps.text(t, now);
                let me = pup.you.name();
                if let Some(line) = wbp_core::chat::classify(t, &me, now) {
                    self.emit(Event::Chat { account, line });
                }
            }
            Packet::Death(d) => {
                pup.dps.note_gone(wbp_core::dps::YOU, true, now);
                self.graveyard(a, d, now);
            }
            _ => {}
        }
        // who left or died near you goes on the boards, and your party's into the diary
        let pup = &mut self.pups[a];
        for g in std::mem::take(&mut pup.roster.just_gone) {
            pup.dps.note_gone(&g.name, g.died, g.at);
        }
        let lines = std::mem::take(&mut self.pups[a].roster.lines);
        for l in lines {
            self.note(l);
        }
        // runs that ended, and realm bosses that died: into the Java pup's files
        let saved = std::mem::take(&mut self.pups[a].dps.saved);
        if !saved.is_empty() {
            if let (Some(dir), Some(key)) = (&self.log_dir(), self.router.accounts[a].key.clone()) {
                for s in &saved {
                    wbp_core::fightlog::save_run(
                        dir,
                        &key,
                        &s.map,
                        s.start_ms,
                        &s.boards,
                        wall_ms(),
                    );
                }
                self.emit(Event::Saved("fights"));
            }
        }
        for s in &saved {
            self.tick_dungeon(a, s);
        }
    }

    /// A class's name ("Wizard"), or "Character" before the game files are read (Java `AboutMe.objectName`).
    fn class_name(&self, t: i32) -> String {
        self.items
            .get()
            .and_then(|g| g.items.object(t))
            .map(|o| {
                if o.display.is_empty() || o.display.starts_with('{') {
                    o.id_name.clone()
                } else {
                    o.display.clone()
                }
            })
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Character".into())
    }

    /// A dungeon's boss died on this character (or its Mark dropped for you there): ticked for the fame bonuses
    /// (fame-dungeons.txt, Java `FameDungeons.completed`). Only the pup keeping the logs ticks, so a run counts once.
    fn tick_dungeon(&mut self, a: usize, s: &wbp_core::dps::Saved) {
        let boss = s
            .boards
            .iter()
            .any(|b| b.killed && b.kind == wbp_core::dps::Kind::Boss);
        let pup = &mut self.pups[a];
        let mark = pup.mark_map.take();
        let by_mark = !boss
            && mark
                .as_deref()
                .and_then(crate::fame_dungeons::dungeon_of)
                .is_some_and(|d| {
                    crate::fame_dungeons::dungeon_of(&s.map).as_deref() == Some(d.as_str())
                });
        let char_id = pup.you.char_id;
        let run = (s.map.clone(), s.start_ms);
        if !(boss || by_mark) || char_id < 0 || pup.ticked.as_ref() == Some(&run) {
            return;
        }
        let (Some(dir), Some(key)) = (self.log_dir(), self.router.accounts[a].key.clone()) else {
            return;
        };
        self.pups[a].ticked = Some(run);
        let f = dir.join("fame-dungeons.txt");
        let now = wall_ms() / 1000;
        if let Some(t) = self.pups[a].you.me.as_ref().map(|t| t.object_type) {
            let label = self.class_name(t);
            crate::fame_dungeons::name(&f, &key, char_id, &label, now);
        }
        if let Some(first) = crate::fame_dungeons::completed(&f, &key, char_id, &s.map, now) {
            self.note(format!(
                "*proud wag* first {first} on this character!{} (Me > Fame > Fame Bonuses)",
                if by_mark {
                    " (I missed the boss dying, but its Mark dropped for you.)"
                } else {
                    ""
                }
            ));
        }
        self.emit(Event::Saved("fame dungeons"));
    }

    /// One of your characters died: into the graveyard (`deaths.txt`), and off the characters list.
    fn graveyard(&mut self, a: usize, d: &wbp_proto::game::Death, now: i64) {
        let (Some(dir), Some(key)) = (self.data_dir.clone(), self.router.accounts[a].key.clone())
        else {
            return;
        };
        if !d.account_id.is_empty() && d.account_id != key {
            return;
        }
        let you = &self.pups[a].you;
        let char_id = if d.char_id >= 0 {
            d.char_id
        } else {
            you.char_id
        };
        let chars = dir.join("character-items.txt");
        let saved = wbp_core::characters::read_chars(&chars)
            .into_iter()
            .find(|c| c.account == key && c.char_id == char_id);
        let mut death = wbp_core::characters::Death {
            account: key.clone(),
            char_id,
            class_type: -1,
            level: -1,
            at: wall_ms() / 1000,
            killed_by: wbp_core::dps::clean_name(&d.killed_by),
            where_: self.pups[a].bags.map_name().to_string(),
            base_fame: -1,
            total_fame: d.total_fame,
            bonuses: wbp_core::deaths::my_death(d, char_id).bonuses,
            ..Default::default()
        };
        if let Some(c) = &saved {
            death.class_type = c.class_type;
            death.name = c.name.clone();
            death.seasonal = c.seasonal;
            death.level = c.level;
            death.base_fame = c.fame;
            death.gear = c.gear.clone();
            death.bags = c.bags.clone();
            death.stats = c.stats.clone();
        }
        if let (Some(t), true) = (&you.me, char_id == you.char_id) {
            if death.class_type < 0 {
                death.class_type = t.object_type;
            }
            if death.name.is_empty() {
                death.name = t.name();
            }
            if let Some(l) = t.int(wbp_core::characters::stat::LEVEL).filter(|l| *l > 0) {
                death.level = l;
            }
            if let Some(f) = t
                .int(wbp_core::characters::stat::CURR_FAME)
                .filter(|f| *f >= 0)
            {
                death.base_fame = f;
            }
            death.seasonal |= t.int(wbp_core::characters::stat::SEASONAL).unwrap_or(0) != 0;
            if death.gear.len() < 4 || death.gear.iter().all(|g| *g <= 0) {
                death.gear = t.gear().to_vec();
            }
        }
        // the last few hits you took
        let hits = self.pups[a].close.last_hits(now);
        if !hits.is_empty() {
            death.last_hits = Some(hits);
        }
        if wbp_core::characters::add_death(&dir.join("deaths.txt"), &death) {
            self.pups[a].killers = None; // worked out again with this one
            wbp_core::characters::forget_char(&chars, &key, char_id);
            self.emit(Event::Saved("deaths"));
        }
    }

    /// The window's snapshots: the boards, the players in view and you, each at most so often (or `force`).
    fn snapshots(&mut self, a: usize, now: i64, force: bool) {
        let account = self.account(a);
        let files = self.items.clone();
        let info = crate::info::Info(files.get());
        let due = |sent: i64, every: i64| force || sent == i64::MIN || now - sent >= every;
        let pup = &mut self.pups[a];
        let mut out = Vec::new();
        if pup.dps.changed && due(pup.sent[0], 500) {
            pup.dps.changed = false;
            pup.sent[0] = now;
            let of = |r: &wbp_core::dps::Run| crate::FightRun {
                map: r.map_name.clone(),
                start_ms: r.start_ms,
                boards: r.boards(&info),
            };
            // only the run in progress is worked out again; finished ones are shared as they were
            let mut runs: Vec<Arc<crate::FightRun>> = pup
                .dps
                .current()
                .map(|r| Arc::new(of(r)))
                .into_iter()
                .collect();
            let mut keep = HashMap::new();
            for r in pup.dps.finished() {
                let done = pup
                    .finished
                    .remove(&r.start_ms)
                    .unwrap_or_else(|| Arc::new(of(r)));
                runs.push(done.clone());
                keep.insert(r.start_ms, done);
            }
            pup.finished = keep;
            out.push(Event::Fights { account, runs });
        }
        if pup.roster.changed && due(pup.sent[1], 500) {
            pup.roster.changed = false;
            pup.sent[1] = now;
            out.push(Event::Players {
                account,
                map: pup.roster.map_name.clone(),
                players: pup.roster.players(),
                gone: pup.roster.gone(),
                party: pup.roster.party_size(),
                party_name: pup.roster.party_name.clone(),
                party_max: pup.roster.party_max,
            });
        }
        let mut note = None;
        if pup.me_changed && due(pup.sent[2], 1000) {
            if let Some(t) = pup.you.me.clone() {
                pup.me_changed = false;
                pup.sent[2] = now;
                note = Some((pup.you.char_id, t.clone()));
                let mastery = wbp_core::dps::mastery_multiplier(
                    pup.exalts.get(&t.object_type).map(|v| &v[..]),
                );
                out.push(Event::Me {
                    account,
                    key: self.router.accounts[a].key.clone().unwrap_or_default(),
                    char_id: pup.you.char_id,
                    mastery,
                    thing: t,
                });
            }
        }
        for e in out {
            self.emit(e);
        }
        // the character as it is now, into character-items.txt
        if let (Some((char_id, t)), Some(dir), Some(key)) =
            (note, &self.data_dir, self.router.accounts[a].key.clone())
        {
            if char_id >= 0 && !t.name().is_empty() {
                let c = wbp_core::characters::Char::of(&key, char_id, &t, wall_ms() / 1000);
                // what the character is, for the Fame Bonuses list
                let label = (char_id, self.class_name(c.class_type));
                if self.pups[a].fame_label != label {
                    crate::fame_dungeons::name(
                        &dir.join("fame-dungeons.txt"),
                        &key,
                        char_id,
                        &label.1,
                        c.at,
                    );
                    self.pups[a].fame_label = label;
                }
                let place = if c.seasonal {
                    "seasonal character"
                } else {
                    "character"
                };
                let on: Vec<i32> = c.gear.iter().chain(&c.bags).copied().collect();
                let fresh = crate::collection::note_owned(
                    &dir.join("owned-items.txt"),
                    &key,
                    place,
                    &on,
                    c.at,
                );
                if wbp_core::characters::note_char(&dir.join("character-items.txt"), c) {
                    self.emit(Event::Saved("characters"));
                }
                if fresh > 0 {
                    self.emit(Event::Saved("owned"));
                }
            }
        }
    }

    fn handle_bags(&mut self, a: usize, p: &Packet, now: i64) {
        self.last_account = a;
        let account = self.account(a);
        let pup = &mut self.pups[a];
        let mut bags = Vec::new();
        let mut ups = Vec::new();
        match p {
            Packet::MapInfo(m) => {
                pup.bags.map_info(m);
                pup.players.map = pup.bags.map_name().to_string();
                let (mods, grade) = m.modifier_parts();
                let modifiers: Vec<String> = mods
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect();
                let map = pup.bags.map_name().to_string();
                self.emit(Event::Entered {
                    account,
                    map,
                    modifiers,
                    grade,
                });
            }
            // 2.34.66: an item you dropped from your inventory: its bag is yours, not loot
            Packet::InvDrop(x) => pup.bags.you_dropped(x.slot_object.object_type, now),
            Packet::CreateSuccess(c) => {
                pup.bags.create_success(c);
                pup.me.create_success(c);
                pup.you.create_success(c);
                pup.players.create_success(c);
                self.emit(Event::Character {
                    account,
                    char_id: c.char_id,
                    object_id: c.object_id,
                });
            }
            Packet::Update(u) => {
                bags = pup.bags.update(u, now);
                ups = pup.me.update(u, now);
                pup.you.update(u);
                pup.players.update(u, now);
                if pup.name.is_empty() {
                    if let Some(n) = self.router.accounts[a].label.clone() {
                        pup.name = n;
                    }
                }
                self.upe_pick(a);
            }
            Packet::NewTick(t) => {
                pup.last_tick = Some(now);
                bags = pup.bags.new_tick(t, now);
                ups = pup.me.new_tick(t, now);
                pup.you.new_tick(t);
                pup.players.new_tick(t);
            }
            Packet::ForgeRequest(f) => {
                if let Some(g) = self.items.get() {
                    let offered: Vec<i32> =
                        f.dismantled_items.iter().map(|s| s.object_type).collect();
                    let soul = wbp_upe::flow::uses_soul_fire(&g.items, &offered);
                    let before = pup
                        .you
                        .me
                        .as_ref()
                        .map(wbp_upe::flow::slot_items)
                        .unwrap_or_default();
                    pup.forge_ask = Some((soul, f.result_item_type, before));
                }
            }
            Packet::ForgeResult(r) => {
                if let (true, Some((soul, wants, before)), Some(g)) =
                    (r.success, pup.forge_ask.take(), self.items.get())
                {
                    let results: Vec<(i32, i32)> = r
                        .results
                        .iter()
                        .map(|s| (s.slot_id, s.object_type))
                        .collect();
                    let item = wbp_upe::flow::forged_item(&g.items, wants, &results);
                    if item > 0 {
                        // its rarity comes a moment later, in the character's stats
                        let slot = wbp_upe::flow::forged_slot(item, &results);
                        pup.forge_wait = Some((item, slot, soul, before, now + 1500, 0));
                    }
                }
            }
            Packet::Death(d) => {
                let d = deaths::my_death(d, pup.me.char_id);
                // the post: what killed it and its fame, with the character as it was
                let live = pup.you.me.clone();
                self.emit(Event::Died {
                    account,
                    char_id: d.char_id,
                    killed_by: d.killed_by.clone(),
                    total_fame: d.total_fame,
                    bonuses: d.bonuses.clone(),
                });
                let name = live
                    .as_ref()
                    .map(|t| t.name())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "Your character".into());
                let death = wbp_post::death::Death {
                    name,
                    class_type: live.as_ref().map_or(-1, |t| t.object_type),
                    level: live.as_ref().and_then(|t| t.int(stat::LEVEL)).unwrap_or(-1),
                    base_fame: live.as_ref().and_then(|t| t.int(stat::FAME)).unwrap_or(-1),
                    total_fame: d.total_fame,
                    killer: d.killed_by.clone(),
                    gear: live.as_ref().map_or([-1; 4], |t| t.gear()),
                    look: live.as_ref().map_or([0; 3], |t| t.look()),
                    gear_data: live.as_ref().and_then(|t| t.gear_data()),
                    ..Default::default()
                };
                self.post_death(death, d.char_id, true);
                let playing = self.pups[a].you.char_id;
                self.upe_died(d.char_id, playing, &d.killed_by);
            }
            Packet::Notification(n) => {
                if let Some(d) = deaths::death_notice(n) {
                    let me = pup.you.name();
                    let me = if me.is_empty() { pup.name.clone() } else { me };
                    // in view: if they're not in your guild, it's not a guild death
                    let seen = pup.players.find(&d.name, now).cloned();
                    let guild = pup.you.guild();
                    let other_guild = seen.as_ref().is_some_and(|t| {
                        !guild.is_empty() && !guild.eq_ignore_ascii_case(t.text(stat::GUILD).trim())
                    });
                    if !d.name.eq_ignore_ascii_case(&me)
                        && !other_guild
                        && self.first_death(&d.name, now)
                    {
                        self.emit(Event::GuildDeath {
                            account,
                            name: d.name.clone(),
                            level: d.level,
                            killer: d.killer.clone(),
                        });
                        let death = wbp_post::death::Death {
                            name: d.name.clone(),
                            class_type: seen.as_ref().map_or(-1, |t| t.object_type),
                            level: if d.level > 0 {
                                d.level
                            } else {
                                seen.as_ref().and_then(|t| t.int(stat::LEVEL)).unwrap_or(-1)
                            },
                            base_fame: seen.as_ref().and_then(|t| t.int(stat::FAME)).unwrap_or(-1),
                            total_fame: -1,
                            killer: d.killer.clone(),
                            gear: seen.as_ref().map_or([-1; 4], |t| t.gear()),
                            look: seen.as_ref().map_or([0; 3], |t| t.look()),
                            gear_data: seen.as_ref().and_then(|t| t.gear_data()),
                            ..Default::default()
                        };
                        self.post_death(death, -1, false);
                    }
                }
            }
            _ => {}
        }
        self.forge_check(a, now);
        for u in &ups {
            self.upe_upgrade(a, u.item, u.to);
        }
        for u in ups {
            let item = self.item(u.item, Rarity::None);
            self.emit(Event::Upgrade {
                account,
                item,
                slot: u.slot,
                from: u.from,
                to: u.to,
            });
        }
        self.show_bags(a, bags);
    }

    /// Bags whose wait is over (call now and then when no packets come; `i64::MAX` at the end of a recording).
    pub fn poll(&mut self, now: i64) {
        for a in 0..self.pups.len() {
            let bags = self.pups[a].bags.poll(now);
            self.show_bags(a, bags);
            if now != i64::MAX {
                self.snapshots(a, now, false);
            }
        }
        if now != i64::MAX {
            self.online_round(now);
        }
    }

    /// Says everyone's gone (the pup is stopping, or stopped telling Biscuit), as the Java's `sendOffline`.
    fn say_offline(&mut self) {
        let (Some(url), Some(p)) = (self.online_url(), &self.posting) else {
            return;
        };
        let online = self.online.clone();
        online.lock().unwrap().reported.clear();
        let _ = p
            .jobs
            .send(Box::new(move |poster: &wbp_post::send::Poster| {
                // read here, after the reports queued before it have had their answers
                let said: Vec<String> = online
                    .lock()
                    .unwrap()
                    .said
                    .drain()
                    .map(|(_, n)| n)
                    .collect();
                for n in said {
                    let _ = (poster.send)(
                        &url,
                        "application/json; charset=utf-8",
                        crate::online::offline(&n).as_bytes(),
                    );
                }
            }));
    }

    /// New enchant alerts.
    pub fn set_alerts(&mut self, a: Alerts) {
        self.alerts = a;
    }

    /// The first enchant in this bag your enchant alerts want.
    fn wanted(&self, d: &BagDrop, items: &[ItemLine]) -> Option<wbp_core::enchant_alerts::Match> {
        if self.alerts.rules.is_empty() {
            return None;
        }
        let files = self.items.get()?;
        let class_slots: Vec<Vec<i32>> = files
            .items
            .class_types()
            .into_iter()
            .filter_map(|c| files.items.object(c)?.slot_types.clone())
            .map(|s| s.split(',').filter_map(|v| v.trim().parse().ok()).collect())
            .collect();
        let named: Vec<(i32, String)> = items
            .iter()
            .map(|i| (i.id, i.name.clone().unwrap_or_else(|| i.id.to_string())))
            .collect();
        wbp_core::enchant_alerts::match_bag(
            &self.alerts.rules,
            &named,
            &d.item_enchants(),
            &files.enchant_names,
            |id| {
                files.items.object(id).map_or(0, |o| {
                    wbp_core::enchant_alerts::kind_of_slot(o.slot(), &class_slots)
                })
            },
        )
    }

    /// The /pup/online address, when this pup tells Biscuit who's on.
    fn online_url(&self) -> Option<String> {
        let p = self.posting.as_ref().filter(|p| p.cfg.online)?;
        crate::online::url_for(&wbp_post::links::biscuit_link_in(&p.settings)?)
    }

    /// About once a minute: tells Biscuit who's playing on each account, and who's stopped (Java's `sendOnline`).
    fn online_round(&mut self, now: i64) {
        let Some(url) = self.online_url() else { return };
        {
            let mut o = self.online.lock().unwrap();
            if o.next_at.is_some_and(|t| now < t) {
                return;
            }
            // nobody in game and nobody said to be: wait for someone (the first report goes as soon as you're in)
            let playing = self.pups.iter().any(|p| {
                p.last_tick.is_some_and(|t| now - t <= 30_000) && !p.you.name().is_empty()
            });
            if !playing && o.said.is_empty() && o.reported.is_empty() {
                return;
            }
            o.next_at = Some(now + 60_000);
        }
        for a in 0..self.pups.len() {
            let report = self.online_report(a, now);
            {
                let mut o = self.online.lock().unwrap();
                if report.is_some() {
                    o.reported.insert(a);
                } else if !o.reported.remove(&a) && !o.said.contains_key(&a) {
                    continue; // nothing to say
                }
            }
            let Some(p) = &self.posting else { return };
            let (online, url) = (self.online.clone(), url.clone());
            let _ = p.jobs.send(Box::new(move |poster: &wbp_post::send::Poster| {
                let send = |json: &str| -> bool {
                    matches!((poster.send)(&url, "application/json; charset=utf-8", json.as_bytes()),
                        Ok((code, _, _)) if code / 100 == 2)
                };
                // read here: the jobs run in order, so the last report's answer is in
                let said = online.lock().unwrap().said.get(&a).cloned();
                match report {
                    Some((json, name)) => {
                        let ok = send(&json);
                        let mut o = online.lock().unwrap();
                        o.accepted(ok, wall_ms()); // its pictures count as sent only if Biscuit took it
                        if ok {
                            o.said.insert(a, name.clone());
                        }
                        drop(o);
                        if let Some(was) = said.filter(|was| !was.eq_ignore_ascii_case(&name)) {
                            send(&crate::online::offline(&was));
                        }
                    }
                    None => {
                        if let Some(was) = said {
                            send(&crate::online::offline(&was));
                            online.lock().unwrap().said.remove(&a);
                        }
                    }
                }
            }));
        }
    }

    /// What this account is doing, and the name it's for; none when it isn't in game (Java's `GuildOnline.report`).
    fn online_report(&mut self, a: usize, now: i64) -> Option<(String, String)> {
        use serde_json::{json, Map, Value};
        let files_cell = self.items.clone();
        let files = files_cell.get();
        let key = self.router.accounts[a].key.clone().unwrap_or_default();
        let chars_file = self
            .data_dir
            .as_ref()
            .map(|d| d.join("character-items.txt"));
        let pup = &mut self.pups[a];
        let name = pup.you.name();
        if name.is_empty() || pup.last_tick.is_none_or(|t| now - t > 30_000) {
            return None;
        }
        let wall = wall_ms();
        let online = self.online.clone();
        let mut o = online.lock().unwrap();
        o.report_start();
        let name_of = |t: i32| crate::online::object_name(files, t);
        let class_max = |t: i32| {
            files
                .and_then(|g| g.items.object(t))
                .filter(|o| o.class.eq_ignore_ascii_case("Player"))
                .map(|o| o.max_stats)
        };
        let mut me = Map::new();
        me.insert("name".into(), json!(name));
        let current = pup.you.me.clone();
        let cls = current.as_ref().map_or(-1, |t| t.object_type);
        if cls > 0 {
            me.insert("cls".into(), json!(name_of(cls)));
        }
        o.note_class(cls);
        if let Some(f) = current
            .as_ref()
            .and_then(|t| t.int(stat::FAME))
            .filter(|f| *f >= 0)
        {
            me.insert("fame".into(), json!(f));
        }
        let where_ = crate::online::place_label(pup.bags.map_name());
        if !where_.is_empty() {
            me.insert("map".into(), json!(where_));
        }
        if let Some(t) = &current {
            let gear = t.gear();
            let data = t.gear_data().unwrap_or_default();
            me.insert("gear".into(), json!(gear));
            let rar: Vec<i32> = (0..4)
                .map(|k| {
                    if gear[k] <= 0 {
                        0
                    } else {
                        wbp_core::shiny::rarity_of(data.get(k).map(String::as_str))
                    }
                })
                .collect();
            me.insert("rar".into(), json!(rar));
        }
        let char_id = pup.you.char_id;
        if char_id > 0 {
            me.insert("char".into(), json!(char_id));
        }
        if let Some(t) = &current {
            o.looks(&mut me, t, files, wall);
            let stats = wbp_core::characters::Char::of(&key, char_id, t, wall / 1000).stats;
            let maxed = crate::online::maxed_of(class_max(t.object_type), &stats);
            if maxed >= 0 {
                me.insert("maxed".into(), json!(maxed));
            }
        }
        // your characters from the last week, newest first (at most 20)
        let mut saved: Vec<wbp_core::characters::Char> = chars_file
            .as_ref()
            .map(|f| wbp_core::characters::read_chars(f))
            .unwrap_or_default()
            .into_iter()
            .filter(|c| !key.is_empty() && c.account == key)
            .collect();
        saved.sort_by_key(|c| std::cmp::Reverse(c.at));
        let mut chars = Vec::new();
        for c in &saved {
            if wall / 1000 - c.at > crate::online::CHAR_DAYS * 86_400
                || c.char_id <= 0
                || c.class_type <= 0
            {
                continue;
            }
            let mut j = Map::new();
            j.insert("id".into(), json!(c.char_id));
            j.insert("cls".into(), json!(name_of(c.class_type)));
            j.insert("at".into(), json!(c.at));
            if c.level > 0 {
                j.insert("lvl".into(), json!(c.level));
            }
            if c.fame >= 0 {
                j.insert("fame".into(), json!(c.fame));
            }
            let m = crate::online::maxed_of(class_max(c.class_type), &c.stats);
            if m >= 0 {
                j.insert("maxed".into(), json!(m));
            }
            let skin = if c.skin > 0 && c.skin != c.class_type {
                c.skin
            } else {
                0
            };
            if skin > 0 {
                j.insert("skin".into(), json!(skin));
            }
            if c.seasonal {
                j.insert("seasonal".into(), json!(true));
            }
            if c.gear.len() == 4 {
                j.insert("gear".into(), json!(c.gear));
            }
            if let Some(pic) = o.look_png(
                files,
                &format!("{name}#{}", c.char_id),
                (c.class_type, skin, 0, 0),
                wall,
            ) {
                j.insert("look".into(), json!(pic));
            }
            chars.push(Value::Object(j));
            if chars.len() >= 20 {
                break;
            }
        }
        if !chars.is_empty() {
            me.insert("chars".into(), Value::Array(chars));
        }
        // exaltations the game sent this session, and the skins seen on your characters
        let mut exalts: Vec<(i32, [i32; 8])> = pup.exalts.iter().map(|(k, v)| (*k, *v)).collect();
        exalts.sort();
        let mut skins: Vec<(i32, i32)> = Vec::new();
        if let Some(t) = &current {
            let sk = t.int(stat::SKIN).unwrap_or(-1);
            if sk > 0 && sk != t.object_type {
                skins.push((sk, t.object_type));
            }
        }
        for c in &saved {
            if c.skin > 0 && c.skin != c.class_type && !skins.iter().any(|s| s.0 == c.skin) {
                skins.push((c.skin, c.class_type));
            }
        }
        // pets this account has had out (at most 10), and which classes had them
        let mut pets: Vec<Value> = Vec::new();
        if let Some(d) = &self.data_dir {
            let cache = crate::pets::Cache::load(&d.join(crate::pets::CACHE));
            let mut ids: Vec<i32> = Vec::new();
            for (k, v) in &cache.of_char {
                if k.starts_with(&format!("{key}:")) && !ids.contains(v) {
                    ids.push(*v);
                }
            }
            for id in ids {
                let Some(p) = cache.pets.get(&id) else {
                    continue;
                };
                if pets.len() >= 10 {
                    break;
                }
                let look = if p.skin > 0 && !crate::online::object_name(files, p.skin).is_empty() {
                    p.skin
                } else {
                    p.kind
                };
                let mut j = Map::new();
                j.insert("id".into(), json!(id));
                let kind = crate::online::object_name(files, look);
                j.insert(
                    "kind".into(),
                    json!(if kind.is_empty() {
                        "Pet".to_string()
                    } else {
                        kind
                    }),
                );
                if look > 0 {
                    j.insert("look".into(), json!(look));
                }
                let r = crate::pets::rarity_name(p.rarity);
                if !r.is_empty() {
                    j.insert("rarity".into(), json!(r));
                }
                if p.max_level > 0 {
                    j.insert("max".into(), json!(p.max_level));
                }
                let ab: Vec<Value> = (0..3)
                    .filter(|k| p.ability_level[*k] >= 0)
                    .map(|k| json!({"name": crate::pets::ability_name(p.ability_type[k], k), "lvl": p.ability_level[k]}))
                    .collect();
                if !ab.is_empty() {
                    j.insert("abilities".into(), json!(ab));
                }
                let mut with: Vec<String> = Vec::new();
                for (k, v) in &cache.of_char {
                    let Some(cid) = k
                        .strip_prefix(&format!("{key}:"))
                        .and_then(|c| c.parse::<i32>().ok())
                    else {
                        continue;
                    };
                    if *v != id {
                        continue;
                    }
                    if let Some(c) = saved.iter().find(|c| c.char_id == cid) {
                        let n = crate::online::object_name(files, c.class_type);
                        if !n.is_empty() && !with.contains(&n) {
                            with.push(n);
                        }
                    }
                }
                if !with.is_empty() {
                    j.insert("with".into(), json!(with.join(", ")));
                }
                pets.push(Value::Object(j));
            }
        }
        o.extras(&mut me, files, &key, &exalts, &skins, &pets, wall);
        let info = crate::info::Info(files);
        o.graves(
            &mut me,
            files,
            |t| wbp_core::roster::is_grave(&info, t),
            wall,
        );
        o.classes(&mut me, files, wall);
        if pup.roster.party_size() > 0 {
            me.insert("party".into(), json!(pup.roster.party_size()));
            me.insert("pmax".into(), json!(pup.roster.party_max));
        }
        // guildmates in view now, and those who walked past since the last report
        let guild = pup.you.guild().trim().to_string();
        let mut seen: Vec<Value> = Vec::new();
        let mut done = std::collections::HashSet::new();
        done.insert(name.to_lowercase());
        let passed = pup.players.take_passed();
        if !guild.is_empty() {
            let in_view: Vec<Thing> = pup.players.in_view().cloned().collect();
            for t in &in_view {
                let n = t.name();
                if n.is_empty() || t.text(stat::GUILD).trim() != guild {
                    continue;
                }
                if done.insert(n.to_lowercase()) {
                    let mut one = Map::new();
                    one.insert("name".into(), json!(n));
                    if t.object_type > 0 {
                        one.insert("cls".into(), json!(name_of(t.object_type)));
                    }
                    o.note_class(t.object_type);
                    if !where_.is_empty() {
                        one.insert("map".into(), json!(where_));
                    }
                    o.looks(&mut one, t, files, wall);
                    seen.push(Value::Object(one));
                }
                if seen.len() >= 40 {
                    break;
                }
            }
            for p in passed.iter().rev() {
                if seen.len() >= 40 {
                    break;
                }
                if p.guild != guild || !done.insert(p.name.to_lowercase()) {
                    continue;
                }
                let mut one = Map::new();
                one.insert("name".into(), json!(p.name));
                if p.class_type > 0 {
                    one.insert("cls".into(), json!(name_of(p.class_type)));
                }
                o.note_class(p.class_type);
                let m = if p.map.is_empty() {
                    where_.clone()
                } else {
                    crate::online::place_label(&p.map)
                };
                if !m.is_empty() {
                    one.insert("map".into(), json!(m));
                }
                seen.push(Value::Object(one));
            }
        }
        let mut out = Map::new();
        out.insert("me".into(), Value::Object(me));
        if !seen.is_empty() {
            out.insert("seen".into(), Value::Array(seen));
        }
        Some((Value::Object(out).to_string(), name))
    }

    /// The last bags, and waits for the posts still being made.
    pub fn finish(&mut self) {
        self.poll(i64::MAX);
        // the runs in progress end (saved as the Java pup saves them when it closes), and the last snapshots
        let files = self.items.clone();
        for a in 0..self.pups.len() {
            self.pups[a].dps.flush(&crate::info::Info(files.get()));
            self.track(a, &Packet::Other(0), 0);
            self.closing = true;
            self.track_history(a, &Packet::Other(0));
            self.closing = false;
            self.snapshots(a, 0, true);
        }
        self.say_offline();
        for p in [self.posting.take(), self.parked.take()]
            .into_iter()
            .flatten()
        {
            drop(p.jobs);
            let _ = p.thread.join();
        }
    }

    /// True the first time a death is seen in the last 90 s (the same person can die again soon, on a new character).
    fn first_death(&mut self, name: &str, now: i64) -> bool {
        self.deaths_posted.retain(|_, at| now - *at <= 90_000);
        let key = name.to_lowercase();
        if self.deaths_posted.contains_key(&key) {
            return false;
        }
        self.deaths_posted.insert(key, now);
        true
    }

    /// Posts (or saves) a death, on the posting thread. `mine`: your own (with its gear for Biscuit's /upe board).
    fn post_death(&self, d: wbp_post::death::Death, char_id: i32, mine: bool) {
        let Some(p) = &self.posting else { return };
        if !p.cfg.deaths {
            return;
        }
        let url = wbp_post::links::post_url(
            &p.settings,
            p.settings
                .get("deaths.url")
                .map(String::as_str)
                .unwrap_or(""),
            Some("deaths"),
        );
        let (items, save, saved, sink) = (
            self.items.clone(),
            p.cfg.save.clone(),
            p.saved.clone(),
            self.sink.clone(),
        );
        let job = move |poster: &wbp_post::send::Poster| {
            let game = items.get();
            let post = wbp_post::death::death_items(&d, game.map(|g| &g.items));
            let class_name = game
                .and_then(|g| g.items.object(d.class_type))
                .map(|o| {
                    if o.display.is_empty() {
                        o.id_name.clone()
                    } else {
                        o.display.clone()
                    }
                })
                .unwrap_or_default();
            let sprites: Vec<_> = post
                .iter()
                .map(|i| game.and_then(|g| g.sprite(i.id)))
                .collect();
            // the character as they looked (Java 2.34.54): their skin and dyes, else the plain class
            let class =
                game.and_then(|g| g.look_sprite(d.class_type, d.look[0], d.look[1], d.look[2]));
            let cards: Vec<wbp_post::card::CardItem> = post
                .iter()
                .zip(&sprites)
                .map(|(i, s)| wbp_post::card::CardItem {
                    item: i,
                    rarity: game.map_or(wbp_items::Rarity::None, |g| g.items.info(i.id).rarity),
                    sprite: s.as_deref(),
                })
                .collect();
            let pic = wbp_post::card::death_png(class.as_deref(), &cards);
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|t| t.as_secs())
                .unwrap_or(0) as i64;
            let json = wbp_post::death::death_json(
                &d,
                now,
                (now as usize).wrapping_mul(2654435761) >> 7,
                pic.is_some(),
            );
            let gear_query = if mine {
                let cls = (!class_name.is_empty()).then_some(class_name.as_str());
                wbp_post::links::death_gear(&url, &d.name, char_id, cls, &d.gear)
            } else {
                String::new()
            };
            let target = wbp_post::death::death_target(&url, &d, &class_name, &gear_query);
            let files: Vec<(String, Vec<u8>)> = pic
                .into_iter()
                .map(|p| ("death.png".to_string(), p))
                .collect();
            if let Some(dir) = save {
                let n = saved.fetch_add(1, Ordering::Relaxed) + 1;
                let base = format!(
                    "{n:03} death {}",
                    d.name
                        .replace(|c: char| !c.is_alphanumeric() && c != ' ', "_")
                );
                let _ = std::fs::write(dir.join(format!("{base}.json")), &json);
                for (name, data) in &files {
                    let _ = std::fs::write(dir.join(format!("{base} {name}")), data);
                }
                sink(Event::Note(format!(
                    "(saved the death post to {})",
                    dir.join(format!("{base}.json")).display()
                )));
            }
            if wbp_post::message::is_valid_url(&url) {
                poster.post(&target, &json, &files, "death");
            }
        };
        let _ = p.jobs.send(Box::new(job));
    }

    /// Posts (or saves) a bag of a colour being posted, on the posting thread.
    fn post(&self, d: &Delivery) {
        let Some(p) = &self.posting else { return };
        let items = d.drop.items();
        let shiny = |id: i32| self.items.get().is_some_and(|g| g.items.is_shiny(id));
        let min = p.cfg.min_rarity;
        // "Shiny only" takes a shiny from a bag of any colour
        let any_shiny = items.iter().any(|(id, _)| shiny(*id));
        if !p.cfg.kinds.contains(&d.drop.kind) && !(min == SHINY_ONLY && any_shiny) {
            return;
        }
        // "Contest only": bag posts take a break while there's a UPE character
        if self.upe.as_ref().is_some_and(|u| {
            let p = u.contest.as_ref().map_or(&u.props, |c| &c.p);
            p.get("contest.only").map(String::as_str) == Some("true")
                && p.get("contest.on").map(String::as_str) == Some("true")
                && p.get("contest.charId")
                    .and_then(|v| v.trim().parse::<i32>().ok())
                    .is_some_and(|id| id >= 0)
        }) {
            return;
        }
        // where bags go: the /pup link in any box (Biscuit's loot channels, kind=bags), else the bag webhook
        let bag_url = Self::bag_url(p);
        let rare_enough = match min {
            0 => true,
            SHINY_ONLY => any_shiny,
            m => items
                .iter()
                .any(|(_, r)| *r != Rarity::None && *r as u8 >= m),
        };
        if !rare_enough {
            if bag_url.is_some() {
                self.note(if min == SHINY_ONLY {
                    "*sniffs* no shiny item in it, so it stays off Discord.".to_string()
                } else {
                    format!(
                        "*sniffs* nothing {} or better in it, so it stays off Discord.",
                        Rarity::ALL[min.min(4) as usize].label()
                    )
                });
            }
            return;
        }
        let (drop, items, sink) = (d.drop.clone(), self.items.clone(), self.sink.clone());
        let (url, mention, save, saved) = (
            bag_url,
            p.cfg.mention.clone(),
            p.cfg.save.clone(),
            p.saved.clone(),
        );
        let shoot = p.cfg.screenshot;
        let enchant_discord = self.alerts.discord;
        let job = move |poster: &wbp_post::send::Poster| {
            let dropped_at = drop.seen_ms / 1000;
            let extras = wbp_post::message::Extras {
                detail: drop
                    .enchant_alert
                    .as_ref()
                    .filter(|_| enchant_discord)
                    .map(|l| format!("\u{2728} **Enchant you wanted:** {l}")),
                ..Default::default()
            };
            // the game as it is now, straight after the bag
            let shot = if shoot {
                match wbp_post::shot::capture() {
                    Ok(j) => Some(j),
                    Err(why) => {
                        sink(Event::Note(format!(
                            "(*tilts head* no game picture this time: {why}.)"
                        )));
                        None
                    }
                }
            } else {
                None
            };
            let (json, files) = wbp_post::bag_post(
                &drop,
                dropped_at,
                items.get(),
                mention.as_deref(),
                &extras,
                shot,
            );
            let what = format!("{} bag", drop.kind.name());
            if let Some(dir) = save {
                let n = saved.fetch_add(1, Ordering::Relaxed) + 1;
                let base = format!("{n:03} {}", drop.kind.name());
                let _ = std::fs::write(dir.join(format!("{base}.json")), &json);
                for (name, data) in &files {
                    let _ = std::fs::write(dir.join(format!("{base} {name}")), data);
                }
                sink(Event::Note(format!(
                    "(saved the {what} post to {})",
                    dir.join(format!("{base}.json")).display()
                )));
            }
            if let Some(url) = url {
                poster.post(&url, &json, &files, &what);
            }
        };
        let _ = p.jobs.send(Box::new(job));
    }

    /// The contest's settings: written to its file, or (with none) what changed reported to the window.
    /// Where bag posts go, as the Java's `postUrl("", null)`: none if no good link is saved.
    fn bag_url(p: &Posting) -> Option<String> {
        let u = wbp_post::links::post_url(&p.settings, "", None);
        wbp_post::message::is_valid_url(&u).then_some(u)
    }

    fn save_upe(&mut self) {
        let Some(u) = self.upe.as_mut() else { return };
        let p = u.contest.as_ref().map_or(&u.props, |c| &c.p).clone();
        match &u.props_file {
            Some(f) => {
                let _ = crate::Settings {
                    path: f.clone(),
                    map: p,
                }
                .save();
            }
            None => {
                let changed: std::collections::BTreeMap<String, Option<String>> = p
                    .iter()
                    .filter(|(k, v)| k.starts_with("contest.") && u.saved.get(*k) != Some(*v))
                    .map(|(k, v)| (k.clone(), Some(v.clone())))
                    .chain(
                        u.saved
                            .keys()
                            .filter(|k| k.starts_with("contest.") && !p.contains_key(*k))
                            .map(|k| (k.clone(), None)),
                    )
                    .collect();
                u.saved = p;
                if !changed.is_empty() {
                    self.emit(Event::UpeSettings(changed));
                }
            }
        }
    }

    /// The character you're on becomes the UPE character (once, when asked to).
    fn upe_pick(&mut self, a: usize) {
        if !self.upe.as_ref().is_some_and(|u| u.pick) {
            return;
        }
        let you = &self.pups[a].you;
        let (Some(t), char_id) = (you.me.clone(), you.char_id) else {
            return;
        };
        let name = t.name();
        if name.is_empty() || char_id < 0 {
            return;
        }
        let account = self.router.accounts[a].key.clone().unwrap_or_default();
        // 2.34.68: only a fresh character can start a run
        let level = t.int(wbp_core::players::stat::LEVEL).unwrap_or(-1);
        let fame = t.int(wbp_core::players::stat::FAME).unwrap_or(-1);
        let newest = self
            .data_dir
            .as_ref()
            .map(|d| wbp_core::characters::read_chars(&d.join("character-items.txt")))
            .unwrap_or_default()
            .iter()
            .filter(|c| c.account == account)
            .map(|c| c.char_id)
            .max()
            .unwrap_or(-1);
        let worn: Vec<(String, String)> = t
            .gear()
            .iter()
            .filter(|id| **id > 0)
            .map(|id| {
                let i = self.item(*id, wbp_core::enchant::Rarity::None);
                let name = i.name.clone().unwrap_or_else(|| id.to_string());
                (i.badge, name)
            })
            .collect();
        let why = wbp_upe::contest::fresh_problems(level, fame, char_id, newest, &worn);
        let Some(c) = self.contest() else { return };
        let cls = wbp_upe::contest::object_name(c.items(), t.object_type);
        let mut said = None;
        let mut refused = None;
        if c.char_id() != char_id && !why.is_empty() {
            refused = Some(why);
        } else if c.char_id() != char_id {
            let fresh = if level < 0 {
                String::new()
            } else {
                format!("level {level}, {} fame", fame.max(0))
            };
            c.pick_fresh(&account, char_id, &name, &cls, &fresh);
            said = Some(format!("UPE: a new run for {}", c.who()));
        }
        if let Some(s) = said {
            self.emit(Event::Upe(s));
        }
        if let Some(why) = refused {
            self.emit(Event::UpeNotFresh(why));
        }
        self.upe.as_mut().unwrap().pick = false;
        self.save_upe();
    }

    /// Where UPE posts go: the contest's webhook, else the Biscuit link (kind=upe); "" when only saving them.
    fn upe_url(&self) -> Option<String> {
        let p = self.posting.as_ref()?;
        let mut settings: HashMap<String, String> = p.settings.clone();
        if let Some(w) = self.upe.as_ref().and_then(|u| {
            u.contest
                .as_ref()
                .map_or(u.props.get("contest.webhook"), |c| {
                    c.p.get("contest.webhook")
                })
        }) {
            settings.insert("contest.webhook".into(), w.clone());
        }
        let url = wbp_post::links::upe_url(&settings);
        (!url.is_empty() || p.cfg.save.is_some()).then_some(url)
    }

    /// The UPE link with what the character wears (for Biscuit's /upe board), or none.
    fn upe_target(&self, a: usize) -> Option<String> {
        let url = self.upe_url()?;
        let you = &self.pups[a].you;
        let Some(t) = &you.me else { return Some(url) };
        let rarity = t.gear_data().map(|data| {
            let gear = t.gear();
            [0, 1, 2, 3].map(|i| {
                if gear[i] <= 0 {
                    return 0;
                }
                match wbp_core::enchant::slots(data.get(i).map(String::as_str)) {
                    Some(s) if !s.is_empty() && s.len() <= 4 => s.len() as i32,
                    _ => 0,
                }
            })
        });
        let cls = self
            .items
            .get()
            .map(|g| wbp_upe::contest::object_name(&g.items, t.object_type))
            .unwrap_or_default();
        let cls = (t.object_type > 0 && !cls.is_empty()).then_some(cls.as_str());
        Some(wbp_post::links::with_gear(
            &url,
            &t.name(),
            &t.gear(),
            rarity.as_ref(),
            you.char_id,
            cls,
        ))
    }

    fn send_json(
        &self,
        url: String,
        json: String,
        files: Vec<(String, Vec<u8>)>,
        what: &'static str,
    ) {
        let Some(p) = &self.posting else { return };
        let (save, saved) = (p.cfg.save.clone(), p.saved.clone());
        let _ = p
            .jobs
            .send(Box::new(move |poster: &wbp_post::send::Poster| {
                if let Some(dir) = save {
                    let n = saved.fetch_add(1, Ordering::Relaxed) + 1;
                    let _ = std::fs::write(dir.join(format!("{n:03} {what}.json")), &json);
                    for (name, data) in &files {
                        let _ = std::fs::write(dir.join(format!("{n:03} {what} {name}")), data);
                    }
                }
                if wbp_post::message::is_valid_url(&url) {
                    poster.post(&url, &json, &files, what);
                }
            }));
    }

    fn upe_lines(&self, log: &[String]) {
        for l in log {
            self.emit(Event::Upe(l.clone()));
        }
    }

    /// A bag, for the UPE.
    fn upe_bag(&mut self, a: usize, d: &Delivery) {
        let you = &self.pups[a].you;
        let (class, playing) = (you.me.as_ref().map_or(-1, |t| t.object_type), you.char_id);
        let names: Vec<String> = match self.items.get() {
            Some(g) => d
                .drop
                .items()
                .iter()
                .map(|(id, _)| g.items.info(*id).name)
                .collect(),
            None => return,
        };
        let Some(c) = self.contest() else { return };
        // (the boss that died just before isn't tracked yet: no Umi bonus)
        let o = wbp_upe::flow::bag(c, &d.drop, None, class, playing, &names);
        self.upe_lines(&o.log);
        if !o.log.is_empty() {
            self.save_upe();
        }
        let (Some((note, detail)), Some(url)) = (o.bag_post, self.upe_target(a)) else {
            return;
        };
        let Some(p) = &self.posting else { return };
        let (drop, items, shoot, save, saved) = (
            d.drop.clone(),
            self.items.clone(),
            p.cfg.screenshot,
            p.cfg.save.clone(),
            p.saved.clone(),
        );
        let _ = p
            .jobs
            .send(Box::new(move |poster: &wbp_post::send::Poster| {
                let extras = wbp_post::message::Extras {
                    note: Some(note),
                    detail: Some(detail),
                    ..Default::default()
                };
                let shot = if shoot {
                    wbp_post::shot::capture().ok()
                } else {
                    None
                };
                let (json, files) = wbp_post::bag_post(
                    &drop,
                    drop.seen_ms / 1000,
                    items.get(),
                    None,
                    &extras,
                    shot,
                );
                if let Some(dir) = save {
                    let n = saved.fetch_add(1, Ordering::Relaxed) + 1;
                    let _ = std::fs::write(
                        dir.join(format!("{n:03} UPE {} bag.json", drop.kind.name())),
                        &json,
                    );
                    for (name, data) in &files {
                        let _ = std::fs::write(
                            dir.join(format!("{n:03} UPE {} bag {name}", drop.kind.name())),
                            data,
                        );
                    }
                }
                if wbp_post::message::is_valid_url(&url) {
                    poster.post(&url, &json, &files, "UPE bag");
                }
            }));
    }

    /// An item you're carrying went up in rarity: the UPE adds the difference.
    fn upe_upgrade(&mut self, a: usize, item: i32, to: Rarity) {
        let you = &self.pups[a].you;
        let (class, playing) = (you.me.as_ref().map_or(-1, |t| t.object_type), you.char_id);
        let Some(c) = self.contest() else { return };
        let it = wbp_upe::It::of(c.items(), item, Rarity::None);
        let o = wbp_upe::flow::upgrade(c, &it, class, playing, to);
        self.upe_lines(&o.log);
        if let Some(json) = o.json {
            self.save_upe();
            if let Some(url) = self.upe_target(a) {
                self.send_json(url, json, vec![], "upgrade post");
            }
        }
    }

    /// A Forge craft waiting for its rarity: checks it, and counts it once it's known (or after 8 tries).
    fn forge_check(&mut self, a: usize, now: i64) {
        let pup = &mut self.pups[a];
        let Some((item, slot, soul, before, due, tries)) = pup.forge_wait.clone() else {
            return;
        };
        if now < due {
            return;
        }
        let e = wbp_upe::flow::forged_enchant(item, Some(&before), pup.you.me.as_ref(), slot);
        if e == Rarity::None && tries + 1 < 8 {
            pup.forge_wait = Some((item, slot, soul, before, now + 1000, tries + 1));
            return;
        }
        pup.forge_wait = None;
        let (class, playing) = (
            pup.you.me.as_ref().map_or(-1, |t| t.object_type),
            pup.you.char_id,
        );
        let Some(c) = self.contest() else { return };
        let it = wbp_upe::It::of(c.items(), item, e);
        let o = wbp_upe::flow::craft(c, &it, class, playing, soul);
        self.upe_lines(&o.log);
        if !o.log.is_empty() {
            self.save_upe();
        }
        if let (Some(json), Some(url)) = (o.json, self.upe_target(a)) {
            self.send_json(url, json, vec![], "forge post");
        }
    }

    /// Your character died: if it's the UPE character, the run is over and its total is posted (with a picture).
    fn upe_died(&mut self, char_id: i32, playing: i32, killed_by: &str) {
        let Some(c) = self.contest() else { return };
        let (log, over) = wbp_upe::flow::died(c, char_id, playing, killed_by, "");
        self.upe_lines(&log);
        if !over {
            return;
        }
        self.save_upe();
        let c = self.upe.as_ref().unwrap().contest.as_ref().unwrap();
        self.emit(Event::UpeTotal { points: c.total() });
        // "Add a game picture to my RIP post" (on unless turned off, as the Java's)
        let with_shot = c.p.get("contest.ripShot").map(String::as_str) != Some("false");
        let Some(url) = self.upe_url() else { return };
        let shot = if with_shot {
            wbp_post::shot::capture().ok()
        } else {
            None
        };
        let json = c.summary_json(true, shot.is_some());
        let files = shot
            .map(|s| vec![("game.jpg".to_string(), s)])
            .unwrap_or_default();
        self.send_json(url, json, files, "contest total");
    }

    fn show_bags(&mut self, a: usize, bags: Vec<Delivery>) {
        let account = self.account(a);
        // a dungeon boss's Mark in your bag proves the boss died (Java 2.34.67)
        if let Some(g) = self.items.get() {
            for d in &bags {
                let pup = &self.pups[a];
                let mark = d.drop.items().iter().any(|(id, _)| {
                    g.items.info(*id).name.starts_with("Mark of ")
                        && !pup.bags.dropped_recently(*id, d.drop.seen_ms)
                });
                if mark && crate::fame_dungeons::dungeon_of(&d.drop.map_name).is_some() {
                    self.pups[a].mark_map = Some(d.drop.map_name.clone());
                }
            }
        }
        for mut d in bags {
            let codes = d.drop.codes();
            let items: Vec<ItemLine> = d
                .drop
                .items()
                .iter()
                .zip(
                    codes
                        .iter()
                        .map(String::as_str)
                        .chain(std::iter::repeat("")),
                )
                .map(|((id, r), code)| ItemLine {
                    key: if code.is_empty() {
                        String::new()
                    } else {
                        self.key_text(code)
                    },
                    ..self.item(*id, *r)
                })
                .collect();
            // a Divine item, in any bag (Java 2.34.66): said in the diary
            let divine: Vec<&str> = items
                .iter()
                .filter(|i| i.rarity == wbp_core::enchant::Rarity::Divine)
                .map(|i| i.name.as_deref().unwrap_or("an item"))
                .collect();
            if !divine.is_empty() {
                let shown = d
                    .drop
                    .quiet
                    .clone()
                    .unwrap_or_else(|| d.drop.kind.name().to_string());
                let line = format!(
                    "*gasps* a Divine item! {} ({} bag{}).",
                    divine.join(", "),
                    shown.to_lowercase(),
                    if d.drop.map_name.is_empty() {
                        String::new()
                    } else {
                        format!(", {}", d.drop.map_name)
                    }
                );
                self.emit(Event::Note(line));
            }
            // a shiny in any bag: said in the diary (Java's `host.shiny`)
            let shinies: Vec<&str> = items
                .iter()
                .filter(|i| i.shiny)
                .map(|i| i.name.as_deref().unwrap_or("an item"))
                .collect();
            if !shinies.is_empty() {
                let map = if d.drop.map_name.is_empty() {
                    "?"
                } else {
                    d.drop.map_name.as_str()
                };
                self.emit(Event::Note(format!(
                    "*sparkly zoomies* SHINY! {} in {map}!",
                    shinies.join(", ")
                )));
            }
            // an enchant you wanted (Java 2.34.63)
            let wanted = self.wanted(&d.drop, &items);
            if let Some(m) = &wanted {
                let line = m.line();
                let shown = match &d.drop.quiet {
                    Some(q) => format!(
                        "*sniff sniff* an enchant you wanted: {line} (in a {} bag{})",
                        q.to_lowercase(),
                        if d.drop.map_name.is_empty() {
                            String::new()
                        } else {
                            format!(", {}", d.drop.map_name)
                        }
                    ),
                    None => format!("*ears perk up* an enchant you wanted: {line}!"),
                };
                self.emit(Event::Note(shown));
                self.emit(Event::EnchantWanted {
                    account,
                    line: line.clone(),
                    sound: m.rule.sound.clone(),
                    quiet: d.drop.quiet.is_some(),
                });
                if d.drop.quiet.is_none() {
                    d.drop.enchant_alert = Some(line);
                }
            }
            // every bag (not the quiet ones) into the Java pup's loot-log.txt, for Total loot
            if d.drop.quiet.is_none() {
                if let Some(dir) = &self.log_dir() {
                    let you = &self.pups[a].you;
                    let codes = d.drop.codes();
                    let e = wbp_core::lootlog::Entry {
                        at: wall_ms() / 1000,
                        kind: Some(d.drop.kind),
                        account: self.router.accounts[a].key.clone().unwrap_or_default(),
                        map: d.drop.map_name.clone(),
                        items: items.iter().map(|i| i.id).collect(),
                        rarity: items.iter().map(|i| i.rarity as i32).collect(),
                        enchants: codes
                            .iter()
                            .map(|c| {
                                wbp_core::enchant::slots((!c.is_empty()).then_some(c.as_str()))
                                    .unwrap_or_default()
                                    .into_iter()
                                    .filter(|t| *t >= -1)
                                    .collect()
                            })
                            .collect(),
                        char_class: you.me.as_ref().map_or(-1, |t| t.object_type),
                        char_id: you.char_id,
                        enemy: String::new(),
                        seasonal: you
                            .me
                            .as_ref()
                            .and_then(|t| t.int(wbp_core::characters::stat::SEASONAL))
                            .map_or(-1, |v| (v != 0) as i32),
                    };
                    wbp_core::lootlog::add(&dir.join("loot-log.txt"), &e);
                    self.emit(Event::Saved("loot"));
                }
            }
            if d.drop.quiet.is_some() {
                // not posted, logged or counted: only looked inside
                self.emit(Event::QuietBag {
                    account,
                    drop: d.drop,
                    items,
                });
                continue;
            }
            // the pup didn't see you arrive (started, or listening again, mid-dungeon): guess the place from the items
            let names = items.iter().filter_map(|i| i.name.as_deref());
            self.pups[a].bags.guess_place(&mut d.drop, names);
            self.post(&d);
            self.upe_bag(a, &d);
            self.emit(Event::Bag {
                account,
                drop: d.drop,
                items,
            });
        }
    }
}

/// The settings file the UPE keeps, read as Java's `Properties` (older "key=value" files read the same).
pub fn load_props(file: &Path) -> wbp_upe::Props {
    crate::Settings::load(file).0.map
}

/// The wall clock (ms), for what's saved.
fn wall_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
