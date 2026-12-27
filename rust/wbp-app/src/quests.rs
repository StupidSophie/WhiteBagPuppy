//! The Tinkerer's quests (Java `MeTracker`'s quests and `AboutMe`'s Quests tab): the game sends them when you open
//! his quest window; the last ones are kept per account in tinker-quests.txt (`account<TAB>ms<TAB>JSON`, the JSON as
//! the Java's Gson writes `QuestData[]`), and boxes you cross off, quests hidden or pinned in tinker-ticks.txt.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Quest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expiration: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requirements: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rewards: Option<Vec<i32>>,
    pub completed: bool,
    pub item_of_choice: bool,
    pub repeatable: bool,
    pub category: i32,
    pub unknown_int: i32,
}

impl Quest {
    pub fn of(q: &wbp_proto::game::Quest) -> Quest {
        Quest {
            id: Some(q.id.clone()),
            name: Some(q.name.clone()),
            description: Some(q.description.clone()),
            expiration: Some(q.expiration.clone()),
            requirements: Some(q.requirements.clone()),
            rewards: Some(q.rewards.clone()),
            completed: q.completed,
            item_of_choice: q.item_of_choice,
            repeatable: q.repeatable,
            category: q.category,
            unknown_int: q.unknown_int,
        }
    }

    pub fn name(&self) -> &str {
        self.name
            .as_deref()
            .filter(|n| !n.is_empty())
            .unwrap_or("Quest")
    }

    pub fn requirements(&self) -> Vec<i32> {
        self.requirements
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|i| *i > 0)
            .collect()
    }

    pub fn rewards(&self) -> Vec<i32> {
        self.rewards
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|i| *i > 0)
            .collect()
    }

    /// What its ticks are kept under (Java `questKey`).
    pub fn key(&self) -> String {
        let id = self
            .id
            .as_deref()
            .filter(|i| !i.is_empty())
            .or(self.name.as_deref());
        id.map_or("quest".into(), |i| i.replace('\n', " ").replace('|', "/"))
    }
}

/// The quests last given to this account, and when (ms).
pub fn read_saved(path: &Path, account: &str) -> Option<(i64, Vec<Quest>)> {
    let mut out = None;
    for l in std::fs::read_to_string(path).unwrap_or_default().lines() {
        let mut f = l.splitn(3, '\t');
        let (Some(a), Some(at), Some(json)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        if a != account {
            continue;
        }
        if let (Ok(at), Ok(list)) = (
            at.parse::<i64>(),
            serde_json::from_str::<Option<Vec<Quest>>>(json),
        ) {
            out = Some((at, list.unwrap_or_default()));
        }
    }
    out
}

pub fn save(path: &Path, account: &str, at: i64, list: &[Quest]) {
    if account.is_empty() {
        return;
    }
    let mut lines: Vec<String> = std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with(&format!("{account}\t")))
        .map(String::from)
        .collect();
    lines.push(format!(
        "{account}\t{at}\t{}",
        serde_json::to_string(list).unwrap_or_else(|_| "[]".into())
    ));
    let _ = std::fs::write(path, lines.join("\n") + "\n");
}

pub const SECTIONS: [&str; 7] = [
    "Daily Quest Chests",
    "Daily Misc",
    "Weekly",
    "Permanent Account Rewards",
    "Exchange",
    "Skin Exchange",
    "Other",
];

/// Which section of the Tinkerer's window a quest is in, dailies first (Java `questRank`); `name_of` names an object.
pub fn rank(q: &Quest, name_of: impl Fn(i32) -> String) -> usize {
    let n = q.name.clone().unwrap_or_default().to_lowercase();
    if q.rewards()
        .iter()
        .any(|&id| name_of(id).to_lowercase().contains("quest chest"))
    {
        return 0;
    }
    if n.starts_with("daily") || n.contains("daily quest") {
        return 0;
    }
    if n.contains("weekly") || n.contains("craftsmanship") {
        return 2;
    }
    let c = q.category;
    if c == 0 {
        return if ["eggs", "scout", "potion fusion", "laundry"]
            .iter()
            .any(|w| n.contains(w))
        {
            1
        } else {
            0
        };
    }
    if (999..=1001).contains(&c) || (6999..=7000).contains(&c) || (7162..=7163).contains(&c) {
        return if n.contains("ore refin") { 4 } else { 3 };
    }
    if (7010..=7012).contains(&c) || c == 11000 {
        return 4;
    }
    if c == 9080 || (9095..=9097).contains(&c) {
        return 5;
    }
    6
}

/// The first midnight UTC after the quests were fetched (ms): when the dailies reset.
pub fn daily_reset(fetched_ms: i64) -> i64 {
    let day = 86_400_000;
    (fetched_ms / day + 1) * day
}

/// When a quest ends (ms), or 0 if it has no end (or it's past, or years away).
pub fn ends(q: &Quest, now_ms: i64) -> i64 {
    let e = q.expiration.as_deref().unwrap_or("").trim();
    if e.is_empty() {
        return 0;
    }
    let ms = match e.parse::<f64>() {
        Ok(s) => (s * 1000.0) as i64,
        Err(_) => match chrono::DateTime::parse_from_rfc3339(e) {
            Ok(t) => t.timestamp_millis(),
            Err(_) => return 0,
        },
    };
    if ms <= now_ms || ms - now_ms > 366 * 86_400_000 {
        0
    } else {
        ms
    }
}

/// "2d 4h", "3h 12m" or "8m".
pub fn countdown(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    let (d, h, m) = (s / 86400, s % 86400 / 3600, s % 3600 / 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{}m", m.max(1))
    }
}

/// The crossed-off boxes and flags (hidden, pinned), in file order (tinker-ticks.txt).
#[derive(Debug, Clone, Default)]
pub struct Ticks {
    pub set: Vec<String>,
}

impl Ticks {
    pub fn read(path: &Path) -> Ticks {
        let mut set: Vec<String> = Vec::new();
        for l in std::fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
        {
            if !set.iter().any(|s| s == l) {
                set.push(l.into());
            }
        }
        Ticks { set }
    }

    fn save(&self, path: &Path) {
        let mut s = self.set.join("\n");
        s.push('\n');
        let _ = std::fs::write(path, s);
    }

    pub fn flag(&self, key: &str) -> bool {
        self.set.iter().any(|s| s == key)
    }

    pub fn set_flag(&mut self, path: &Path, key: &str, on: bool) {
        let had = self.flag(key);
        if on == had {
            return;
        }
        if on {
            self.set.push(key.into());
        } else {
            self.set.retain(|s| s != key);
        }
        self.save(path);
    }

    pub fn has(&self, quest: &str, index: usize) -> bool {
        self.flag(&format!("{quest}|{index}"))
    }

    pub fn toggle(&mut self, path: &Path, quest: &str, index: usize) {
        let k = format!("{quest}|{index}");
        let on = !self.flag(&k);
        self.set_flag(path, &k, on);
    }
}

/// True when you're carrying (or have crossed off) everything this quest wants.
pub fn ready(q: &Quest, carried: &[i32], account: &str, ticks: &Ticks) -> bool {
    let req = q.requirements.clone().unwrap_or_default();
    if req.is_empty() {
        return false;
    }
    let mut pool = carried.to_vec();
    let key = format!("{account}/{}", q.key());
    for (i, &id) in req.iter().enumerate() {
        if id <= 0 {
            continue;
        }
        if let Some(k) = pool.iter().position(|&c| c == id) {
            pool.remove(k);
            continue;
        }
        if !ticks.has(&key, i) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quests_keep_and_read_the_javas_file() {
        let dir = std::env::temp_dir().join(format!("wbp-quests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("tinker-quests.txt");
        // as the Java's Gson writes it
        std::fs::write(&f, "acc\t1000\t[{\"id\":\"q1\",\"name\":\"Daily: Potions\",\"requirements\":[5,5,7],\"rewards\":[9],\"completed\":false,\"itemOfChoice\":false,\"repeatable\":true,\"category\":0,\"unknownInt\":0}]\nother\t5\t[]\n").unwrap();
        let (at, q) = read_saved(&f, "acc").unwrap();
        assert_eq!(
            (at, q.len(), q[0].name(), q[0].requirements()),
            (1000, 1, "Daily: Potions", vec![5, 5, 7])
        );
        save(&f, "acc", 2000, &q);
        assert_eq!(read_saved(&f, "acc").unwrap().0, 2000);
        assert_eq!(read_saved(&f, "other").unwrap(), (5, vec![]));
        let t = dir.join("tinker-ticks.txt");
        let mut ticks = Ticks::read(&t);
        assert!(!ready(&q[0], &[5, 7], "acc", &ticks));
        ticks.toggle(&t, "acc/q1", 1);
        assert!(ready(&q[0], &[5, 7], "acc", &ticks));
        assert!(Ticks::read(&t).has("acc/q1", 1));
        assert_eq!(rank(&q[0], |_| String::new()), 0);
        assert_eq!(daily_reset(86_400_000 + 5), 2 * 86_400_000);
        assert_eq!(countdown(3 * 3_600_000 + 12 * 60_000), "3h 12m");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
