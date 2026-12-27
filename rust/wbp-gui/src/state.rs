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

/// Where an account is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Whereabouts {
    pub map: String,
    pub modifiers: Vec<String>,
    pub grade: Option<String>,
    pub char_id: Option<i32>,
    /// the account's label from the game (its name), once known
    pub label: Option<String>,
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
    /// each account's realm events: the map, and what's been seen
    pub realm_events: HashMap<usize, (String, Vec<wbp_core::realm_events::Entry>)>,
}

/// The players in view on one account's map.
#[derive(Debug, Clone, Default)]
pub struct PlayersNow {
    pub map: String,
    pub players: Vec<wbp_core::roster::Player>,
    pub gone: Vec<wbp_core::roster::Gone>,
    pub party: usize,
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

    pub fn apply(&mut self, m: Msg) {
        match m {
            Msg::Watching(n) => {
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
                let w = self.whereabouts(account.index);
                w.map = map;
                w.modifiers = modifiers;
                w.grade = grade;
            }
            Event::Character {
                account, char_id, ..
            } => self.whereabouts(account.index).char_id = Some(char_id),
            Event::Bag {
                account,
                drop,
                items,
            } => {
                self.bags.push_front(BagRow {
                    account: account.index,
                    drop,
                    items,
                    at: clock(),
                });
                self.bags.truncate(KEEP);
            }
            Event::Upgrade { .. } => self.upgrades += 1,
            Event::Died { .. } | Event::GuildDeath { .. } => self.deaths += 1,
            Event::Upe(l) => {
                self.upe.push_front(l);
                self.upe.truncate(KEEP);
            }
            Event::UpeTotal { points } => self.upe_total = Some(points),
            Event::Fights { account, runs } => {
                self.fights.insert(account.index, runs);
            }
            Event::Players {
                account,
                map,
                players,
                gone,
                party,
            } => {
                self.players.insert(
                    account.index,
                    PlayersNow {
                        map,
                        players,
                        gone,
                        party,
                    },
                );
            }
            Event::Me {
                account,
                char_id,
                thing,
                mastery,
            } => {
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
