//! What the window knows: whether the pup is watching, where each account is, the bags, upgrades and deaths seen, the
//! UPE's lines, and the diary (every line the engine reported, as the Java's "pup diary").

use std::collections::{HashMap, VecDeque};

use wbp_app::{Event, ItemLine};
use wbp_core::bags::BagDrop;

use crate::live::Msg;

/// Is the pup watching?
#[derive(Debug, Clone, PartialEq)]
pub enum Watch {
    Starting,
    Watching {
        interfaces: usize,
    },
    Asleep(String),
    /// a recording, read to its end
    Replayed {
        packets: u64,
    },
}

/// A bag, as the Loot page lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct BagRow {
    pub account: usize,
    pub drop: BagDrop,
    pub items: Vec<ItemLine>,
    /// when it came out (wall clock, "HH:MM")
    pub at: String,
}

/// One line of the sleek looks' Activity (Java `ActivityFeed`, 2.34.71): a drop, a Divine item or UPE points.
#[derive(Debug, Clone, PartialEq)]
pub struct Activity {
    /// "HH:MM"
    pub at: String,
    pub title: String,
    pub meta: String,
    pub kind: ActivityKind,
    /// the tag on the right ("White", "Divine", "UPE +12", a bag's colour)
    pub tag: String,
    /// the dot's colour (RGB)
    pub dot: u32,
    /// the bag it came from, so Home can leave out bags you don't watch
    pub bag: Option<wbp_core::bags::BagKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    White,
    Bag,
    Divine,
    Upe,
}

/// Where an account is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Whereabouts {
    /// the server (from the last dungeon it entered)
    pub server: String,
    /// the account's id in the shared files ("" until the game says)
    pub key: String,
    pub map: String,
    pub modifiers: Vec<String>,
    pub grade: Option<String>,
    pub char_id: Option<i32>,
    /// the account's label from the game (its name), once known
    pub label: Option<String>,
    /// when it came into this area
    pub entered: Option<std::time::Instant>,
    /// the dungeon's modifiers with their bonuses (from the callout's lookup)
    pub here: Option<wbp_app::callout::Here>,
}

#[derive(Debug, Default)]
pub struct State {
    pub watch: Option<Watch>,
    /// the network interface the game's traffic is on
    pub traffic: Option<String>,
    pub accounts: Vec<Whereabouts>,
    /// the account being played
    pub playing: usize,
    /// newest first
    pub bags: VecDeque<BagRow>,
    pub diary: VecDeque<(String, String)>,
    /// diary lines not yet handed to the Bag Diary sync: (line, character)
    fresh: Vec<(String, String)>,
    pub upe: VecDeque<String>,
    pub upe_total: Option<i32>,
    pub items_known: Option<usize>,
    pub deaths: u32,
    pub upgrades: u32,
    pub connections: u32,
    /// each account's leaderboards (newest run first)
    pub fights: HashMap<usize, Vec<std::sync::Arc<wbp_app::FightRun>>>,
    /// each account's players in view
    pub players: HashMap<usize, PlayersNow>,
    /// each account's character, as it is now
    pub me: HashMap<usize, (i32, wbp_core::players::Thing)>,
    /// each account's proc items and cooldowns, as last sent (Java 2.34.50)
    pub procs: HashMap<usize, crate::proc_overlay::Snap>,
    /// the chat (every account), oldest first
    pub chat: VecDeque<(usize, wbp_core::chat::Line)>,
    /// bumped when a file the Java pup keeps changes, so pages read it again
    pub files_version: u64,
    /// each account's Exaltation Mastery for the class being played
    pub mastery: HashMap<usize, f32>,
    /// the newest drops, Divine items and UPE points, newest first (60 kept)
    pub activity: VecDeque<Activity>,
    /// when watching started (for the sleek looks' status line)
    pub watch_since: Option<std::time::Instant>,
    /// each character's fame when first seen this session, and when (for fame an hour)
    pub fame_start: HashMap<i32, (i64, std::time::Instant)>,
    /// each account's realm events: the map, and what's been seen
    pub realm_events: HashMap<usize, (String, Vec<wbp_core::realm_events::Entry>)>,
    /// each account's fame this session (Me > Fame)
    pub fame: HashMap<usize, FameSession>,
    /// when the game was last heard from (your character, an area, a bag)
    pub heard: Option<std::time::Instant>,
    /// the stretch of play going on (started, last heard), and this session's finished stretches (ms)
    pub play: Option<(std::time::Instant, std::time::Instant)>,
    pub play_done_ms: u64,
    /// how far behind the game the pup reads (ms, when said), when it was last late, and the PC's memory
    pub behind: Option<(i64, std::time::Instant)>,
    pub late_at: Option<std::time::Instant>,
    pub memory: Option<(i32, String)>,
    /// each account's pet in view, and why its abilities couldn't be read
    pub pets: HashMap<usize, Option<wbp_app::PetSeen>>,
    pub pet_note: HashMap<usize, String>,
    /// the mini overlay's flash: when, and its colour (pink for a white bag, gold for a shiny)
    pub flash: Option<(std::time::Instant, u32)>,
    /// a danger warning on the overlay, for 12 seconds
    pub danger: Option<(std::time::Instant, String)>,
    /// each account's loot boosts as the game last said: drop and tier time left (ms), and when it said
    pub loot: HashMap<usize, (i64, i64, std::time::Instant)>,
}

/// The overlay's red flash for a danger warning (always shown, unlike the white and shiny flashes).
pub const DANGER: u32 = 0xE0483E;

/// The loot boosts don't count down in the Nexus and the vault (Java `MeTracker.lootSafe`).
pub fn loot_paused(map: &str) -> bool {
    !map.is_empty() && (wbp_core::runlog::is_hub(map) || wbp_core::runlog::is_vault(map))
}

/// Fame gained in one visit to an area (Java `MeTracker.FameVisit`).
#[derive(Debug, Clone)]
pub struct FameVisit {
    pub area: String,
    pub char_id: i32,
    pub start_ms: i64,
    pub end_ms: i64,
    pub start_fame: i64,
    pub end_fame: i64,
}

impl FameVisit {
    pub fn gained(&self) -> i64 {
        if self.start_fame < 0 || self.end_fame < 0 {
            0
        } else {
            self.end_fame - self.start_fame
        }
    }
}

/// An account's fame this session: the character's fame over time and each visit (Java `MeTracker`'s fame parts).
#[derive(Debug, Default)]
pub struct FameSession {
    pub char_id: i32,
    pub now: i64,
    /// (wall ms, fame) each time it changed, for the character being played
    pub samples: Vec<(i64, i64)>,
    pub visits: Vec<FameVisit>,
    /// the visit going on (an index into `visits`), none once you leave the area
    open: Option<usize>,
}

impl FameSession {
    /// Your fame now, in this area.
    pub fn note(&mut self, char_id: i32, fame: i64, area: &str, now_ms: i64) {
        if fame < 0 || char_id < 0 {
            return;
        }
        if self.char_id != char_id {
            self.samples.clear();
        }
        self.char_id = char_id;
        self.now = fame;
        let open = self.open.filter(|&i| self.visits[i].char_id == char_id);
        let i = match open {
            Some(i) => i,
            None => {
                self.visits.push(FameVisit {
                    area: if area.is_empty() {
                        "Somewhere".into()
                    } else {
                        area.into()
                    },
                    char_id,
                    start_ms: now_ms,
                    end_ms: now_ms,
                    start_fame: fame,
                    end_fame: fame,
                });
                if self.visits.len() > 200 {
                    self.visits.remove(0);
                }
                self.visits.len() - 1
            }
        };
        self.open = Some(i);
        self.visits[i].end_fame = fame;
        self.visits[i].end_ms = now_ms;
        if self.samples.last().is_none_or(|s| s.1 != fame) {
            self.samples.push((now_ms, fame));
            if self.samples.len() > 5000 {
                self.samples.remove(1);
            }
        }
    }

    /// A new area: the next fame starts a new visit.
    pub fn new_area(&mut self) {
        self.open = None;
    }

    /// This character's visits, newest first.
    pub fn visits_now(&self) -> Vec<&FameVisit> {
        self.visits
            .iter()
            .rev()
            .filter(|v| v.char_id == self.char_id)
            .collect()
    }
}

#[cfg(test)]
mod fame_tests {
    use super::FameSession;

    #[test]
    fn visits_and_samples() {
        let mut s = FameSession::default();
        s.note(3, 100, "Nexus", 0);
        s.note(3, 100, "Nexus", 10);
        s.new_area();
        s.note(3, 120, "Pirate Cave", 20);
        s.note(3, 150, "Pirate Cave", 80);
        let v = s.visits_now();
        assert_eq!(
            (v.len(), v[0].area.as_str(), v[0].gained(), v[1].gained()),
            (2, "Pirate Cave", 30, 0)
        );
        assert_eq!(s.samples, [(0, 100), (20, 120), (80, 150)]);
        // another character starts its own samples
        s.note(4, 7, "Nexus", 90);
        assert_eq!((s.samples.len(), s.visits_now().len()), (1, 1));
    }
}

/// The players in view on one account's map.
#[derive(Debug, Clone, Default)]
pub struct PlayersNow {
    pub map: String,
    pub players: Vec<wbp_core::roster::Player>,
    pub gone: Vec<wbp_core::roster::Gone>,
    pub party: usize,
    pub party_name: String,
    pub party_max: i32,
}

const KEEP: usize = 500;

/// The wall clock, local time, as "HH:MM".
pub fn clock() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

impl State {
    pub fn watch(&self) -> Watch {
        self.watch.clone().unwrap_or(Watch::Starting)
    }

    pub fn watching(&self) -> bool {
        matches!(self.watch(), Watch::Watching { .. })
    }

    fn whereabouts(&mut self, a: usize) -> &mut Whereabouts {
        if self.accounts.len() <= a {
            self.accounts.resize_with(a + 1, Whereabouts::default);
        }
        &mut self.accounts[a]
    }

    /// Where the account being played is.
    pub fn here(&self) -> Option<&Whereabouts> {
        self.accounts.get(self.playing)
    }

    pub fn note(&mut self, line: String) {
        self.note_for(line, None);
    }

    /// A diary line, about this account if it's about one; also kept in `fresh` for the Bag Diary sync.
    fn note_for(&mut self, line: String, account: Option<usize>) {
        let who = account
            .or(Some(self.playing))
            .and_then(|a| self.me.get(&a))
            .map(|(_, t)| t.name())
            .unwrap_or_default();
        self.fresh.push((line.clone(), who));
        self.diary.push_front((clock(), line));
        self.diary.truncate(KEEP);
    }

    /// Diary lines since the last call, each with the RotMG character it's about ("" if none is known).
    pub fn take_fresh(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.fresh)
    }

    fn feed(&mut self, a: Activity) {
        self.activity.push_front(a);
        self.activity.truncate(60);
    }

    /// A bag into the Activity (Java 2.34.71): the bag itself, and its Divine items on a line of their own.
    fn feed_bag(&mut self, drop: &wbp_core::bags::BagDrop, items: &[wbp_app::ItemLine]) {
        let name = |i: &wbp_app::ItemLine| i.name.clone().unwrap_or_else(|| format!("#{}", i.id));
        let map = if drop.map_name.is_empty() {
            "?"
        } else {
            drop.map_name.as_str()
        };
        let bag = drop.kind.name();
        let divine: Vec<String> = items
            .iter()
            .filter(|i| i.rarity == wbp_core::enchant::Rarity::Divine)
            .map(name)
            .collect();
        if !divine.is_empty() {
            self.feed(Activity {
                at: clock(),
                title: divine.join(", "),
                meta: format!("{bag} bag · {map}"),
                kind: ActivityKind::Divine,
                tag: "Divine".into(),
                dot: 0xA784F0,
                bag: Some(drop.kind),
            });
        }
        let white = drop.kind.colour() == wbp_core::bags::BagKind::White;
        let names: Vec<String> = items.iter().map(name).collect();
        self.feed(Activity {
            at: clock(),
            title: if names.is_empty() {
                format!("{bag} bag")
            } else {
                names.join(", ")
            },
            meta: format!("{bag} bag · {map}"),
            kind: if white {
                ActivityKind::White
            } else {
                ActivityKind::Bag
            },
            tag: if white { "White".into() } else { bag.into() },
            dot: drop.kind.color(),
            bag: Some(drop.kind),
        });
    }

    /// UPE points into the Activity, with the newest bag's items.
    fn feed_upe(&mut self, gained: i32, total: i32) {
        let (title, meta) = match self.bags.front() {
            Some(b) => {
                let names: Vec<String> = b
                    .items
                    .iter()
                    .map(|i| i.name.clone().unwrap_or_else(|| format!("#{}", i.id)))
                    .collect();
                let map = if b.drop.map_name.is_empty() {
                    "?"
                } else {
                    b.drop.map_name.as_str()
                };
                (
                    names.join(", "),
                    format!("{} bag · {map} · total {total}", b.drop.kind.name()),
                )
            }
            None => ("UPE points".to_string(), format!("total {total}")),
        };
        self.feed(Activity {
            at: clock(),
            title,
            meta,
            kind: ActivityKind::Upe,
            tag: format!("UPE +{gained}"),
            dot: 0xE0A93B,
            bag: None,
        });
    }

    pub fn apply(&mut self, m: Msg) {
        match m {
            Msg::Watching(n) => {
                if !self.watching() {
                    self.watch_since = Some(std::time::Instant::now());
                }
                self.watch = Some(Watch::Watching { interfaces: n });
                self.note(format!("Watching {n} network interfaces for the game."));
            }
            Msg::Traffic(d) => {
                self.note(format!("Game traffic on {d}"));
                self.traffic = Some(d);
            }
            Msg::Asleep(why) => {
                self.note(format!("Not watching: {why}"));
                self.watch = Some(Watch::Asleep(why));
            }
            Msg::Replayed(packets) => {
                self.note(format!("Read the recording: {packets} game packets."));
                self.watch = Some(Watch::Replayed { packets });
            }
            Msg::Event(e) => self.event(e),
        }
    }

    fn event(&mut self, e: Event) {
        if let Some(line) = e.line() {
            // connection chatter stays out of the diary
            if !matches!(
                e,
                Event::Opened { .. }
                    | Event::Synced { .. }
                    | Event::Lost { .. }
                    | Event::Closed { .. }
            ) {
                self.note_for(line, e.account());
            }
        }
        if matches!(
            e,
            Event::Me { .. } | Event::Entered { .. } | Event::Bag { .. } | Event::Chat { .. }
        ) {
            let now = std::time::Instant::now();
            self.heard = Some(now);
            // time in game: a gap of two minutes ends a stretch (as the engine's play-log.txt)
            match &mut self.play {
                Some((start, last)) if last.elapsed().as_secs() <= 120 => *last = now,
                p => {
                    if let Some((start, last)) = p {
                        self.play_done_ms += last.duration_since(*start).as_millis() as u64;
                    }
                    *p = Some((now, now));
                }
            }
        }
        match e {
            Event::Opened { .. } => self.connections += 1,
            Event::GameFiles { items, .. } => self.items_known = Some(items),
            Event::Playing { account, label } => {
                self.playing = account.index;
                self.whereabouts(account.index).label = Some(label);
            }
            Event::Entered {
                account,
                map,
                modifiers,
                grade,
            } => {
                self.playing = account.index;
                // the loot boosts count down everywhere but the Nexus and the vault (Java `rollLoot`)
                let was_map = self.whereabouts(account.index).map.clone();
                if let Some(l) = self.loot.get_mut(&account.index) {
                    if !loot_paused(&was_map) {
                        let gone = l.2.elapsed().as_millis() as i64;
                        l.0 = (l.0 - gone).max(0);
                        l.1 = (l.1 - gone).max(0);
                    }
                    l.2 = std::time::Instant::now();
                }
                let w = self.whereabouts(account.index);
                if w.here.as_ref().is_some_and(|h| h.map != map) {
                    w.here = None;
                }
                w.map = map;
                w.modifiers = modifiers;
                w.grade = grade;
                w.entered = Some(std::time::Instant::now());
                self.fame.entry(account.index).or_default().new_area();
            }
            Event::Character {
                account, char_id, ..
            } => self.whereabouts(account.index).char_id = Some(char_id),
            Event::Bag {
                account,
                drop,
                items,
            } => {
                self.feed_bag(&drop, &items);
                if items.iter().any(|i| i.shiny) {
                    self.flash = Some((std::time::Instant::now(), 0xE8B12A));
                } else if drop.kind.colour() == wbp_core::bags::BagKind::White {
                    self.flash = Some((std::time::Instant::now(), 0xFF8FB8));
                }
                self.bags.push_front(BagRow {
                    account: account.index,
                    drop,
                    items,
                    at: clock(),
                });
                self.bags.truncate(KEEP);
            }
            Event::Dungeon {
                account,
                server,
                here,
                ..
            } => {
                let w = self.whereabouts(account.index);
                if !server.is_empty() {
                    w.server = server;
                }
                w.here = Some(here);
            }
            Event::Pet { account, seen } => {
                self.pets.insert(account.index, seen);
            }
            Event::PetNote { account, note } => {
                self.pet_note.insert(account.index, note);
            }
            Event::Behind { ms, .. } => {
                let now = std::time::Instant::now();
                self.behind = Some((ms, now));
                if ms >= crate::health::LATE_MS {
                    self.late_at = Some(now);
                }
            }
            Event::Upgrade { .. } => self.upgrades += 1,
            Event::Died { .. } | Event::GuildDeath { .. } => self.deaths += 1,
            Event::Upe(l) => {
                self.upe.push_front(l);
                self.upe.truncate(KEEP);
            }
            Event::UpeTotal { points } => {
                if let Some(was) = self.upe_total.filter(|w| points > *w) {
                    self.feed_upe(points - was, points);
                }
                self.upe_total = Some(points);
            }
            Event::Fights { account, runs } => {
                self.fights.insert(account.index, runs);
            }
            Event::Players {
                account,
                map,
                players,
                gone,
                party,
                party_name,
                party_max,
            } => {
                self.players.insert(
                    account.index,
                    PlayersNow {
                        map,
                        players,
                        gone,
                        party,
                        party_name,
                        party_max,
                    },
                );
            }
            Event::Me {
                account,
                char_id,
                thing,
                mastery,
                key,
            } => {
                if !key.is_empty() {
                    self.whereabouts(account.index).key = key;
                }
                if let Some(f) = thing.int(57) {
                    // CURR_FAME_STAT: the first seen this session is where fame an hour counts from
                    self.fame_start
                        .entry(char_id)
                        .or_insert((f as i64, std::time::Instant::now()));
                    let area = self.whereabouts(account.index).map.clone();
                    let now = chrono::Utc::now().timestamp_millis();
                    self.fame
                        .entry(account.index)
                        .or_default()
                        .note(char_id, f as i64, &area, now);
                }
                // the loot boosts' seconds left (LD_TIMER_STAT, LT_TIMER_STAT), sent now and then
                let (d, t) = (
                    thing.int(67).map(|v| v.max(0) as i64 * 1000),
                    thing.int(68).map(|v| v.max(0) as i64 * 1000),
                );
                if d.is_some() || t.is_some() {
                    let was = self.loot.get(&account.index).copied();
                    let (d, t) = (
                        d.unwrap_or(was.map_or(0, |w| w.0)),
                        t.unwrap_or(was.map_or(0, |w| w.1)),
                    );
                    if was.is_none_or(|w| (w.0, w.1) != (d, t)) {
                        self.loot
                            .insert(account.index, (d, t, std::time::Instant::now()));
                    }
                }
                self.me.insert(account.index, (char_id, thing));
                self.mastery.insert(account.index, mastery);
            }
            Event::RealmEvents {
                account,
                map,
                entries,
            } => {
                self.realm_events.insert(account.index, (map, entries));
            }
            Event::Procs {
                account,
                rows,
                now,
                last_seen,
            } => {
                self.procs.insert(
                    account.index,
                    crate::proc_overlay::Snap {
                        rows,
                        now,
                        last_seen,
                        got: std::time::Instant::now(),
                    },
                );
            }
            Event::Chat { account, line } => {
                self.chat.push_back((account.index, line));
                while self.chat.len() > 5000 {
                    self.chat.pop_front();
                }
            }
            Event::Saved(_) => self.files_version += 1,
            _ => {}
        }
    }
}
