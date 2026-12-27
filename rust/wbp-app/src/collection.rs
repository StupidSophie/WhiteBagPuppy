//! The collection book (Java `LootBook`): every UT and ST item that can drop in a bag, by where it drops (from the
//! bundled `collection-items.txt`), matched to the game's items by name; the shiny versions the game files list;
//! and which of them you have, looted (loot-log.txt) or seen owned (owned-items.txt, shared with the Java pup).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;
use wbp_core::lootbook::norm;
use wbp_core::lootlog::Entry;
use wbp_items::Items;

const BOOK: &str = include_str!("../../../src/main/resources/whitebag/collection-items.txt");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    /// "UT" or "ST"
    pub tier: String,
    /// every place it drops
    pub places: Vec<String>,
    /// the game's item id, or -1 when the game files don't have it by that name
    pub id: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub name: String,
    /// indexes into [`Book::items`]
    pub items: Vec<usize>,
}

/// The book, matched to the game files.
#[derive(Debug, Clone, Default)]
pub struct Book {
    pub items: Vec<Item>,
    /// the places in file order (alphabetical), with only the items the game has
    pub places: Vec<Place>,
    by_norm: HashMap<String, usize>,
    /// the shiny versions, by name; and which entry each shiny id is (the game lists some more than once)
    pub shinies: Vec<Item>,
    shiny_by_id: HashMap<i32, usize>,
    /// shinies listed more than once: entry, how many copies
    pub shiny_copies: Vec<(usize, usize)>,
}

fn labels(s: &str) -> Vec<String> {
    s.to_uppercase()
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Its name with "Shiny" taken out: "Coral Bow Shiny", "Shiny Coral Bow" and "Coral Bow (Shiny)" are all the shiny
/// Coral Bow.
fn shiny_base(name: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"(?i)\(\s*shiny\s*\)|\bshiny\b").unwrap());
    r.replace_all(name, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn internal(base: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)\b(proc[a-z0-9]*|proj(ectile)?|effect|test)\b|proc\d|procs?[a-d]$|test$")
            .unwrap()
    })
    .is_match(base)
}

impl Book {
    /// The book as bundled, matched to these game files.
    pub fn of(game: &Items) -> Book {
        let mut items: Vec<Item> = Vec::new();
        let mut by_norm: HashMap<String, usize> = HashMap::new();
        let mut places: Vec<Place> = Vec::new();
        for line in BOOK.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.splitn(3, '|').collect();
            if f.len() < 3 {
                continue;
            }
            let key = norm(f[2]);
            let i = *by_norm.entry(key).or_insert_with(|| {
                items.push(Item {
                    name: f[2].trim().to_string(),
                    tier: f[1].trim().to_string(),
                    places: Vec::new(),
                    id: -1,
                });
                items.len() - 1
            });
            let place = f[0].trim();
            items[i].places.push(place.to_string());
            match places.iter_mut().find(|p| p.name == place) {
                Some(p) => p.items.push(i),
                None => places.push(Place {
                    name: place.to_string(),
                    items: vec![i],
                }),
            }
        }
        // each item's game id, by its shown name or the game's own name (never a shiny version's)
        let ids = game.item_ids();
        let inner = |id: i32| {
            game.object(id)
                .map(|o| o.id_name.clone())
                .unwrap_or_default()
        };
        let mut by_name: HashMap<String, i32> = HashMap::new();
        for &id in &ids {
            if game.is_shiny(id) {
                continue;
            }
            let n = game.info(id).name;
            if !n.is_empty() {
                let k = norm(&n);
                match by_name.get(&k).copied() {
                    None => {
                        by_name.insert(k, id);
                    }
                    // two items showing the same name: keep the one whose own game name is that name too
                    Some(had) if k != norm(&inner(had)) && k == norm(&inner(id)) => {
                        by_name.insert(k, id);
                    }
                    _ => {}
                }
            }
            let i = inner(id);
            if !i.is_empty() {
                by_name.entry(norm(&i)).or_insert(id);
            }
        }
        if !by_name.is_empty() {
            for it in items.iter_mut() {
                if let Some(id) = by_name.get(&norm(&it.name)) {
                    it.id = *id;
                }
            }
            for p in places.iter_mut() {
                p.items.retain(|i| items[*i].id >= 0);
            }
            places.retain(|p| !p.items.is_empty());
        }
        // the shiny versions: labelled SHINY, UT or ST equipment, not the internal effects that carry the label too
        let mut shinies: Vec<Item> = Vec::new();
        let mut shiny_by_id: HashMap<i32, usize> = HashMap::new();
        let mut shiny_by_name: HashMap<String, usize> = HashMap::new();
        let mut copies: Vec<(usize, usize)> = Vec::new();
        for &id in &ids {
            let Some(o) = game.object(id) else { continue };
            let l = labels(&o.labels);
            let has = |x: &str| l.iter().any(|y| y == x);
            if !has("SHINY") || has("CONSUMABLE") || has("SIGIL") {
                continue;
            }
            let (ut, st) = (has("UT") || has("TAB_UT"), has("ST") || has("TAB_ST"));
            if !ut && !st {
                continue;
            }
            let base = shiny_base(&game.info(id).name);
            if base.is_empty() || internal(&base) {
                continue;
            }
            if let Some(&same) = shiny_by_name.get(&norm(&base)) {
                shiny_by_id.insert(id, same);
                match copies.iter_mut().find(|(i, _)| *i == same) {
                    Some(c) => c.1 += 1,
                    None => copies.push((same, 2)),
                }
                continue;
            }
            let normal = by_norm.get(&norm(&base)).map(|i| items[*i].places.clone());
            shinies.push(Item {
                name: format!("{base} (Shiny)"),
                tier: if st && !ut { "ST" } else { "UT" }.into(),
                places: normal.unwrap_or_else(|| vec!["Other".into()]),
                id,
            });
            shiny_by_name.insert(norm(&base), shinies.len() - 1);
            shiny_by_id.insert(id, shinies.len() - 1);
        }
        // by name (keeping the ids pointing at the right entries)
        let mut order: Vec<usize> = (0..shinies.len()).collect();
        order.sort_by(|a, b| {
            shinies[*a]
                .name
                .to_lowercase()
                .cmp(&shinies[*b].name.to_lowercase())
        });
        let mut moved = vec![0usize; shinies.len()];
        for (new, old) in order.iter().enumerate() {
            moved[*old] = new;
        }
        let shinies: Vec<Item> = order.iter().map(|i| shinies[*i].clone()).collect();
        for v in shiny_by_id.values_mut() {
            *v = moved[*v];
        }
        for c in copies.iter_mut() {
            c.0 = moved[c.0];
        }
        Book {
            items,
            places,
            by_norm,
            shinies,
            shiny_by_id,
            shiny_copies: copies,
        }
    }

    /// How many items the book has that the game has too.
    pub fn count(&self) -> usize {
        self.items.iter().filter(|i| i.id >= 0).count()
    }

    pub fn by_name(&self, name: &str) -> Option<&Item> {
        self.by_norm.get(&norm(name)).map(|i| &self.items[*i])
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.by_norm.get(&norm(name)).copied()
    }

    pub fn shiny_of(&self, id: i32) -> Option<usize> {
        self.shiny_by_id.get(&id).copied()
    }

    /// The shinies as places: the places their normal items drop, plus "Other", by name.
    pub fn shiny_places(&self) -> Vec<Place> {
        let mut out: BTreeMap<String, Place> = BTreeMap::new();
        for (i, it) in self.shinies.iter().enumerate() {
            for p in &it.places {
                out.entry(p.to_lowercase())
                    .or_insert_with(|| Place {
                        name: p.clone(),
                        items: Vec::new(),
                    })
                    .items
                    .push(i);
            }
        }
        out.into_values().collect()
    }

    /// "Coral Bow (Shiny) ×2 (Ocean Trench)" for each shiny listed more than once, by dungeon then name.
    pub fn shiny_merges(&self) -> Vec<String> {
        let mut l: Vec<(usize, usize)> = self.shiny_copies.clone();
        l.sort_by(|a, b| {
            let (x, y) = (&self.shinies[a.0], &self.shinies[b.0]);
            x.places
                .join(",")
                .to_lowercase()
                .cmp(&y.places.join(",").to_lowercase())
                .then_with(|| x.name.to_lowercase().cmp(&y.name.to_lowercase()))
        });
        l.iter()
            .map(|(i, n)| {
                let it = &self.shinies[*i];
                format!("{} ×{n} ({})", it.name, it.places.join(", "))
            })
            .collect()
    }
}

/// UT first, then by name (Java `LootBook.sorted`).
pub fn sorted(mut list: Vec<&Item>) -> Vec<&Item> {
    list.sort_by(|a, b| {
        if a.tier == b.tier {
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        } else if a.tier == "UT" {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    });
    list
}

/// An item seen owned: in a vault, a gift chest, or on a character (owned-items.txt, `account|where|item|first`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sighting {
    pub account: String,
    pub place: String,
    pub item: i32,
    pub first: i64,
}

pub fn read_owned(path: &Path) -> Vec<Sighting> {
    let mut seen: Vec<Sighting> = Vec::new();
    let mut keys = std::collections::HashSet::new();
    for l in std::fs::read_to_string(path).unwrap_or_default().lines() {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 4 {
            continue;
        }
        let (Ok(item), Ok(first)) = (f[2].parse::<i32>(), f[3].parse::<i64>()) else {
            continue;
        };
        if keys.insert(format!("{}|{}|{item}", f[0], f[1])) {
            seen.push(Sighting {
                account: f[0].into(),
                place: f[1].into(),
                item,
                first,
            });
        }
    }
    seen
}

/// Notes items as seen owned in a place; how many weren't known there before (Java `Owned.note`).
pub fn note_owned(path: &Path, account: &str, place: &str, items: &[i32], now: i64) -> usize {
    if account.is_empty() {
        return 0;
    }
    let have = read_owned(path);
    let mut fresh = Vec::new();
    for &id in items.iter().filter(|i| **i > 0) {
        if have
            .iter()
            .any(|s| s.account == account && s.place == place && s.item == id)
            || fresh
                .iter()
                .any(|l: &String| l.starts_with(&format!("{account}|{place}|{id}|")))
        {
            continue;
        }
        fresh.push(format!("{account}|{place}|{id}|{now}"));
    }
    if !fresh.is_empty() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            for l in &fresh {
                let _ = writeln!(f, "{l}");
            }
        }
    }
    fresh.len()
}

/// "in your vault", "on a character"... (Java `Owned.describe`).
pub fn describe_place(place: &str) -> &'static str {
    match place {
        "vault" => "in your vault",
        "seasonal vault" => "in your seasonal vault",
        "gift chest" => "in your gift chest",
        "seasonal spoils" => "in your seasonal spoils",
        "seasonal character" => "on a seasonal character",
        _ => "on a character",
    }
}

/// What you have of an item: how many times looted, when first, where, and where it's been seen owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub times: usize,
    pub first: i64,
    pub place: String,
    pub owned: String,
}

impl Default for Found {
    fn default() -> Self {
        Found {
            times: 0,
            first: i64::MAX,
            place: String::new(),
            owned: String::new(),
        }
    }
}

impl Found {
    /// "Found 3 times, first on 9 Oct 2026 in Lost Halls" or "In your vault (seen 9 Oct 2026)".
    pub fn describe(&self) -> String {
        let when = chrono::DateTime::from_timestamp(self.first, 0)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format("%-d %b %Y")
                    .to_string()
            })
            .unwrap_or_default();
        if self.times == 0 {
            let mut c = self.owned.chars();
            let o = c
                .next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default();
            return format!("{o} (seen {when})");
        }
        format!(
            "Found {}, first on {when}{}{}",
            if self.times == 1 {
                "once".to_string()
            } else {
                format!("{} times", self.times)
            },
            if self.place.is_empty() {
                String::new()
            } else {
                format!(" in {}", self.place)
            },
            if self.owned.is_empty() {
                String::new()
            } else {
                format!(". Also {}", self.owned)
            }
        )
    }
}

impl Book {
    /// The book's items in these bags and sightings (by index), the normal ones; shinies go to [`Book::found_shinies`].
    pub fn found(&self, game: &Items, bags: &[Entry], owned: &[Sighting]) -> HashMap<usize, Found> {
        let mut out: HashMap<usize, Found> = HashMap::new();
        let mut cache: HashMap<i32, Option<usize>> = HashMap::new();
        let mut look = |id: i32| {
            *cache
                .entry(id)
                .or_insert_with(|| self.index_of(&game.info(id).name))
        };
        for e in bags {
            for &id in &e.items {
                if game.is_shiny(id) {
                    continue;
                }
                let Some(i) = look(id) else { continue };
                let f = out.entry(i).or_default();
                f.times += 1;
                if e.at < f.first {
                    f.first = e.at;
                    f.place = e.map.clone();
                }
            }
        }
        for s in owned {
            if game.is_shiny(s.item) {
                continue;
            }
            let Some(i) = look(s.item) else { continue };
            let f = out.entry(i).or_default();
            if f.owned.is_empty() {
                f.owned = describe_place(&s.place).into();
            }
            if f.times == 0 && s.first < f.first {
                f.first = s.first;
            }
        }
        out
    }

    pub fn found_shinies(&self, bags: &[Entry], owned: &[Sighting]) -> HashMap<usize, Found> {
        let mut out: HashMap<usize, Found> = HashMap::new();
        for e in bags {
            for id in &e.items {
                let Some(i) = self.shiny_of(*id) else {
                    continue;
                };
                let f = out.entry(i).or_default();
                f.times += 1;
                if e.at < f.first {
                    f.first = e.at;
                    f.place = e.map.clone();
                }
            }
        }
        for s in owned {
            let Some(i) = self.shiny_of(s.item) else {
                continue;
            };
            let f = out.entry(i).or_default();
            if f.owned.is_empty() {
                f.owned = describe_place(&s.place).into();
            }
            if f.times == 0 && s.first < f.first {
                f.first = s.first;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The book matched to the real game files (the XML at the top of the repo), against the Java's `LootBook`.
    #[test]
    fn the_book_matches_the_java() {
        let xml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if !xml.join("equip.xml").is_file() {
            eprintln!("collection: no game XML at the top of the repo, skipped");
            return;
        }
        let game = Items::from_xml_dir(&xml).unwrap();
        let b = Book::of(&game);
        let mut out = vec![format!("count {}", b.count())];
        for p in &b.places {
            out.push(format!("place {}", p.name));
            for i in &p.items {
                let it = &b.items[*i];
                out.push(format!("  {} {} {}", it.tier, it.name, it.id));
            }
        }
        for it in &b.shinies {
            out.push(format!(
                "shiny {} {} {} {}",
                it.tier,
                it.name,
                it.id,
                it.places.join(",")
            ));
        }
        out.extend(b.shiny_merges().into_iter().map(|m| format!("merge {m}")));
        let java: Vec<&str> = include_str!("../tests/data/collection-java.txt")
            .lines()
            .collect();
        let mut wrong = 0;
        for (k, (r, j)) in out.iter().zip(&java).enumerate() {
            // two items show as Scorchium Stone: the Java keeps whichever its HashMap lists first (the hidden
            // ability object 0xe080); this keeps the lowest id, the real stone of the Magmatic Mystic Set (0x4b44)
            if *j == "  ST Scorchium Stone 57472" && r == "  ST Scorchium Stone 19268" {
                continue;
            }
            if r != j {
                wrong += 1;
                if wrong <= 8 {
                    eprintln!("line {k}\n  java: {j}\n  rust: {r}");
                }
            }
        }
        assert_eq!(out.len(), java.len(), "line counts");
        assert_eq!(wrong, 0);
    }
}

// ------------------------------------------------------------------------------------------------ the bundled lists

const ATLAS: &str = include_str!("../../../src/main/resources/whitebag/dungeon-atlas.txt");
const EVENTS: &str = include_str!("../../../src/main/resources/whitebag/event-items.txt");

/// A dungeon of the bundled atlas (Java `DungeonPage.Dungeon`): its type, difficulty, what drops its portal (and
/// whether always), and its UT and ST items.
#[derive(Debug, Clone, PartialEq)]
pub struct Dungeon {
    pub name: String,
    pub kind: String,
    pub difficulty: f64,
    pub drops: Vec<(String, bool)>,
    pub ut: Vec<String>,
    pub st: Vec<String>,
}

pub fn dungeons() -> &'static [Dungeon] {
    static ALL: OnceLock<Vec<Dungeon>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Dungeon> = Vec::new();
        for line in ATLAS.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.split('|').collect();
            match f[0] {
                "D" if f.len() >= 4 => all.push(Dungeon {
                    name: f[1].into(),
                    kind: f[2].into(),
                    difficulty: f[3].trim().parse().unwrap_or(0.0),
                    drops: Vec::new(),
                    ut: Vec::new(),
                    st: Vec::new(),
                }),
                "P" if f.len() >= 2 => {
                    if let Some(d) = all.last_mut() {
                        d.drops.push((f[1].into(), f.get(2) == Some(&"1")));
                    }
                }
                "U" if f.len() >= 2 => {
                    if let Some(d) = all.last_mut() {
                        d.ut.push(f[1].into());
                    }
                }
                "S" if f.len() >= 2 => {
                    if let Some(d) = all.last_mut() {
                        d.st.push(f[1].into());
                    }
                }
                _ => {}
            }
        }
        all
    })
}

/// The dungeon types in the order the Dungeons page groups them.
pub const DUNGEON_TYPES: [&str; 8] = [
    "Realm Dungeons",
    "Oryx's Castle",
    "Advanced Dungeons",
    "Heroic Dungeons",
    "Wormholes",
    "Advanced Wormholes",
    "Realm Event Dungeons",
    "Special Event Dungeons",
];

pub fn type_index(t: &str) -> usize {
    DUNGEON_TYPES
        .iter()
        .position(|x| *x == t)
        .unwrap_or(DUNGEON_TYPES.len())
}

/// A holiday or event and the items only it drops (Java `HolidayPage.Event`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub name: String,
    pub months: Vec<u32>,
    /// (tier, name)
    pub items: Vec<(String, String)>,
}

impl Event {
    pub fn on_now(&self, month: u32) -> bool {
        self.months.contains(&month)
    }

    /// Months until it's usually on (0 now); events with no set time come last.
    pub fn months_away(&self, month: u32) -> u32 {
        self.months
            .iter()
            .map(|m| (m + 12 - month) % 12)
            .min()
            .unwrap_or(99)
    }

    pub fn when(&self) -> String {
        if self.months.is_empty() {
            return "now and then".into();
        }
        const M: [&str; 13] = [
            "",
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let mut s = String::from("usually ");
        for (i, m) in self.months.iter().enumerate() {
            if i > 0 {
                s.push_str(if i == self.months.len() - 1 {
                    " and "
                } else {
                    ", "
                });
            }
            s.push_str(M.get(*m as usize).copied().unwrap_or("?"));
        }
        s
    }
}

pub fn events() -> &'static [Event] {
    static ALL: OnceLock<Vec<Event>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: Vec<Event> = Vec::new();
        for l in EVENTS.lines() {
            if l.starts_with('#') || l.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = l.split('|').collect();
            if f.len() < 4 {
                continue;
            }
            let i = match out.iter().position(|e| e.name == f[0]) {
                Some(i) => i,
                None => {
                    out.push(Event {
                        name: f[0].into(),
                        months: Vec::new(),
                        items: Vec::new(),
                    });
                    out.len() - 1
                }
            };
            let e = &mut out[i];
            if e.months.is_empty() && !f[1].is_empty() {
                e.months = f[1]
                    .split(',')
                    .filter_map(|m| m.trim().parse().ok())
                    .collect();
            }
            e.items.push((f[2].into(), f[3].into()));
        }
        out
    })
}

/// A reward chest opened (quest-chests.txt, `at|account|chest|items`, written by the Java pup for now).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chest {
    pub at: i64,
    pub account: String,
    pub chest: i32,
    pub items: Vec<i32>,
}

pub fn read_chests(path: &Path) -> Vec<Chest> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            if f.len() < 4 {
                return None;
            }
            Some(Chest {
                at: f[0].parse().ok()?,
                account: f[1].into(),
                chest: f[2].parse().ok()?,
                items: f[3]
                    .split(',')
                    .filter_map(|p| p.trim().parse().ok())
                    .collect(),
            })
        })
        .collect()
}

/// The RealmEye wiki page of an item or dungeon (Java `RealmEye.url`).
pub fn realmeye(name: &str) -> String {
    let n = name
        .replace(" (Shiny)", "")
        .replace('\u{2019}', "'")
        .trim()
        .to_lowercase();
    let mut slug = String::new();
    for c in n.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    format!("https://www.realmeye.com/wiki/{}", slug.trim_matches('-'))
}

/// True if a dungeon you ran (its game name) is this place of the book (Java `LootBook.samePlace`).
pub fn same_place(map: &str, place: &str) -> bool {
    let (a, b) = (norm(map), norm(place));
    if a == b {
        return true;
    }
    if !a.is_empty() && badge_key(map) == badge_key(place) {
        return true;
    }
    (a == "realm of the mad god" || a == "realm") && b == "realm"
}

/// "The Shatters" -> "shatters" (Java `EasyBadges.key`), with the game's names where they differ from the list's.
pub fn badge_key(name: &str) -> String {
    let mut k = name.to_lowercase().replace('\u{2019}', "'");
    if let Some(rest) = k.strip_prefix("the ") {
        k = rest.to_string();
    }
    let k: String = k
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect();
    match k.as_str() {
        "oryxmaniasanctuary" => "oryxmania".into(),
        "mgm2dungeon" => "madgodmayhem".into(),
        _ => k,
    }
}

#[cfg(test)]
mod list_tests {
    use super::*;

    #[test]
    fn the_lists_read() {
        let d = dungeons();
        assert!(d.len() > 50, "{} dungeons", d.len());
        assert!(d
            .iter()
            .any(|d| d.name == "The Shatters" && !d.ut.is_empty()));
        let e = events();
        assert!(!e.is_empty() && e.iter().all(|e| !e.items.is_empty()));
        assert_eq!(
            realmeye("Pirate King's Cutlass (Shiny)"),
            "https://www.realmeye.com/wiki/pirate-king-s-cutlass"
        );
        assert!(same_place("Realm of the Mad God", "Realm"));
        assert!(same_place("mgm2 Dungeon", "Mad God Mayhem"));
        assert_eq!(
            Event {
                name: "x".into(),
                months: vec![10, 11],
                items: vec![]
            }
            .when(),
            "usually October and November"
        );
    }
}
