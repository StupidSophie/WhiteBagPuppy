//! Pup badges (Java `Badges` and `EasyBadges`): achievements worked out from the logs both pups keep (bags, runs,
//! kills, fame, play time, the collection, trades and the puzzle), unlocked into badges.txt
//! (`account|badge|time|quiet`). The very first check for an account saves what it already earned quietly, so old
//! history doesn't flood Discord; a badge new in this version that's already earned unlocks quietly too ("~id").

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;

use chrono::{Datelike, TimeZone, Timelike};
use wbp_core::bags::BagKind;
use wbp_core::fightlog::Dps;
use wbp_core::history::{Fame, Play};
use wbp_core::lootlog::Entry;
use wbp_core::runlog::{self, Run};
use wbp_core::tradelog::Trade;

use crate::collection::{self as book, Book, Sighting};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Bronze,
    Silver,
    Gold,
    Pink,
    Prismatic,
}

impl Tier {
    pub fn rgb(self) -> u32 {
        match self {
            Tier::Bronze => 0xCD8B5A,
            Tier::Silver => 0x9FA8B8,
            Tier::Gold => 0xE8B630,
            Tier::Pink => 0xFF6FA8,
            Tier::Prismatic => 0x9B5CFF,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tier::Bronze => "Bronze",
            Tier::Silver => "Silver",
            Tier::Gold => "Gold",
            Tier::Pink => "Pink",
            Tier::Prismatic => "Prismatic",
        }
    }
}

/// What a badge counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum C {
    Badges,
    Bags,
    BiggestHit,
    Blues,
    Boosted,
    BoostedWhites,
    BossKills,
    BusiestDay,
    Classes,
    Collection,
    Colours,
    CompletedDungeons,
    Cyans,
    DarkMode,
    DayStreak,
    DifferentBosses,
    Divines,
    Dungeons10,
    DungeonsVisited,
    EarlyRuns,
    Eggs,
    EventKills,
    Fame,
    FestiveWhites,
    FirstRunWhites,
    Golds,
    Items,
    Legendaries,
    LongestRunMinutes,
    LongestSessionHours,
    LuckyRuns,
    Minibosses,
    MostColoursOneDay,
    MostDivinesOneDay,
    MostEventsOneDay,
    MostFameOneDay,
    MostLegendariesOneBag,
    MostRunsOneDungeon,
    MostWhitesOneDay,
    MostWhitesOneRun,
    NewYear,
    NightRuns,
    Oranges,
    Pets,
    PlayDays,
    PlaySecondsHours,
    PracticePerfect,
    PracticeSolved,
    PuzzlePerfect,
    PuzzleSolved,
    QuickKills,
    QuickWhites,
    Rares,
    Reds,
    Runs,
    SeasonalItems,
    Shinies,
    SoloKills,
    SpookyWhites,
    SpringWhites,
    Titles,
    TopBigGroup,
    TopDamage,
    TradePartners,
    Trades,
    ValentineWhites,
    VaultItems,
    Wardrobe,
    WhiteDungeons,
    WhiteRunsInARow,
    Whites,
    /// runs in one dungeon (by its key)
    RunsIn(String),
    /// bags in one dungeon (by its key)
    BagsIn(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badge {
    pub id: String,
    pub name: String,
    pub desc: String,
    /// a letter, or "paw" / "bone" (little pictures)
    pub glyph: String,
    pub tier: Tier,
    pub need: i64,
    pub count: C,
}

/// What the badges are counted from, for one account (Java `Badges.Stats`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stats {
    pub badges: i64,
    pub bags: i64,
    pub biggest_hit: i64,
    pub blues: i64,
    pub boosted: i64,
    pub boosted_whites: i64,
    pub boss_kills: i64,
    pub busiest_day: i64,
    pub classes: i64,
    pub collection: i64,
    pub colours: i64,
    pub completed_dungeons: i64,
    pub cyans: i64,
    pub dark_mode: i64,
    pub day_streak: i64,
    pub different_bosses: i64,
    pub divines: i64,
    pub dungeons10: i64,
    pub dungeons_visited: i64,
    pub early_runs: i64,
    pub eggs: i64,
    pub event_kills: i64,
    pub fame: i64,
    pub festive_whites: i64,
    pub first_run_whites: i64,
    pub golds: i64,
    pub items: i64,
    pub legendaries: i64,
    pub longest_run_minutes: i64,
    pub longest_session_hours: i64,
    pub lucky_runs: i64,
    pub minibosses: i64,
    pub most_colours_one_day: i64,
    pub most_divines_one_day: i64,
    pub most_events_one_day: i64,
    pub most_fame_one_day: i64,
    pub most_legendaries_one_bag: i64,
    pub most_runs_one_dungeon: i64,
    pub most_whites_one_day: i64,
    pub most_whites_one_run: i64,
    pub new_year: i64,
    pub night_runs: i64,
    pub oranges: i64,
    pub pets: i64,
    pub play_days: i64,
    pub practice_perfect: i64,
    pub practice_solved: i64,
    pub puzzle_perfect: i64,
    pub puzzle_solved: i64,
    pub quick_kills: i64,
    pub quick_whites: i64,
    pub rares: i64,
    pub reds: i64,
    pub runs: i64,
    pub seasonal_items: i64,
    pub shinies: i64,
    pub solo_kills: i64,
    pub spooky_whites: i64,
    pub spring_whites: i64,
    pub titles: i64,
    pub top_big_group: i64,
    pub top_damage: i64,
    pub trade_partners: i64,
    pub trades: i64,
    pub valentine_whites: i64,
    pub vault_items: i64,
    pub wardrobe: i64,
    pub white_dungeons: i64,
    pub white_runs_in_a_row: i64,
    pub whites: i64,
    pub play_seconds: i64,
    pub broke_streak: i64,
    pub most_run_dungeon: String,
    pub runs_by: HashMap<String, i64>,
    pub bags_by: HashMap<String, i64>,
}

impl Stats {
    pub fn of(&self, c: &C) -> i64 {
        let s = self;
        match c {
            C::Badges => s.badges,
            C::Bags => s.bags,
            C::BiggestHit => s.biggest_hit,
            C::Blues => s.blues,
            C::Boosted => s.boosted,
            C::BoostedWhites => s.boosted_whites,
            C::BossKills => s.boss_kills,
            C::BusiestDay => s.busiest_day,
            C::Classes => s.classes,
            C::Collection => s.collection,
            C::Colours => s.colours,
            C::CompletedDungeons => s.completed_dungeons,
            C::Cyans => s.cyans,
            C::DarkMode => s.dark_mode,
            C::DayStreak => s.day_streak,
            C::DifferentBosses => s.different_bosses,
            C::Divines => s.divines,
            C::Dungeons10 => s.dungeons10,
            C::DungeonsVisited => s.dungeons_visited,
            C::EarlyRuns => s.early_runs,
            C::Eggs => s.eggs,
            C::EventKills => s.event_kills,
            C::Fame => s.fame,
            C::FestiveWhites => s.festive_whites,
            C::FirstRunWhites => s.first_run_whites,
            C::Golds => s.golds,
            C::Items => s.items,
            C::Legendaries => s.legendaries,
            C::LongestRunMinutes => s.longest_run_minutes,
            C::LongestSessionHours => s.longest_session_hours,
            C::LuckyRuns => s.lucky_runs,
            C::Minibosses => s.minibosses,
            C::MostColoursOneDay => s.most_colours_one_day,
            C::MostDivinesOneDay => s.most_divines_one_day,
            C::MostEventsOneDay => s.most_events_one_day,
            C::MostFameOneDay => s.most_fame_one_day,
            C::MostLegendariesOneBag => s.most_legendaries_one_bag,
            C::MostRunsOneDungeon => s.most_runs_one_dungeon,
            C::MostWhitesOneDay => s.most_whites_one_day,
            C::MostWhitesOneRun => s.most_whites_one_run,
            C::NewYear => s.new_year,
            C::NightRuns => s.night_runs,
            C::Oranges => s.oranges,
            C::Pets => s.pets,
            C::PlayDays => s.play_days,
            C::PlaySecondsHours => s.play_seconds / 3600,
            C::PracticePerfect => s.practice_perfect,
            C::PracticeSolved => s.practice_solved,
            C::PuzzlePerfect => s.puzzle_perfect,
            C::PuzzleSolved => s.puzzle_solved,
            C::QuickKills => s.quick_kills,
            C::QuickWhites => s.quick_whites,
            C::Rares => s.rares,
            C::Reds => s.reds,
            C::Runs => s.runs,
            C::SeasonalItems => s.seasonal_items,
            C::Shinies => s.shinies,
            C::SoloKills => s.solo_kills,
            C::SpookyWhites => s.spooky_whites,
            C::SpringWhites => s.spring_whites,
            C::Titles => s.titles,
            C::TopBigGroup => s.top_big_group,
            C::TopDamage => s.top_damage,
            C::TradePartners => s.trade_partners,
            C::Trades => s.trades,
            C::ValentineWhites => s.valentine_whites,
            C::VaultItems => s.vault_items,
            C::Wardrobe => s.wardrobe,
            C::WhiteDungeons => s.white_dungeons,
            C::WhiteRunsInARow => s.white_runs_in_a_row,
            C::Whites => s.whites,
            C::RunsIn(k) => s.runs_by.get(k).copied().unwrap_or(0),
            C::BagsIn(k) => s.bags_by.get(k).copied().unwrap_or(0),
        }
    }
}

type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    Tier,
    i64,
    C,
);

fn rows() -> Vec<Row> {
    vec![
        (
            "white1",
            "First White",
            "Loot your first white bag",
            "W",
            Tier::Bronze,
            1,
            C::Whites,
        ),
        (
            "white10",
            "White Collar",
            "Loot 10 white bags",
            "W",
            Tier::Silver,
            10,
            C::Whites,
        ),
        (
            "white50",
            "Snow Pile",
            "Loot 50 white bags",
            "W",
            Tier::Gold,
            50,
            C::Whites,
        ),
        (
            "white100",
            "Blizzard",
            "Loot 100 white bags",
            "W",
            Tier::Pink,
            100,
            C::Whites,
        ),
        (
            "legendary",
            "Ooh, Shiny",
            "Loot a Legendary item",
            "L",
            Tier::Silver,
            1,
            C::Legendaries,
        ),
        (
            "divine",
            "Divine Intervention",
            "Loot a Divine item",
            "D",
            Tier::Pink,
            1,
            C::Divines,
        ),
        (
            "lucky",
            "Lucky Pup",
            "Get two white bags in one run",
            "2",
            Tier::Gold,
            1,
            C::LuckyRuns,
        ),
        (
            "runs10",
            "Getting Started",
            "Finish 10 dungeon runs",
            "R",
            Tier::Bronze,
            10,
            C::Runs,
        ),
        (
            "runs100",
            "Regular",
            "Finish 100 dungeon runs",
            "R",
            Tier::Silver,
            100,
            C::Runs,
        ),
        (
            "runs500",
            "Dungeon Dweller",
            "Finish 500 dungeon runs",
            "R",
            Tier::Gold,
            500,
            C::Runs,
        ),
        (
            "devoted",
            "Devoted",
            "Run the same dungeon 100 times",
            "♥",
            Tier::Gold,
            100,
            C::MostRunsOneDungeon,
        ),
        (
            "boss50",
            "Boss Hunter",
            "Help kill 50 bosses",
            "B",
            Tier::Bronze,
            50,
            C::BossKills,
        ),
        (
            "boss500",
            "Boss Slayer",
            "Help kill 500 bosses",
            "B",
            Tier::Gold,
            500,
            C::BossKills,
        ),
        (
            "topdog",
            "Top Dog",
            "Do the most damage in a group 25 times",
            "1",
            Tier::Silver,
            25,
            C::TopDamage,
        ),
        (
            "solo",
            "Solo Act",
            "Kill a boss doing all the damage",
            "!",
            Tier::Gold,
            1,
            C::SoloKills,
        ),
        (
            "events25",
            "Event Chaser",
            "Help kill 25 realm events",
            "E",
            Tier::Silver,
            25,
            C::EventKills,
        ),
        (
            "fame10k",
            "Famous",
            "Gain 10,000 fame",
            "F",
            Tier::Silver,
            10_000,
            C::Fame,
        ),
        (
            "fame100k",
            "Legend",
            "Gain 100,000 fame",
            "F",
            Tier::Pink,
            100_000,
            C::Fame,
        ),
        (
            "time10",
            "Dedicated",
            "Play for 10 hours",
            "T",
            Tier::Bronze,
            10,
            C::PlaySecondsHours,
        ),
        (
            "time100",
            "Realm Regular",
            "Play for 100 hours",
            "T",
            Tier::Gold,
            100,
            C::PlaySecondsHours,
        ),
        (
            "collect25",
            "Collector",
            "Find 25 items for your collection",
            "C",
            Tier::Bronze,
            25,
            C::Collection,
        ),
        (
            "collect100",
            "Curator",
            "Find 100 items for your collection",
            "C",
            Tier::Gold,
            100,
            C::Collection,
        ),
        (
            "complete",
            "Completionist",
            "Find every item from one dungeon",
            "★",
            Tier::Pink,
            1,
            C::CompletedDungeons,
        ),
        (
            "trades10",
            "Wheeler Dealer",
            "Finish 10 trades",
            "$",
            Tier::Bronze,
            10,
            C::Trades,
        ),
        (
            "puzzle",
            "Puzzle Solved",
            "Solve the Shatters puzzle in game",
            "P",
            Tier::Silver,
            1,
            C::PuzzleSolved,
        ),
        (
            "bigbrain",
            "Big Brain",
            "Solve the Shatters puzzle in the fewest shots",
            "P",
            Tier::Pink,
            1,
            C::PuzzlePerfect,
        ),
        (
            "practice",
            "Puzzle Pup",
            "Solve a practice puzzle perfectly",
            "P",
            Tier::Bronze,
            1,
            C::PracticePerfect,
        ),
        (
            "goodpup",
            "Good Pup",
            "Solve 10 practice puzzles",
            "paw",
            Tier::Bronze,
            10,
            C::PracticeSolved,
        ),
        (
            "verygoodpup",
            "Very Good Pup",
            "Solve 50 practice puzzles",
            "paw",
            Tier::Silver,
            50,
            C::PracticeSolved,
        ),
        (
            "bestinshow",
            "Best in Show",
            "Solve 25 practice puzzles perfectly",
            "paw",
            Tier::Gold,
            25,
            C::PracticePerfect,
        ),
        (
            "bellyrubs",
            "Belly Rubs",
            "Pet the pup 25 times",
            "♥",
            Tier::Bronze,
            25,
            C::Pets,
        ),
        (
            "spoiled",
            "Spoiled Rotten",
            "Pet the pup 500 times",
            "♥",
            Tier::Pink,
            500,
            C::Pets,
        ),
        (
            "fetch",
            "Fetch!",
            "Loot 100 bags of any colour",
            "bone",
            Tier::Bronze,
            100,
            C::Bags,
        ),
        (
            "fetchchamp",
            "Fetch Champion",
            "Loot 1,000 bags of any colour",
            "bone",
            Tier::Gold,
            1000,
            C::Bags,
        ),
        (
            "sniffer",
            "Sniffer Dog",
            "Sniff out a shiny item",
            "★",
            Tier::Silver,
            1,
            C::Shinies,
        ),
        (
            "bonecollector",
            "Bone Collector",
            "Find 10 shiny items",
            "bone",
            Tier::Pink,
            10,
            C::Shinies,
        ),
        (
            "zoomies",
            "Zoomies",
            "Finish 10 dungeon runs in one day",
            "Z",
            Tier::Silver,
            10,
            C::BusiestDay,
        ),
        (
            "midnight",
            "Midnight Walkies",
            "Start a dungeon run between midnight and 4 am",
            "M",
            Tier::Bronze,
            1,
            C::NightRuns,
        ),
        (
            "walkies",
            "Walkies",
            "Run 10 different dungeons",
            "paw",
            Tier::Silver,
            10,
            C::DungeonsVisited,
        ),
        (
            "longwalkies",
            "Long Walkies",
            "Run 30 different dungeons",
            "paw",
            Tier::Gold,
            30,
            C::DungeonsVisited,
        ),
        (
            "packleader",
            "Pack Leader",
            "Do the most damage in a group 100 times",
            "1",
            Tier::Pink,
            100,
            C::TopDamage,
        ),
        (
            "loyal",
            "Loyal Companion",
            "Play on 30 different days",
            "♥",
            Tier::Gold,
            30,
            C::PlayDays,
        ),
        (
            "white250",
            "Avalanche",
            "Loot 250 white bags",
            "W",
            Tier::Pink,
            250,
            C::Whites,
        ),
        (
            "white500",
            "Ice Age",
            "Loot 500 white bags",
            "W",
            Tier::Pink,
            500,
            C::Whites,
        ),
        (
            "jackpot",
            "Jackpot",
            "Get three white bags in one run",
            "3",
            Tier::Pink,
            3,
            C::MostWhitesOneRun,
        ),
        (
            "blessed",
            "Blessed",
            "Loot 10 Divine items",
            "D",
            Tier::Pink,
            10,
            C::Divines,
        ),
        (
            "dungeonmaster",
            "Dungeon Master",
            "Finish 1,000 dungeon runs",
            "R",
            Tier::Pink,
            1000,
            C::Runs,
        ),
        (
            "obsessed",
            "Obsessed",
            "Run the same dungeon 500 times",
            "♥",
            Tier::Pink,
            500,
            C::MostRunsOneDungeon,
        ),
        (
            "traveller",
            "World Traveller",
            "Run 60 different dungeons",
            "paw",
            Tier::Pink,
            60,
            C::DungeonsVisited,
        ),
        (
            "boss2000",
            "Boss Exterminator",
            "Help kill 2,000 bosses",
            "B",
            Tier::Pink,
            2000,
            C::BossKills,
        ),
        (
            "onepuparmy",
            "One Pup Army",
            "Kill 10 bosses doing all the damage",
            "!",
            Tier::Pink,
            10,
            C::SoloKills,
        ),
        (
            "events250",
            "Storm Chaser",
            "Help kill 250 realm events",
            "E",
            Tier::Pink,
            250,
            C::EventKills,
        ),
        (
            "mythic",
            "Mythic",
            "Gain 1,000,000 fame",
            "F",
            Tier::Pink,
            1_000_000,
            C::Fame,
        ),
        (
            "time500",
            "Realm Resident",
            "Play for 500 hours",
            "T",
            Tier::Pink,
            500,
            C::PlaySecondsHours,
        ),
        (
            "bestfriend",
            "Best Friends Forever",
            "Play on 100 different days",
            "♥",
            Tier::Pink,
            100,
            C::PlayDays,
        ),
        (
            "museum",
            "Museum",
            "Find 300 items for your collection",
            "C",
            Tier::Pink,
            300,
            C::Collection,
        ),
        (
            "completionist5",
            "Master Completionist",
            "Find every item from 5 dungeons",
            "★",
            Tier::Pink,
            5,
            C::CompletedDungeons,
        ),
        (
            "shinyhunter",
            "Shiny Hunter",
            "Find 25 shiny items",
            "★",
            Tier::Pink,
            25,
            C::Shinies,
        ),
        (
            "puzzlemaster",
            "Puzzle Master",
            "Solve the Shatters puzzle in the fewest shots 10 times",
            "P",
            Tier::Pink,
            10,
            C::PuzzlePerfect,
        ),
        (
            "puzzleaddict",
            "Puzzle Addict",
            "Solve 500 practice puzzles",
            "paw",
            Tier::Pink,
            500,
            C::PracticeSolved,
        ),
        (
            "turbozoomies",
            "Turbo Zoomies",
            "Finish 25 dungeon runs in one day",
            "Z",
            Tier::Pink,
            25,
            C::BusiestDay,
        ),
        (
            "mostloved",
            "Most Loved Pup",
            "Pet the pup 2,000 times",
            "♥",
            Tier::Pink,
            2000,
            C::Pets,
        ),
        (
            "red1",
            "Seeing Red",
            "Loot a red bag",
            "bone",
            Tier::Bronze,
            1,
            C::Reds,
        ),
        (
            "red25",
            "Red Alert",
            "Loot 25 red bags",
            "bone",
            Tier::Silver,
            25,
            C::Reds,
        ),
        (
            "red100",
            "Crimson Tide",
            "Loot 100 red bags",
            "bone",
            Tier::Gold,
            100,
            C::Reds,
        ),
        (
            "orange10",
            "Orange You Glad",
            "Loot 10 orange bags",
            "bone",
            Tier::Bronze,
            10,
            C::Oranges,
        ),
        (
            "orange100",
            "Tangerine Dream",
            "Loot 100 orange bags",
            "bone",
            Tier::Gold,
            100,
            C::Oranges,
        ),
        (
            "gold25",
            "Golden Retriever",
            "Loot 25 gold bags",
            "bone",
            Tier::Silver,
            25,
            C::Golds,
        ),
        (
            "gold250",
            "Midas Paws",
            "Loot 250 gold bags",
            "bone",
            Tier::Pink,
            250,
            C::Golds,
        ),
        (
            "egg10",
            "Egg Hunt",
            "Loot 10 egg baskets",
            "bone",
            Tier::Bronze,
            10,
            C::Eggs,
        ),
        (
            "egg50",
            "Easter Pup",
            "Loot 50 egg baskets",
            "bone",
            Tier::Gold,
            50,
            C::Eggs,
        ),
        (
            "blue25",
            "Feeling Blue",
            "Loot 25 blue bags",
            "bone",
            Tier::Silver,
            25,
            C::Blues,
        ),
        (
            "blue250",
            "Deep Blue",
            "Loot 250 blue bags",
            "bone",
            Tier::Pink,
            250,
            C::Blues,
        ),
        (
            "cyan1",
            "Cyan Sighting",
            "Loot a cyan bag",
            "bone",
            Tier::Silver,
            1,
            C::Cyans,
        ),
        (
            "cyan10",
            "Cyan Collector",
            "Loot 10 cyan bags",
            "bone",
            Tier::Pink,
            10,
            C::Cyans,
        ),
        (
            "boostwhite",
            "Boost Mode",
            "Loot a boosted white bag",
            "W",
            Tier::Silver,
            1,
            C::BoostedWhites,
        ),
        (
            "boostwhite10",
            "Turbo Snow",
            "Loot 10 boosted white bags",
            "W",
            Tier::Pink,
            10,
            C::BoostedWhites,
        ),
        (
            "boosted100",
            "Supercharged",
            "Loot 100 boosted bags of any colour",
            "bone",
            Tier::Gold,
            100,
            C::Boosted,
        ),
        (
            "rainbow",
            "Taste the Rainbow",
            "Loot a bag of every colour",
            "★",
            Tier::Gold,
            7,
            C::Colours,
        ),
        (
            "doublerainbow",
            "Double Rainbow",
            "Loot a bag of every colour in one day",
            "★",
            Tier::Pink,
            7,
            C::MostColoursOneDay,
        ),
        (
            "rare100",
            "Rare Breed",
            "Loot 100 Rare items",
            "L",
            Tier::Silver,
            100,
            C::Rares,
        ),
        (
            "packrat",
            "Pack Rat",
            "Loot 1,000 items from bags",
            "bone",
            Tier::Gold,
            1000,
            C::Items,
        ),
        (
            "legendtrio",
            "Legendary Trio",
            "Get 3 Legendary items in one bag",
            "L",
            Tier::Pink,
            3,
            C::MostLegendariesOneBag,
        ),
        (
            "divinedouble",
            "Heaven Sent",
            "Loot 2 Divine items in one day",
            "D",
            Tier::Pink,
            2,
            C::MostDivinesOneDay,
        ),
        (
            "snowday",
            "Snow Day",
            "Loot 3 white bags in one day",
            "W",
            Tier::Silver,
            3,
            C::MostWhitesOneDay,
        ),
        (
            "snowstorm",
            "Snowstorm",
            "Loot 5 white bags in one day",
            "W",
            Tier::Gold,
            5,
            C::MostWhitesOneDay,
        ),
        (
            "whiteout10",
            "White Out",
            "Loot white bags in 10 different dungeons",
            "W",
            Tier::Gold,
            10,
            C::WhiteDungeons,
        ),
        (
            "whiteout25",
            "Snow Globe Trotter",
            "Loot white bags in 25 different dungeons",
            "W",
            Tier::Pink,
            25,
            C::WhiteDungeons,
        ),
        (
            "backtoback",
            "Back to Back",
            "Get a white bag in 2 runs in a row",
            "2",
            Tier::Gold,
            2,
            C::WhiteRunsInARow,
        ),
        (
            "beginnersluck",
            "Beginner's Luck",
            "Get a white bag on your first run of a dungeon",
            "!",
            Tier::Gold,
            1,
            C::FirstRunWhites,
        ),
        (
            "smashgrab",
            "Smash and Grab",
            "Get a white bag in a run under 5 minutes",
            "Z",
            Tier::Pink,
            1,
            C::QuickWhites,
        ),
        (
            "spooky",
            "Spooky Pup",
            "Loot a white bag in October",
            "W",
            Tier::Silver,
            1,
            C::SpookyWhites,
        ),
        (
            "festive",
            "Festive Pup",
            "Loot a white bag in December",
            "W",
            Tier::Silver,
            1,
            C::FestiveWhites,
        ),
        (
            "earlybird",
            "Early Bird",
            "Start a dungeon run between 5 and 7 am",
            "M",
            Tier::Bronze,
            1,
            C::EarlyRuns,
        ),
        (
            "nightowl",
            "Night Owl",
            "Start 50 runs between midnight and 4 am",
            "M",
            Tier::Gold,
            50,
            C::NightRuns,
        ),
        (
            "longhaul",
            "Long Haul",
            "Spend an hour in one dungeon",
            "T",
            Tier::Silver,
            60,
            C::LongestRunMinutes,
        ),
        (
            "regulars",
            "Regular Customer",
            "Run 10 different dungeons 10 times each",
            "R",
            Tier::Gold,
            10,
            C::Dungeons10,
        ),
        (
            "dailywalk",
            "Daily Walkies",
            "Play 7 days in a row",
            "♥",
            Tier::Silver,
            7,
            C::DayStreak,
        ),
        (
            "goodhabit",
            "Good Habit",
            "Play 30 days in a row",
            "♥",
            Tier::Pink,
            30,
            C::DayStreak,
        ),
        (
            "session6",
            "Marathon Pup",
            "Play for 6 hours in one go",
            "T",
            Tier::Gold,
            6,
            C::LongestSessionHours,
        ),
        (
            "session12",
            "No Sleep Pup",
            "Play for 12 hours in one go",
            "T",
            Tier::Pink,
            12,
            C::LongestSessionHours,
        ),
        (
            "time1000",
            "Realm Lifer",
            "Play for 1,000 hours",
            "T",
            Tier::Pink,
            1000,
            C::PlaySecondsHours,
        ),
        (
            "newyear",
            "Happy New Year",
            "Play on the 1st of January",
            "★",
            Tier::Gold,
            1,
            C::NewYear,
        ),
        (
            "firstbite",
            "First Bite",
            "Help kill a boss",
            "B",
            Tier::Bronze,
            1,
            C::BossKills,
        ),
        (
            "mini100",
            "Mini Menace",
            "Help kill 100 minibosses",
            "B",
            Tier::Silver,
            100,
            C::Minibosses,
        ),
        (
            "mini1000",
            "Mini Massacre",
            "Help kill 1,000 minibosses",
            "B",
            Tier::Pink,
            1000,
            C::Minibosses,
        ),
        (
            "bestiary25",
            "Monster Manual",
            "Kill 25 different bosses",
            "B",
            Tier::Gold,
            25,
            C::DifferentBosses,
        ),
        (
            "quickkill",
            "Speed Kill",
            "Kill a boss in under 10 seconds",
            "!",
            Tier::Gold,
            1,
            C::QuickKills,
        ),
        (
            "hit100k",
            "Heavy Hitter",
            "Do 100,000 damage to one boss",
            "!",
            Tier::Gold,
            100_000,
            C::BiggestHit,
        ),
        (
            "showoff",
            "Show Off",
            "Do the most damage in a group 5 times",
            "1",
            Tier::Bronze,
            5,
            C::TopDamage,
        ),
        (
            "topofpack",
            "Top of the Pack",
            "Do the most damage with 10 or more players",
            "1",
            Tier::Pink,
            1,
            C::TopBigGroup,
        ),
        (
            "eventday",
            "Event Marathon",
            "Help kill 20 realm events in one day",
            "E",
            Tier::Pink,
            20,
            C::MostEventsOneDay,
        ),
        (
            "events100",
            "Event Regular",
            "Help kill 100 realm events",
            "E",
            Tier::Gold,
            100,
            C::EventKills,
        ),
        (
            "fame1k",
            "Rising Star",
            "Gain 1,000 fame",
            "F",
            Tier::Bronze,
            1000,
            C::Fame,
        ),
        (
            "famerush",
            "Fame Rush",
            "Gain 2,000 fame in one day",
            "F",
            Tier::Gold,
            2000,
            C::MostFameOneDay,
        ),
        (
            "class5",
            "Class Act",
            "Gain fame on 5 different classes",
            "C",
            Tier::Silver,
            5,
            C::Classes,
        ),
        (
            "class10",
            "Jack of All Trades",
            "Gain fame on 10 different classes",
            "C",
            Tier::Gold,
            10,
            C::Classes,
        ),
        (
            "class15",
            "Master of Many",
            "Gain fame on 15 different classes",
            "C",
            Tier::Pink,
            15,
            C::Classes,
        ),
        (
            "trades50",
            "Haggler",
            "Finish 50 trades",
            "$",
            Tier::Silver,
            50,
            C::Trades,
        ),
        (
            "trades100",
            "Trader Pup",
            "Finish 100 trades",
            "$",
            Tier::Gold,
            100,
            C::Trades,
        ),
        (
            "partners25",
            "Social Butterfly",
            "Trade with 25 different players",
            "$",
            Tier::Pink,
            25,
            C::TradePartners,
        ),
        (
            "collect50",
            "Hobbyist",
            "Find 50 items for your collection",
            "C",
            Tier::Silver,
            50,
            C::Collection,
        ),
        (
            "collect200",
            "Gallery",
            "Find 200 items for your collection",
            "C",
            Tier::Pink,
            200,
            C::Collection,
        ),
        (
            "shiny3",
            "Sparkle",
            "Find 3 shiny items",
            "★",
            Tier::Gold,
            3,
            C::Shinies,
        ),
        (
            "vault100",
            "Vault Keeper",
            "Have 100 different items in your vaults",
            "V",
            Tier::Gold,
            100,
            C::VaultItems,
        ),
        (
            "seasonal25",
            "Seasonal Stash",
            "Own 25 different items in seasonal",
            "S",
            Tier::Silver,
            25,
            C::SeasonalItems,
        ),
        (
            "pets100",
            "Head Scratches",
            "Pet the pup 100 times",
            "♥",
            Tier::Silver,
            100,
            C::Pets,
        ),
        (
            "practice100",
            "Puzzle Champ",
            "Solve 100 practice puzzles",
            "paw",
            Tier::Gold,
            100,
            C::PracticeSolved,
        ),
        (
            "practiceperfect100",
            "Flawless",
            "Solve 100 practice puzzles perfectly",
            "paw",
            Tier::Pink,
            100,
            C::PracticePerfect,
        ),
        (
            "nightpup",
            "Night Pup",
            "Turn on dark mode",
            "M",
            Tier::Bronze,
            1,
            C::DarkMode,
        ),
        (
            "dressup",
            "Dress Up",
            "Unlock 10 hats and outfits for the pup",
            "paw",
            Tier::Gold,
            10,
            C::Wardrobe,
        ),
        (
            "titles5",
            "Title Holder",
            "Wear 5 different titles",
            "T",
            Tier::Silver,
            5,
            C::Titles,
        ),
        (
            "titles25",
            "Name Dropper",
            "Wear 25 different titles",
            "T",
            Tier::Pink,
            25,
            C::Titles,
        ),
        (
            "badges25",
            "Badge Collector",
            "Unlock 25 badges",
            "★",
            Tier::Gold,
            25,
            C::Badges,
        ),
        (
            "badges75",
            "Decorated",
            "Unlock 75 badges",
            "★",
            Tier::Pink,
            75,
            C::Badges,
        ),
        (
            "white25",
            "Snowball",
            "Loot 25 white bags",
            "W",
            Tier::Silver,
            25,
            C::Whites,
        ),
        (
            "sweetheart",
            "Sweetheart",
            "Loot a white bag in February",
            "♥",
            Tier::Silver,
            1,
            C::ValentineWhites,
        ),
        (
            "springpup",
            "Spring Pup",
            "Loot a white bag in April",
            "W",
            Tier::Silver,
            1,
            C::SpringWhites,
        ),
        (
            "egg100",
            "Egg Hoarder",
            "Loot 100 egg baskets",
            "bone",
            Tier::Pink,
            100,
            C::Eggs,
        ),
        (
            "legendary10",
            "Shiny Things",
            "Loot 10 Legendary items",
            "L",
            Tier::Silver,
            10,
            C::Legendaries,
        ),
        (
            "legendary50",
            "Treasure Hunter",
            "Loot 50 Legendary items",
            "L",
            Tier::Gold,
            50,
            C::Legendaries,
        ),
        (
            "divine5",
            "Heavenly",
            "Loot 5 Divine items",
            "D",
            Tier::Gold,
            5,
            C::Divines,
        ),
        (
            "rare500",
            "Rare Collector",
            "Loot 500 Rare items",
            "L",
            Tier::Gold,
            500,
            C::Rares,
        ),
        (
            "items5000",
            "Overflowing Backpack",
            "Loot 5,000 items from bags",
            "bone",
            Tier::Pink,
            5000,
            C::Items,
        ),
        (
            "runs50",
            "Getting Comfy",
            "Finish 50 dungeon runs",
            "R",
            Tier::Bronze,
            50,
            C::Runs,
        ),
        (
            "runs250",
            "Seasoned Explorer",
            "Finish 250 dungeon runs",
            "R",
            Tier::Gold,
            250,
            C::Runs,
        ),
        (
            "runs2500",
            "Dungeon Royalty",
            "Finish 2,500 dungeon runs",
            "R",
            Tier::Pink,
            2500,
            C::Runs,
        ),
        (
            "favourite",
            "Favourite Spot",
            "Run the same dungeon 25 times",
            "♥",
            Tier::Silver,
            25,
            C::MostRunsOneDungeon,
        ),
        (
            "explorer20",
            "Explorer",
            "Run 20 different dungeons",
            "paw",
            Tier::Gold,
            20,
            C::DungeonsVisited,
        ),
        (
            "earlybird25",
            "Morning Pup",
            "Start 25 runs between 5 and 7 am",
            "M",
            Tier::Gold,
            25,
            C::EarlyRuns,
        ),
        (
            "nightowl200",
            "Nocturnal",
            "Start 200 runs between midnight and 4 am",
            "M",
            Tier::Pink,
            200,
            C::NightRuns,
        ),
        (
            "boss100",
            "Boss Botherer",
            "Help kill 100 bosses",
            "B",
            Tier::Silver,
            100,
            C::BossKills,
        ),
        (
            "boss1000",
            "Boss Bane",
            "Help kill 1,000 bosses",
            "B",
            Tier::Pink,
            1000,
            C::BossKills,
        ),
        (
            "events10",
            "Event Rookie",
            "Help kill 10 realm events",
            "E",
            Tier::Bronze,
            10,
            C::EventKills,
        ),
        (
            "events500",
            "Tempest",
            "Help kill 500 realm events",
            "E",
            Tier::Pink,
            500,
            C::EventKills,
        ),
        (
            "quickkill10",
            "Speed Demon",
            "Kill 10 bosses in under 10 seconds",
            "!",
            Tier::Pink,
            10,
            C::QuickKills,
        ),
        (
            "fame50k",
            "Celebrity",
            "Gain 50,000 fame",
            "F",
            Tier::Gold,
            50_000,
            C::Fame,
        ),
        (
            "fame500k",
            "Superstar",
            "Gain 500,000 fame",
            "F",
            Tier::Pink,
            500_000,
            C::Fame,
        ),
        (
            "session3",
            "Long Walk",
            "Play for 3 hours in one go",
            "T",
            Tier::Bronze,
            3,
            C::LongestSessionHours,
        ),
        (
            "time50",
            "Comfy",
            "Play for 50 hours",
            "T",
            Tier::Silver,
            50,
            C::PlaySecondsHours,
        ),
        (
            "time250",
            "Homebody",
            "Play for 250 hours",
            "T",
            Tier::Gold,
            250,
            C::PlaySecondsHours,
        ),
        (
            "days7",
            "First Week",
            "Play on 7 different days",
            "♥",
            Tier::Bronze,
            7,
            C::PlayDays,
        ),
        (
            "days60",
            "Two Months Strong",
            "Play on 60 different days",
            "♥",
            Tier::Gold,
            60,
            C::PlayDays,
        ),
        (
            "days200",
            "Old Friends",
            "Play on 200 different days",
            "♥",
            Tier::Pink,
            200,
            C::PlayDays,
        ),
        (
            "fortnight",
            "Fortnight",
            "Play 14 days in a row",
            "♥",
            Tier::Gold,
            14,
            C::DayStreak,
        ),
        (
            "collect10",
            "Starter Set",
            "Find 10 items for your collection",
            "C",
            Tier::Bronze,
            10,
            C::Collection,
        ),
        (
            "collect400",
            "Hall of Fame",
            "Find 400 items for your collection",
            "C",
            Tier::Pink,
            400,
            C::Collection,
        ),
        (
            "complete3",
            "Set Finisher",
            "Find every item from 3 dungeons",
            "★",
            Tier::Gold,
            3,
            C::CompletedDungeons,
        ),
        (
            "complete10",
            "Dungeon Scholar",
            "Find every item from 10 dungeons",
            "★",
            Tier::Pink,
            10,
            C::CompletedDungeons,
        ),
        (
            "shiny50",
            "Glitter Pup",
            "Find 50 shiny items",
            "★",
            Tier::Pink,
            50,
            C::Shinies,
        ),
        (
            "trades25",
            "Market Regular",
            "Finish 25 trades",
            "$",
            Tier::Bronze,
            25,
            C::Trades,
        ),
        (
            "trades250",
            "Trade Baron",
            "Finish 250 trades",
            "$",
            Tier::Pink,
            250,
            C::Trades,
        ),
        (
            "partners5",
            "Making Friends",
            "Trade with 5 different players",
            "$",
            Tier::Bronze,
            5,
            C::TradePartners,
        ),
        (
            "pets1",
            "First Pat",
            "Pet the pup",
            "♥",
            Tier::Bronze,
            1,
            C::Pets,
        ),
        (
            "practice1000",
            "Puzzle Wizard",
            "Solve 1,000 practice puzzles",
            "paw",
            Tier::Pink,
            1000,
            C::PracticeSolved,
        ),
        (
            "fashionista",
            "Fashionista",
            "Unlock 25 hats and outfits for the pup",
            "paw",
            Tier::Pink,
            25,
            C::Wardrobe,
        ),
        (
            "badges50",
            "Medal Rack",
            "Unlock 50 badges",
            "★",
            Tier::Gold,
            50,
            C::Badges,
        ),
        (
            "e-bags1",
            "First Fetch",
            "Loot your first bag",
            "bone",
            Tier::Bronze,
            1,
            C::Bags,
        ),
        (
            "e-bags2",
            "Double Fetch",
            "Loot 2 bags of any colour",
            "bone",
            Tier::Bronze,
            2,
            C::Bags,
        ),
        (
            "e-bags3",
            "Hat Trick of Bags",
            "Loot 3 bags of any colour",
            "bone",
            Tier::Bronze,
            3,
            C::Bags,
        ),
        (
            "e-bags5",
            "Handful of Bags",
            "Loot 5 bags of any colour",
            "bone",
            Tier::Bronze,
            5,
            C::Bags,
        ),
        (
            "e-bags10",
            "Bag Buddy",
            "Loot 10 bags of any colour",
            "bone",
            Tier::Bronze,
            10,
            C::Bags,
        ),
        (
            "e-bags15",
            "Bag Pal",
            "Loot 15 bags of any colour",
            "bone",
            Tier::Bronze,
            15,
            C::Bags,
        ),
        (
            "e-bags20",
            "Bag Bestie",
            "Loot 20 bags of any colour",
            "bone",
            Tier::Bronze,
            20,
            C::Bags,
        ),
        (
            "e-bags30",
            "Sack Sniffer",
            "Loot 30 bags of any colour",
            "bone",
            Tier::Bronze,
            30,
            C::Bags,
        ),
        (
            "e-bags40",
            "Pouch Pup",
            "Loot 40 bags of any colour",
            "bone",
            Tier::Bronze,
            40,
            C::Bags,
        ),
        (
            "e-bags50",
            "Bag Fifty",
            "Loot 50 bags of any colour",
            "bone",
            Tier::Silver,
            50,
            C::Bags,
        ),
        (
            "e-bags60",
            "Satchel Seeker",
            "Loot 60 bags of any colour",
            "bone",
            Tier::Silver,
            60,
            C::Bags,
        ),
        (
            "e-bags75",
            "Loot Hound",
            "Loot 75 bags of any colour",
            "bone",
            Tier::Silver,
            75,
            C::Bags,
        ),
        (
            "e-bags150",
            "Bag Bundle",
            "Loot 150 bags of any colour",
            "bone",
            Tier::Silver,
            150,
            C::Bags,
        ),
        (
            "e-bags200",
            "Bag Barrel",
            "Loot 200 bags of any colour",
            "bone",
            Tier::Silver,
            200,
            C::Bags,
        ),
        (
            "e-bags250",
            "Bag Mountain",
            "Loot 250 bags of any colour",
            "bone",
            Tier::Silver,
            250,
            C::Bags,
        ),
        (
            "e-bags300",
            "Bag Tower",
            "Loot 300 bags of any colour",
            "bone",
            Tier::Silver,
            300,
            C::Bags,
        ),
        (
            "e-bags400",
            "Bag Castle",
            "Loot 400 bags of any colour",
            "bone",
            Tier::Gold,
            400,
            C::Bags,
        ),
        (
            "e-bags500",
            "Bag Kingdom",
            "Loot 500 bags of any colour",
            "bone",
            Tier::Gold,
            500,
            C::Bags,
        ),
        (
            "e-runs1",
            "First Steps",
            "Finish your first dungeon run",
            "R",
            Tier::Bronze,
            1,
            C::Runs,
        ),
        (
            "e-runs2",
            "Second Helping",
            "Finish 2 dungeon runs",
            "R",
            Tier::Bronze,
            2,
            C::Runs,
        ),
        (
            "e-runs3",
            "Third Time Lucky",
            "Finish 3 dungeon runs",
            "R",
            Tier::Bronze,
            3,
            C::Runs,
        ),
        (
            "e-runs5",
            "High Five",
            "Finish 5 dungeon runs",
            "R",
            Tier::Bronze,
            5,
            C::Runs,
        ),
        (
            "e-runs15",
            "Warming Up",
            "Finish 15 dungeon runs",
            "R",
            Tier::Bronze,
            15,
            C::Runs,
        ),
        (
            "e-runs20",
            "Into the Groove",
            "Finish 20 dungeon runs",
            "R",
            Tier::Bronze,
            20,
            C::Runs,
        ),
        (
            "e-runs25",
            "Quarter Century",
            "Finish 25 dungeon runs",
            "R",
            Tier::Bronze,
            25,
            C::Runs,
        ),
        (
            "e-runs30",
            "Thirty Trips",
            "Finish 30 dungeon runs",
            "R",
            Tier::Bronze,
            30,
            C::Runs,
        ),
        (
            "e-runs40",
            "Forty Forays",
            "Finish 40 dungeon runs",
            "R",
            Tier::Silver,
            40,
            C::Runs,
        ),
        (
            "e-runs60",
            "Sixty Strolls",
            "Finish 60 dungeon runs",
            "R",
            Tier::Silver,
            60,
            C::Runs,
        ),
        (
            "e-runs75",
            "Seasoned Sniffer",
            "Finish 75 dungeon runs",
            "R",
            Tier::Silver,
            75,
            C::Runs,
        ),
        (
            "e-runs150",
            "Trail Blazer",
            "Finish 150 dungeon runs",
            "R",
            Tier::Silver,
            150,
            C::Runs,
        ),
        (
            "e-runs200",
            "Path Finder",
            "Finish 200 dungeon runs",
            "R",
            Tier::Silver,
            200,
            C::Runs,
        ),
        (
            "e-runs300",
            "Dungeon Diver",
            "Finish 300 dungeon runs",
            "R",
            Tier::Gold,
            300,
            C::Runs,
        ),
        (
            "e-whites2",
            "Snow Twins",
            "Loot 2 white bags",
            "W",
            Tier::Bronze,
            2,
            C::Whites,
        ),
        (
            "e-whites3",
            "Snow Trio",
            "Loot 3 white bags",
            "W",
            Tier::Bronze,
            3,
            C::Whites,
        ),
        (
            "e-whites4",
            "Four Flakes",
            "Loot 4 white bags",
            "W",
            Tier::Bronze,
            4,
            C::Whites,
        ),
        (
            "e-whites5",
            "Flurry",
            "Loot 5 white bags",
            "W",
            Tier::Bronze,
            5,
            C::Whites,
        ),
        (
            "e-whites15",
            "Snow Angel",
            "Loot 15 white bags",
            "W",
            Tier::Silver,
            15,
            C::Whites,
        ),
        (
            "e-whites20",
            "Snowdrift",
            "Loot 20 white bags",
            "W",
            Tier::Silver,
            20,
            C::Whites,
        ),
        (
            "e-reds2",
            "Cherry Pair",
            "Loot 2 red bags",
            "bone",
            Tier::Bronze,
            2,
            C::Reds,
        ),
        (
            "e-reds3",
            "Rosy Trio",
            "Loot 3 red bags",
            "bone",
            Tier::Bronze,
            3,
            C::Reds,
        ),
        (
            "e-reds5",
            "Ruby Handful",
            "Loot 5 red bags",
            "bone",
            Tier::Bronze,
            5,
            C::Reds,
        ),
        (
            "e-reds10",
            "Red Ten",
            "Loot 10 red bags",
            "bone",
            Tier::Bronze,
            10,
            C::Reds,
        ),
        (
            "e-reds15",
            "Scarlet Stash",
            "Loot 15 red bags",
            "bone",
            Tier::Silver,
            15,
            C::Reds,
        ),
        (
            "e-reds20",
            "Crimson Crate",
            "Loot 20 red bags",
            "bone",
            Tier::Silver,
            20,
            C::Reds,
        ),
        (
            "e-reds50",
            "Red Fifty",
            "Loot 50 red bags",
            "bone",
            Tier::Silver,
            50,
            C::Reds,
        ),
        (
            "e-reds75",
            "Red Hoard",
            "Loot 75 red bags",
            "bone",
            Tier::Gold,
            75,
            C::Reds,
        ),
        (
            "e-oranges1",
            "Tangerine Treat",
            "Loot an orange bag",
            "bone",
            Tier::Bronze,
            1,
            C::Oranges,
        ),
        (
            "e-oranges2",
            "Citrus Pair",
            "Loot 2 orange bags",
            "bone",
            Tier::Bronze,
            2,
            C::Oranges,
        ),
        (
            "e-oranges3",
            "Orange Trio",
            "Loot 3 orange bags",
            "bone",
            Tier::Bronze,
            3,
            C::Oranges,
        ),
        (
            "e-oranges5",
            "Juicy Five",
            "Loot 5 orange bags",
            "bone",
            Tier::Bronze,
            5,
            C::Oranges,
        ),
        (
            "e-oranges15",
            "Marmalade",
            "Loot 15 orange bags",
            "bone",
            Tier::Silver,
            15,
            C::Oranges,
        ),
        (
            "e-oranges20",
            "Orchard",
            "Loot 20 orange bags",
            "bone",
            Tier::Silver,
            20,
            C::Oranges,
        ),
        (
            "e-oranges50",
            "Orange Fifty",
            "Loot 50 orange bags",
            "bone",
            Tier::Silver,
            50,
            C::Oranges,
        ),
        (
            "e-oranges75",
            "Orange Grove",
            "Loot 75 orange bags",
            "bone",
            Tier::Gold,
            75,
            C::Oranges,
        ),
        (
            "e-golds1",
            "Gold Star",
            "Loot a gold bag",
            "bone",
            Tier::Bronze,
            1,
            C::Golds,
        ),
        (
            "e-golds2",
            "Golden Pair",
            "Loot 2 gold bags",
            "bone",
            Tier::Bronze,
            2,
            C::Golds,
        ),
        (
            "e-golds3",
            "Golden Trio",
            "Loot 3 gold bags",
            "bone",
            Tier::Bronze,
            3,
            C::Golds,
        ),
        (
            "e-golds5",
            "Gold Rush",
            "Loot 5 gold bags",
            "bone",
            Tier::Bronze,
            5,
            C::Golds,
        ),
        (
            "e-golds10",
            "Gold Ten",
            "Loot 10 gold bags",
            "bone",
            Tier::Silver,
            10,
            C::Golds,
        ),
        (
            "e-golds15",
            "Gilded Pup",
            "Loot 15 gold bags",
            "bone",
            Tier::Silver,
            15,
            C::Golds,
        ),
        (
            "e-golds50",
            "Gold Fifty",
            "Loot 50 gold bags",
            "bone",
            Tier::Silver,
            50,
            C::Golds,
        ),
        (
            "e-golds75",
            "Gold Vault",
            "Loot 75 gold bags",
            "bone",
            Tier::Gold,
            75,
            C::Golds,
        ),
        (
            "e-eggs1",
            "First Egg",
            "Loot an egg basket",
            "bone",
            Tier::Bronze,
            1,
            C::Eggs,
        ),
        (
            "e-eggs2",
            "Egg Pair",
            "Loot 2 egg baskets",
            "bone",
            Tier::Bronze,
            2,
            C::Eggs,
        ),
        (
            "e-eggs3",
            "Egg Trio",
            "Loot 3 egg baskets",
            "bone",
            Tier::Bronze,
            3,
            C::Eggs,
        ),
        (
            "e-eggs5",
            "Egg Hunt Begins",
            "Loot 5 egg baskets",
            "bone",
            Tier::Bronze,
            5,
            C::Eggs,
        ),
        (
            "e-eggs15",
            "Basket Case",
            "Loot 15 egg baskets",
            "bone",
            Tier::Silver,
            15,
            C::Eggs,
        ),
        (
            "e-eggs20",
            "Egg Stash",
            "Loot 20 egg baskets",
            "bone",
            Tier::Silver,
            20,
            C::Eggs,
        ),
        (
            "e-eggs25",
            "Egg Hoard",
            "Loot 25 egg baskets",
            "bone",
            Tier::Gold,
            25,
            C::Eggs,
        ),
        (
            "e-blues1",
            "Into the Blue",
            "Loot a blue bag",
            "bone",
            Tier::Bronze,
            1,
            C::Blues,
        ),
        (
            "e-blues2",
            "Blue Pair",
            "Loot 2 blue bags",
            "bone",
            Tier::Bronze,
            2,
            C::Blues,
        ),
        (
            "e-blues3",
            "Blue Trio",
            "Loot 3 blue bags",
            "bone",
            Tier::Bronze,
            3,
            C::Blues,
        ),
        (
            "e-blues5",
            "Blue Five",
            "Loot 5 blue bags",
            "bone",
            Tier::Bronze,
            5,
            C::Blues,
        ),
        (
            "e-blues10",
            "Blue Ten",
            "Loot 10 blue bags",
            "bone",
            Tier::Silver,
            10,
            C::Blues,
        ),
        (
            "e-blues15",
            "Sky High",
            "Loot 15 blue bags",
            "bone",
            Tier::Silver,
            15,
            C::Blues,
        ),
        (
            "e-blues50",
            "Ocean Pup",
            "Loot 50 blue bags",
            "bone",
            Tier::Silver,
            50,
            C::Blues,
        ),
        (
            "e-blues75",
            "Blue Lagoon",
            "Loot 75 blue bags",
            "bone",
            Tier::Gold,
            75,
            C::Blues,
        ),
        (
            "e-cyans2",
            "Cyan Pair",
            "Loot 2 cyan bags",
            "bone",
            Tier::Bronze,
            2,
            C::Cyans,
        ),
        (
            "e-cyans3",
            "Cyan Trio",
            "Loot 3 cyan bags",
            "bone",
            Tier::Bronze,
            3,
            C::Cyans,
        ),
        (
            "e-cyans5",
            "Cyan Five",
            "Loot 5 cyan bags",
            "bone",
            Tier::Silver,
            5,
            C::Cyans,
        ),
        (
            "e-rares1",
            "Rare Find",
            "Loot a Rare item",
            "L",
            Tier::Bronze,
            1,
            C::Rares,
        ),
        (
            "e-rares5",
            "Rare Five",
            "Loot 5 Rare items",
            "L",
            Tier::Bronze,
            5,
            C::Rares,
        ),
        (
            "e-rares10",
            "Rare Ten",
            "Loot 10 Rare items",
            "L",
            Tier::Bronze,
            10,
            C::Rares,
        ),
        (
            "e-rares25",
            "Rarely Seen",
            "Loot 25 Rare items",
            "L",
            Tier::Silver,
            25,
            C::Rares,
        ),
        (
            "e-rares50",
            "Rare Fifty",
            "Loot 50 Rare items",
            "L",
            Tier::Silver,
            50,
            C::Rares,
        ),
        (
            "e-legendaries2",
            "Legend Pair",
            "Loot 2 Legendary items",
            "L",
            Tier::Bronze,
            2,
            C::Legendaries,
        ),
        (
            "e-legendaries3",
            "Legend Trio",
            "Loot 3 Legendary items",
            "L",
            Tier::Bronze,
            3,
            C::Legendaries,
        ),
        (
            "e-legendaries5",
            "Legend Five",
            "Loot 5 Legendary items",
            "L",
            Tier::Bronze,
            5,
            C::Legendaries,
        ),
        (
            "e-legendaries15",
            "Legendary Pup",
            "Loot 15 Legendary items",
            "L",
            Tier::Silver,
            15,
            C::Legendaries,
        ),
        (
            "e-legendaries20",
            "Legend Twenty",
            "Loot 20 Legendary items",
            "L",
            Tier::Silver,
            20,
            C::Legendaries,
        ),
        (
            "e-items10",
            "Pocketful",
            "Loot 10 items from bags",
            "bone",
            Tier::Bronze,
            10,
            C::Items,
        ),
        (
            "e-items25",
            "Armful",
            "Loot 25 items from bags",
            "bone",
            Tier::Bronze,
            25,
            C::Items,
        ),
        (
            "e-items50",
            "Backpack Full",
            "Loot 50 items from bags",
            "bone",
            Tier::Bronze,
            50,
            C::Items,
        ),
        (
            "e-items100",
            "Item Hundred",
            "Loot 100 items from bags",
            "bone",
            Tier::Silver,
            100,
            C::Items,
        ),
        (
            "e-items250",
            "Item Pile",
            "Loot 250 items from bags",
            "bone",
            Tier::Silver,
            250,
            C::Items,
        ),
        (
            "e-items500",
            "Item Heap",
            "Loot 500 items from bags",
            "bone",
            Tier::Silver,
            500,
            C::Items,
        ),
        (
            "e-boosted1",
            "Boosted!",
            "Loot a boosted bag",
            "W",
            Tier::Bronze,
            1,
            C::Boosted,
        ),
        (
            "e-boosted5",
            "Boost Five",
            "Loot 5 boosted bags",
            "W",
            Tier::Bronze,
            5,
            C::Boosted,
        ),
        (
            "e-boosted10",
            "Boost Ten",
            "Loot 10 boosted bags",
            "W",
            Tier::Bronze,
            10,
            C::Boosted,
        ),
        (
            "e-boosted25",
            "Turbo Pup",
            "Loot 25 boosted bags",
            "W",
            Tier::Silver,
            25,
            C::Boosted,
        ),
        (
            "e-boosted50",
            "Boost Fifty",
            "Loot 50 boosted bags",
            "W",
            Tier::Silver,
            50,
            C::Boosted,
        ),
        (
            "e-colours2",
            "Two Tone",
            "Loot bags of 2 different colours",
            "★",
            Tier::Bronze,
            2,
            C::Colours,
        ),
        (
            "e-colours3",
            "Tricolour",
            "Loot bags of 3 different colours",
            "★",
            Tier::Bronze,
            3,
            C::Colours,
        ),
        (
            "e-colours4",
            "Four Colours",
            "Loot bags of 4 different colours",
            "★",
            Tier::Bronze,
            4,
            C::Colours,
        ),
        (
            "e-colours5",
            "Five Colours",
            "Loot bags of 5 different colours",
            "★",
            Tier::Silver,
            5,
            C::Colours,
        ),
        (
            "e-colours6",
            "Nearly Rainbow",
            "Loot bags of 6 different colours",
            "★",
            Tier::Silver,
            6,
            C::Colours,
        ),
        (
            "e-bossills3",
            "Boss Trio",
            "Help kill 3 bosses",
            "B",
            Tier::Bronze,
            3,
            C::BossKills,
        ),
        (
            "e-bossills5",
            "Boss Five",
            "Help kill 5 bosses",
            "B",
            Tier::Bronze,
            5,
            C::BossKills,
        ),
        (
            "e-bossills10",
            "Boss Ten",
            "Help kill 10 bosses",
            "B",
            Tier::Bronze,
            10,
            C::BossKills,
        ),
        (
            "e-bossills15",
            "Boss Fifteen",
            "Help kill 15 bosses",
            "B",
            Tier::Bronze,
            15,
            C::BossKills,
        ),
        (
            "e-bossills20",
            "Boss Twenty",
            "Help kill 20 bosses",
            "B",
            Tier::Bronze,
            20,
            C::BossKills,
        ),
        (
            "e-bossills25",
            "Boss Basher",
            "Help kill 25 bosses",
            "B",
            Tier::Silver,
            25,
            C::BossKills,
        ),
        (
            "e-bossills75",
            "Boss Bother",
            "Help kill 75 bosses",
            "B",
            Tier::Silver,
            75,
            C::BossKills,
        ),
        (
            "e-bossills150",
            "Boss Brawler",
            "Help kill 150 bosses",
            "B",
            Tier::Silver,
            150,
            C::BossKills,
        ),
        (
            "e-bossills200",
            "Boss Buster",
            "Help kill 200 bosses",
            "B",
            Tier::Silver,
            200,
            C::BossKills,
        ),
        (
            "e-bossills250",
            "Boss Breaker",
            "Help kill 250 bosses",
            "B",
            Tier::Silver,
            250,
            C::BossKills,
        ),
        (
            "e-bossills300",
            "Boss Boxer",
            "Help kill 300 bosses",
            "B",
            Tier::Gold,
            300,
            C::BossKills,
        ),
        (
            "e-topamage1",
            "Top Pup",
            "Do the most damage in a group",
            "1",
            Tier::Bronze,
            1,
            C::TopDamage,
        ),
        (
            "e-topamage3",
            "Top Three",
            "Do the most damage in a group 3 times",
            "1",
            Tier::Bronze,
            3,
            C::TopDamage,
        ),
        (
            "e-topamage10",
            "Top Ten",
            "Do the most damage in a group 10 times",
            "1",
            Tier::Silver,
            10,
            C::TopDamage,
        ),
        (
            "e-topamage15",
            "Top Fifteen",
            "Do the most damage in a group 15 times",
            "1",
            Tier::Silver,
            15,
            C::TopDamage,
        ),
        (
            "e-topamage50",
            "Top Fifty",
            "Do the most damage in a group 50 times",
            "1",
            Tier::Silver,
            50,
            C::TopDamage,
        ),
        (
            "e-eventills1",
            "Event Newbie",
            "Help kill a realm event",
            "E",
            Tier::Bronze,
            1,
            C::EventKills,
        ),
        (
            "e-eventills3",
            "Event Trio",
            "Help kill 3 realm events",
            "E",
            Tier::Bronze,
            3,
            C::EventKills,
        ),
        (
            "e-eventills5",
            "Event Five",
            "Help kill 5 realm events",
            "E",
            Tier::Bronze,
            5,
            C::EventKills,
        ),
        (
            "e-eventills15",
            "Event Fifteen",
            "Help kill 15 realm events",
            "E",
            Tier::Silver,
            15,
            C::EventKills,
        ),
        (
            "e-eventills50",
            "Event Fifty",
            "Help kill 50 realm events",
            "E",
            Tier::Silver,
            50,
            C::EventKills,
        ),
        (
            "e-eventills75",
            "Event Expert",
            "Help kill 75 realm events",
            "E",
            Tier::Silver,
            75,
            C::EventKills,
        ),
        (
            "e-minibosses1",
            "Mini Me",
            "Help kill a miniboss",
            "B",
            Tier::Bronze,
            1,
            C::Minibosses,
        ),
        (
            "e-minibosses5",
            "Mini Five",
            "Help kill 5 minibosses",
            "B",
            Tier::Bronze,
            5,
            C::Minibosses,
        ),
        (
            "e-minibosses10",
            "Mini Ten",
            "Help kill 10 minibosses",
            "B",
            Tier::Bronze,
            10,
            C::Minibosses,
        ),
        (
            "e-minibosses25",
            "Mini Mob",
            "Help kill 25 minibosses",
            "B",
            Tier::Silver,
            25,
            C::Minibosses,
        ),
        (
            "e-minibosses50",
            "Mini Fifty",
            "Help kill 50 minibosses",
            "B",
            Tier::Silver,
            50,
            C::Minibosses,
        ),
        (
            "e-minibosses250",
            "Mini Mayhem",
            "Help kill 250 minibosses",
            "B",
            Tier::Silver,
            250,
            C::Minibosses,
        ),
        (
            "e-differentosses1",
            "Boss Sampler",
            "Kill a boss",
            "B",
            Tier::Bronze,
            1,
            C::DifferentBosses,
        ),
        (
            "e-differentosses3",
            "Boss Variety",
            "Kill 3 different bosses",
            "B",
            Tier::Bronze,
            3,
            C::DifferentBosses,
        ),
        (
            "e-differentosses5",
            "Boss Buffet",
            "Kill 5 different bosses",
            "B",
            Tier::Bronze,
            5,
            C::DifferentBosses,
        ),
        (
            "e-differentosses10",
            "Boss Bingo",
            "Kill 10 different bosses",
            "B",
            Tier::Bronze,
            10,
            C::DifferentBosses,
        ),
        (
            "e-differentosses15",
            "Boss Album",
            "Kill 15 different bosses",
            "B",
            Tier::Silver,
            15,
            C::DifferentBosses,
        ),
        (
            "e-differentosses20",
            "Boss Catalogue",
            "Kill 20 different bosses",
            "B",
            Tier::Silver,
            20,
            C::DifferentBosses,
        ),
        (
            "e-fame100",
            "Noticed",
            "Gain 100 fame",
            "F",
            Tier::Bronze,
            100,
            C::Fame,
        ),
        (
            "e-fame250",
            "Talked About",
            "Gain 250 fame",
            "F",
            Tier::Bronze,
            250,
            C::Fame,
        ),
        (
            "e-fame500",
            "Up and Coming",
            "Gain 500 fame",
            "F",
            Tier::Bronze,
            500,
            C::Fame,
        ),
        (
            "e-fame2500",
            "Well Known",
            "Gain 2,500 fame",
            "F",
            Tier::Bronze,
            2500,
            C::Fame,
        ),
        (
            "e-fame5000",
            "Celebrity Pup",
            "Gain 5,000 fame",
            "F",
            Tier::Silver,
            5000,
            C::Fame,
        ),
        (
            "e-fame7500",
            "Fan Club",
            "Gain 7,500 fame",
            "F",
            Tier::Silver,
            7500,
            C::Fame,
        ),
        (
            "e-fame15000",
            "Headline",
            "Gain 15,000 fame",
            "F",
            Tier::Silver,
            15000,
            C::Fame,
        ),
        (
            "e-fame20000",
            "Front Page",
            "Gain 20,000 fame",
            "F",
            Tier::Silver,
            20000,
            C::Fame,
        ),
        (
            "e-fame25000",
            "Star Pup",
            "Gain 25,000 fame",
            "F",
            Tier::Silver,
            25000,
            C::Fame,
        ),
        (
            "e-playeconds1",
            "First Hour",
            "Play for an hour",
            "T",
            Tier::Bronze,
            1,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds2",
            "Two Hours",
            "Play for 2 hours",
            "T",
            Tier::Bronze,
            2,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds3",
            "Three Hours",
            "Play for 3 hours",
            "T",
            Tier::Bronze,
            3,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds4",
            "Four Hours",
            "Play for 4 hours",
            "T",
            Tier::Bronze,
            4,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds5",
            "Five Hours",
            "Play for 5 hours",
            "T",
            Tier::Bronze,
            5,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds6",
            "Six Hours",
            "Play for 6 hours",
            "T",
            Tier::Bronze,
            6,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds8",
            "Full Day's Work",
            "Play for 8 hours",
            "T",
            Tier::Bronze,
            8,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds12",
            "Half a Day",
            "Play for 12 hours",
            "T",
            Tier::Bronze,
            12,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds15",
            "Fifteen Hours",
            "Play for 15 hours",
            "T",
            Tier::Silver,
            15,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds20",
            "Twenty Hours",
            "Play for 20 hours",
            "T",
            Tier::Silver,
            20,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds25",
            "Day and a Bit",
            "Play for 25 hours",
            "T",
            Tier::Silver,
            25,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds30",
            "Thirty Hours",
            "Play for 30 hours",
            "T",
            Tier::Silver,
            30,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds40",
            "Forty Hours",
            "Play for 40 hours",
            "T",
            Tier::Silver,
            40,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds60",
            "Sixty Hours",
            "Play for 60 hours",
            "T",
            Tier::Gold,
            60,
            C::PlaySecondsHours,
        ),
        (
            "e-playeconds75",
            "Seventy-Five Hours",
            "Play for 75 hours",
            "T",
            Tier::Gold,
            75,
            C::PlaySecondsHours,
        ),
        (
            "e-playays1",
            "Hello Pup",
            "Play on a day the pup is watching",
            "♥",
            Tier::Bronze,
            1,
            C::PlayDays,
        ),
        (
            "e-playays2",
            "Back Again",
            "Play on 2 different days",
            "♥",
            Tier::Bronze,
            2,
            C::PlayDays,
        ),
        (
            "e-playays3",
            "Third Visit",
            "Play on 3 different days",
            "♥",
            Tier::Bronze,
            3,
            C::PlayDays,
        ),
        (
            "e-playays5",
            "Five Days",
            "Play on 5 different days",
            "♥",
            Tier::Bronze,
            5,
            C::PlayDays,
        ),
        (
            "e-playays10",
            "Ten Days",
            "Play on 10 different days",
            "♥",
            Tier::Silver,
            10,
            C::PlayDays,
        ),
        (
            "e-playays14",
            "Two Weeks of Days",
            "Play on 14 different days",
            "♥",
            Tier::Silver,
            14,
            C::PlayDays,
        ),
        (
            "e-playays21",
            "Three Weeks of Days",
            "Play on 21 different days",
            "♥",
            Tier::Silver,
            21,
            C::PlayDays,
        ),
        (
            "e-daytreak2",
            "Two in a Row",
            "Play 2 days in a row",
            "♥",
            Tier::Bronze,
            2,
            C::DayStreak,
        ),
        (
            "e-daytreak3",
            "Three in a Row",
            "Play 3 days in a row",
            "♥",
            Tier::Bronze,
            3,
            C::DayStreak,
        ),
        (
            "e-daytreak5",
            "Five in a Row",
            "Play 5 days in a row",
            "♥",
            Tier::Silver,
            5,
            C::DayStreak,
        ),
        (
            "e-collection1",
            "First Exhibit",
            "Find an item for your collection",
            "C",
            Tier::Bronze,
            1,
            C::Collection,
        ),
        (
            "e-collection5",
            "Little Shelf",
            "Find 5 items for your collection",
            "C",
            Tier::Bronze,
            5,
            C::Collection,
        ),
        (
            "e-collection15",
            "Showcase",
            "Find 15 items for your collection",
            "C",
            Tier::Bronze,
            15,
            C::Collection,
        ),
        (
            "e-collection20",
            "Gallery Wall",
            "Find 20 items for your collection",
            "C",
            Tier::Bronze,
            20,
            C::Collection,
        ),
        (
            "e-collection30",
            "Exhibition",
            "Find 30 items for your collection",
            "C",
            Tier::Silver,
            30,
            C::Collection,
        ),
        (
            "e-collection40",
            "Wing of Wonders",
            "Find 40 items for your collection",
            "C",
            Tier::Silver,
            40,
            C::Collection,
        ),
        (
            "e-collection60",
            "Museum Pup",
            "Find 60 items for your collection",
            "C",
            Tier::Silver,
            60,
            C::Collection,
        ),
        (
            "e-collection75",
            "Grand Display",
            "Find 75 items for your collection",
            "C",
            Tier::Gold,
            75,
            C::Collection,
        ),
        (
            "e-dungeonsisited1",
            "Off We Go",
            "Run a dungeon",
            "paw",
            Tier::Bronze,
            1,
            C::DungeonsVisited,
        ),
        (
            "e-dungeonsisited2",
            "Wanderer",
            "Run 2 different dungeons",
            "paw",
            Tier::Bronze,
            2,
            C::DungeonsVisited,
        ),
        (
            "e-dungeonsisited3",
            "Tourist",
            "Run 3 different dungeons",
            "paw",
            Tier::Bronze,
            3,
            C::DungeonsVisited,
        ),
        (
            "e-dungeonsisited5",
            "Sightseer",
            "Run 5 different dungeons",
            "paw",
            Tier::Bronze,
            5,
            C::DungeonsVisited,
        ),
        (
            "e-dungeonsisited7",
            "Globetrotter",
            "Run 7 different dungeons",
            "paw",
            Tier::Silver,
            7,
            C::DungeonsVisited,
        ),
        (
            "e-dungeonsisited15",
            "Voyager",
            "Run 15 different dungeons",
            "paw",
            Tier::Silver,
            15,
            C::DungeonsVisited,
        ),
        (
            "e-dungeonsisited25",
            "Cartographer",
            "Run 25 different dungeons",
            "paw",
            Tier::Gold,
            25,
            C::DungeonsVisited,
        ),
        (
            "e-busiestay2",
            "Busy Day",
            "Finish 2 dungeon runs in one day",
            "Z",
            Tier::Bronze,
            2,
            C::BusiestDay,
        ),
        (
            "e-busiestay3",
            "Busier Day",
            "Finish 3 dungeon runs in one day",
            "Z",
            Tier::Bronze,
            3,
            C::BusiestDay,
        ),
        (
            "e-busiestay5",
            "Five a Day",
            "Finish 5 dungeon runs in one day",
            "Z",
            Tier::Bronze,
            5,
            C::BusiestDay,
        ),
        (
            "e-busiestay7",
            "Seven a Day",
            "Finish 7 dungeon runs in one day",
            "Z",
            Tier::Silver,
            7,
            C::BusiestDay,
        ),
        (
            "e-busiestay15",
            "Marathon Day",
            "Finish 15 dungeon runs in one day",
            "Z",
            Tier::Silver,
            15,
            C::BusiestDay,
        ),
        (
            "e-trades1",
            "First Trade",
            "Finish a trade",
            "$",
            Tier::Bronze,
            1,
            C::Trades,
        ),
        (
            "e-trades2",
            "Swap Shop",
            "Finish 2 trades",
            "$",
            Tier::Bronze,
            2,
            C::Trades,
        ),
        (
            "e-trades3",
            "Trade Trio",
            "Finish 3 trades",
            "$",
            Tier::Bronze,
            3,
            C::Trades,
        ),
        (
            "e-trades5",
            "Deal Maker",
            "Finish 5 trades",
            "$",
            Tier::Bronze,
            5,
            C::Trades,
        ),
        (
            "e-trades15",
            "Bargain Hunter",
            "Finish 15 trades",
            "$",
            Tier::Silver,
            15,
            C::Trades,
        ),
        (
            "e-trades20",
            "Market Pup",
            "Finish 20 trades",
            "$",
            Tier::Silver,
            20,
            C::Trades,
        ),
        (
            "e-tradeartners1",
            "New Friend",
            "Trade with someone",
            "$",
            Tier::Bronze,
            1,
            C::TradePartners,
        ),
        (
            "e-tradeartners3",
            "Friendly Pup",
            "Trade with 3 different players",
            "$",
            Tier::Bronze,
            3,
            C::TradePartners,
        ),
        (
            "e-tradeartners10",
            "Trade Circle",
            "Trade with 10 different players",
            "$",
            Tier::Silver,
            10,
            C::TradePartners,
        ),
        (
            "e-pets5",
            "Chin Scratches",
            "Pet the pup 5 times",
            "♥",
            Tier::Bronze,
            5,
            C::Pets,
        ),
        (
            "e-pets10",
            "Ear Rubs",
            "Pet the pup 10 times",
            "♥",
            Tier::Bronze,
            10,
            C::Pets,
        ),
        (
            "e-pets50",
            "Good Boy Pats",
            "Pet the pup 50 times",
            "♥",
            Tier::Bronze,
            50,
            C::Pets,
        ),
        (
            "e-pets75",
            "Snuggles",
            "Pet the pup 75 times",
            "♥",
            Tier::Bronze,
            75,
            C::Pets,
        ),
        (
            "e-pets150",
            "Pup Pampering",
            "Pet the pup 150 times",
            "♥",
            Tier::Silver,
            150,
            C::Pets,
        ),
        (
            "e-pets200",
            "Lap Dog",
            "Pet the pup 200 times",
            "♥",
            Tier::Silver,
            200,
            C::Pets,
        ),
        (
            "e-pets250",
            "Teacher's Pet",
            "Pet the pup 250 times",
            "♥",
            Tier::Silver,
            250,
            C::Pets,
        ),
        (
            "e-pets300",
            "Very Spoiled",
            "Pet the pup 300 times",
            "♥",
            Tier::Gold,
            300,
            C::Pets,
        ),
        (
            "e-practiceolved1",
            "Puzzle Paw",
            "Solve a practice puzzle",
            "paw",
            Tier::Bronze,
            1,
            C::PracticeSolved,
        ),
        (
            "e-practiceolved3",
            "Puzzle Trio",
            "Solve 3 practice puzzles",
            "paw",
            Tier::Bronze,
            3,
            C::PracticeSolved,
        ),
        (
            "e-practiceolved5",
            "Puzzle Five",
            "Solve 5 practice puzzles",
            "paw",
            Tier::Bronze,
            5,
            C::PracticeSolved,
        ),
        (
            "e-practiceolved25",
            "Puzzle Fan",
            "Solve 25 practice puzzles",
            "paw",
            Tier::Silver,
            25,
            C::PracticeSolved,
        ),
        (
            "e-practiceerfect3",
            "Neat Paws",
            "Solve 3 practice puzzles perfectly",
            "paw",
            Tier::Bronze,
            3,
            C::PracticePerfect,
        ),
        (
            "e-practiceerfect5",
            "Tidy Paws",
            "Solve 5 practice puzzles perfectly",
            "paw",
            Tier::Bronze,
            5,
            C::PracticePerfect,
        ),
        (
            "e-practiceerfect10",
            "Perfect Paws",
            "Solve 10 practice puzzles perfectly",
            "paw",
            Tier::Silver,
            10,
            C::PracticePerfect,
        ),
        (
            "e-shinies2",
            "Twinkle",
            "Find 2 shiny items",
            "★",
            Tier::Bronze,
            2,
            C::Shinies,
        ),
        (
            "e-shinies5",
            "Shimmer",
            "Find 5 shiny items",
            "★",
            Tier::Silver,
            5,
            C::Shinies,
        ),
        (
            "e-vaulttems10",
            "Vault Starter",
            "Have 10 different items in your vaults",
            "V",
            Tier::Bronze,
            10,
            C::VaultItems,
        ),
        (
            "e-vaulttems25",
            "Vault Shelf",
            "Have 25 different items in your vaults",
            "V",
            Tier::Bronze,
            25,
            C::VaultItems,
        ),
        (
            "e-vaulttems50",
            "Vault Stash",
            "Have 50 different items in your vaults",
            "V",
            Tier::Silver,
            50,
            C::VaultItems,
        ),
        (
            "e-vaulttems200",
            "Vault Hoard",
            "Have 200 different items in your vaults",
            "V",
            Tier::Silver,
            200,
            C::VaultItems,
        ),
        (
            "e-classes1",
            "Class Begins",
            "Gain fame on a class",
            "C",
            Tier::Bronze,
            1,
            C::Classes,
        ),
        (
            "e-classes2",
            "Second Class",
            "Gain fame on 2 different classes",
            "C",
            Tier::Bronze,
            2,
            C::Classes,
        ),
        (
            "e-classes3",
            "Third Class",
            "Gain fame on 3 different classes",
            "C",
            Tier::Bronze,
            3,
            C::Classes,
        ),
        (
            "e-classes4",
            "Fourth Class",
            "Gain fame on 4 different classes",
            "C",
            Tier::Silver,
            4,
            C::Classes,
        ),
        (
            "e-classes6",
            "Six Classes",
            "Gain fame on 6 different classes",
            "C",
            Tier::Silver,
            6,
            C::Classes,
        ),
        (
            "e-classes8",
            "Eight Classes",
            "Gain fame on 8 different classes",
            "C",
            Tier::Silver,
            8,
            C::Classes,
        ),
        (
            "e-titles1",
            "Named Pup",
            "Wear a title",
            "★",
            Tier::Bronze,
            1,
            C::Titles,
        ),
        (
            "e-titles2",
            "Two Titles",
            "Wear 2 different titles",
            "★",
            Tier::Bronze,
            2,
            C::Titles,
        ),
        (
            "e-titles3",
            "Three Titles",
            "Wear 3 different titles",
            "★",
            Tier::Bronze,
            3,
            C::Titles,
        ),
        (
            "e-titles10",
            "Ten Titles",
            "Wear 10 different titles",
            "★",
            Tier::Silver,
            10,
            C::Titles,
        ),
        (
            "e-wardrobe1",
            "First Outfit",
            "Unlock a hat or outfit for the pup",
            "♥",
            Tier::Bronze,
            1,
            C::Wardrobe,
        ),
        (
            "e-wardrobe2",
            "Accessorised",
            "Unlock 2 hats and outfits for the pup",
            "♥",
            Tier::Bronze,
            2,
            C::Wardrobe,
        ),
        (
            "e-wardrobe3",
            "Fashionable",
            "Unlock 3 hats and outfits for the pup",
            "♥",
            Tier::Bronze,
            3,
            C::Wardrobe,
        ),
        (
            "e-wardrobe5",
            "Trendsetter",
            "Unlock 5 hats and outfits for the pup",
            "♥",
            Tier::Silver,
            5,
            C::Wardrobe,
        ),
        (
            "e-wardrobe8",
            "Model Pup",
            "Unlock 8 hats and outfits for the pup",
            "♥",
            Tier::Silver,
            8,
            C::Wardrobe,
        ),
        (
            "e-badges5",
            "Medal Start",
            "Unlock 5 badges",
            "★",
            Tier::Bronze,
            5,
            C::Badges,
        ),
        (
            "e-badges10",
            "Medal Ten",
            "Unlock 10 badges",
            "★",
            Tier::Bronze,
            10,
            C::Badges,
        ),
        (
            "e-badges15",
            "Medal Fifteen",
            "Unlock 15 badges",
            "★",
            Tier::Bronze,
            15,
            C::Badges,
        ),
        (
            "e-badges100",
            "Medal Wall",
            "Unlock 100 badges",
            "★",
            Tier::Bronze,
            100,
            C::Badges,
        ),
        (
            "e-badges150",
            "Medal Shelf",
            "Unlock 150 badges",
            "★",
            Tier::Silver,
            150,
            C::Badges,
        ),
        (
            "e-badges200",
            "Medal Hall",
            "Unlock 200 badges",
            "★",
            Tier::Silver,
            200,
            C::Badges,
        ),
        (
            "e-badges300",
            "Medal Museum",
            "Unlock 300 badges",
            "★",
            Tier::Silver,
            300,
            C::Badges,
        ),
        (
            "e-badges400",
            "Medal Palace",
            "Unlock 400 badges",
            "★",
            Tier::Gold,
            400,
            C::Badges,
        ),
        (
            "e-nightuns3",
            "After Dark",
            "Start 3 runs between midnight and 4 am",
            "M",
            Tier::Bronze,
            3,
            C::NightRuns,
        ),
        (
            "e-nightuns5",
            "Moonlit Pup",
            "Start 5 runs between midnight and 4 am",
            "M",
            Tier::Bronze,
            5,
            C::NightRuns,
        ),
        (
            "e-nightuns10",
            "Moon Walker",
            "Start 10 runs between midnight and 4 am",
            "M",
            Tier::Silver,
            10,
            C::NightRuns,
        ),
        (
            "e-earlyuns5",
            "Sunrise Pup",
            "Start 5 runs between 5 and 7 am",
            "M",
            Tier::Bronze,
            5,
            C::EarlyRuns,
        ),
        (
            "e-earlyuns10",
            "Dawn Patrol",
            "Start 10 runs between 5 and 7 am",
            "M",
            Tier::Silver,
            10,
            C::EarlyRuns,
        ),
    ]
}

/// Dungeons with no Hello / Treats from / Regular badges.
const NO_BADGES: [&str; 1] = ["madgodmayhem"];

/// Every badge: the main ones, the easy ones, then three for every dungeon of the atlas (Java `Badges.ALL`).
pub fn all() -> &'static [Badge] {
    static ALL: OnceLock<Vec<Badge>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: Vec<Badge> = rows()
            .into_iter()
            .map(|(id, name, desc, glyph, tier, need, count)| Badge {
                id: id.into(),
                name: name.into(),
                desc: desc.into(),
                glyph: glyph.into(),
                tier,
                need,
                count,
            })
            .collect();
        let mut done = HashSet::new();
        for d in book::dungeons() {
            let k = book::badge_key(&d.name);
            if runlog::is_hub(&d.name)
                || NO_BADGES.contains(&k.as_str())
                || k.is_empty()
                || !done.insert(k.clone())
            {
                continue;
            }
            let mut add = |id: String,
                           name: String,
                           desc: String,
                           glyph: &str,
                           tier: Tier,
                           need: i64,
                           count: C| {
                out.push(Badge {
                    id,
                    name,
                    desc,
                    glyph: glyph.into(),
                    tier,
                    need,
                    count,
                });
            };
            add(
                format!("e-visit-{k}"),
                format!("Hello, {}", d.name),
                format!("Finish a run in {}", d.name),
                "paw",
                Tier::Bronze,
                1,
                C::RunsIn(k.clone()),
            );
            add(
                format!("e-bag-{k}"),
                format!("Treats from {}", d.name),
                format!("Loot a bag in {}", d.name),
                "bone",
                Tier::Bronze,
                1,
                C::BagsIn(k.clone()),
            );
            add(
                format!("e-run5-{k}"),
                format!("{} Regular", d.name),
                format!("Finish 5 runs in {}", d.name),
                "paw",
                Tier::Silver,
                5,
                C::RunsIn(k),
            );
        }
        out
    })
}

pub fn by_id(id: &str) -> Option<&'static Badge> {
    all().iter().find(|b| b.id == id)
}

// ------------------------------------------------------------------------------------------------ the logs

/// Everything the badges are counted from (every account's; [`stats`] picks out one account's).
#[derive(Debug, Clone, Default)]
pub struct Logs {
    pub bags: Vec<Entry>,
    pub runs: Vec<Run>,
    pub dps: Vec<Dps>,
    pub fame: Vec<Fame>,
    pub play: Vec<Play>,
    pub trades: Vec<Trade>,
    pub owned: Vec<Sighting>,
    /// badge-events.txt: (account, event)
    pub events: Vec<(String, String)>,
    /// titles-worn.txt: (account, title id)
    pub worn: Vec<(String, i32)>,
    pub unlocks: Vec<Unlock>,
}

impl Logs {
    /// The logs in the data folder.
    pub fn read(dir: &Path) -> Logs {
        Logs {
            bags: wbp_core::lootlog::read(&dir.join("loot-log.txt")),
            runs: runlog::read(&dir.join("runs-log.txt")),
            dps: wbp_core::fightlog::read_dps(&dir.join("dps-log.txt")),
            fame: wbp_core::history::read_fame(&dir.join("fame-log.txt")),
            play: wbp_core::history::read_play(&dir.join("play-log.txt")),
            trades: wbp_core::tradelog::read(&dir.join("trade-log.txt")),
            owned: book::read_owned(&dir.join("owned-items.txt")),
            events: read_events(&dir.join("badge-events.txt")),
            worn: wbp_core::history::read_worn(&dir.join("titles-worn.txt")),
            unlocks: read_unlocks(&dir.join("badges.txt")),
        }
    }
}

/// What only the window knows: how many wardrobe items are open, and whether it's dark.
#[derive(Debug, Clone, Copy, Default)]
pub struct Window {
    pub wardrobe: i64,
    pub wardrobe_all: bool,
    pub dark: bool,
}

/// Unix seconds to the wall clock where you are (the badges count days and hours as you live them).
pub fn local(at: i64) -> chrono::NaiveDateTime {
    chrono::Local
        .timestamp_opt(at, 0)
        .single()
        .map_or_else(chrono::NaiveDateTime::default, |d| d.naive_local())
}

fn white(e: &Entry) -> bool {
    e.kind.is_some_and(|k| k.colour() == BagKind::White)
}

/// How many times something the logs don't keep happened (badge-events.txt): for this account, plus any noted
/// before the game said which account it was; with no account yet, everyone's.
pub fn count(events: &[(String, String)], account: &str, event: &str) -> i64 {
    events
        .iter()
        .filter(|(a, e)| e == event && (account.is_empty() || a == account || a.is_empty()))
        .count() as i64
}

fn event_for(events: &[(String, String)], account: &str, event: &str) -> i64 {
    events
        .iter()
        .filter(|(a, e)| e == event && a == account)
        .count() as i64
}

/// The badge counts for one account (Java `Badges.stats`). `mine` says which log lines are this account's.
pub fn stats(
    logs: &Logs,
    account: &str,
    mine: &dyn Fn(&str) -> bool,
    game: &wbp_items::Items,
    b: &Book,
    w: Window,
) -> Stats {
    stats_in(logs, account, mine, game, b, w, &local)
}

/// [`stats`], with days and hours worked out by `clock`.
#[allow(clippy::too_many_arguments)]
pub fn stats_in(
    logs: &Logs,
    account: &str,
    mine: &dyn Fn(&str) -> bool,
    game: &wbp_items::Items,
    b: &Book,
    w: Window,
    clock: &dyn Fn(i64) -> chrono::NaiveDateTime,
) -> Stats {
    let day = |at: i64| clock(at).date();
    let hour = |at: i64| clock(at).hour();
    let mut s = Stats::default();
    let bags: Vec<&Entry> = logs.bags.iter().filter(|e| mine(&e.account)).collect();
    let runs: Vec<&Run> = logs.runs.iter().filter(|r| mine(&r.account)).collect();
    for e in &bags {
        if runlog::is_dungeon(&e.map) {
            *s.bags_by.entry(book::badge_key(&e.map)).or_default() += 1;
        }
        if white(e) {
            s.whites += 1;
        }
        for r in &e.rarity {
            match r {
                3 => s.legendaries += 1,
                4 => s.divines += 1,
                _ => {}
            }
        }
    }
    let mut whites_per_day: HashMap<chrono::NaiveDate, i64> = HashMap::new();
    let mut whites_at: HashMap<String, Vec<i64>> = HashMap::new();
    for e in bags.iter().filter(|e| white(e)) {
        let n = whites_per_day.entry(day(e.at)).or_default();
        *n += 1;
        s.most_whites_one_day = s.most_whites_one_day.max(*n);
        whites_at.entry(e.map.clone()).or_default().push(e.at);
    }
    let whites_in = |r: &Run| -> i64 {
        whites_at.get(&r.map).map_or(0, |v| {
            v.iter()
                .filter(|at| **at >= r.at && **at <= r.at + r.seconds + 10)
                .count() as i64
        })
    };
    let mut by_map: HashMap<String, i64> = HashMap::new();
    for r in runs.iter().filter(|r| runlog::is_dungeon(&r.map)) {
        s.runs += 1;
        *s.runs_by.entry(book::badge_key(&r.map)).or_default() += 1;
        let n = by_map.entry(r.map.clone()).or_default();
        *n += 1;
        if *n > s.most_runs_one_dungeon {
            s.most_runs_one_dungeon = *n;
            s.most_run_dungeon = r.map.clone();
        }
        let w = whites_in(r);
        if w >= 2 {
            s.lucky_runs += 1;
        }
        s.most_whites_one_run = s.most_whites_one_run.max(w);
    }
    let own_runs: Vec<Run> = runs.iter().map(|r| (*r).clone()).collect();
    let own_bags: Vec<Entry> = bags.iter().map(|e| (*e).clone()).collect();
    for st in wbp_core::drystreak::compute(&own_runs, &own_bags, &HashSet::new()) {
        if st.map.is_empty() {
            continue;
        }
        for (_, n) in &st.broken {
            s.broke_streak = s.broke_streak.max(*n);
        }
    }
    // kills
    let events = wbp_core::fightlog::event_names();
    let kills: Vec<&Dps> = logs
        .dps
        .iter()
        .filter(|d| mine(&d.account) && d.killed)
        .collect();
    let each = wbp_core::fightlog::one_each(&kills, &events);
    let boss_kind = |d: &Dps| d.kind.is_empty() || d.kind == "BOSS";
    for d in &each {
        let ev = !wbp_core::fightlog::event_of(d, &events).is_empty();
        if ev {
            s.event_kills += 1;
        }
        if ev || boss_kind(d) {
            s.boss_kills += 1;
        }
        if d.rank == 1 && d.players > 1 {
            s.top_damage += 1;
        }
        if d.share >= 99.0 && (boss_kind(d) || ev) {
            s.solo_kills += 1;
        }
    }
    s.fame = logs
        .fame
        .iter()
        .filter(|f| mine(&f.account))
        .map(|f| f.gained)
        .sum();
    let plays: Vec<Play> = logs
        .play
        .iter()
        .filter(|p| mine(&p.account))
        .cloned()
        .collect();
    s.play_seconds = plays.iter().map(|p| p.end - p.start).sum();
    // the collection
    let owned: Vec<Sighting> = logs
        .owned
        .iter()
        .filter(|o| mine(&o.account))
        .cloned()
        .collect();
    let found = b.found(game, &own_bags, &owned);
    s.collection = found.len() as i64;
    for p in &b.places {
        if p.name == "Elsewhere" || p.items.is_empty() {
            continue;
        }
        if p.items.iter().all(|i| found.contains_key(i)) {
            s.completed_dungeons += 1;
        }
    }
    s.trades = logs.trades.iter().filter(|t| mine(&t.account)).count() as i64;
    s.puzzle_solved = event_for(&logs.events, account, "puzzle");
    s.puzzle_perfect = event_for(&logs.events, account, "puzzle-perfect");
    s.practice_perfect = count(&logs.events, account, "practice-perfect");
    s.practice_solved = count(&logs.events, account, "practice");
    s.pets = count(&logs.events, account, "pet");
    s.bags = bags.len() as i64;
    s.shinies = b.found_shinies(&own_bags, &owned).len() as i64;
    s.dungeons_visited = by_map.len() as i64;
    let mut per_day: HashMap<chrono::NaiveDate, i64> = HashMap::new();
    for r in runs.iter().filter(|r| runlog::is_dungeon(&r.map)) {
        let n = per_day.entry(day(r.at)).or_default();
        *n += 1;
        s.busiest_day = s.busiest_day.max(*n);
        if hour(r.at) < 4 {
            s.night_runs += 1;
        }
    }
    let days: HashSet<chrono::NaiveDate> = plays.iter().map(|p| day(p.start)).collect();
    s.play_days = days.len() as i64;

    // the 2.8 ones: bag colours, items
    let mut colours: HashSet<BagKind> = HashSet::new();
    let mut colours_by_day: HashMap<chrono::NaiveDate, HashSet<BagKind>> = HashMap::new();
    let mut divines_by_day: HashMap<chrono::NaiveDate, i64> = HashMap::new();
    let mut white_maps: HashSet<String> = HashSet::new();
    for e in &bags {
        let Some(k) = e.kind else { continue };
        let c = k.colour();
        let d = day(e.at);
        match c {
            BagKind::Red => s.reds += 1,
            BagKind::Orange => s.oranges += 1,
            BagKind::Gold => s.golds += 1,
            BagKind::Egg => s.eggs += 1,
            BagKind::Blue => s.blues += 1,
            BagKind::Cyan => s.cyans += 1,
            BagKind::White => {
                if runlog::is_dungeon(&e.map) {
                    white_maps.insert(book::badge_key(&e.map));
                }
                match d.month() {
                    10 => s.spooky_whites += 1,
                    12 => s.festive_whites += 1,
                    2 => s.valentine_whites += 1,
                    4 => s.spring_whites += 1,
                    _ => {}
                }
            }
            _ => {}
        }
        if k != c {
            s.boosted += 1;
            if c == BagKind::White {
                s.boosted_whites += 1;
            }
        }
        colours.insert(c);
        let today = colours_by_day.entry(d).or_default();
        today.insert(c);
        s.most_colours_one_day = s.most_colours_one_day.max(today.len() as i64);
        s.items += e.items.len() as i64;
        let mut legendaries = 0;
        for r in &e.rarity {
            if *r == 2 {
                s.rares += 1;
            }
            if *r == 3 {
                legendaries += 1;
            }
            if *r == 4 {
                let n = divines_by_day.entry(d).or_default();
                *n += 1;
                s.most_divines_one_day = s.most_divines_one_day.max(*n);
            }
        }
        s.most_legendaries_one_bag = s.most_legendaries_one_bag.max(legendaries);
    }
    s.colours = colours.len() as i64;
    s.white_dungeons = white_maps.len() as i64;
    // runs, oldest first
    let mut sorted: Vec<&Run> = runs
        .iter()
        .copied()
        .filter(|r| runlog::is_dungeon(&r.map))
        .collect();
    sorted.sort_by_key(|r| r.at);
    let mut ran_before: HashSet<String> = HashSet::new();
    let mut in_a_row = 0;
    for r in sorted {
        let w = whites_in(r);
        in_a_row = if w > 0 { in_a_row + 1 } else { 0 };
        s.white_runs_in_a_row = s.white_runs_in_a_row.max(in_a_row);
        if w > 0 && !ran_before.contains(&r.map) {
            s.first_run_whites += 1;
        }
        if w > 0 && r.seconds > 0 && r.seconds < 300 {
            s.quick_whites += 1;
        }
        ran_before.insert(r.map.clone());
        s.longest_run_minutes = s.longest_run_minutes.max(r.seconds / 60);
        let h = hour(r.at);
        if (5..7).contains(&h) {
            s.early_runs += 1;
        }
    }
    for n in by_map.values() {
        if *n >= 10 {
            s.dungeons10 += 1;
        }
    }
    // days in a row, the longest sitting, new year
    let mut day_list: Vec<chrono::NaiveDate> = days.into_iter().collect();
    day_list.sort();
    let mut streak = 0;
    let mut prev: Option<chrono::NaiveDate> = None;
    for d in day_list {
        streak = if prev.and_then(|p| p.succ_opt()) == Some(d) {
            streak + 1
        } else {
            1
        };
        s.day_streak = s.day_streak.max(streak);
        if d.month() == 1 && d.day() == 1 {
            s.new_year = 1;
        }
        prev = Some(d);
    }
    s.longest_session_hours = wbp_core::history::longest_sitting(&plays) / 3600;
    // fights
    let mut bosses: HashSet<String> = HashSet::new();
    let mut events_by_day: HashMap<chrono::NaiveDate, i64> = HashMap::new();
    for d in &each {
        let ev = !wbp_core::fightlog::event_of(d, &events).is_empty();
        let boss = ev || boss_kind(d);
        if d.kind == "MINIBOSS" {
            s.minibosses += 1;
        }
        if boss && !d.boss.is_empty() {
            bosses.insert(d.boss.clone());
        }
        if boss && d.seconds > 0.0 && d.seconds < 10.0 {
            s.quick_kills += 1;
        }
        s.biggest_hit = s.biggest_hit.max(d.damage);
        if d.rank == 1 && d.players >= 10 {
            s.top_big_group += 1;
        }
        if ev {
            let n = events_by_day.entry(day(d.at)).or_default();
            *n += 1;
            s.most_events_one_day = s.most_events_one_day.max(*n);
        }
    }
    s.different_bosses = bosses.len() as i64;
    // fame and classes
    let mut fame_by_day: HashMap<chrono::NaiveDate, i64> = HashMap::new();
    let mut classes: HashSet<String> = HashSet::new();
    for f in logs.fame.iter().filter(|f| mine(&f.account)) {
        let n = fame_by_day.entry(day(f.end)).or_default();
        *n += f.gained;
        s.most_fame_one_day = s.most_fame_one_day.max(*n);
        if !f.class.is_empty() && f.gained > 0 {
            classes.insert(f.class.clone());
        }
    }
    s.classes = classes.len() as i64;
    // trades, vaults
    let partners: HashSet<String> = logs
        .trades
        .iter()
        .filter(|t| mine(&t.account) && !t.partner.is_empty())
        .map(|t| t.partner.to_lowercase())
        .collect();
    s.trade_partners = partners.len() as i64;
    let mut vault: HashSet<i32> = HashSet::new();
    let mut seasonal: HashSet<i32> = HashSet::new();
    for o in &owned {
        if ["vault", "seasonal vault", "gift chest", "seasonal spoils"].contains(&o.place.as_str())
        {
            vault.insert(o.item);
        }
        if ["seasonal vault", "seasonal character", "seasonal spoils"].contains(&o.place.as_str()) {
            seasonal.insert(o.item);
        }
    }
    s.vault_items = vault.len() as i64;
    s.seasonal_items = seasonal.len() as i64;
    // the pup
    s.badges = unlocked(&logs.unlocks, account).len() as i64;
    s.wardrobe = w.wardrobe;
    let _ = w.wardrobe_all;
    s.titles = logs
        .worn
        .iter()
        .filter(|(a, _)| mine(a))
        .map(|(_, t)| *t)
        .collect::<HashSet<i32>>()
        .len() as i64;
    s.dark_mode = w.dark as i64;
    s
}

// ------------------------------------------------------------------------------------------------ unlocks

/// A line of badges.txt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unlock {
    pub account: String,
    pub id: String,
    pub at: i64,
    /// earned before the badge existed (or on the first check): shown, never announced
    pub quiet: bool,
}

pub fn read_unlocks(path: &Path) -> Vec<Unlock> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            if f.len() < 3 {
                return None;
            }
            Some(Unlock {
                account: f[0].into(),
                id: f[1].into(),
                at: f[2].parse().ok()?,
                quiet: f.get(3) == Some(&"1"),
            })
        })
        .collect()
}

pub fn read_events(path: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            (f.len() >= 2).then(|| (f[0].to_string(), f[1].to_string()))
        })
        .collect()
}

/// Notes something the logs don't keep ("pet", "puzzle", "practice", "practice-perfect").
pub fn note(path: &Path, account: &str, event: &str, now_s: i64) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{account}|{event}|{now_s}");
    }
}

/// When this account unlocked each badge (first unlock), without the markers and removed badges.
pub fn unlocked<'a>(all: &'a [Unlock], account: &str) -> Vec<&'a Unlock> {
    let mut seen = HashSet::new();
    all.iter()
        .filter(|u| {
            u.account == account && u.id != "-" && !u.id.starts_with('~') && by_id(&u.id).is_some()
        })
        .filter(|u| seen.insert(u.id.clone()))
        .collect()
}

/// True if any account has unlocked this badge (the wardrobe and app icons are shared).
pub fn any_unlocked(all: &[Unlock], id: &str) -> bool {
    all.iter().any(|u| u.id == id)
}

/// Works out which badges this account has now, saves the new ones to `file` and gives the ones to announce
/// (Java `Badges.check`).
pub fn check(
    file: &Path,
    logs: &mut Logs,
    account: &str,
    s: &Stats,
    now_s: i64,
) -> Vec<&'static Badge> {
    if account.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mine: Vec<&Unlock> = logs
        .unlocks
        .iter()
        .filter(|u| u.account == account)
        .collect();
    let first = mine.is_empty();
    let have: HashSet<String> = mine.iter().map(|u| u.id.clone()).collect();
    let mut fresh = Vec::new();
    let add = |id: String, quiet: bool, lines: &mut Vec<Unlock>| {
        lines.push(Unlock {
            account: account.into(),
            id,
            at: now_s,
            quiet,
        });
    };
    for b in all() {
        // a badge this account hasn't been checked for yet (new in this version): earned already means it was
        // earned before the badge existed, so it unlocks quietly instead of being announced
        let seen = have.contains(&format!("~{}", b.id));
        if !seen {
            add(format!("~{}", b.id), true, &mut lines);
        }
        if have.contains(&b.id) || s.of(&b.count) < b.need {
            continue;
        }
        let quiet = first || !seen;
        add(b.id.clone(), quiet, &mut lines);
        if !quiet {
            fresh.push(b);
        }
    }
    if first && fresh.is_empty() && have.is_empty() {
        add("-".into(), true, &mut lines); // checked, even with nothing earned yet
    }
    if !lines.is_empty() {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
        {
            for u in &lines {
                let _ = writeln!(
                    f,
                    "{}|{}|{}|{}",
                    u.account,
                    u.id,
                    u.at,
                    if u.quiet { 1 } else { 0 }
                );
            }
        }
        logs.unlocks.extend(lines);
    }
    fresh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlocking() {
        let dir = std::env::temp_dir().join(format!("wbp-unlock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("badges.txt");
        let _ = std::fs::remove_file(&file);
        let mut logs = Logs::default();
        let mut s = Stats {
            whites: 1,
            ..Default::default()
        };
        // the first check saves what's earned quietly: nothing to announce
        assert!(check(&file, &mut logs, "acc", &s, 10).is_empty());
        assert!(logs.unlocks.iter().any(|u| u.id == "white1" && u.quiet));
        // then a new one is announced, once
        s.whites = 10;
        let fresh: Vec<&str> = check(&file, &mut logs, "acc", &s, 20)
            .iter()
            .map(|b| b.id.as_str())
            .collect();
        assert!(fresh.contains(&"white10") && !fresh.contains(&"white1"));
        assert!(check(&file, &mut logs, "acc", &s, 30).is_empty());
        // read back from the file the same
        let again = read_unlocks(&file);
        assert_eq!(again.len(), logs.unlocks.len());
        assert_eq!(
            unlocked(&again, "acc")
                .iter()
                .filter(|u| u.id == "white10")
                .count(),
            1
        );
        assert!(
            check(&file, &mut logs, "", &s, 40).is_empty(),
            "no account, no badges"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every badge and its count from a made-up set of logs, against the Java's `Badges.stats` on the same logs
    /// and the real game XML (at the top of the repo).
    #[test]
    fn counts_match_the_java() {
        let xml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if !xml.join("equip.xml").is_file() {
            eprintln!("badges: no game XML at the top of the repo, skipped");
            return;
        }
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/badges");
        let dir = std::env::temp_dir().join(format!("wbp-badges-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(&data).unwrap().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let Some(n) = n.strip_suffix(".in") else {
                continue;
            };
            let n = format!(
                "{}.txt",
                n.strip_suffix("-l")
                    .map_or(n.to_string(), |b| format!("{b}-log"))
            );
            std::fs::copy(e.path(), dir.join(n)).unwrap();
        }
        let game = wbp_items::Items::from_xml_dir(&xml).unwrap();
        let b = Book::of(&game);
        let logs = Logs::read(&dir);
        let java = std::fs::read_to_string(data.join("java.txt")).unwrap();
        let mut out = Vec::new();
        let mut wardrobe = 0;
        for l in java.lines().filter(|l| l.starts_with("account ")) {
            wardrobe = l.rsplit(' ').next().unwrap().parse().unwrap();
        }
        for acc in ["acc1", "acc2"] {
            let mine = |x: &str| x == acc || (x.is_empty() && acc == "acc1");
            let utc = |at: i64| {
                chrono::DateTime::from_timestamp(at, 0)
                    .unwrap_or_default()
                    .naive_utc()
            };
            let s = stats_in(
                &logs,
                acc,
                &mine,
                &game,
                &b,
                Window {
                    wardrobe,
                    wardrobe_all: false,
                    dark: false,
                },
                &utc,
            );
            out.push(format!("account {acc} wardrobe {wardrobe}"));
            for x in all() {
                out.push(format!(
                    "{}|{}|{}|{}|{}|{}|{}",
                    x.id,
                    x.name,
                    x.desc,
                    x.glyph,
                    x.tier.label().to_uppercase(),
                    x.need,
                    s.of(&x.count)
                ));
            }
        }
        let java: Vec<&str> = java.lines().collect();
        let mut wrong = 0;
        for (r, j) in out.iter().zip(&java) {
            if r != j {
                wrong += 1;
                if wrong <= 10 {
                    eprintln!("java: {j}\nrust: {r}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(out.len(), java.len(), "line counts");
        assert_eq!(wrong, 0);
    }
}
