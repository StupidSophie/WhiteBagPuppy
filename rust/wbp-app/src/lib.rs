//! White Bag Puppy's engine, shared by the window and the logger (`wbp-sniff`): captured game traffic goes in, and
//! what happened comes out as [`Event`]s, instead of being printed.

pub mod ability;
pub mod accounts;
pub mod backup;
pub mod badges;
pub mod callout;
mod callout_tables;
pub mod collection;
pub mod doctor;
pub mod engine;
pub mod event;
pub mod fame_dungeons;
pub mod gate;
pub mod info;
pub mod leaderboard;
pub mod netcheck;
pub mod new_items;
pub mod online;
pub mod pets;
pub mod presence;
pub mod quests;
pub mod recap;
pub mod servers;
pub mod settings;
pub mod titles;
pub mod update;
pub mod upe_rank;
pub mod vault;
pub mod weapon;

pub use engine::{Alerts, Engine, PostConfig, Sink, UpeConfig, SHINY_ONLY};
pub use event::{Account, Event, FightRun, ItemLine, PetSeen};
pub use settings::Settings;
