//! New items after a game update (Java `NewItems`): the items in the game files now that weren't there last time,
//! for the diary, and added to new-items.txt. The Java pup compares with the files it extracted before; this pup reads
//! the game's files fresh each start, so it keeps the ids it saw last in rust-item-ids.txt.

use std::collections::HashSet;
use std::path::Path;

use wbp_items::Items;

pub const IDS_FILE: &str = "rust-item-ids.txt";

/// The item ids seen last time (none the first time).
pub fn read_ids(path: &Path) -> HashSet<i32> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|s| s.trim().parse().ok())
        .collect()
}

pub fn write_ids(path: &Path, ids: &[i32]) {
    let text: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
    let _ = std::fs::write(path, text.join(",") + "\n");
}

fn internal(name: &str) -> bool {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        regex::Regex::new(
            r"(?i)\b(proc[a-z0-9]*|proj(ectile)?|effect|test|dummy|placeholder)\b|proc\d|test$",
        )
        .unwrap()
    })
    .is_match(name)
}

/// The items that weren't in `before`: "Coral Bow (UT)", "Doom Bow ✨"... Empty when there was nothing before to
/// compare with.
pub fn since(before: &HashSet<i32>, items: &Items) -> Vec<String> {
    if before.is_empty() {
        return vec![];
    }
    let mut fresh: Vec<i32> = items
        .item_ids()
        .into_iter()
        .filter(|id| !before.contains(id))
        .collect();
    fresh.sort();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for id in fresh {
        let i = items.info(id);
        if i.name.starts_with("Item #") || internal(&i.name) || !seen.insert(i.name.clone()) {
            continue;
        }
        out.push(format!(
            "{}{}{}",
            i.name,
            if i.badge.is_empty() {
                String::new()
            } else {
                format!(" ({})", i.badge)
            },
            if items.is_shiny(id) { " ✨" } else { "" }
        ));
    }
    out
}

/// "*ears up* the game update added 12 new items: A, B, C and 4 more...", or none if there are none. With `file`,
/// the full list is added to it too.
pub fn report(items: &[String], file: Option<&Path>) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    if let Some(f) = file {
        let mut text = format!(
            "== Game update read {}: {} new items ==\n",
            chrono::Local::now().format("%-d %b %Y, %-I:%M %p"),
            items.len()
        );
        for i in items {
            text += i;
            text.push('\n');
        }
        text.push('\n');
        use std::io::Write;
        if let Ok(mut out) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(f)
        {
            let _ = out.write_all(text.as_bytes());
        }
    }
    let show = items.len().min(25);
    let mut s = format!(
        "*ears up* the game update added {} new item{}: {}",
        items.len(),
        if items.len() == 1 { "" } else { "s" },
        items[..show].join(", ")
    );
    if items.len() > show {
        s += &format!(
            " and {} more (the full list is in new-items.txt)",
            items.len() - show
        );
    }
    Some(s + ".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_java_words_it() {
        assert!(internal("Proc Effect") && internal("Bow test") && internal("proc2 thing"));
        assert!(!internal("Doom Bow") && !internal("Protest Sign"));
        let one = report(&["Coral Bow (UT)".to_string()], None).unwrap();
        assert_eq!(
            one,
            "*ears up* the game update added 1 new item: Coral Bow (UT)."
        );
        let many: Vec<String> = (0..30).map(|i| format!("Thing {i}")).collect();
        assert!(report(&many, None)
            .unwrap()
            .ends_with(" and 5 more (the full list is in new-items.txt)."));
        assert!(report(&[], None).is_none());
        let dir = std::env::temp_dir().join(format!("wbp-newitems-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(IDS_FILE);
        write_ids(&f, &[3, 1, 2]);
        assert_eq!(read_ids(&f), [1, 2, 3].into_iter().collect());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
