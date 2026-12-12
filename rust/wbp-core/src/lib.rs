//! White Bag Puppy's game logic, from decoded packets: loot bags, UPE upgrades, deaths, and which account each game
//! connection belongs to.
//!
//! Ported from the pup's Java (`BagTracker`, `UpgradeWatch`, `DeathNotice`, `AccountRouter`, `Enchant`) and checked
//! against it: `tests/java_parity.rs` feeds both the same inputs. Time is passed in (ms) instead of read from a clock,
//! so a session can be replayed exactly.

pub mod bags;
pub mod deaths;
pub mod enchant;
pub mod players;
pub mod router;
pub mod upgrades;
