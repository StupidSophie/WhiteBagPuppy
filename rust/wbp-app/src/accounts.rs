//! Settings > Accounts (the Java pup's `AccountMerge` and its account list): moving saved data (badges, bags, runs,
//! characters, fame...) from one game account ID to another, for when the pup starts seeing your account under a new
//! ID and your badges look empty; and forgetting an account the pup has seen.

use std::path::Path;

use crate::Settings;

/// Java's `Integer.toHexString(key.hashCode())`, the short id the pup shows for an account.
pub fn hash_hex(s: &str) -> String {
    let mut h: i32 = 0;
    for u in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as i32);
    }
    format!("{:x}", h as u32)
}

/// Files that aren't the pup's own logs, so they're left alone.
fn skip(name: &str) -> bool {
    !name.ends_with(".txt")
        || name == "new-items.txt"
        || name.starts_with("README")
        || name.starts_with("LICENSE")
}

/// One line with `from` swapped for `to`: JSON "account" fields, and |-separated fields (Java `AccountMerge.fix`).
pub fn fix(line: &str, from: &str, to: &str) -> String {
    if line.trim().starts_with('{') {
        let re = regex::Regex::new(r#""account"\s*:\s*"([^"]*)""#).unwrap();
        return re
            .replace_all(line, |c: &regex::Captures| {
                if &c[1] == from {
                    format!("\"account\":\"{to}\"")
                } else {
                    c[0].to_string()
                }
            })
            .into_owned();
    }
    if !line.contains(from) {
        return line.to_string();
    }
    let mut any = false;
    let f: Vec<String> = line
        .split('|')
        .map(|f| {
            if f == from {
                any = true;
                to.to_string()
            } else if let Some(rest) = f.strip_prefix(&format!("{from}/")) {
                // ticks like "<account>/<quest>#pin"
                any = true;
                format!("{to}/{rest}")
            } else {
                f.to_string()
            }
        })
        .collect();
    if any {
        f.join("|")
    } else {
        line.to_string()
    }
}

/// Rewrites every saved log in `dir` so `from`'s data belongs to `to`, after a backup; the settings that name `from`
/// too. Returns how many lines changed. The pup should be restarted afterwards (what it has loaded has the old ID).
/// Line endings are kept as they were.
pub fn move_data(
    dir: &Path,
    from: &str,
    to: &str,
    settings: &mut Settings,
) -> Result<usize, String> {
    if from.is_empty() || to.is_empty() || from == to {
        return Ok(0);
    }
    crate::backup::backup_now(dir, "before moving account data")?;
    let mut changed = 0;
    let entries = std::fs::read_dir(dir).map_err(|e| format!("couldn't read the folder: {e}"))?;
    let mut files: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    for file in files {
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if skip(&name) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue; // not text the pup wrote
        };
        let mut out = String::with_capacity(text.len());
        let mut here = 0;
        for piece in text.split_inclusive('\n') {
            let (body, end) = match piece.strip_suffix("\r\n") {
                Some(b) => (b, "\r\n"),
                None => match piece.strip_suffix('\n') {
                    Some(b) => (b, "\n"),
                    None => (piece, ""),
                },
            };
            let fixed = fix(body, from, to);
            if fixed != body {
                here += 1;
            }
            out.push_str(&fixed);
            out.push_str(end);
        }
        if here > 0 {
            std::fs::write(&file, out).map_err(|e| format!("couldn't write {name}: {e}"))?;
            changed += here;
        }
    }
    let keys: Vec<String> = settings
        .map
        .iter()
        .filter(|(_, v)| v.as_str() == from)
        .map(|(k, _)| k.clone())
        .collect();
    for k in keys {
        settings.set(&k, to);
    }
    Ok(changed)
}

/// An account ID the pup has data for.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub key: String,
    pub name: String,
    pub badges: usize,
    pub bags: usize,
    /// Unix seconds
    pub last: i64,
}

impl Found {
    pub fn new(key: &str) -> Found {
        Found {
            key: key.into(),
            name: String::new(),
            badges: 0,
            bags: 0,
            last: 0,
        }
    }

    /// "Sophie  (12 badges, 340 bags, last seen 3 Dec 2026)"
    pub fn label(&self) -> String {
        let n = if self.name.is_empty() {
            "an account"
        } else {
            &self.name
        };
        let last = if self.last > 0 {
            chrono::DateTime::from_timestamp(self.last, 0)
                .map(|t| {
                    format!(
                        ", last seen {}",
                        t.with_timezone(&chrono::Local).format("%-d %b %Y")
                    )
                })
                .unwrap_or_default()
        } else {
            String::new()
        };
        format!(
            "{n}  ({} {}, {} {}{last})",
            self.badges,
            if self.badges == 1 { "badge" } else { "badges" },
            self.bags,
            if self.bags == 1 { "bag" } else { "bags" }
        )
    }
}

/// Every account ID with data, most recently seen first (Java `AccountMerge.accounts`).
pub fn found(dir: &Path) -> Vec<Found> {
    let mut by: Vec<Found> = Vec::new();
    fn at<'a>(by: &'a mut Vec<Found>, key: &str) -> &'a mut Found {
        match by.iter().position(|f| f.key == key) {
            Some(i) => &mut by[i],
            None => {
                by.push(Found::new(key));
                by.last_mut().unwrap()
            }
        }
    }
    for u in crate::badges::read_unlocks(&dir.join("badges.txt")) {
        if u.account.is_empty() {
            continue;
        }
        let f = at(&mut by, &u.account);
        if u.id != "-" && !u.id.starts_with('~') && crate::badges::by_id(&u.id).is_some() {
            f.badges += 1;
        }
        f.last = f.last.max(u.at);
    }
    for e in wbp_core::lootlog::read(&dir.join("loot-log.txt")) {
        if e.account.is_empty() {
            continue;
        }
        let f = at(&mut by, &e.account);
        f.bags += 1;
        f.last = f.last.max(e.at);
    }
    for c in wbp_core::characters::read_chars(&dir.join("character-items.txt")) {
        let f = at(&mut by, &c.account);
        f.last = f.last.max(c.at);
        if f.name.is_empty() && !c.name.is_empty() {
            f.name = c.name.clone();
        }
    }
    let names = names(dir);
    for f in &mut by {
        if let Some((_, n)) = names
            .iter()
            .find(|(k, _)| *k == f.key)
            .filter(|(_, n)| !n.is_empty())
        {
            f.name = n.clone();
        }
    }
    by.sort_by_key(|f| std::cmp::Reverse(f.last));
    by
}

/// Each account's in-game name from names.txt, in the order first seen (Java `History.allNames`).
pub fn names(dir: &Path) -> Vec<(String, String)> {
    wbp_core::history::read_names(&dir.join("names.txt"))
        .into_iter()
        .map(|(a, n, _)| (a, wbp_core::dps::clean_name(&n)))
        .collect()
}

/// The accounts on Settings > Accounts: key, name ("" if none yet) and how many characters are saved.
pub fn seen(dir: &Path) -> Vec<(String, String, usize)> {
    let mut out: Vec<(String, String, usize)> =
        names(dir).into_iter().map(|(k, n)| (k, n, 0)).collect();
    for c in wbp_core::characters::read_chars(&dir.join("character-items.txt")) {
        if c.account.is_empty() {
            continue;
        }
        match out.iter_mut().find(|(k, _, _)| *k == c.account) {
            Some(x) => x.2 += 1,
            None => out.push((c.account.clone(), String::new(), 1)),
        }
    }
    out
}

/// Takes an account's name and saved characters off the pup; its old bags and runs stay. How many characters went.
pub fn forget(dir: &Path, key: &str) -> usize {
    wbp_core::history::forget_name(&dir.join("names.txt"), key);
    wbp_core::characters::forget_account(&dir.join("character-items.txt"), key)
}

/// The pair "Find missing badges and data" suggests (Java `mergeAccounts`): into the account you're playing (if
/// it's listed; otherwise, not in game, the one with the fewest badges), from the one with the most badges that
/// isn't it. Indexes into `all`.
pub fn suggest(all: &[Found], playing: Option<&str>) -> (usize, usize) {
    let mut into = playing
        .and_then(|p| all.iter().position(|f| f.key == p))
        .unwrap_or(0);
    if playing.is_none() {
        for (i, f) in all.iter().enumerate() {
            if f.badges < all[into].badges {
                into = i;
            }
        }
    }
    let mut from: Option<usize> = None;
    for (i, f) in all.iter().enumerate() {
        if i != into && from.is_none_or(|j| f.badges > all[j].badges) {
            from = Some(i);
        }
    }
    (from.unwrap_or(0), into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_as_the_java_fixes_them() {
        assert_eq!(
            fix("old|s-first-bag|1700000000|1", "old", "new"),
            "new|s-first-bag|1700000000|1"
        );
        assert_eq!(
            fix("1700000000|WHITE|old|Realm|1,2", "old", "new"),
            "1700000000|WHITE|new|Realm|1,2"
        );
        assert_eq!(fix("old/12#pin|x", "old", "new"), "new/12#pin|x");
        assert_eq!(fix("older|x", "old", "new"), "older|x");
        assert_eq!(
            fix(
                r#"{"account" : "old","charId":3,"by":{"account":"other"}}"#,
                "old",
                "new"
            ),
            r#"{"account":"new","charId":3,"by":{"account":"other"}}"#
        );
        assert_eq!(hash_hex("hello"), "5e918d2");
    }

    #[test]
    fn moves_every_log_and_the_settings() {
        let dir = std::env::temp_dir().join(format!("wbp-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("badges.txt"),
            "old|s-first-bag|1700000000\r\nnew|s-first-bag|1700000100\r\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("deaths.txt"),
            "{\"account\":\"old\",\"charId\":1}\n",
        )
        .unwrap();
        std::fs::write(dir.join("new-items.txt"), "old\n").unwrap();
        std::fs::write(dir.join("names.txt"), "old|Sophie\nnew|Sophie2\n").unwrap();
        let mut s = Settings {
            path: dir.join("s.properties"),
            map: Default::default(),
        };
        s.set("accounts.legacyOwner", "old");
        let n = move_data(&dir, "old", "new", &mut s).unwrap();
        assert_eq!(n, 3);
        assert_eq!(
            std::fs::read_to_string(dir.join("badges.txt")).unwrap(),
            "new|s-first-bag|1700000000\r\nnew|s-first-bag|1700000100\r\n"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("new-items.txt")).unwrap(),
            "old\n"
        );
        assert_eq!(s.get("accounts.legacyOwner"), Some("new"));
        assert!(dir.join("backups").is_dir() || std::fs::read_dir(&dir).unwrap().count() > 4);
        // forgetting: its name and characters go
        std::fs::write(
            dir.join("character-items.txt"),
            "new|7|782|Sophie|0|1765000000|1,2,3,4||20|1234|1,1,1,1,1,1,1,1|-1\n",
        )
        .unwrap();
        assert_eq!(
            seen(&dir).iter().find(|s| s.0 == "new").map(|s| s.2),
            Some(1)
        );
        assert_eq!(forget(&dir, "new"), 1);
        assert!(seen(&dir).iter().all(|s| s.0 != "new"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn suggests_old_into_new() {
        let f = |k: &str, b: usize| Found {
            badges: b,
            ..Found::new(k)
        };
        let all = vec![f("a", 3), f("b", 40), f("c", 0)];
        assert_eq!(suggest(&all, Some("a")), (1, 0));
        assert_eq!(suggest(&all, None), (1, 2));
        assert_eq!(f("x", 1).label(), "an account  (1 badge, 0 bags)");
    }
}

#[cfg(test)]
mod java {
    /// The same lines through the Java's `AccountMerge.fix` (tests/data/account-fix-java.txt).
    #[test]
    fn fixes_as_the_java_does() {
        let lines = [
            "old|s-first-bag|1700000000|1",
            "1700000000|WHITE|old|Realm|1,2",
            "old/12#pin|x",
            "older|x",
            r#"{"account" : "old","charId":3,"by":{"account":"other"}}"#,
            r#"  {"account":"old"} {"account":"old"}"#,
            "x|old|",
            "old",
            "|old/|old/a/b",
        ];
        let mut got: Vec<String> = lines.iter().map(|l| super::fix(l, "old", "new")).collect();
        got.push(super::hash_hex("5553575208353792"));
        let java = include_str!("../tests/data/account-fix-java.txt");
        assert_eq!(got, java.lines().collect::<Vec<_>>());
    }
}
