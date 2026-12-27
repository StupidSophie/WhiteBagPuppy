//! Enchant alerts (Java 2.34.63/64, `EnchantAlerts`): enchants you care about ("Loot Bonus, tier III or better", "any
//! unique enchant"), each with its own sound and for which kind of item; a bag with an item carrying one plays it,
//! is tagged in the bag list, and (if you like) says so in its Discord post.
//!
//! Saved as `enchant.alerts`: rules split by ";", each "family|min tier|sound|kind". The family is an enchant's name
//! without its tier ("Loot Bonus") or [`ANY_UNIQUE`]; min tier 0 is any tier; kind is which items (0 any, then
//! [`KINDS`]; rules saved before 2.34.64 have no kind, so any item).

use std::collections::{BTreeMap, HashMap};

/// The rule that matches every enchant without a tier (the unique and awakened ones).
pub const ANY_UNIQUE: &str = "Any unique enchant";
pub const SOUNDS: [&str; 5] = ["Sparkle", "Chime", "Ding", "Bark", "Fanfare"];
pub const TIERS: [&str; 6] = [
    "Any tier",
    "I or better",
    "II or better",
    "III or better",
    "IV or better",
    "V or better",
];
pub const KINDS: [&str; 5] = ["Any item", "Weapons", "Abilities", "Armor", "Rings"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub family: String,
    pub min_tier: i32,
    pub sound: String,
    /// 0 any item, 1 weapons, 2 abilities, 3 armor, 4 rings
    pub kind: i32,
}

impl Rule {
    pub fn new(family: &str, min_tier: i32, sound: &str, kind: i32) -> Rule {
        Rule {
            family: family.to_string(),
            min_tier: min_tier.max(0),
            sound: sound.to_string(),
            kind: if (0..KINDS.len() as i32).contains(&kind) {
                kind
            } else {
                0
            },
        }
    }
}

/// What matched in a bag: the enchant's name, the item it's on, and the rule (for its sound).
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub enchant: String,
    pub item: String,
    pub rule: Rule,
}

impl Match {
    /// "Loot Bonus III on Doom Bow"
    pub fn line(&self) -> String {
        format!("{} on {}", self.enchant, self.item)
    }
}

pub fn roman(r: &str) -> i32 {
    let (mut total, mut prev) = (0, 0);
    for c in r.chars().rev() {
        let v = match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            _ => return 0,
        };
        total += if v < prev { -v } else { v };
        prev = prev.max(v);
    }
    total
}

/// "Loot Bonus III" -> ("Loot Bonus", "III"), when it ends in a roman numeral after a space.
fn split(name: &str) -> Option<(&str, &str)> {
    let t = name.trim();
    let k = t.rfind(char::is_whitespace)?;
    let (head, num) = (t[..k].trim_end(), &t[k + 1..]);
    (!head.is_empty() && !num.is_empty() && num.chars().all(|c| matches!(c, 'I' | 'V' | 'X')))
        .then_some((head, num))
}

/// An enchant's tier from the roman numeral at the end of its name (0 if none: a unique enchant).
pub fn tier_of(name: &str) -> i32 {
    split(name).map_or(0, |(_, n)| roman(n))
}

/// An enchant's name without its tier: "Loot Bonus III" is "Loot Bonus".
pub fn family_of(name: &str) -> String {
    match split(name) {
        Some((head, n)) if roman(n) > 0 => head.trim().to_string(),
        _ => name.trim().to_string(),
    }
}

/// The enchant families that come in tiers, A to Z (case ignored), for the picker.
pub fn families<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for n in names {
        if tier_of(n) > 0 {
            let f = family_of(n);
            out.entry(f.to_lowercase()).or_insert(f);
        }
    }
    out.into_values().collect()
}

pub fn parse(saved: &str) -> Vec<Rule> {
    let mut out = Vec::new();
    for part in saved.split(';') {
        let f: Vec<&str> = part.split('|').collect();
        if f.len() < 3 || f[0].trim().is_empty() {
            continue;
        }
        let tier = f[1].trim().parse().unwrap_or(0);
        let kind = f.get(3).and_then(|k| k.trim().parse().ok()).unwrap_or(0);
        out.push(Rule::new(f[0].trim(), tier, f[2].trim(), kind));
    }
    out
}

pub fn format(rules: &[Rule]) -> String {
    rules
        .iter()
        .map(|r| {
            format!(
                "{}|{}|{}|{}",
                r.family.replace([';', '|'], ""),
                r.min_tier,
                r.sound,
                r.kind
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Does this enchant (by name) set off this rule?
pub fn matches(r: &Rule, enchant: &str) -> bool {
    let tier = tier_of(enchant);
    if r.family == ANY_UNIQUE {
        return tier == 0;
    }
    tier > 0 && family_of(enchant).eq_ignore_ascii_case(&r.family) && tier >= r.min_tier
}

/// What kind of item a slot type is: 1 weapon, 2 ability, 3 armor, 4 ring, 0 if it can't tell. From each class's
/// four equipment slots (`class_slots`, in game order), else a few known ones.
pub fn kind_of_slot(slot_type: i32, class_slots: &[Vec<i32>]) -> i32 {
    if slot_type <= 0 {
        return 0;
    }
    for s in class_slots {
        for (k, t) in s.iter().take(4).enumerate() {
            if *t == slot_type {
                return k as i32 + 1;
            }
        }
    }
    match slot_type {
        9 => 4,
        6 | 7 | 14 => 3,
        1 | 2 | 3 | 8 | 17 | 24 => 1,
        _ => 0,
    }
}

/// The first enchant in the bag that one of the rules wants: items (id, name) and each one's enchant types, in bag
/// order. An item whose kind can't be told always counts, so an alert is never missed.
pub fn match_bag(
    rules: &[Rule],
    items: &[(i32, String)],
    enchants: &[Vec<i32>],
    names: &HashMap<i32, (String, String)>,
    kind_of: impl Fn(i32) -> i32,
) -> Option<Match> {
    for (i, (id, item)) in items.iter().enumerate().take(enchants.len()) {
        let mut kind = -1;
        for t in &enchants[i] {
            let Some((name, _)) = names.get(t) else {
                continue;
            };
            for r in rules {
                if !matches(r, name) {
                    continue;
                }
                if r.kind != 0 && kind < 0 {
                    kind = kind_of(*id);
                }
                let k = kind.max(0);
                if r.kind == 0 || k == 0 || r.kind == k {
                    return Some(Match {
                        enchant: name.clone(),
                        item: item.clone(),
                        rule: r.clone(),
                    });
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_families_and_rules() {
        assert_eq!(tier_of("Loot Bonus III"), 3);
        assert_eq!(tier_of("Loot Bonus IV"), 4);
        assert_eq!(tier_of("Echo"), 0);
        assert_eq!(family_of("Loot Bonus III"), "Loot Bonus");
        assert_eq!(family_of("Echo"), "Echo");
        let rules = parse("Loot Bonus|3|Chime;Any unique enchant|0|Fanfare|1;|1|x;bad");
        assert_eq!(
            rules,
            [
                Rule::new("Loot Bonus", 3, "Chime", 0),
                Rule::new(ANY_UNIQUE, 0, "Fanfare", 1)
            ]
        );
        assert_eq!(
            format(&rules),
            "Loot Bonus|3|Chime|0;Any unique enchant|0|Fanfare|1"
        );
        assert!(matches(&rules[0], "Loot Bonus IV"));
        assert!(!matches(&rules[0], "Loot Bonus II"));
        assert!(matches(&rules[1], "Echo"));
        assert!(!matches(&rules[1], "Loot Bonus IV"));
        let mut names = HashMap::new();
        names.insert(5, ("Loot Bonus IV".to_string(), String::new()));
        names.insert(6, ("Echo".to_string(), String::new()));
        let items = [(100, "Doom Bow".to_string()), (200, "Ring".to_string())];
        let m = match_bag(&rules, &items, &[vec![], vec![5]], &names, |_| 4).unwrap();
        assert_eq!(m.line(), "Loot Bonus IV on Ring");
        // a unique enchant on a ring isn't wanted by a weapons-only rule
        assert!(match_bag(&rules[1..], &items, &[vec![], vec![6]], &names, |_| 4).is_none());
        assert!(match_bag(&rules[1..], &items, &[vec![6], vec![]], &names, |_| 1).is_some());
        assert_eq!(kind_of_slot(14, &[]), 3);
        assert_eq!(kind_of_slot(17, &[vec![3, 12, 6, 9]]), 1);
        assert_eq!(kind_of_slot(12, &[vec![3, 12, 6, 9]]), 2);
        assert_eq!(
            families(["Loot Bonus I", "loot bonus II", "Echo", "Attack III"].into_iter()),
            ["Attack", "Loot Bonus"]
        );
    }
}
