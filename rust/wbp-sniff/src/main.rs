//! White Bag Puppy (Rust), so far: watches the game and logs where you are, your character, every loot bag that drops
//! with its items (a full bag and its overflow as one), your UPE upgrades, and deaths (yours and your guild's). Each
//! game account's packets are kept apart. No window yet.
//!
//!     wbp-sniff                       watch live (needs Npcap on Windows, libpcap elsewhere; run as admin/root)
//!     wbp-sniff --record play.pcap    watch live and keep a recording of the game traffic
//!     wbp-sniff --replay play.pcap    read a recording instead
//!     wbp-sniff --scrub old.pcap new.pcap   blank the login in a recording made before recordings did that
//!     wbp-sniff --items [list.txt]    read the game's items, and write them all to a list
//!     wbp-sniff --items list.txt --compare-xml <WhiteBagPuppy>\assets\xml
//!                                     also check the game files read the same as the Java pup's copy of them
//!     wbp-sniff --webhook <Discord webhook or Biscuit link>   post bags (white ones, or --bags red,orange,... or all;
//!                                     --mention <your Discord id> to be pinged)
//!                                     deaths (yours and your guild's) go there too, or to --deaths <link>; --no-deaths;
//!                                     --screenshot puts a picture of the game under bag posts (Windows)
//!     wbp-sniff --save-posts posts    save each bag's post (its message and pictures) to a folder instead, to look at
//!     wbp-sniff --upe                 the UPE contest on (upe.properties, upe-contest.txt): bags, upgrades and Forge
//!                                     crafts on the UPE character score; its posts go to --upe-webhook <link> or the
//!                                     Biscuit link; --upe-pick makes the character you're on the UPE character
//!     wbp-sniff --sprites <WhiteBagPuppy folder>
//!                                     check the sprites read from the game files match the Java pup's copies
//!                                     (assets\sprites, assets\flatbuffer), and write a few to sprites-check\
//!
//! Item names come from the game's own files (`resources.assets`), found where the game installs, or given with
//! `--game <file or folder>`.
//!
//! Recordings have the login in each HELLO blanked and the PC's own addresses replaced (see `wbp_net::scrub`), so
//! they're safe to share.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use wbp_core::bags::{BagKind, BagTracker, Delivery};
use wbp_core::deaths;
use wbp_core::enchant::Rarity;
use wbp_core::players::{stat, Me, Players};
use wbp_core::router::{Routed, Router};
use wbp_core::upgrades::MyUpgrades;
use wbp_items::{GameFiles, Items};
use wbp_net::live::Pcap;
use wbp_net::pcapfile;
use wbp_net::scrub::Scrubber;
use wbp_net::wire;
use wbp_net::{NetEvent, Tracker};
use wbp_proto::packets::Packet;
use wbp_proto::stream::Event;

/// One of the pup's accounts: its bags, its character's upgrades, and where it is.
struct Pup {
    bags: BagTracker,
    me: MyUpgrades,
    name: String,
    /// your character's stats, and the other players in view (for death posts)
    you: Me,
    players: Players,
    /// a Forge request sent: Soul Fire offered, the item asked for, your slots before
    forge_ask: Option<(bool, i32, Vec<i32>)>,
    /// a craft made, waiting for its rarity: item, slot, Soul Fire, slots before, next check, checks so far
    forge_wait: Option<(i32, i32, bool, Vec<i32>, i64, u32)>,
}

impl Pup {
    /// With the game files (once read) saying which objects are players.
    fn with_files(files: &Arc<OnceLock<GameFiles>>) -> Pup {
        let mut p = Pup::new();
        let files = files.clone();
        p.players.is_player =
            Box::new(move |t| match files.get().and_then(|g| g.items.object(t)) {
                Some(o) if !o.class.is_empty() => o.class.eq_ignore_ascii_case("Player"),
                _ => wbp_core::players::CLASSES.contains(&t),
            });
        p
    }

    fn new() -> Pup {
        let mut bags = BagTracker::new();
        bags.watched = BagKind::ALL.into(); // the logger shows every bag
        Pup {
            bags,
            me: MyUpgrades::new(),
            name: String::new(),
            you: Me::new(),
            players: Players::new(),
            forge_ask: None,
            forge_wait: None,
        }
    }
}

#[derive(Default)]
struct Game {
    router: Router,
    pups: Vec<Pup>,
    /// each connection's game server
    servers: HashMap<u32, String>,
    packets: u64,
    /// the game's items and sprites, once read (in the background, so watching starts straight away)
    items: Arc<OnceLock<GameFiles>>,
    /// where bags are posted, if anywhere
    posting: Option<Posting>,
    /// deaths already posted (name -> when), so the same death isn't posted twice
    deaths_posted: HashMap<String, i64>,
    /// the UPE contest, if it's on
    upe: Option<Upe>,
}

/// The UPE contest: its settings (kept in upe.properties) and run (upe-contest.txt, as the Java pup's).
struct Upe {
    contest: Option<wbp_upe::Contest>,
    props: wbp_upe::Props,
    props_file: PathBuf,
    run_file: PathBuf,
    /// make the character being played the UPE character once it loads
    pick: bool,
}

impl Upe {
    /// The settings file: "key=value" lines.
    fn load(file: &std::path::Path) -> wbp_upe::Props {
        let mut p = wbp_upe::Props::new();
        if let Ok(t) = std::fs::read_to_string(file) {
            for l in t.lines() {
                if let Some((k, v)) = l.split_once('=') {
                    if !k.starts_with('#') {
                        p.insert(k.trim().to_string(), v.to_string());
                    }
                }
            }
        }
        p
    }

    fn save(&self) {
        let p = self.contest.as_ref().map_or(&self.props, |c| &c.p);
        let text: String = p
            .iter()
            .map(|(k, v)| format!("{k}={}\n", v.replace('\n', " ")))
            .collect();
        let _ = std::fs::write(&self.props_file, text);
    }
}

/// Posting bags: to a webhook or Biscuit link, or saved to a folder to look at.
struct Posting {
    /// the links, as the pup's settings ("webhook.url", "deaths.url")
    settings: HashMap<String, String>,
    deaths: bool,
    /// a picture of the game under bag posts (live only)
    screenshot: bool,
    url: Option<String>,
    mention: Option<String>,
    save: Option<PathBuf>,
    kinds: std::collections::HashSet<BagKind>,
    jobs: std::sync::mpsc::Sender<wbp_post::send::Job>,
    thread: std::thread::JoinHandle<()>,
    saved: Arc<std::sync::atomic::AtomicUsize>,
}

impl Game {
    fn new(items: Arc<OnceLock<GameFiles>>) -> Game {
        Game {
            pups: vec![Pup::with_files(&items)],
            items,
            ..Default::default()
        }
    }

    /// "[account 2] " when more than one game account has turned up.
    fn who(&self, a: usize) -> String {
        if self.pups.len() > 1 {
            format!("[account {}] ", a + 1)
        } else {
            String::new()
        }
    }

    fn item(&self, id: i32, rarity: Rarity) -> String {
        let r = if rarity == Rarity::None {
            String::new()
        } else {
            format!(" ({})", rarity.label())
        };
        match self.items.get().map(|g| &g.items) {
            Some(k) => {
                let info = k.info(id);
                let shiny = if k.is_shiny(id) { " ✨" } else { "" };
                if info.badge.is_empty() {
                    format!("{}{shiny}{r}", info.name)
                } else {
                    format!("{} [{}]{shiny}{r}", info.name, info.badge)
                }
            }
            None => format!("{id}{r}"),
        }
    }

    fn packet(&mut self, conn: u32, incoming: bool, kind: u8, payload: &[u8], now: i64) {
        self.packets += 1;
        let p = match Packet::decode(kind, payload) {
            Ok(Packet::Other(_)) => return,
            Ok(p) => p,
            Err(e) => {
                if incoming {
                    eprintln!("  couldn't read a type {kind} packet: {e}");
                }
                return;
            }
        };
        let ip = self.servers.get(&conn).cloned().unwrap_or_default();
        for r in self.router.packet(conn, &ip, p) {
            match r {
                Routed::NewAccount(_) => self.pups.push(Pup::with_files(&self.items)),
                Routed::Playing(a) => {
                    if self.pups.len() > 1 || a > 0 {
                        let label = self.router.accounts[a].label.clone().unwrap_or_default();
                        println!("Now playing on account {} {label}", a + 1);
                    }
                }
                Routed::Log(l) => eprintln!("({l})"),
                Routed::Packet {
                    account, packet, ..
                } => self.handle(account, &packet, now),
            }
        }
        self.poll(now);
    }

    fn handle(&mut self, a: usize, p: &Packet, now: i64) {
        let who = self.who(a);
        let pup = &mut self.pups[a];
        let mut bags = Vec::new();
        let mut ups = Vec::new();
        match p {
            Packet::MapInfo(m) => {
                pup.bags.map_info(m);
                let (mods, grade) = m.modifier_parts();
                let mods: Vec<String> = mods
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect();
                println!(
                    "{who}Entered {}{}{}",
                    pup.bags.map_name(),
                    if mods.is_empty() {
                        String::new()
                    } else {
                        format!(" (modifiers: {})", mods.join("; "))
                    },
                    grade.map(|g| format!(" grade {g}")).unwrap_or_default()
                );
            }
            Packet::CreateSuccess(c) => {
                pup.bags.create_success(c);
                pup.me.create_success(c);
                pup.you.create_success(c);
                pup.players.create_success(c);
                println!(
                    "{who}Playing character #{} (object {})",
                    c.char_id, c.object_id
                );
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
                let bonuses = if d.bonuses.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", d.bonuses.join(", "))
                };
                println!(
                    "{who}Your character #{} died, killed by {}: {} fame{bonuses}",
                    d.char_id, d.killed_by, d.total_fame
                );
                // the post: what killed it and its fame, with the character as it was
                let live = pup.you.me.clone();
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
                        let level = if d.level > 0 {
                            format!(" at level {}", d.level)
                        } else {
                            String::new()
                        };
                        println!("{who}{} died{level}, killed by {}", d.name, d.killer);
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
            println!(
                "{who}Upgrade: {} in slot {} went {} -> {}",
                self.item(u.item, Rarity::None),
                u.slot,
                if u.from == Rarity::None {
                    "plain"
                } else {
                    u.from.label()
                },
                u.to.label()
            );
        }
        self.show_bags(a, bags);
    }

    /// Bags whose wait is over.
    fn poll(&mut self, now: i64) {
        for a in 0..self.pups.len() {
            let bags = self.pups[a].bags.poll(now);
            self.show_bags(a, bags);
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
        if !p.deaths {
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
        let (items, save, saved) = (self.items.clone(), p.save.clone(), p.saved.clone());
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
            let class = game.and_then(|g| {
                if d.class_type > 0 {
                    g.sprite(d.class_type)
                } else {
                    None
                }
            });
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
                let n = saved.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                let base = format!(
                    "{n:03} death {}",
                    d.name
                        .replace(|c: char| !c.is_alphanumeric() && c != ' ', "_")
                );
                let _ = std::fs::write(dir.join(format!("{base}.json")), &json);
                for (name, data) in &files {
                    let _ = std::fs::write(dir.join(format!("{base} {name}")), data);
                }
                eprintln!(
                    "(saved the death post to {})",
                    dir.join(format!("{base}.json")).display()
                );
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
        if !p.kinds.contains(&d.drop.kind) {
            return;
        }
        let (drop, items) = (d.drop.clone(), self.items.clone());
        let (url, mention, save, saved) = (
            p.url.clone(),
            p.mention.clone(),
            p.save.clone(),
            p.saved.clone(),
        );
        let shoot = p.screenshot;
        let job = move |poster: &wbp_post::send::Poster| {
            let dropped_at = drop.seen_ms / 1000;
            let extras = wbp_post::message::Extras::default();
            // the game as it is now, straight after the bag
            let shot = if shoot {
                match wbp_post::shot::capture() {
                    Ok(j) => Some(j),
                    Err(why) => {
                        eprintln!("(*tilts head* no game picture this time: {why}.)");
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
                let n = saved.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                let base = format!("{n:03} {}", drop.kind.name());
                let _ = std::fs::write(dir.join(format!("{base}.json")), &json);
                for (name, data) in &files {
                    let _ = std::fs::write(dir.join(format!("{base} {name}")), data);
                }
                eprintln!(
                    "(saved the {what} post to {})",
                    dir.join(format!("{base}.json")).display()
                );
            }
            if let Some(url) = url {
                poster.post(&url, &json, &files, &what);
            }
        };
        let _ = p.jobs.send(Box::new(job));
    }

    /// The contest, made once the game files are read.
    fn contest(&mut self) -> Option<&mut wbp_upe::Contest> {
        let upe = self.upe.as_mut()?;
        if upe.contest.is_none() {
            let g = self.items.get()?;
            let c =
                wbp_upe::Contest::new(upe.props.clone(), &upe.run_file, Arc::new(g.items.clone()));
            upe.contest = Some(c);
        }
        upe.contest.as_mut()
    }

    fn save_upe(&self) {
        if let Some(u) = &self.upe {
            u.save();
        }
    }

    /// `--upe-pick`: the character you're on becomes the UPE character (once).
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
        let Some(c) = self.contest() else { return };
        let cls = wbp_upe::contest::object_name(c.items(), t.object_type);
        if c.char_id() != char_id {
            c.pick(&account, char_id, &name, &cls);
            println!("(UPE: a new run for {})", c.who());
        }
        self.upe.as_mut().unwrap().pick = false;
        self.save_upe();
    }

    /// Where UPE posts go: --upe-webhook, else the Biscuit link (kind=upe); "" when only saving them.
    fn upe_url(&self) -> Option<String> {
        let p = self.posting.as_ref()?;
        let mut settings: std::collections::HashMap<String, String> = p.settings.clone();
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
        (!url.is_empty() || p.save.is_some()).then_some(url)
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
        let (save, saved) = (p.save.clone(), p.saved.clone());
        let _ = p
            .jobs
            .send(Box::new(move |poster: &wbp_post::send::Poster| {
                if let Some(dir) = save {
                    let n = saved.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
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
        for l in &o.log {
            println!("({l})");
        }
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
            p.screenshot,
            p.save.clone(),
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
                    let n = saved.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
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
    fn upe_upgrade(&mut self, a: usize, item: i32, to: wbp_core::enchant::Rarity) {
        let you = &self.pups[a].you;
        let (class, playing) = (you.me.as_ref().map_or(-1, |t| t.object_type), you.char_id);
        let Some(c) = self.contest() else { return };
        let it = wbp_upe::It::of(c.items(), item, wbp_core::enchant::Rarity::None);
        let o = wbp_upe::flow::upgrade(c, &it, class, playing, to);
        for l in &o.log {
            println!("({l})");
        }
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
        if e == wbp_core::enchant::Rarity::None && tries + 1 < 8 {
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
        for l in &o.log {
            println!("({l})");
        }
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
        for l in &log {
            println!("({l})");
        }
        if !over {
            return;
        }
        self.save_upe();
        let c = self.upe.as_ref().unwrap().contest.as_ref().unwrap();
        println!("(Final UPE total: {} points.)", c.total());
        let total_json = |shot: bool| c.summary_json(true, shot);
        let Some(url) = self.upe_url() else { return };
        let shot = wbp_post::shot::capture().ok();
        let json = total_json(shot.is_some());
        let files = shot
            .map(|s| vec![("game.jpg".to_string(), s)])
            .unwrap_or_default();
        self.send_json(url, json, files, "contest total");
    }

    fn show_bags(&mut self, a: usize, bags: Vec<Delivery>) {
        let who = self.who(a);
        for d in bags {
            self.post(&d);
            self.upe_bag(a, &d);
            let items: Vec<String> = d
                .drop
                .items()
                .iter()
                .map(|(id, r)| self.item(*id, *r))
                .collect();
            println!(
                "{who}{} bag in {} at ({:.1}, {:.1}): {}",
                d.drop.kind.name(),
                d.drop.map_name,
                d.drop.x,
                d.drop.y,
                if items.is_empty() {
                    "empty".to_string()
                } else {
                    items.join(", ")
                }
            );
        }
    }
}

fn run(events: &mut Vec<NetEvent>, game: &mut Game, now: i64) {
    for e in events.drain(..) {
        match e {
            NetEvent::Opened {
                conn,
                fresh,
                server,
            } => {
                let ip = format!("{}.{}.{}.{}", server[0], server[1], server[2], server[3]);
                eprintln!(
                    "[connection {conn}] to {ip} ({})",
                    if fresh {
                        "from its start"
                    } else {
                        "already going: finding the cipher"
                    }
                );
                game.servers.insert(conn, ip);
            }
            NetEvent::Stream {
                conn,
                incoming,
                event,
            } => {
                let dir = if incoming { "server" } else { "client" };
                match event {
                    Event::Synced { offset, tick } => {
                        eprintln!("[connection {conn}] {dir} side in step (keystream offset {offset}, tick {tick})")
                    }
                    other => eprintln!("[connection {conn}] {dir} side: {other:?}"),
                }
            }
            NetEvent::Gap {
                conn,
                incoming,
                gap,
            } => eprintln!(
                "[connection {conn}] {} lost {} bytes",
                if incoming { "server" } else { "client" },
                gap.missing
            ),
            NetEvent::Closed { conn } => {
                eprintln!("[connection {conn}] closed");
                game.router.closed(conn);
                game.servers.remove(&conn);
            }
            NetEvent::Packet {
                conn,
                incoming,
                frame,
            } => game.packet(conn, incoming, frame.kind, &frame.payload, now),
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|k| args.get(k + 1))
            .cloned()
    };
    let game_file = match opt("--game") {
        Some(p) => Some(
            wbp_items::game_file(std::path::Path::new(&p))
                .unwrap_or_else(|| fail(&format!("no resources.assets at or under {p}"))),
        ),
        None => wbp_items::find_game(),
    };

    if args.iter().any(|a| a == "--items") {
        items_command(&args, game_file);
        return;
    }
    if let Some(pup) = opt("--sprites") {
        sprites_command(&pup, game_file);
        return;
    }

    let mut game = Game::new(Arc::new(OnceLock::new()));
    let scrubbing = args.iter().any(|a| a == "--scrub");
    match game_file.filter(|_| !scrubbing) {
        Some(path) => {
            let cell = game.items.clone();
            let load = std::thread::spawn(move || {
                let t = Instant::now();
                match GameFiles::open(&path) {
                    Ok(game) => {
                        eprintln!(
                            "(read {} items and the sprite sheets {:?} from the game files in {:.2?})",
                            game.items.item_ids().len(),
                            game.sprites.atlases(),
                            t.elapsed()
                        );
                        let _ = cell.set(game);
                    }
                    Err(e) => eprintln!(
                        "(couldn't read the game files at {}: {e}; items show as numbers)",
                        path.display()
                    ),
                }
            });
            // a recording isn't live: read the game files first, so its bags get their item names
            if opt("--replay").is_some() {
                let _ = load.join();
            }
        }
        None if scrubbing => {}
        None => eprintln!(
            "(game files not found, so items show as numbers: give their place with --game)"
        ),
    }
    game.posting = posting(&args, &opt);
    if args.iter().any(|a| a == "--upe" || a == "--upe-pick") {
        let props_file = PathBuf::from("upe.properties");
        let mut props = Upe::load(&props_file);
        props.insert("contest.on".into(), "true".into());
        if let Some(w) = opt("--upe-webhook") {
            props.insert("contest.webhook".into(), wbp_post::message::with_scheme(&w));
        }
        let upe = Upe {
            contest: None,
            props,
            props_file,
            run_file: PathBuf::from("upe-contest.txt"),
            pick: args.iter().any(|a| a == "--upe-pick"),
        };
        upe.save();
        eprintln!(
            "UPE contest on (run kept in upe-contest.txt){}",
            if upe.pick {
                ": the character you're on will be the UPE character"
            } else {
                ""
            }
        );
        game.upe = Some(upe);
    }
    let mut tracker = Tracker::new();
    let mut events = Vec::new();
    let started = Instant::now();

    if let Some(from) = opt("--scrub") {
        let to = args
            .iter()
            .position(|a| a == "--scrub")
            .and_then(|k| args.get(k + 2))
            .unwrap_or_else(|| {
                fail("--scrub needs two files: the recording, and where to write it")
            });
        let file =
            std::fs::File::open(&from).unwrap_or_else(|e| fail(&format!("can't open {from}: {e}")));
        let mut rec = pcapfile::Reader::new(std::io::BufReader::new(file))
            .unwrap_or_else(|e| fail(&e.to_string()));
        let out =
            std::fs::File::create(to).unwrap_or_else(|e| fail(&format!("can't write {to}: {e}")));
        let mut w = pcapfile::Writer::new(std::io::BufWriter::new(out), rec.link_type)
            .unwrap_or_else(|e| fail(&e.to_string()));
        let mut scrub = Scrubber::new(rec.link_type);
        while let Some(r) = rec.next_record().unwrap_or_else(|e| fail(&e.to_string())) {
            for (ts, f) in scrub.push(r.ts_us, &r.data) {
                w.write(ts, &f).unwrap_or_else(|e| fail(&e.to_string()));
            }
        }
        for (ts, f) in scrub.finish() {
            w.write(ts, &f).unwrap_or_else(|e| fail(&e.to_string()));
        }
        eprintln!(
            "Wrote {to}: the login blanked in {} HELLO packets",
            scrub.hellos
        );
        return;
    }

    if let Some(path) = opt("--replay") {
        let file =
            std::fs::File::open(&path).unwrap_or_else(|e| fail(&format!("can't open {path}: {e}")));
        let mut rec = pcapfile::Reader::new(std::io::BufReader::new(file))
            .unwrap_or_else(|e| fail(&e.to_string()));
        let link = rec.link_type;
        while let Some(r) = rec.next_record().unwrap_or_else(|e| fail(&e.to_string())) {
            if let Ok(seg) = wire::segment(link, &r.data) {
                tracker.segment(&seg, |e| events.push(e));
                run(&mut events, &mut game, (r.ts_us / 1000) as i64);
            }
        }
        game.poll(i64::MAX); // the last bags, whose wait the recording ended in
                             // and the posts still being made
        if let Some(p) = game.posting.take() {
            drop(p.jobs);
            let _ = p.thread.join();
        }
        eprintln!(
            "Read {} game packets in {:.2?}",
            game.packets,
            started.elapsed()
        );
        return;
    }

    let pcap = Arc::new(Pcap::load().unwrap_or_else(|e| fail(&e)));
    let devices = pcap.devices().unwrap_or_else(|e| fail(&e));
    if devices.is_empty() {
        fail("no network interfaces (on Windows, run as administrator; elsewhere, as root)");
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (rx, failed, _threads) = pcap
        .start(&devices, stop.clone())
        .unwrap_or_else(|e| fail(&e));
    for (name, why) in &failed {
        eprintln!("(not watching {name}: {why})");
    }
    eprintln!(
        "Watching {} interfaces for the game. Play, and bags show up here.",
        devices.len() - failed.len()
    );
    // written straight to the file (no buffer), so the recording is whole even if the pup is closed mid-way; only
    // the frames of a connection's first moment wait, until its HELLO has been blanked
    let record_path = opt("--record");
    let mut record: Option<(pcapfile::Writer<std::fs::File>, Scrubber)> = None;
    let mut chosen: Option<usize> = None;
    for c in rx {
        let Ok(seg) = wire::segment(c.link_type, &c.data) else {
            continue;
        };
        match chosen {
            None => {
                chosen = Some(c.device);
                let d = &devices[c.device];
                eprintln!(
                    "Game traffic on {}",
                    if d.description.trim().is_empty() {
                        &d.name
                    } else {
                        &d.description
                    }
                );
            }
            Some(d) if d != c.device => continue,
            _ => {}
        }
        if let Some(path) = &record_path {
            if record.is_none() {
                let f = std::fs::File::create(path)
                    .unwrap_or_else(|e| fail(&format!("can't write {path}: {e}")));
                record = Some((
                    pcapfile::Writer::new(f, c.link_type).unwrap_or_else(|e| fail(&e.to_string())),
                    Scrubber::new(c.link_type),
                ));
            }
            let (w, scrub) = record.as_mut().unwrap();
            for (ts, f) in scrub.push(c.ts_us, &c.data) {
                let _ = w.write(ts, &f);
            }
        }
        tracker.segment(&seg, |e| events.push(e));
        run(&mut events, &mut game, (c.ts_us / 1000) as i64);
    }
    stop.store(true, Ordering::Relaxed);
}

/// `--webhook <link>`, `--mention <id>`, `--bags white,red,...` and `--save-posts <folder>`.
fn posting(args: &[String], opt: &dyn Fn(&str) -> Option<String>) -> Option<Posting> {
    let url = opt("--webhook").map(|u| wbp_post::message::with_scheme(&u));
    let save = opt("--save-posts").map(PathBuf::from);
    if url.is_none() && save.is_none() {
        return None;
    }
    if let Some(u) = &url {
        if !wbp_post::message::is_valid_url(u) {
            fail("that isn't a Discord webhook or a Biscuit link (type /pup link in Discord for one)");
        }
    }
    if let Some(d) = &save {
        std::fs::create_dir_all(d)
            .unwrap_or_else(|e| fail(&format!("can't make {}: {e}", d.display())));
    }
    // white bags by default, as the pup
    let kinds: std::collections::HashSet<BagKind> = match opt("--bags") {
        None => BagKind::ALL
            .into_iter()
            .filter(|k| k.default_on())
            .collect(),
        Some(list) if list.eq_ignore_ascii_case("all") => BagKind::ALL.into(),
        Some(list) => {
            let want: Vec<String> = list.split(',').map(|w| w.trim().to_lowercase()).collect();
            // "red" takes the boosted red too
            BagKind::ALL
                .into_iter()
                .filter(|k| {
                    want.iter().any(|w| {
                        k.colour().name().to_lowercase().starts_with(w.as_str())
                            || k.name().eq_ignore_ascii_case(w)
                    })
                })
                .collect()
        }
    };
    let log: wbp_post::send::Log = Arc::new(|s: String| eprintln!("({s})"));
    let user_agent = format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION"));
    let poster = wbp_post::send::Poster::new(
        wbp_post::send::http(&user_agent),
        log,
        std::path::Path::new("outbox"),
    );
    let mut names: Vec<&str> = BagKind::ALL
        .iter()
        .filter(|k| kinds.contains(k))
        .map(|k| k.name())
        .collect();
    names.dedup();
    eprintln!(
        "Posting {} bags{}{}",
        names.join(", "),
        url.as_ref()
            .map(|_| " to the link given")
            .unwrap_or_default(),
        save.as_ref()
            .map(|d| format!(" (saved to {})", d.display()))
            .unwrap_or_default()
    );
    let _ = args;
    let (jobs, thread) = poster.spawn();
    let mut settings = HashMap::new();
    if let Some(u) = &url {
        settings.insert("webhook.url".to_string(), u.clone());
    }
    if let Some(u) = opt("--deaths") {
        settings.insert("deaths.url".to_string(), wbp_post::message::with_scheme(&u));
    }
    Some(Posting {
        settings,
        deaths: !args.iter().any(|a| a == "--no-deaths"),
        screenshot: args.iter().any(|a| a == "--screenshot") && opt("--replay").is_none(),
        url,
        mention: opt("--mention"),
        save,
        kinds,
        jobs,
        thread,
        saved: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
    })
}

/// Reads a PNG as R G B A bytes (none if it can't).
fn read_png(path: &std::path::Path) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?));
    d.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    Some((info.width, info.height, buf))
}

fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut e = png::Encoder::new(f, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().map_err(std::io::Error::other)?;
    w.write_image_data(rgba).map_err(std::io::Error::other)
}

/// `--sprites <pup folder>`: the sprites read straight from the game file against the Java pup's extracted copies.
fn sprites_command(pup: &str, game_file: Option<PathBuf>) {
    use wbp_items::sprites::{piece_from, Rect};
    let path = game_file.unwrap_or_else(|| {
        fail("the game files weren't found where the game installs: give their place with --game")
    });
    let pup = std::path::Path::new(pup);
    let t = Instant::now();
    let mut f = std::io::BufReader::new(
        std::fs::File::open(&path).unwrap_or_else(|e| fail(&e.to_string())),
    );
    let data = wbp_items::unity::game_data_in(&mut f).unwrap_or_else(|e| fail(&e.to_string()));
    eprintln!(
        "Read the game file's list in {:.2?}: {} text files, sprite sheets {:?}",
        t.elapsed(),
        data.texts.len(),
        data.sheets
            .iter()
            .map(|s| format!("{} {}x{}", s.name, s.width, s.height))
            .collect::<Vec<_>>()
    );
    // spritesheetf, byte for byte
    let flat = data.texts.iter().rev().find(|t| t.name == "spritesheetf");
    match (
        flat,
        std::fs::read(pup.join("assets").join("flatbuffer").join("spritesheetf")),
    ) {
        (Some(ours), Ok(theirs)) if ours.data == theirs => {
            let places = wbp_items::sprites::read_spritesheetf(&ours.data);
            let n: usize = places.values().map(|m| m.len()).sum();
            eprintln!(
                "spritesheetf: the same as the pup's ({} bytes, {} sheets, {n} sprites)",
                theirs.len(),
                places.len()
            );
        }
        (Some(ours), Ok(theirs)) => eprintln!(
            "spritesheetf: DIFFERENT ({} bytes here, {} in the pup's)",
            ours.data.len(),
            theirs.len()
        ),
        (None, _) => eprintln!("spritesheetf: not in the game file"),
        (_, Err(e)) => eprintln!("spritesheetf: the pup's copy couldn't be read ({e})"),
    }
    // every pixel of each atlas
    for name in wbp_items::unity::SHEET_NAMES {
        let Some(s) = data.sheets.iter().rev().find(|s| s.name == name) else {
            eprintln!("{name}: not in the game file");
            continue;
        };
        let png = pup
            .join("assets")
            .join("sprites")
            .join(format!("{name}.png"));
        let t = Instant::now();
        let Some((w, h, theirs)) = read_png(&png) else {
            eprintln!("{name}: the pup's {} couldn't be read", png.display());
            continue;
        };
        if (w, h) != (s.width, s.height) {
            eprintln!(
                "{name}: DIFFERENT size ({}x{} here, {w}x{h} in the pup's)",
                s.width, s.height
            );
            continue;
        }
        let whole = Rect {
            x: 0,
            y: 0,
            w: w as i32,
            h: h as i32,
            atlas: 0,
        };
        let ours = piece_from(&mut f, s, whole).unwrap_or_else(|e| fail(&e.to_string()));
        let (mut opaque, mut partly) = (0u64, 0u64);
        let mut examples = Vec::new();
        for (k, (a, b)) in ours.rgba.chunks(4).zip(theirs.chunks(4)).enumerate() {
            // a see-through pixel's colour doesn't show
            if a != b && !(a[3] == 0 && b[3] == 0) {
                if a[3] == 255 && b[3] == 255 {
                    opaque += 1;
                } else {
                    partly += 1;
                }
                if examples.len() < 3 {
                    examples.push(format!(
                        "({}, {}) here {:?}, pup's {:?}",
                        k as u32 % w,
                        k as u32 / w,
                        a,
                        b
                    ));
                }
            }
        }
        if opaque + partly == 0 {
            eprintln!(
                "{name}: every pixel the same as the pup's ({w}x{h}, {:.2?})",
                t.elapsed()
            );
        } else {
            eprintln!(
                "{name}: {} pixels DIFFERENT ({opaque} solid, {partly} partly see-through), e.g. {}",
                opaque + partly,
                examples.join("; ")
            );
        }
    }
    // a few to look at
    let game = wbp_items::GameFiles::open(&path).unwrap_or_else(|e| fail(&e.to_string()));
    let out = std::path::Path::new("sprites-check");
    let _ = std::fs::create_dir_all(out);
    let mut wrote = 0;
    let mut ids: Vec<i32> = vec![1292, 1291, 1708];
    ids.extend(
        game.items
            .item_ids()
            .into_iter()
            .filter(|&id| game.items.info(id).badge == "UT")
            .take(12),
    );
    for id in ids {
        if let Some(sp) = game.sprite(id) {
            let name: String = game
                .items
                .info(id)
                .name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == ' ' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            if write_png(&out.join(format!("{id} {name}.png")), sp.w, sp.h, &sp.rgba).is_ok() {
                wrote += 1;
            }
        }
    }
    eprintln!("Wrote {wrote} sprites to sprites-check\\ to look at");
}

/// `--items`: reads the game's items, says how long it took, and writes them all to a list; with `--compare-xml`,
/// checks the game files read the same as the Java pup's extracted copy of them.
fn items_command(args: &[String], game_file: Option<PathBuf>) {
    let after = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|k| args.get(k + 1))
            .filter(|v| !v.starts_with("--"))
            .cloned()
    };
    let compare = after("--compare-xml");
    if let Some(dir) = &compare {
        if !std::path::Path::new(dir).is_dir() {
            fail(&format!(
                "there's no folder {dir}: give the assets\\xml folder inside your White Bag Puppy folder"
            ));
        }
    }
    let path = game_file.unwrap_or_else(|| {
        fail("the game files weren't found where the game installs: give their place with --game")
    });
    eprintln!("Game files: {}", path.display());
    let t = Instant::now();
    let texts = wbp_items::unity::text_assets(&path).unwrap_or_else(|e| fail(&e.to_string()));
    let read = t.elapsed();
    let xml: Vec<_> = texts
        .iter()
        .filter(|a| wbp_items::unity::is_xml(a))
        .collect();
    let items = Items::from_xml(xml.iter().map(|a| &a.data[..]));
    eprintln!(
        "Read {} text files ({} XML) in {read:.2?}, and {} objects ({} items) from them in {:.2?}",
        texts.len(),
        xml.len(),
        items.len(),
        items.item_ids().len(),
        t.elapsed() - read
    );
    let list = |items: &Items| {
        let mut out = String::new();
        for id in items.item_ids() {
            let i = items.info(id);
            out += &format!("{id}\t{}\t{}\n", i.name, i.badge);
        }
        out
    };
    let ours = list(&items);
    if let Some(to) = after("--items") {
        std::fs::write(&to, &ours).unwrap_or_else(|e| fail(&format!("can't write {to}: {e}")));
        eprintln!("Wrote every item to {to}");
    }
    let Some(dir) = compare else {
        return;
    };
    // the Java writes each XML text asset as <name>.xml, numbering repeated names (name2, name3...)
    let mut seen = std::collections::HashSet::new();
    let (mut same, mut differ, mut missing) = (0, Vec::new(), Vec::new());
    for a in &xml {
        let mut name = a.name.clone();
        let mut n = 1;
        while !seen.insert(name.clone()) {
            n += 1;
            name = format!("{}{n}", a.name);
        }
        match std::fs::read(std::path::Path::new(&dir).join(format!("{name}.xml"))) {
            Ok(d) if d == a.data => same += 1,
            Ok(_) => differ.push(name),
            Err(_) => missing.push(name),
        }
    }
    eprintln!(
        "Compared with {dir}: {same} files the same, {} different, {} not there",
        differ.len(),
        missing.len()
    );
    for n in differ.iter().take(10) {
        eprintln!("  different: {n}.xml");
    }
    for n in missing.iter().take(10) {
        eprintln!("  not there: {n}.xml");
    }
    let theirs =
        Items::from_xml_dir(std::path::Path::new(&dir)).unwrap_or_else(|e| fail(&e.to_string()));
    let theirs = list(&theirs);
    if theirs == ours {
        eprintln!("Every item's name and badge is the same from both.");
    } else {
        let (a, b): (Vec<_>, Vec<_>) = (ours.lines().collect(), theirs.lines().collect());
        eprintln!(
            "Item lists differ ({} items from the game, {} from the folder):",
            a.len(),
            b.len()
        );
        for (x, y) in a.iter().zip(&b).filter(|(x, y)| x != y).take(10) {
            eprintln!("  game:   {x}\n  folder: {y}");
        }
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("White Bag Puppy: {msg}");
    std::process::exit(1)
}
