//! White Bag Puppy's game logic, from decoded packets: loot bags, UPE upgrades, deaths, which account each game
//! connection belongs to, damage leaderboards, chat, the players in view and your characters.
//!
//! Ported from the pup's Java (`BagTracker`, `UpgradeWatch`, `DeathNotice`, `AccountRouter`, `Enchant`) and checked
//! against it: `tests/java_parity.rs` feeds both the same inputs. Time is passed in (ms) instead of read from a clock,
//! so a session can be replayed exactly.

pub mod app_name;
pub mod bags;
pub mod characters;
pub mod chat;
pub mod close_calls;
pub mod deaths;
pub mod dps;
pub mod drystreak;
pub mod enchant;
pub mod enchant_alerts;
pub mod fightlog;
pub mod history;
pub mod lootbook;
pub mod lootlog;
pub mod pcstats;
mod pcstats_tables;
pub mod players;
pub mod procs;
pub mod puzzle;
pub mod realm_events;
pub mod roster;
pub mod router;
pub mod runlog;
pub mod shiny;
pub mod tradelog;
pub mod upgrades;
pub mod version;
