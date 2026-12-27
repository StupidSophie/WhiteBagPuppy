//! Every loot bag seen (Java `LootStats`): loot-log.txt next to the settings, one bag a line, for Loot > Total
//! loot (Java 2.34.64/80). `at|TYPE|map|items|account|rarities|class|enemy|charId|seasonal|enchants`.

use std::path::Path;

use crate::bags::BagKind;

/// A bag colour as the Java's `BagType` name ("BOOSTED_WHITE").
pub fn type_name(k: BagKind) -> String {
    let mut s = String::new();
    for (i, c) in format!("{k:?}").chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            s.push('_');
        }
        s.push(c.to_ascii_uppercase());
    }
    s
}

pub fn type_of(name: &str) -> Option<BagKind> {
    BagKind::ALL.into_iter().find(|k| type_name(*k) == name)
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Entry {
    /// Unix seconds
    pub at: i64,
    pub kind: Option<BagKind>,
    /// "" for bags logged before accounts were tracked
    pub account: String,
    pub map: String,
    pub items: Vec<i32>,
    /// each item's rarity (enchantment slots, 0-4), same order as items; may be shorter for old lines
    pub rarity: Vec<i32>,
    /// each item's enchantment slots (an enchantment's number, or -1 empty); empty for older bags
    pub enchants: Vec<Vec<i32>>,
    pub char_class: i32,
    pub char_id: i32,
    pub enemy: String,
    /// 1 seasonal, 0 not, -1 not recorded
    pub seasonal: i32,
}

fn join(v: &[i32], sep: &str) -> String {
    v.iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(sep)
}

impl Entry {
    pub fn line(&self) -> String {
        let mut l = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.at,
            self.kind.map(type_name).unwrap_or_default(),
            self.map.replace('|', "/"),
            join(&self.items, ","),
            self.account.replace('|', "/"),
            join(&self.rarity, ","),
            self.char_class,
            self.enemy.replace('|', "/").replace('\n', " "),
            self.char_id,
            self.seasonal
        );
        if self.enchants.iter().any(|e| !e.is_empty()) {
            l += "|";
            l += &self
                .enchants
                .iter()
                .map(|e| join(e, "."))
                .collect::<Vec<_>>()
                .join(";");
        }
        l
    }

    pub fn parse(l: &str) -> Option<Entry> {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 4 {
            return None;
        }
        let nums = |s: &str, sep: char| -> Option<Vec<i32>> {
            s.split(sep)
                .filter(|p| !p.trim().is_empty())
                .map(|p| p.trim().parse().ok())
                .collect()
        };
        let int = |k: usize, d: i32| -> Option<i32> {
            match f.get(k).map(|s| s.trim()) {
                Some(s) if !s.is_empty() => s.parse().ok(),
                _ => Some(d),
            }
        };
        Some(Entry {
            at: f[0].parse().ok()?,
            kind: Some(type_of(f[1])?),
            map: f[2].to_string(),
            items: nums(f[3], ',')?,
            account: f.get(4).map_or("", |s| s).to_string(),
            rarity: f.get(5).map_or(Some(vec![]), |s| nums(s, ','))?,
            char_class: int(6, -1)?,
            enemy: f.get(7).map_or("", |s| s).to_string(),
            char_id: int(8, -1)?,
            seasonal: int(9, -1)?,
            enchants: match f.get(10).filter(|s| !s.trim().is_empty()) {
                Some(s) => s
                    .split(';')
                    .map(|i| nums(i, '.'))
                    .collect::<Option<Vec<_>>>()?,
                None => vec![],
            },
        })
    }

    /// The rarity (slot count) of item k; 0 if not saved.
    pub fn rarity_of(&self, k: usize) -> usize {
        self.rarity
            .get(k)
            .copied()
            .filter(|r| (0..=4).contains(r))
            .unwrap_or(0) as usize
    }
}

pub fn read(file: &Path) -> Vec<Entry> {
    std::fs::read_to_string(file)
        .map(|t| t.lines().filter_map(Entry::parse).collect())
        .unwrap_or_default()
}

pub fn add(file: &Path, e: &Entry) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
    {
        let _ = writeln!(f, "{}", e.line());
    }
}

pub const WHEN: [&str; 4] = ["All time", "Today", "This week", "This month"];
pub const BAGS: [&str; 6] = ["Any bag", "White", "Red", "Orange", "Gold", "Other"];
pub const SORT: [&str; 3] = ["Most first", "Shinies first", "A to Z"];
pub const RARITY: [&str; 6] = [
    "Any rarity",
    "Divine",
    "Legendary",
    "Rare",
    "Uncommon",
    "No slots",
];

/// True if a bag of this colour is in this bag filter.
pub fn bag_in(filter: usize, k: Option<BagKind>) -> bool {
    let Some(k) = k else { return filter == 0 };
    let c = k.colour();
    match filter {
        0 => true,
        1 => c == BagKind::White,
        2 => c == BagKind::Red,
        3 => c == BagKind::Orange,
        4 => c == BagKind::Gold,
        _ => !matches!(
            c,
            BagKind::White | BagKind::Red | BagKind::Orange | BagKind::Gold
        ),
    }
}

/// The slot count a rarity filter wants (Divine 4 .. Uncommon 1, No slots 0); none for any.
pub fn slots_for(filter: usize) -> Option<usize> {
    match filter {
        1..=4 => Some(5 - filter),
        5 => Some(0),
        _ => None,
    }
}

/// One item, all its drops together.
#[derive(Debug, Clone, PartialEq)]
pub struct Total {
    pub name: String,
    pub id: i32,
    pub shiny: bool,
    pub count: usize,
    pub first: i64,
    pub last: i64,
    /// how many of each rarity (slots 0-4)
    pub by_rarity: [usize; 5],
}

/// Adds up the bags: one total per item (by name, since the game can have two ids for one item), sorted.
#[allow(clippy::too_many_arguments)]
pub fn totals(
    bags: &[Entry],
    since: i64,
    bag_filter: usize,
    rarity_filter: usize,
    sort: usize,
    find: &str,
    name: impl Fn(i32) -> String,
    shiny: impl Fn(i32) -> bool,
) -> Vec<Total> {
    let want = slots_for(rarity_filter);
    let q = find.trim().to_lowercase();
    let mut by: Vec<(String, Total)> = Vec::new();
    let mut at: std::collections::HashMap<String, usize> = Default::default();
    for e in bags {
        if e.at < since || !bag_in(bag_filter, e.kind) {
            continue;
        }
        for (k, &id) in e.items.iter().enumerate() {
            if id <= 0 || want.is_some_and(|w| e.rarity_of(k) != w) {
                continue;
            }
            let n = name(id);
            let n = if n.is_empty() {
                format!("Item {id}")
            } else {
                n
            };
            if !q.is_empty() && !n.to_lowercase().contains(&q) {
                continue;
            }
            let sh = shiny(id);
            let key = format!("{}{}", n.to_lowercase(), if sh { "*" } else { "" });
            let i = *at.entry(key.clone()).or_insert_with(|| {
                by.push((
                    key,
                    Total {
                        name: n.clone(),
                        id,
                        shiny: sh,
                        count: 0,
                        first: i64::MAX,
                        last: 0,
                        by_rarity: [0; 5],
                    },
                ));
                by.len() - 1
            });
            let t = &mut by[i].1;
            t.count += 1;
            t.by_rarity[e.rarity_of(k)] += 1;
            t.first = t.first.min(e.at);
            t.last = t.last.max(e.at);
        }
    }
    let mut out: Vec<Total> = by.into_iter().map(|(_, t)| t).collect();
    let most = |a: &Total, b: &Total| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    };
    match sort {
        2 => out.sort_by_key(|t| t.name.to_lowercase()),
        1 => out.sort_by(|a, b| b.shiny.cmp(&a.shiny).then_with(|| most(a, b))),
        _ => out.sort_by(most),
    }
    out
}

/// ×3, ×58, ×1.2k
pub fn count(n: usize) -> String {
    if n >= 10_000 {
        format!("×{}k", n / 1000)
    } else if n >= 1000 {
        format!("×{:.1}k", n as f64 / 1000.0)
    } else {
        format!("×{n}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_totals() {
        let e = Entry {
            at: 100,
            kind: Some(BagKind::BoostedWhite),
            account: "acc".into(),
            map: "O3".into(),
            items: vec![5, 6],
            rarity: vec![4, 0],
            enchants: vec![vec![12, -1], vec![]],
            char_class: 0x30e,
            char_id: 7,
            enemy: String::new(),
            seasonal: 0,
        };
        let l = e.line();
        assert_eq!(l, "100|BOOSTED_WHITE|O3|5,6|acc|4,0|782||7|0|12.-1;");
        assert_eq!(Entry::parse(&l), Some(e.clone()));
        let old = Entry::parse("50|RED|Shatters|9").unwrap();
        assert_eq!((old.char_id, old.seasonal, old.rarity.len()), (-1, -1, 0));
        let bags = vec![e.clone(), e.clone(), old];
        let name = |id: i32| match id {
            5 => "Crown".to_string(),
            6 => "Ring".to_string(),
            _ => String::new(),
        };
        let t = totals(&bags, 0, 0, 0, 0, "", name, |id| id == 6);
        assert_eq!(
            t.iter()
                .map(|t| (t.name.as_str(), t.count))
                .collect::<Vec<_>>(),
            [("Crown", 2), ("Ring", 2), ("Item 9", 1)]
        );
        let t = totals(&bags, 0, 0, 0, 1, "", name, |id| id == 6);
        assert_eq!(t[0].name, "Ring", "shinies first");
        let t = totals(&bags, 0, 0, 1, 0, "", name, |_| false);
        assert_eq!(t.len(), 1, "only Divine");
        assert_eq!(t[0].by_rarity[4], 2);
        assert_eq!(
            totals(&bags, 0, 2, 0, 0, "", name, |_| false).len(),
            1,
            "red bags"
        );
        assert_eq!(count(1234), "×1.2k");
        assert_eq!(count(12345), "×12k");
    }
}
