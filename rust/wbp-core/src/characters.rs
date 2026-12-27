//! Your characters as last seen (`character-items.txt`, the Java pup's `CharacterBags`) and the graveyard
//! (`deaths.txt`, its `DeathLog`), in the Java's own formats so both pups share them.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::players::Thing;

/// Stat numbers.
pub mod stat {
    pub const MAX_HP: u8 = 0;
    pub const HP: u8 = 1;
    pub const MAX_MP: u8 = 3;
    pub const LEVEL: u8 = 7;
    pub const ATTACK: u8 = 20;
    pub const DEFENSE: u8 = 21;
    pub const SPEED: u8 = 22;
    pub const SEASONAL: u8 = 24;
    pub const SKIN: u8 = 25;
    pub const VITALITY: u8 = 26;
    pub const WISDOM: u8 = 27;
    pub const DEXTERITY: u8 = 28;
    pub const NUM_STARS: u8 = 30;
    pub const NAME: u8 = 31;
    pub const CURR_FAME: u8 = 57;
    pub const GUILD: u8 = 62;
    pub const UNIQUE_DATA: u8 = 80;
    pub const EXP: u8 = 6;
    pub const NEXT_LEVEL_EXP: u8 = 5;
    pub const MP: u8 = 4;
}

/// Each base stat and its gear boost: life, mana, attack, defense, speed, dexterity, vitality, wisdom.
pub const STATS: [(u8, u8); 8] = [
    (stat::MAX_HP, 46),
    (stat::MAX_MP, 47),
    (stat::ATTACK, 48),
    (stat::DEFENSE, 49),
    (stat::SPEED, 50),
    (stat::DEXTERITY, 53),
    (stat::VITALITY, 51),
    (stat::WISDOM, 52),
];

/// The stats' short names, in that order.
pub const STAT_NAMES: [&str; 8] = ["HP", "MP", "ATT", "DEF", "SPD", "DEX", "VIT", "WIS"];

/// One character as last seen.
#[derive(Debug, Clone, PartialEq)]
pub struct Char {
    pub account: String,
    pub char_id: i32,
    pub class_type: i32,
    pub name: String,
    pub seasonal: bool,
    /// when it was seen (Unix seconds)
    pub at: i64,
    pub gear: Vec<i32>,
    pub bags: Vec<i32>,
    pub level: i32,
    pub fame: i32,
    /// the 8 base stats without gear (empty when unknown)
    pub stats: Vec<i32>,
    pub skin: i32,
}

fn join(a: &[i32]) -> String {
    a.iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn split(s: &str) -> Vec<i32> {
    if s.is_empty() {
        return vec![];
    }
    s.split(',')
        .map(|p| p.trim().parse().unwrap_or(-1))
        .collect()
}

impl Char {
    /// `account|charId|class|name|seasonal|at|gear|bags|level|fame|stats|skin`
    pub fn line(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.account.replace('|', "/"),
            self.char_id,
            self.class_type,
            self.name.replace('|', "/"),
            if self.seasonal { 1 } else { 0 },
            self.at,
            join(&self.gear),
            join(&self.bags),
            self.level,
            self.fame,
            join(&self.stats),
            self.skin
        )
    }

    pub fn parse(l: &str) -> Option<Char> {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 8 {
            return None;
        }
        let mut c = Char {
            account: f[0].to_string(),
            char_id: f[1].parse().ok()?,
            class_type: f[2].parse().ok()?,
            name: f[3].to_string(),
            seasonal: f[4] == "1",
            at: f[5].parse().ok()?,
            gear: split(f[6]),
            bags: split(f[7]),
            level: -1,
            fame: -1,
            stats: vec![],
            skin: -1,
        };
        if f.len() >= 11 {
            c.level = f[8].parse().ok()?;
            c.fame = f[9].parse().ok()?;
            c.stats = split(f[10]);
        }
        if f.len() >= 12 && !f[11].is_empty() {
            c.skin = f[11].parse().ok()?;
        }
        Some(c)
    }

    /// The character you're on now (`CharacterBags.note`).
    pub fn of(account: &str, char_id: i32, t: &Thing, now_secs: i64) -> Char {
        let i = |s: u8, d: i32| t.int(s).unwrap_or(d);
        let gear = (8..=11).map(|s| i(s, -1)).collect();
        // inventory 4-11, then the backpack (as the Java lists its stat types)
        let bags = (12..=19)
            .chain(131..=146)
            .map(|s| i(s, -1))
            .filter(|v| *v > 0)
            .collect();
        let stats = STATS
            .iter()
            .map(|&(s, boost)| {
                let total = i(s, -1);
                if total < 0 {
                    -1
                } else {
                    total - i(boost, 0)
                }
            })
            .collect();
        let skin = i(stat::SKIN, -1);
        Char {
            account: account.to_string(),
            char_id,
            class_type: t.object_type,
            name: t.name(),
            seasonal: i(stat::SEASONAL, 0) != 0,
            at: now_secs,
            gear,
            bags,
            level: i(stat::LEVEL, -1),
            fame: i(stat::CURR_FAME, -1),
            stats,
            skin: if skin == t.object_type { -1 } else { skin },
        }
    }

    /// The same as `other` apart from when it was seen.
    pub fn same(&self, other: &Char) -> bool {
        let mut a = self.clone();
        a.at = other.at;
        a.name = other.name.clone();
        a.seasonal = other.seasonal;
        a == *other
    }
}

/// `character-items.txt`: every character, latest first in the file's own order (one line each).
pub fn read_chars(path: &Path) -> Vec<Char> {
    let mut out: Vec<Char> = Vec::new();
    if let Ok(t) = std::fs::read_to_string(path) {
        for c in t.lines().filter_map(Char::parse) {
            match out
                .iter_mut()
                .find(|x| x.account == c.account && x.char_id == c.char_id)
            {
                Some(x) => *x = c,
                None => out.push(c),
            }
        }
    }
    out
}

/// Notes a character (writes the file only when something changed). True if it changed.
pub fn note_char(path: &Path, c: Char) -> bool {
    let mut all = read_chars(path);
    match all
        .iter_mut()
        .find(|x| x.account == c.account && x.char_id == c.char_id)
    {
        Some(x) if x.same(&c) => return false,
        Some(x) => *x = c,
        None => all.push(c),
    }
    write_chars(path, &all);
    true
}

pub fn forget_char(path: &Path, account: &str, char_id: i32) {
    let mut all = read_chars(path);
    let n = all.len();
    all.retain(|x| !(x.account == account && x.char_id == char_id));
    if all.len() != n {
        write_chars(path, &all);
    }
}

/// Takes all of an account's characters off the list; how many (Java `CharacterBags.forgetAccount`).
pub fn forget_account(path: &Path, account: &str) -> usize {
    let mut all = read_chars(path);
    let n = all.len();
    all.retain(|x| x.account != account);
    let gone = n - all.len();
    if gone > 0 {
        write_chars(path, &all);
    }
    gone
}

fn write_chars(path: &Path, all: &[Char]) {
    let text: String = all.iter().map(|c| c.line() + "\n").collect();
    let _ = std::fs::write(path, text);
}

/// One death in the graveyard (`deaths.txt`, one JSON line each, as Gson writes the Java's `DeathLog.Death`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Death {
    pub account: String,
    pub char_id: i32,
    pub class_type: i32,
    pub level: i32,
    pub name: String,
    pub seasonal: bool,
    pub at: i64,
    pub killed_by: String,
    #[serde(rename = "where")]
    pub where_: String,
    pub base_fame: i32,
    pub total_fame: i32,
    pub gear: Vec<i32>,
    pub bags: Vec<i32>,
    pub stats: Vec<i32>,
    pub bonuses: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_hits: Option<String>,
}

pub fn read_deaths(path: &Path) -> Vec<Death> {
    std::fs::read_to_string(path)
        .map(|t| {
            t.lines()
                .filter(|l| !l.trim().is_empty())
                .filter_map(|l| serde_json::from_str(l).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Adds a death (the game can send it twice: one within 2 minutes is the same). True if it was new.
pub fn add_death(path: &Path, d: &Death) -> bool {
    if read_deaths(path)
        .iter()
        .any(|x| x.account == d.account && x.char_id == d.char_id && (x.at - d.at).abs() < 120)
    {
        return false;
    }
    let Ok(line) = serde_json::to_string(d) else {
        return false;
    };
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| writeln!(f, "{line}"))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_line_as_the_java_writes_it() {
        let l = "acc1|7|782|Sophie|0|1765000000|2590,-1,3000,4000|12,13|20|1234|720,252,75,25,75,75,75,75|-1";
        let c = Char::parse(l).unwrap();
        assert_eq!(
            (c.char_id, c.level, c.fame, c.stats.len()),
            (7, 20, 1234, 8)
        );
        assert_eq!(c.line(), l);
        // an older line (8 fields)
        let old = Char::parse("acc|1|768|Bob|1|5|1,2,3,4|").unwrap();
        assert_eq!((old.level, old.seasonal, old.bags.len()), (-1, true, 0));
    }

    #[test]
    fn a_death_as_gson_writes_it() {
        let java = r#"{"account":"a","charId":3,"classType":782,"level":20,"name":"Sophie","seasonal":false,"at":1765000000,"killedBy":"Oryx","where":"Oryx's Castle","baseFame":900,"totalFame":1500,"gear":[1,2,3,4],"bags":[],"stats":[1,2,3,4,5,6,7,8],"bonuses":["Well Equipped +120"]}"#;
        let d: Death = serde_json::from_str(java).unwrap();
        assert_eq!(d.where_, "Oryx's Castle");
        assert_eq!(serde_json::to_string(&d).unwrap(), java);
    }
}
