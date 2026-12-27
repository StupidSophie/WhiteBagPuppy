//! What the engine reports. Each event is something that happened in the game, or a note about the connection, the
//! game files or posting; [`Event::line`] gives the line the logger prints for it.

use std::fmt;

use wbp_core::bags::BagDrop;
use wbp_core::enchant::Rarity;

/// Which game account an event is about, and how many have turned up so far (the account is only named once there's
/// more than one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Account {
    /// from 0
    pub index: usize,
    /// accounts seen so far
    pub of: usize,
}

impl fmt::Display for Account {
    /// "[account 2] " when more than one game account has turned up, otherwise nothing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.of > 1 {
            write!(f, "[account {}] ", self.index + 1)
        } else {
            Ok(())
        }
    }
}

/// An item as shown: its name and badge from the game files (none if they aren't read yet), whether it's shiny, and
/// the rarity it rolled.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemLine {
    pub id: i32,
    /// None while the game files aren't read
    pub name: Option<String>,
    /// "UT", "ST", "T12"...; empty when none
    pub badge: String,
    pub shiny: bool,
    pub rarity: Rarity,
    /// a dungeon key's grade and modifiers ("grade B: Weakboss III, Loot Boost"), Java 2.34.67; empty for others
    pub key: String,
}

impl fmt::Display for ItemLine {
    /// "Name [UT] ✨ (Legendary)", or the id when the game files aren't read.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let r = if self.rarity == Rarity::None {
            String::new()
        } else {
            format!(" ({})", self.rarity.label())
        };
        let key = if self.key.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.key)
        };
        match &self.name {
            Some(name) => {
                let shiny = if self.shiny { " ✨" } else { "" };
                let name = format!("{name}{key}");
                if self.badge.is_empty() {
                    write!(f, "{name}{shiny}{r}")
                } else {
                    write!(f, "{name} [{}]{shiny}{r}", self.badge)
                }
            }
            None => write!(f, "{}{key}{r}", self.id),
        }
    }
}

/// One run's leaderboards.
#[derive(Debug, Clone, PartialEq)]
pub struct FightRun {
    pub map: String,
    pub start_ms: i64,
    pub boards: Vec<wbp_core::dps::Board>,
}

/// Your pet as the game shows it in view (its abilities come from pet-cache.txt).
#[derive(Debug, Clone, PartialEq)]
pub struct PetSeen {
    pub instance_id: i32,
    pub kind: i32,
    pub skin: i32,
    pub rarity: i32,
    pub max_level: i32,
}

/// Something the engine saw or did.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A game connection opened: `fresh` from its start, otherwise already going (its cipher is being found).
    Opened {
        conn: u32,
        server: String,
        fresh: bool,
    },
    /// One side of a connection is in step with the cipher.
    Synced {
        conn: u32,
        incoming: bool,
        offset: usize,
        tick: i32,
    },
    /// Bytes lost on one side of a connection (it's found again after).
    Lost {
        conn: u32,
        incoming: bool,
        bytes: u32,
    },
    Closed {
        conn: u32,
    },
    /// The game files are read: how many items, and the sprite sheets found.
    GameFiles {
        items: usize,
        sheets: Vec<String>,
    },
    /// A note: something that couldn't be read, a post sent or saved, the game files' progress...
    Note(String),
    /// Now playing on this account (said when there's more than one, or it isn't the first).
    Playing {
        account: Account,
        label: String,
    },
    /// Entered an area: its name, the dungeon's modifiers and its grade, if any.
    Entered {
        account: Account,
        map: String,
        modifiers: Vec<String>,
        grade: Option<String>,
    },
    /// A character loaded.
    Character {
        account: Account,
        char_id: i32,
        object_id: i32,
    },
    /// A loot bag (a full bag and its overflow as one), with its items.
    Bag {
        account: Account,
        drop: BagDrop,
        items: Vec<ItemLine>,
    },
    /// A quiet bag (Java 2.34.66: brown, pink, purple, soulbound) with its items: never posted or logged, only
    /// looked inside (for the Divine sound).
    QuietBag {
        account: Account,
        drop: BagDrop,
        items: Vec<ItemLine>,
    },
    /// An item you carry went up in rarity.
    Upgrade {
        account: Account,
        item: ItemLine,
        slot: usize,
        from: Rarity,
        to: Rarity,
    },
    /// Your character died.
    Died {
        account: Account,
        char_id: i32,
        killed_by: String,
        total_fame: i32,
        bonuses: Vec<String>,
    },
    /// A guildmate (or someone not known to be outside your guild) died.
    GuildDeath {
        account: Account,
        name: String,
        /// -1 when not given
        level: i32,
        killer: String,
    },
    /// The UPE contest: what it did (scores, a new run, why something didn't count...).
    Upe(String),
    /// You entered a dungeon (or /server said which server it's on): the callout's what's needed for it.
    Dungeon {
        account: Account,
        map: String,
        server: String,
        here: crate::callout::Here,
    },
    /// You're in a new map: its first tick came (Java 2.34.80, for the dungeon sound).
    LoadedIn {
        account: Account,
        map: String,
    },
    /// A realm event that alerts you was seen for the first time (Java's `onEvent`).
    RealmEvent {
        account: Account,
        entry: wbp_core::realm_events::Entry,
    },
    /// The realm events seen so far, and the map you're in (for "Seen in this realm").
    RealmEvents {
        account: Account,
        map: String,
        entries: Vec<wbp_core::realm_events::Entry>,
    },
    /// A bag with an enchant your enchant alerts want (Java 2.34.63): its line, and the rule's sound. `quiet`: in a
    /// quiet bag (its sound comes sooner, as it has none of its own).
    EnchantWanted {
        account: Account,
        line: String,
        sound: String,
        quiet: bool,
    },
    /// "Use the character I'm on now" was refused: the character isn't fresh (Java 2.34.68), for these reasons.
    UpeNotFresh(Vec<String>),
    /// The UPE character died: the run's final total.
    UpeTotal {
        points: i32,
    },
    /// The UPE contest's settings that changed ("contest.total"...; none: removed), for the window to keep in the
    /// settings it shares with the Java pup.
    UpeSettings(std::collections::BTreeMap<String, Option<String>>),
    /// Your Protective Matrix or Amulet of Restoration procced (`ready: false`), or its cooldown ran out by itself while
    /// you still wear it (`ready: true`): for the sounds (Java 2.34.50).
    Proc {
        account: Account,
        family: wbp_core::procs::Family,
        ready: bool,
    },
    /// The proc items this account wears and their cooldowns, when they change and about once a second while the game
    /// still tells the pup about you. Times are the engine's clock: `now` is when this was sent; `last_seen` when it last
    /// heard about you (the overlay hides after 8 s of quiet).
    Procs {
        account: Account,
        rows: Vec<wbp_core::procs::Row>,
        now: i64,
        last_seen: i64,
    },
    /// This account's damage leaderboards, newest run first (sent at most twice a second while they change).
    Fights {
        account: Account,
        /// shared: a finished run's boards are worked out once
        runs: Vec<std::sync::Arc<FightRun>>,
    },
    /// A chat line.
    Chat {
        account: Account,
        line: wbp_core::chat::Line,
    },
    /// The players in view, and who left or died near you (sent at most twice a second while it changes).
    Players {
        account: Account,
        map: String,
        players: Vec<wbp_core::roster::Player>,
        gone: Vec<wbp_core::roster::Gone>,
        party: usize,
        /// the party's description and how many it takes (when the game said)
        party_name: String,
        party_max: i32,
    },
    /// Your character as it is now (at most once a second).
    Me {
        account: Account,
        char_id: i32,
        thing: wbp_core::players::Thing,
        /// your class's Exaltation Mastery (1.0 to 1.1), from the exaltations the game sent
        mastery: f32,
        /// the account's id, as its lines in the shared files are saved under ("" until the game says)
        key: String,
    },
    /// The Shatters' puzzle board as read in game (bit i set: tower i is green), and the towers' object types
    /// (green, red) for their pictures.
    Puzzle {
        account: Account,
        green: u16,
        types: (Option<i32>, Option<i32>),
    },
    /// Your pet as it's in view now (none: not in view).
    Pet {
        account: Account,
        seen: Option<PetSeen>,
    },
    /// Why your pet's abilities couldn't be read ("" once they were).
    PetNote {
        account: Account,
        note: String,
    },
    /// How far behind the game the pup is reading (ms), about once a second while in game.
    Behind {
        account: Account,
        ms: i64,
    },
    /// Five seconds or more behind (at most every ten minutes): the window says so, with the PC's memory.
    BehindNote(i64),
    /// Your HP got really low but you lived (it's in close-calls.txt when this pup keeps the logs).
    CloseCall {
        account: Account,
        call: wbp_core::close_calls::Call,
    },
    /// Something that killed or nearly killed you before came into view (once per enemy per map).
    Danger {
        account: Account,
        enemy: String,
        deaths: usize,
        nearly: usize,
    },
    /// The first account the pup has seen: its vault is vault.txt ("accounts.legacyOwner" in the settings).
    LegacyOwner(String),
    /// A file the Java pup keeps changed ("fights", "characters", "deaths"): pages showing it read it again.
    Saved(&'static str),
}

impl Event {
    /// Notes about connections, the game files and posting, as opposed to what happened in the game (the logger
    /// prints these to stderr).
    pub fn is_note(&self) -> bool {
        matches!(
            self,
            Event::Opened { .. }
                | Event::Synced { .. }
                | Event::Lost { .. }
                | Event::Closed { .. }
                | Event::GameFiles { .. }
                | Event::Note(_)
        )
    }

    /// The line the logger prints (none for events it doesn't print).
    /// The account it's about, if it's about one.
    pub fn account(&self) -> Option<usize> {
        match self {
            Event::Playing { account, .. }
            | Event::Entered { account, .. }
            | Event::Character { account, .. }
            | Event::Bag { account, .. }
            | Event::Upgrade { account, .. }
            | Event::Died { account, .. }
            | Event::GuildDeath { account, .. }
            | Event::Fights { account, .. }
            | Event::Chat { account, .. }
            | Event::Players { account, .. }
            | Event::Me { account, .. }
            | Event::Proc { account, .. }
            | Event::QuietBag { account, .. }
            | Event::EnchantWanted { account, .. }
            | Event::RealmEvent { account, .. }
            | Event::RealmEvents { account, .. }
            | Event::Dungeon { account, .. }
            | Event::LoadedIn { account, .. }
            | Event::Procs { account, .. }
            | Event::Puzzle { account, .. }
            | Event::CloseCall { account, .. }
            | Event::Behind { account, .. }
            | Event::Pet { account, .. }
            | Event::PetNote { account, .. }
            | Event::Danger { account, .. } => Some(account.index),
            _ => None,
        }
    }

    pub fn line(&self) -> Option<String> {
        let side = |incoming: bool| if incoming { "server" } else { "client" };
        Some(match self {
            Event::Opened {
                conn,
                server,
                fresh,
            } => format!(
                "[connection {conn}] to {server} ({})",
                if *fresh {
                    "from its start"
                } else {
                    "already going: finding the cipher"
                }
            ),
            Event::Synced {
                conn,
                incoming,
                offset,
                tick,
            } => format!(
                "[connection {conn}] {} side in step (keystream offset {offset}, tick {tick})",
                side(*incoming)
            ),
            Event::Lost {
                conn,
                incoming,
                bytes,
            } => format!("[connection {conn}] {} lost {bytes} bytes", side(*incoming)),
            Event::Closed { conn } => format!("[connection {conn}] closed"),
            Event::GameFiles { .. }
            | Event::UpeSettings(_)
            | Event::Fights { .. }
            | Event::Chat { .. }
            | Event::Players { .. }
            | Event::Me { .. }
            | Event::Proc { .. }
            | Event::Procs { .. }
            | Event::QuietBag { .. }
            | Event::EnchantWanted { .. }
            | Event::RealmEvent { .. }
            | Event::RealmEvents { .. }
            | Event::Dungeon { .. }
            | Event::LoadedIn { .. }
            | Event::LegacyOwner(_)
            | Event::Puzzle { .. }
            | Event::CloseCall { .. }
            | Event::Behind { .. }
            | Event::BehindNote(_)
            | Event::Pet { .. }
            | Event::PetNote { .. }
            | Event::Danger { .. }
            | Event::Saved(_) => return None,
            Event::Note(n) => n.clone(),
            Event::Playing { account, label } => {
                format!("Now playing on account {} {label}", account.index + 1)
            }
            Event::Entered {
                account,
                map,
                modifiers,
                grade,
            } => format!(
                "{account}Entered {map}{}{}",
                if modifiers.is_empty() {
                    String::new()
                } else {
                    format!(" (modifiers: {})", modifiers.join("; "))
                },
                grade.as_ref().map(|g| format!(" grade {g}")).unwrap_or_default()
            ),
            Event::Character {
                account,
                char_id,
                object_id,
            } => format!("{account}Playing character #{char_id} (object {object_id})"),
            Event::Bag {
                account,
                drop,
                items,
            } => format!(
                "{account}{} bag in {} at ({:.1}, {:.1}): {}",
                drop.kind.name(),
                drop.map_name,
                drop.x,
                drop.y,
                if items.is_empty() {
                    "empty".to_string()
                } else {
                    items
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            ),
            Event::Upgrade {
                account,
                item,
                slot,
                from,
                to,
            } => format!(
                "{account}Upgrade: {item} in slot {slot} went {} -> {}",
                if *from == Rarity::None {
                    "plain"
                } else {
                    from.label()
                },
                to.label()
            ),
            Event::Died {
                account,
                char_id,
                killed_by,
                total_fame,
                bonuses,
            } => format!(
                "{account}Your character #{char_id} died, killed by {killed_by}: {total_fame} fame{}",
                if bonuses.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", bonuses.join(", "))
                }
            ),
            Event::GuildDeath {
                account,
                name,
                level,
                killer,
            } => format!(
                "{account}{name} died{}, killed by {killer}",
                if *level > 0 {
                    format!(" at level {level}")
                } else {
                    String::new()
                }
            ),
            Event::Upe(l) => format!("({l})"),
            Event::UpeNotFresh(why) => format!(
                "*tilts head* The UPE has to start on a brand-new character: {}. Make a new character, load in on \
                 it, then press \"Use the character I'm on now\" again.",
                why.join("; ")
            ),
            Event::UpeTotal { points } => format!("(Final UPE total: {points} points.)"),
        })
    }
}
