//! Close calls (the Java pup's `CloseCalls`): your HP dropped really low (20% or less) but you lived, healing back
//! up or getting out (the Nexus, or leaving the map). It remembers what hit you last, so danger warnings know what
//! nearly killed you too, and the last few hits before a death go into the graveyard.
//! Kept in `close-calls.txt`, one JSON line each, shared with the Java pup.

use std::collections::{HashMap, VecDeque};
use std::path::Path;

use serde::{Deserialize, Serialize};
use wbp_proto::packets::{NewTick, Stat, Update};

/// Low enough to count, and healed enough to call it survived.
pub const LOW: f64 = 0.20;
pub const SAFE: f64 = 0.50;
const MAX_HP_STAT: u8 = 0;
const HP_STAT: u8 = 1;

/// One close call, as Gson writes the Java's `CloseCalls.Call`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Call {
    pub account: String,
    pub char_id: i32,
    pub class_type: i32,
    pub name: String,
    /// Unix seconds
    pub at: i64,
    #[serde(rename = "where")]
    pub where_: String,
    /// The lowest you got, and your max HP then.
    pub hp: i32,
    pub max_hp: i32,
    /// What hit you last before the low point ("" if not known).
    pub by: String,
    /// You got away by leaving the map (the Nexus, mostly) rather than healing up.
    pub escaped: bool,
}

impl Default for Call {
    fn default() -> Self {
        Call {
            account: String::new(),
            char_id: -1,
            class_type: -1,
            name: String::new(),
            at: 0,
            where_: String::new(),
            hp: -1,
            max_hp: -1,
            by: String::new(),
            escaped: false,
        }
    }
}

impl Call {
    /// How low you got, in percent (at least 1).
    pub fn percent(&self) -> i32 {
        if self.max_hp > 0 {
            ((self.hp as f64 * 100.0 / self.max_hp as f64 + 0.5).floor() as i32).max(1)
        } else {
            0
        }
    }
}

/// One drop in your HP and what did it.
#[derive(Debug, Clone)]
struct Hit {
    at: i64,
    by: String,
    dmg: i32,
}

/// What a reading of your HP came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Nothing,
    /// Your HP went to 0 (a death, even if the game's death message is missed).
    Zero,
    /// You lived: a close call (its account, character and name are for the caller to fill in).
    Call(Call),
}

/// One account's tracker. Times are ms, passed in.
#[derive(Debug)]
pub struct Tracker {
    my_id: i32,
    hp: i32,
    max_hp: i32,
    last_hp: i32,
    /// each enemy in view's object type, so a hit's shooter can be named
    types: HashMap<i32, i32>,
    last_by: String,
    last_by_at: Option<i64>,
    /// what hit you since your HP was last read; the next drop in HP is put down to them
    hitters: VecDeque<(String, i64)>,
    hits: VecDeque<Hit>,
    /// the low point while you're in danger
    low: Option<Call>,
    last_call_at: Option<i64>,
}

impl Default for Tracker {
    fn default() -> Self {
        Tracker {
            my_id: -1,
            hp: -1,
            max_hp: -1,
            last_hp: -1,
            types: HashMap::new(),
            last_by: String::new(),
            last_by_at: None,
            hitters: VecDeque::new(),
            hits: VecDeque::new(),
            low: None,
            last_call_at: None,
        }
    }
}

fn stat(stats: &[Stat], id: u8) -> Option<i32> {
    stats.iter().find(|s| s.id == id).and_then(|s| s.int())
}

impl Tracker {
    pub fn create_success(&mut self, object_id: i32) {
        self.my_id = object_id;
        self.hp = -1;
        self.max_hp = -1;
        self.hits.clear();
        self.hitters.clear();
    }

    /// Entering an area. Leaving while nearly dead is an escape: that close call, if it's not too soon after the last.
    pub fn map_info(&mut self, now: i64) -> Option<Call> {
        self.types.clear();
        self.hits.clear();
        self.hitters.clear();
        let c = self.low.take();
        self.hp = -1;
        self.max_hp = -1;
        let mut c = c?;
        c.escaped = true;
        self.record(c, now)
    }

    /// You died: not a close call after all.
    pub fn death(&mut self) {
        self.low = None;
    }

    /// An enemy's bullet hit you (`name`: the game's name for an object type, if known).
    pub fn player_hit(&mut self, object_id: i32, now: i64, name: &dyn Fn(i32) -> Option<String>) {
        if let Some(t) = self.types.get(&object_id).copied() {
            self.named(name(t), now);
        }
    }

    /// An area attack went off (`orig_type`: what threw it).
    pub fn aoe(&mut self, orig_type: i32, now: i64, name: &dyn Fn(i32) -> Option<String>) {
        if orig_type > 0 {
            self.named(name(orig_type), now);
        }
    }

    pub fn ground_damage(&mut self, now: i64) {
        self.hitter("the ground".into(), now);
    }

    fn named(&mut self, n: Option<String>, now: i64) {
        let Some(n) = n.filter(|n| !n.is_empty() && !n.starts_with("Enemy #")) else {
            return;
        };
        self.last_by = crate::dps::clean_name(&n);
        self.last_by_at = Some(now);
        self.hitter(self.last_by.clone(), now);
    }

    fn hitter(&mut self, n: String, now: i64) {
        if self.hitters.len() >= 12 {
            self.hitters.pop_front();
        }
        self.hitters.push_back((n, now));
    }

    pub fn update(&mut self, u: &Update, now: i64, at_s: i64, map: &str) -> Outcome {
        for o in &u.new_objects {
            if o.status.id == self.my_id {
                self.stats(&o.status.stats, now);
                continue;
            }
            if stat(&o.status.stats, MAX_HP_STAT).is_some_and(|m| m > 0) {
                self.types.insert(o.status.id, o.kind as i32);
            }
        }
        for id in &u.drops {
            self.types.remove(id);
        }
        self.check(now, at_s, map)
    }

    pub fn new_tick(&mut self, t: &NewTick, now: i64, at_s: i64, map: &str) -> Outcome {
        if self.my_id != -1 {
            let me = self.my_id;
            for s in t.statuses.iter().filter(|s| s.id == me) {
                self.stats(&s.stats, now);
            }
        }
        self.check(now, at_s, map)
    }

    fn stats(&mut self, stats: &[Stat], now: i64) {
        let m = stat(stats, MAX_HP_STAT);
        let same_max = m.is_none_or(|m| m <= 0 || m == self.max_hp);
        if let Some(m) = m.filter(|m| *m > 0) {
            self.max_hp = m;
        }
        let Some(h) = stat(stats, HP_STAT) else {
            return;
        };
        // hits more than 1.5 seconds old have already shown up in your HP (or missed)
        while self.hitters.front().is_some_and(|(_, at)| now - at > 1500) {
            self.hitters.pop_front();
        }
        // a drop in HP (not from changing gear): put down to whatever hit you since the last reading
        if self.hp > 0 && h < self.hp && same_max {
            let mut who: Vec<&str> = Vec::new();
            for (n, _) in &self.hitters {
                if !who.contains(&n.as_str()) {
                    who.push(n);
                }
            }
            let by = if who.is_empty() {
                "something unseen".to_string()
            } else {
                who.join(" + ")
            };
            self.hits.push_back(Hit {
                at: now,
                by,
                dmg: self.hp - h.max(0),
            });
            while self.hits.len() > 20 {
                self.hits.pop_front();
            }
            self.hitters.clear();
        }
        self.hp = h;
    }

    fn check(&mut self, now: i64, at_s: i64, map: &str) -> Outcome {
        let zero = self.last_hp > 0 && self.hp <= 0 && self.max_hp > 0 && self.hp != -1;
        self.last_hp = self.hp;
        if zero {
            self.low = None;
            return Outcome::Zero;
        }
        if self.hp <= 0 || self.max_hp <= 0 {
            return Outcome::Nothing;
        }
        let f = self.hp as f64 / self.max_hp as f64;
        if f <= LOW {
            let (hp, max_hp) = (self.hp, self.max_hp);
            let by =
                (self.last_by_at.is_some_and(|t| now - t < 5000)).then(|| self.last_by.clone());
            let low = self.low.get_or_insert_with(|| Call {
                at: at_s,
                where_: map.to_string(),
                ..Default::default()
            });
            if low.hp < 0 || hp < low.hp {
                low.hp = hp;
                low.max_hp = max_hp;
                if let Some(by) = by {
                    low.by = by;
                }
            }
        } else if f >= SAFE {
            if let Some(c) = self.low.take() {
                return self.record(c, now).map_or(Outcome::Nothing, Outcome::Call);
            }
        }
        Outcome::Nothing
    }

    /// One at a time, not every wobble.
    fn record(&mut self, c: Call, now: i64) -> Option<Call> {
        if self.last_call_at.is_some_and(|t| now - t < 30_000) {
            return None;
        }
        self.last_call_at = Some(now);
        Some(c)
    }

    /// The hits in the last few seconds, oldest first: "Abyssal Kraken 140, 140  ·  Hadopelagic Jellyfish 85" ("" if
    /// none).
    pub fn last_hits(&self, now: i64) -> String {
        let recent: Vec<&Hit> = self.hits.iter().filter(|h| now - h.at <= 8000).collect();
        let recent = &recent[recent.len().saturating_sub(6)..];
        let mut sb = String::new();
        let mut prev: Option<&str> = None;
        for h in recent {
            if prev == Some(h.by.as_str()) {
                sb.push_str(&format!(", {}", h.dmg));
            } else {
                if !sb.is_empty() {
                    sb.push_str("  \u{b7}  ");
                }
                sb.push_str(&format!("{} {}", h.by, h.dmg));
            }
            prev = Some(&h.by);
        }
        sb
    }
}

// ---------------------------------------------------------------- the saved list

pub fn read(path: &Path) -> Vec<Call> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

pub fn add(path: &Path, c: &Call) -> bool {
    let Ok(line) = serde_json::to_string(c) else {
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

/// Takes one close call off the list (the first that's the same).
pub fn remove(path: &Path, c: &Call) -> bool {
    let mut all = read(path);
    let Some(i) = all.iter().position(|x| x == c) else {
        return false;
    };
    all.remove(i);
    let mut out = String::new();
    for x in &all {
        if let Ok(l) = serde_json::to_string(x) {
            out.push_str(&l);
            out.push('\n');
        }
    }
    std::fs::write(path, out).is_ok()
}

/// These accounts' close calls, newest first.
pub fn of(all: &[Call], mine: &dyn Fn(&str) -> bool) -> Vec<Call> {
    let mut out: Vec<Call> = all.iter().filter(|c| mine(&c.account)).cloned().collect();
    out.sort_by_key(|c| std::cmp::Reverse(c.at));
    out
}

/// An enemy's name made comparable (Java `DeathLog.key`): "Septavius the Ghost God" -> "septavius the ghost god".
pub fn key(name: &str) -> String {
    crate::dps::clean_name(name)
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// How many times each enemy nearly killed this account (`key` -> count).
pub fn nearly(all: &[Call], account: &str) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    for c in all
        .iter()
        .filter(|c| c.account == account && !c.by.is_empty())
    {
        *out.entry(key(&c.by)).or_default() += 1;
    }
    out
}

/// How many times each enemy killed this account's characters (`key` -> count; Java `DeathLog.killers`).
pub fn killers(deaths: &[crate::characters::Death], account: &str) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    for d in deaths
        .iter()
        .filter(|d| d.account == account && !d.killed_by.trim().is_empty())
    {
        *out.entry(key(&d.killed_by)).or_default() += 1;
    }
    out
}

/// "it's killed you 3 times, and it nearly killed you once" for the diary, and "killed you 3×, nearly killed you
/// once" for the overlay (Java's `danger`).
pub fn danger_why(deaths: usize, nearly: usize) -> (String, String) {
    let (mut why, mut short) = (Vec::new(), Vec::new());
    if deaths > 0 {
        why.push(if deaths == 1 {
            "it killed you once".to_string()
        } else {
            format!("it's killed you {deaths} times")
        });
        short.push(if deaths == 1 {
            "killed you once".to_string()
        } else {
            format!("killed you {deaths}\u{d7}")
        });
    }
    if nearly > 0 {
        why.push(if nearly == 1 {
            "it nearly killed you once".to_string()
        } else {
            format!("it's nearly killed you {nearly} times")
        });
        short.push(if nearly == 1 {
            "nearly killed you once".to_string()
        } else {
            format!("nearly killed you {nearly}\u{d7}")
        });
    }
    (why.join(", and "), short.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wbp_proto::packets::{Object, ObjectStatus, Pos, StatValue};

    fn st(id: u8, v: i32) -> Stat {
        Stat {
            id,
            value: StatValue::Int(v),
            extra: 0,
        }
    }

    fn tick(id: i32, hp: i32, max: i32) -> NewTick {
        NewTick {
            tick_id: 0,
            tick_time: 0,
            server_real_time_ms: 0,
            server_last_rtt_ms: 0,
            statuses: vec![ObjectStatus {
                id,
                pos: Pos { x: 0.0, y: 0.0 },
                stats: vec![st(MAX_HP_STAT, max), st(HP_STAT, hp)],
            }],
        }
    }

    fn enemy(id: i32, kind: u16) -> Update {
        Update {
            pos: Pos { x: 0.0, y: 0.0 },
            level_type: 0,
            tiles: vec![],
            new_objects: vec![Object {
                kind,
                status: ObjectStatus {
                    id,
                    pos: Pos { x: 0.0, y: 0.0 },
                    stats: vec![st(MAX_HP_STAT, 5000)],
                },
            }],
            drops: vec![],
        }
    }

    fn name(t: i32) -> Option<String> {
        (t == 77).then(|| "Abyssal Kraken".to_string())
    }

    #[test]
    fn low_then_healed_is_a_close_call() {
        let mut t = Tracker::default();
        t.create_success(9);
        assert_eq!(
            t.update(&enemy(50, 77), 0, 100, "Ocean Trench"),
            Outcome::Nothing
        );
        assert_eq!(
            t.new_tick(&tick(9, 1000, 1000), 100, 100, "Ocean Trench"),
            Outcome::Nothing
        );
        t.player_hit(50, 200, &name);
        t.player_hit(50, 250, &name);
        assert_eq!(
            t.new_tick(&tick(9, 860, 1000), 300, 100, "Ocean Trench"),
            Outcome::Nothing
        );
        t.ground_damage(400);
        t.player_hit(50, 410, &name);
        assert_eq!(
            t.new_tick(&tick(9, 150, 1000), 500, 101, "Ocean Trench"),
            Outcome::Nothing
        );
        assert_eq!(
            t.new_tick(&tick(9, 120, 1000), 600, 101, "Ocean Trench"),
            Outcome::Nothing
        );
        assert_eq!(
            t.last_hits(700),
            "Abyssal Kraken 140  \u{b7}  the ground + Abyssal Kraken 710  \u{b7}  something unseen 30"
        );
        let Outcome::Call(c) = t.new_tick(&tick(9, 600, 1000), 900, 102, "Ocean Trench") else {
            panic!("no close call")
        };
        assert_eq!(
            (c.hp, c.max_hp, c.percent(), c.escaped),
            (120, 1000, 12, false)
        );
        assert_eq!(
            (c.by.as_str(), c.where_.as_str(), c.at),
            ("Abyssal Kraken", "Ocean Trench", 101)
        );
        // another dip straight after is the same wobble
        t.new_tick(&tick(9, 100, 1000), 1000, 103, "Ocean Trench");
        assert_eq!(
            t.new_tick(&tick(9, 900, 1000), 1100, 103, "Ocean Trench"),
            Outcome::Nothing
        );
    }

    #[test]
    fn leaving_nearly_dead_is_an_escape_and_zero_is_a_death() {
        let mut t = Tracker::default();
        t.create_success(9);
        t.new_tick(&tick(9, 1000, 1000), 0, 1, "Realm");
        t.new_tick(&tick(9, 90, 1000), 100, 1, "Realm");
        let c = t.map_info(200).expect("an escape");
        assert!(c.escaped);
        assert_eq!(c.percent(), 9);
        let mut t = Tracker::default();
        t.create_success(9);
        t.new_tick(&tick(9, 1000, 1000), 0, 1, "Realm");
        t.new_tick(&tick(9, 100, 1000), 100, 1, "Realm");
        assert_eq!(
            t.new_tick(&tick(9, 0, 1000), 200, 1, "Realm"),
            Outcome::Zero
        );
        assert!(t.map_info(300).is_none());
    }

    #[test]
    fn saved_as_the_java_writes_it() {
        let l = r#"{"account":"acc","charId":7,"classType":782,"name":"Sophie","at":1765000000,"where":"Realm","hp":40,"maxHp":900,"by":"Cube God","escaped":true}"#;
        let c: Call = serde_json::from_str(l).unwrap();
        assert_eq!(serde_json::to_string(&c).unwrap(), l);
        assert_eq!(c.percent(), 4);
        let dir = std::env::temp_dir().join(format!("wbp-cc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("close-calls.txt");
        add(&f, &c);
        add(
            &f,
            &Call {
                at: 5,
                by: "cube   god".into(),
                ..c.clone()
            },
        );
        let all = read(&f);
        assert_eq!(of(&all, &|a| a == "acc")[0].at, 1765000000);
        assert_eq!(nearly(&all, "acc").get("cube god"), Some(&2));
        assert!(remove(&f, &c));
        assert_eq!(read(&f).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            danger_why(3, 1).0,
            "it's killed you 3 times, and it nearly killed you once"
        );
        assert_eq!(danger_why(0, 2).1, "nearly killed you 2\u{d7}");
    }
}
