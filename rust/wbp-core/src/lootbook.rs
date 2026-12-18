//! The collection book's places: where each UT and ST item drops (the Java's `LootBook`, from the same
//! `collection-items.txt`, "place|tier|item" per line). Used to guess where a bag is when the pup didn't see you
//! arrive (Java 2.34.34).

use std::collections::HashMap;
use std::sync::OnceLock;

const BOOK: &str = include_str!("../../../src/main/resources/whitebag/collection-items.txt");

/// Lower case, no "the", apostrophes or punctuation, single spaces (the Java's `LootBook.norm`).
pub fn norm(s: &str) -> String {
    let lower = s.to_lowercase().replace(['\u{2019}', '\''], "");
    let mut t = String::with_capacity(lower.len());
    let mut gap = false;
    for c in lower.chars() {
        if c.is_alphanumeric() {
            if gap && !t.is_empty() {
                t.push(' ');
            }
            gap = false;
            t.push(c);
        } else {
            gap = true;
        }
    }
    match t.strip_prefix("the ") {
        Some(rest) => rest.to_string(),
        None => t,
    }
}

/// Every item's places, by its normalised name, in the book's order.
fn book() -> &'static HashMap<String, Vec<&'static str>> {
    static BOOK_PLACES: OnceLock<HashMap<String, Vec<&'static str>>> = OnceLock::new();
    BOOK_PLACES.get_or_init(|| {
        let mut items: HashMap<String, Vec<&'static str>> = HashMap::new();
        for line in BOOK.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.splitn(3, '|').collect();
            if f.len() < 3 {
                continue;
            }
            items.entry(norm(f[2])).or_default().push(f[0].trim());
        }
        items
    })
}

/// Where an item drops, from the book; empty for items it doesn't have (potions, tiered gear).
pub fn places(name: &str) -> &'static [&'static str] {
    book().get(&norm(name)).map_or(&[], Vec::as_slice)
}

/// The one place every item with a home can drop in, or "". Items with no home say nothing; items from different
/// places that share none give "" (the Java's `BagTracker.guessMap`).
pub fn guess_map<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let mut common: Option<Vec<&'static str>> = None;
    for name in names {
        let here = places(name);
        if here.is_empty() {
            continue;
        }
        let mut set: Vec<&'static str> = Vec::new();
        for p in here {
            if !set.contains(p) {
                set.push(p);
            }
        }
        common = Some(match common {
            None => set,
            Some(c) => c.into_iter().filter(|p| set.contains(p)).collect(),
        });
    }
    match common {
        Some(c) if c.len() == 1 => c[0].to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_like_the_java() {
        assert_eq!(norm("The Forgotten Ring"), "forgotten ring");
        assert_eq!(norm("Tlatoani\u{2019}s  Shroud!"), "tlatoanis shroud");
        assert_eq!(
            norm("  Helm of the Jack-o'-naut "),
            "helm of the jack o naut"
        );
    }

    #[test]
    fn guesses_one_place_only() {
        assert_eq!(places("Tlatoani's Shroud").len(), 1);
        let home = places("Tlatoani's Shroud")[0];
        assert_eq!(guess_map(["Tlatoani's Shroud"]), home);
        // potions and unknown items say nothing
        assert_eq!(
            guess_map(["Potion of Life", "Tlatoani's Shroud", "nope"]),
            home
        );
        assert_eq!(guess_map(["Potion of Life"]), "");
        assert_eq!(guess_map(std::iter::empty::<&str>()), "");
        // two items with no place in common
        assert_eq!(guess_map(["Tlatoani's Shroud", "Kiritsukeru"]), "");
    }
}
