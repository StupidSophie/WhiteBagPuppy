//! Which dungeons each character has completed, for the dungeon fame bonuses (Java `FameDungeons`): ticked when you
//! kill a dungeon's boss on that character, from the game's own counts when you load in, and by hand on the Fame
//! Bonuses page. Kept in fame-dungeons.txt (account|character id|dungeon|time|done, on, off, auto, game=N; "#game"
//! and "#name" lines say when the game's counts came and what the character is).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

const BONUSES: &str = include_str!("../../../src/main/resources/whitebag/fame-bonuses.txt");
pub const TIER_NAMES: [&str; 5] = ["Scout", "Explorer", "Adventurer", "Conqueror", "Master"];

/// A set of dungeons to complete once each.
#[derive(Debug, Clone)]
pub struct Set {
    pub name: String,
    pub what: String,
    pub percent: f64,
    pub fame: i32,
    pub dungeons: Vec<String>,
}

/// Fame for completing one dungeon 1, 10, 20, 40 and 100 times.
#[derive(Debug, Clone)]
pub struct Tiers {
    pub dungeon: String,
    pub times: Vec<i32>,
    pub fame: Vec<i32>,
}

pub struct Bonuses {
    pub sets: Vec<Set>,
    pub tiers: Vec<Tiers>,
}

impl Bonuses {
    pub fn tier(&self, dungeon: &str) -> Option<&Tiers> {
        self.tiers.iter().find(|t| t.dungeon == dungeon)
    }

    /// Every dungeon any bonus mentions.
    pub fn dungeons(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for d in self
            .sets
            .iter()
            .flat_map(|s| &s.dungeons)
            .chain(self.tiers.iter().map(|t| &t.dungeon))
        {
            if !out.contains(d) {
                out.push(d.clone());
            }
        }
        out
    }
}

pub fn bonuses() -> &'static Bonuses {
    static B: std::sync::OnceLock<Bonuses> = std::sync::OnceLock::new();
    B.get_or_init(|| {
        let mut b = Bonuses {
            sets: Vec::new(),
            tiers: Vec::new(),
        };
        let ints =
            |s: &str| -> Option<Vec<i32>> { s.split(',').map(|x| x.trim().parse().ok()).collect() };
        for l in BONUSES.lines() {
            if l.starts_with('#') || l.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = l.split('|').collect();
            if f[0] == "C" && f.len() >= 6 {
                let (Ok(percent), Ok(fame)) = (f[3].parse(), f[4].parse()) else {
                    continue;
                };
                b.sets.push(Set {
                    name: f[1].into(),
                    what: f[2].into(),
                    percent,
                    fame,
                    dungeons: f[5]
                        .split(';')
                        .map(str::trim)
                        .filter(|d| !d.is_empty())
                        .map(String::from)
                        .collect(),
                });
            } else if f[0] == "T" && f.len() >= 4 {
                if let (Some(times), Some(fame)) = (ints(f[2]), ints(f[3])) {
                    match b.tiers.iter_mut().find(|t| t.dungeon == f[1]) {
                        Some(t) => (t.times, t.fame) = (times, fame),
                        None => b.tiers.push(Tiers {
                            dungeon: f[1].into(),
                            times,
                            fame,
                        }),
                    }
                }
            }
        }
        b
    })
}

/// One character's dungeons.
#[derive(Debug, Clone, Default)]
pub struct Char {
    pub account: String,
    pub id: i32,
    pub label: String,
    pub last: i64,
    /// dungeon -> when the pup saw you complete it
    pub done: HashMap<String, Vec<i64>>,
    /// dungeon -> completions the game said this character has
    pub game: HashMap<String, i32>,
    pub game_at: i64,
    /// dungeon -> ticked or unticked by hand
    pub manual: HashMap<String, bool>,
}

impl Char {
    pub fn has(&self, dungeon: &str) -> bool {
        self.manual
            .get(dungeon)
            .copied()
            .unwrap_or_else(|| self.times(dungeon) > 0)
    }

    /// The game's count when you last loaded in, plus completions the pup saw since then.
    pub fn times(&self, dungeon: &str) -> i32 {
        let n = self.game.get(dungeon).copied().unwrap_or(0);
        n + self.done.get(dungeon).map_or(0, |v| {
            v.iter().filter(|&&at| at > self.game_at).count() as i32
        })
    }

    pub fn from_game(&self) -> bool {
        self.game_at > 0
    }
}

/// Every character in the file, in the order first seen.
pub fn read(path: &Path) -> Vec<Char> {
    let mut out: Vec<Char> = Vec::new();
    for l in std::fs::read_to_string(path).unwrap_or_default().lines() {
        apply(&mut out, &l.split('|').collect::<Vec<_>>());
    }
    out
}

fn apply(all: &mut Vec<Char>, f: &[&str]) {
    if f.len() < 5 {
        return;
    }
    let (Ok(id), Ok(at)) = (f[1].parse::<i32>(), f[3].parse::<i64>()) else {
        return;
    };
    let c = match all.iter().position(|c| c.account == f[0] && c.id == id) {
        Some(i) => &mut all[i],
        None => {
            all.push(Char {
                account: f[0].into(),
                id,
                ..Default::default()
            });
            all.last_mut().unwrap()
        }
    };
    c.last = c.last.max(at);
    match (f[2], f[4]) {
        ("#game", _) => c.game_at = c.game_at.max(at),
        ("#name", n) => c.label = n.into(),
        (d, w) if w.starts_with("game=") => {
            if let Ok(n) = w[5..].parse::<i32>() {
                if n > 0 {
                    c.game.insert(d.into(), n);
                } else {
                    c.game.remove(d);
                }
                c.game_at = c.game_at.max(at);
            }
        }
        (d, "done") => c.done.entry(d.into()).or_default().push(at),
        (d, "on") => {
            c.manual.insert(d.into(), true);
        }
        (d, "off") => {
            c.manual.insert(d.into(), false);
        }
        (d, "auto") => {
            c.manual.remove(d);
        }
        _ => {}
    }
}

fn write(path: &Path, account: &str, id: i32, dungeon: &str, what: &str, now: i64) {
    if account.is_empty() || id < 0 {
        return;
    }
    use std::io::Write;
    let line = [
        account.replace('|', "/"),
        id.to_string(),
        dungeon.replace('|', "/"),
        now.to_string(),
        what.replace('|', "/"),
    ]
    .join("|");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}

pub fn get(path: &Path, account: &str, id: i32) -> Option<Char> {
    read(path)
        .into_iter()
        .find(|c| c.account == account && c.id == id)
}

/// The name a game map ("The Shatters") goes by in the bonuses (or the dungeon list); None if it isn't a dungeon.
pub fn dungeon_of(map: &str) -> Option<String> {
    if !wbp_core::runlog::is_dungeon(map) {
        return None;
    }
    let m = map.trim().replace('\u{2019}', "'");
    let hit = |d: &str| crate::collection::same_place(&m, d) || d.eq_ignore_ascii_case(&m);
    bonuses()
        .dungeons()
        .into_iter()
        .find(|d| hit(d))
        .or_else(|| {
            crate::collection::dungeons()
                .iter()
                .map(|d| d.name.clone())
                .find(|d| hit(d))
        })
}

/// You finished this dungeon on this character: its name if it was the first time.
pub fn completed(path: &Path, account: &str, id: i32, map: &str, now: i64) -> Option<String> {
    let d = dungeon_of(map)?;
    let first = get(path, account, id).is_none_or(|c| !c.has(&d));
    write(path, account, id, &d, "done", now);
    first.then_some(d)
}

fn plain(s: &str) -> String {
    let s = s.to_lowercase().replace(['\u{2019}', '\''], "");
    let mut out = String::new();
    for w in s
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// The game's own completion counts (from the stats string sent when you load in), so dungeons done before the pup
/// was watching count too; only changes are written. How many dungeons it knew of (0: couldn't read it).
pub fn from_game(path: &Path, account: &str, id: i32, pc_stats: &str, now: i64) -> usize {
    if account.is_empty() || id < 0 || pc_stats.is_empty() {
        return 0;
    }
    let Some(counts) = wbp_core::pcstats::completion_counts(pc_stats) else {
        return 0;
    };
    let mut ours: HashMap<String, String> = HashMap::new();
    for d in bonuses().dungeons() {
        ours.insert(plain(&d), d);
    }
    for d in crate::collection::dungeons() {
        ours.entry(plain(&d.name)).or_insert_with(|| d.name.clone());
    }
    let mut now_counts: BTreeMap<String, i32> = BTreeMap::new();
    for (i, &n) in counts.iter().enumerate() {
        let name = wbp_core::pcstats::DUNGEONS[i].0;
        let d = ours
            .get(&plain(name))
            .cloned()
            .unwrap_or_else(|| name.to_string());
        if n > 0 {
            let e = now_counts.entry(d).or_insert(n);
            *e = (*e).max(n);
        }
    }
    let c = get(path, account, id).unwrap_or_default();
    let changed = c.game_at == 0
        || now_counts.iter().any(|(d, n)| c.game.get(d) != Some(n))
        || c.game.keys().any(|d| !now_counts.contains_key(d));
    if !changed {
        return now_counts.len();
    }
    let mut all: Vec<&String> = c.game.keys().chain(now_counts.keys()).collect();
    all.sort();
    all.dedup();
    for d in all {
        let n = now_counts.get(d).copied().unwrap_or(0);
        if n != c.game.get(d).copied().unwrap_or(0) {
            write(path, account, id, d, &format!("game={n}"), now);
        }
    }
    write(path, account, id, "#game", "seen", now);
    now_counts.len()
}

/// Ticks or unticks a dungeon by hand.
pub fn set(path: &Path, account: &str, id: i32, dungeon: &str, on: bool, now: i64) {
    write(
        path,
        account,
        id,
        dungeon,
        if on { "on" } else { "off" },
        now,
    );
}

/// What a character is ("Wizard"), for the list.
pub fn name(path: &Path, account: &str, id: i32, label: &str, now: i64) {
    if label.is_empty() || get(path, account, id).is_some_and(|c| c.label == label) {
        return;
    }
    write(path, account, id, "#name", label, now);
}

/// "7.5" or "10".
pub fn pct(p: f64) -> String {
    if p == p.round() {
        format!("{}", p as i64)
    } else {
        format!("{p}")
    }
}

/// The dungeon fame bonuses this character has earned: percent of base fame, and flat fame.
pub fn earned(c: &Char) -> (f64, f64) {
    let (mut pct, mut flat) = (0.0, 0.0);
    for s in &bonuses().sets {
        if !s.dungeons.is_empty() && s.dungeons.iter().all(|d| c.has(d)) {
            pct += s.percent;
            flat += s.fame as f64;
        }
    }
    for t in &bonuses().tiers {
        let n = c.times(&t.dungeon);
        for (k, &x) in t.times.iter().enumerate() {
            if n >= x {
                flat += t.fame[k] as f64;
            }
        }
    }
    (pct, flat)
}

/// The closest bonus still to get ("Snake Pit finishes First Steps (+2.5% and +100 fame)"), or None.
pub fn next_bonus(c: &Char) -> Option<String> {
    let mut best = None;
    let mut best_left = usize::MAX;
    for s in &bonuses().sets {
        let left: Vec<&String> = s.dungeons.iter().filter(|d| !c.has(d)).collect();
        if left.is_empty() || left.len() >= best_left {
            continue;
        }
        best_left = left.len();
        best = Some(format!(
            "{}{} (+{}% and +{} fame)",
            if left.len() == 1 {
                format!("{} finishes ", left[0])
            } else {
                format!("{} dungeons left for ", left.len())
            },
            s.name,
            pct(s.percent),
            thousands(s.fame as i64)
        ));
    }
    for t in &bonuses().tiers {
        let n = c.times(&t.dungeon);
        for (k, &x) in t.times.iter().enumerate() {
            if n >= x || n == 0 {
                continue;
            }
            let need = (x - n) as usize;
            if need < best_left {
                best_left = need;
                best = Some(format!(
                    "{need} more {}{} for {} (+{} fame)",
                    t.dungeon,
                    if need == 1 { " run" } else { " runs" },
                    TIER_NAMES[k],
                    thousands(t.fame[k] as i64)
                ));
            }
            break;
        }
    }
    best
}

pub fn thousands(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bonuses_read() {
        let b = bonuses();
        assert!(b
            .sets
            .iter()
            .any(|s| s.name == "First Steps" && s.dungeons.len() == 5 && s.percent == 2.5));
        assert_eq!(b.tier("Pirate Cave").unwrap().times, [1, 10, 20, 40, 100]);
    }

    #[test]
    fn ticks_and_counts() {
        let dir = std::env::temp_dir().join(format!("wbp-fame-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("fame-dungeons.txt");
        let _ = std::fs::remove_file(&f);
        assert_eq!(dungeon_of("Pirate Cave").as_deref(), Some("Pirate Cave"));
        assert_eq!(dungeon_of("Nexus"), None);
        assert_eq!(
            completed(&f, "acc", 3, "Pirate Cave", 100).as_deref(),
            Some("Pirate Cave")
        );
        assert_eq!(completed(&f, "acc", 3, "Pirate Cave", 101), None);
        let c = get(&f, "acc", 3).unwrap();
        assert_eq!(c.times("Pirate Cave"), 2);
        set(&f, "acc", 3, "Spider Den", true, 102);
        set(&f, "acc", 3, "Pirate Cave", false, 103);
        let c = get(&f, "acc", 3).unwrap();
        assert!(c.has("Spider Den") && !c.has("Pirate Cave"));
        name(&f, "acc", 3, "Wizard", 104);
        name(&f, "acc", 3, "Wizard", 105);
        assert_eq!(
            std::fs::read_to_string(&f)
                .unwrap()
                .matches("#name")
                .count(),
            1
        );
        // Pirate Cave's first tier (done twice) counts even unticked; a tick by hand adds no completions
        assert_eq!(earned(&get(&f, "acc", 3).unwrap()), (0.0, 2.0));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
