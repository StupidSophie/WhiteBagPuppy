//! Dry streaks (Java `DryStreak`): how many dungeon runs in a row went by without a white bag, per dungeon and
//! overall, from runs-log.txt and loot-log.txt. A white bag counts for the run it dropped in; the realm and the
//! dungeons that never drop whites are left out.

use std::collections::HashSet;

use crate::bags::BagKind;
use crate::lootlog::Entry;
use crate::runlog::{is_dungeon, Run};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Streak {
    /// "" for all runs together
    pub map: String,
    /// runs since the last white bag
    pub current: i64,
    /// the longest stretch without a white
    pub longest: i64,
    pub runs: i64,
    pub whites: i64,
    /// when the last white dropped (Unix seconds), or 0
    pub last_white: i64,
    /// streaks that ended with a white: when, and how many runs
    pub broken: Vec<(i64, i64)>,
}

impl Streak {
    fn new(map: &str) -> Streak {
        Streak {
            map: map.to_string(),
            ..Default::default()
        }
    }

    /// The current streak is the longest yet (and long enough to mention).
    pub fn is_record(&self) -> bool {
        self.current >= 5 && self.current >= self.longest
    }
}

const NO_WHITES: [&str; 5] = [
    "pirate cave",
    "forest maze",
    "spider den",
    "forbidden jungle",
    "hive",
];

fn key(map: &str) -> String {
    let k = map.trim().to_lowercase();
    k.strip_prefix("the ").map(str::to_string).unwrap_or(k)
}

/// The dungeons to leave out on top of those that never drop whites ("dryStreak.skip", comma-separated).
pub fn skip_list(setting: &str) -> HashSet<String> {
    setting
        .split(',')
        .map(key)
        .filter(|k| !k.is_empty())
        .collect()
}

pub fn no_whites(map: &str, extra: &HashSet<String>) -> bool {
    let k = key(map);
    NO_WHITES.contains(&k.as_str()) || extra.contains(&k)
}

/// A white bag logged just after you left still counts (the bag list arrives a moment later).
const LATE_SECONDS: i64 = 10;

fn white(e: &Entry) -> bool {
    e.kind.is_some_and(|k| k.colour() == BagKind::White)
}

/// Per dungeon, in the order first run (with "" for all of them first). The runs and bags should already be one
/// account's.
pub fn compute(runs: &[Run], bags: &[Entry], extra: &HashSet<String>) -> Vec<Streak> {
    let mut rs: Vec<&Run> = runs
        .iter()
        .filter(|r| is_dungeon(&r.map) && !no_whites(&r.map, extra))
        .collect();
    rs.sort_by_key(|r| r.at);
    let whites: Vec<(i64, &str)> = bags
        .iter()
        .filter(|e| white(e) && is_dungeon(&e.map))
        .map(|e| (e.at, e.map.as_str()))
        .collect();
    let mut out = vec![Streak::new("")];
    for r in &rs {
        if !out.iter().any(|s| s.map == r.map) {
            out.push(Streak::new(&r.map));
        }
    }
    let find = |out: &Vec<Streak>, map: &str| out.iter().position(|s| s.map == map);
    for (at, map) in &whites {
        if let Some(i) = find(&out, map) {
            out[i].whites += 1;
            out[i].last_white = out[i].last_white.max(*at);
        }
        out[0].whites += 1;
        out[0].last_white = out[0].last_white.max(*at);
    }
    for r in &rs {
        let end = r.at + r.seconds + LATE_SECONDS;
        let w = whites
            .iter()
            .any(|(at, map)| *at >= r.at && *at <= end && *map == r.map);
        let i = find(&out, &r.map).unwrap_or(0);
        for x in [i, 0] {
            let s = &mut out[x];
            s.runs += 1;
            if w {
                if s.current > 0 {
                    s.broken.push((r.at + r.seconds, s.current));
                }
                s.longest = s.longest.max(s.current);
                s.current = 0;
            } else {
                s.current += 1;
                s.longest = s.longest.max(s.current);
            }
        }
    }
    // a white in a run that's still going (or wasn't logged) ends the streak too
    let last_end = rs.last().map_or(0, |r| r.at + r.seconds + LATE_SECONDS);
    for s in out.iter_mut() {
        let here = rs
            .iter()
            .rfind(|r| s.map.is_empty() || r.map == s.map)
            .map_or(0, |r| r.at + r.seconds + LATE_SECONDS);
        if s.last_white > if s.map.is_empty() { last_end } else { here } {
            s.current = 0;
        }
    }
    out
}

/// The dungeons, longest current dry streak first (only ones that dropped a white or were run 5+ times).
pub fn worst(all: &[Streak]) -> Vec<&Streak> {
    let mut out: Vec<&Streak> = all
        .iter()
        .filter(|s| !s.map.is_empty() && s.current > 0 && (s.whites > 0 || s.runs >= 5))
        .collect();
    out.sort_by(|a, b| b.current.cmp(&a.current).then(b.longest.cmp(&a.longest)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaks_match_the_java() {
        let runs: Vec<Run> = include_str!("../tests/data/ds-runs-log.txt")
            .lines()
            .filter_map(Run::parse)
            .collect();
        let bags: Vec<Entry> = include_str!("../tests/data/ds-loot-log.txt")
            .lines()
            .filter_map(Entry::parse)
            .collect();
        let all = compute(&runs, &bags, &HashSet::new());
        let mut out: Vec<String> = all
            .iter()
            .map(|s| {
                let b: String = s.broken.iter().map(|(a, n)| format!("{a}:{n},")).collect();
                format!(
                    "[{}] {} {} {} {} {} {} {b}",
                    s.map,
                    s.current,
                    s.longest,
                    s.runs,
                    s.whites,
                    s.last_white,
                    s.is_record()
                )
            })
            .collect();
        out.extend(worst(&all).iter().map(|s| format!("worst [{}]", s.map)));
        let java: Vec<&str> = include_str!("../tests/data/ds-java.txt").lines().collect();
        assert_eq!(out.len(), java.len());
        for (r, j) in out.iter().zip(&java) {
            assert_eq!(r.trim_end(), j.trim_end());
        }
        assert!(no_whites("The Hive", &HashSet::new()));
        assert!(no_whites("Wine Cellar", &skip_list("wine cellar, x")));
    }
}
