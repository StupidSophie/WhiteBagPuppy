//! Every dungeon run (each visit to a dungeon or the realm), in the Java pup's `runs-log.txt`
//! (`at|seconds|map|account`), shared with it: Home's "Runs today" and, later, drop rates (Java `RunLog`).

use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Unix seconds, when you entered
    pub at: i64,
    /// how long you stayed
    pub seconds: i64,
    pub map: String,
    pub account: String,
}

impl Run {
    pub fn line(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.at,
            self.seconds,
            self.map.replace('|', "/"),
            self.account.replace('|', "/")
        )
    }

    pub fn parse(l: &str) -> Option<Run> {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 3 {
            return None;
        }
        Some(Run {
            at: f[0].trim().parse().ok()?,
            seconds: f[1].trim().parse().ok()?,
            map: f[2].to_string(),
            account: f.get(3).map(|s| s.to_string()).unwrap_or_default(),
        })
    }
}

/// Visits shorter than this aren't runs.
pub const MIN_SECONDS: i64 = 20;

const HUBS: &[&str] = &[
    "nexus",
    "guild hall",
    "pet yard",
    "daily quest room",
    "daily login room",
    "cloth bazaar",
    "nexus explanation",
    "vault explanation",
    "guild explanation",
    "kitchen",
    "exalted kitchen",
    "random realm",
    "interregnum daily quest room",
    "court of oryx",
    "",
];

/// The realm itself (not a dungeon).
pub fn is_realm(map: &str) -> bool {
    let m = map.trim().to_lowercase();
    m.contains("realm of the mad god") || m == "realm" || m == "the realm" || m == "rotmg"
}

/// Places in between dungeons (the nexus, the pet yard at any level, guild halls...): not runs.
pub fn is_hub(map: &str) -> bool {
    let m = map.trim().to_lowercase();
    // "Pet Yard 3", "Guild Hall 2" -> the place itself
    let base = match m.rsplit_once(char::is_whitespace) {
        Some((b, last))
            if !last.is_empty()
                && (last.chars().all(|c| c.is_ascii_digit())
                    || last.chars().all(|c| "ivx".contains(c))) =>
        {
            b.trim_end().to_string()
        }
        _ => m.clone(),
    };
    HUBS.contains(&m.as_str())
        || HUBS.contains(&base.as_str())
        || m.contains("guild hall")
        || m.starts_with("pet yard")
        || m.starts_with("nexus")
        || m.ends_with("quest room")
        || m.contains("tutorial")
        || m.contains("character select")
}

pub fn is_vault(map: &str) -> bool {
    map.trim().eq_ignore_ascii_case("vault")
}

/// A real dungeon: not the realm and not your vault (for run counts and dry streaks).
pub fn is_dungeon(map: &str) -> bool {
    !is_realm(map) && !is_vault(map) && is_run(map)
}

pub fn is_run(map: &str) -> bool {
    !is_hub(map)
}

/// How a place is shown: the realm is "In the realm".
pub fn label(map: &str) -> String {
    if is_realm(map) {
        "In the realm".into()
    } else if is_vault(map) {
        "Vault".into()
    } else {
        map.to_string()
    }
}

/// Every run in the file (hubs that older versions logged left out).
pub fn read(path: &Path) -> Vec<Run> {
    std::fs::read_to_string(path)
        .map(|t| {
            t.lines()
                .filter_map(Run::parse)
                .filter(|r| is_run(&r.map))
                .collect()
        })
        .unwrap_or_default()
}

/// A finished visit, if it counts (not a hub, not too short).
pub fn visit(map: &str, account: &str, entered_ms: i64, left_ms: i64) -> Option<Run> {
    let seconds = (left_ms - entered_ms) / 1000;
    (is_run(map) && seconds >= MIN_SECONDS).then(|| Run {
        at: entered_ms / 1000,
        seconds,
        map: map.to_string(),
        account: account.to_string(),
    })
}

/// Adds a run to the end of the file.
pub fn add(path: &Path, r: &Run) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{}", r.line());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_and_hubs() {
        for hub in [
            "Nexus",
            "Pet Yard 3",
            "Guild Hall II",
            "Daily Quest Room",
            "Court of Oryx",
            "",
            "Vault Explanation",
        ] {
            assert!(is_hub(hub), "{hub}");
        }
        for run in [
            "The Shatters",
            "Realm of the Mad God",
            "Vault",
            "Lost Halls",
            "Wine Cellar",
        ] {
            assert!(is_run(run), "{run}");
        }
        assert_eq!(label("Realm of the Mad God"), "In the realm");
        assert!(visit("Nexus", "a", 0, 60_000).is_none());
        assert!(visit("The Shatters", "a", 0, 19_000).is_none());
        let r = visit("The Shatters", "a|b", 5_000, 65_000).unwrap();
        assert_eq!(r.line(), "5|60|The Shatters|a/b");
        assert_eq!(Run::parse(&r.line()).unwrap().map, "The Shatters");
        assert_eq!(Run::parse("1|2|Snake Pit").unwrap().account, "");
        assert!(Run::parse("x|2|Snake Pit").is_none());
    }
}
