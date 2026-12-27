//! Dungeon modifiers' names from the game's `mods.xml` (Java 2.34.67, `DungeonMods.read`): each `<DungeonModifier
//! id="WEAKBOSS_3" type="0x55">`'s `DisplayId` (else a name made from its id), by its number, as a key's code lists
//! its modifiers by number.

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::Reader;

const ROMAN: [&str; 7] = ["", "I", "II", "III", "IV", "V", "VI"];

/// WEAKBOSS_3 -> "Weakboss III" (Java's `guessName`, for a modifier without a `DisplayId`).
pub fn guess_name(token: &str) -> String {
    let mut t = token.trim();
    let mut tier = String::new();
    if let Some(us) = t.rfind('_').filter(|us| *us > 0) {
        if let Ok(n) = t[us + 1..].parse::<i32>() {
            tier = if n > 0 && (n as usize) < ROMAN.len() {
                format!(" {}", ROMAN[n as usize])
            } else {
                format!(" {n}")
            };
            t = &t[..us];
        }
    }
    let words: Vec<String> = t
        .replace('_', " ")
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect();
    words.join(" ") + &tier
}

fn number(s: &str) -> Option<i32> {
    let s = s.trim();
    match s.strip_prefix("0x") {
        Some(h) => i32::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

/// Uppercase letters and digits only, so WEAKBOSS_3, WeakBoss3 and "weak boss 3" all match (Java's `canonical`).
pub fn canonical(token: &str) -> String {
    token
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// One modifier: its id, display name and bonuses in percent.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModInfo {
    pub token: String,
    pub name: String,
    pub loot: i32,
    pub xp: i32,
    pub dust: i32,
}

/// "1.18" -> 18
fn percent(amount: &str) -> i32 {
    amount
        .trim()
        .parse::<f64>()
        .map_or(0, |a| ((a - 1.0) * 100.0).round() as i32)
}

/// Every modifier in mods.xml: by canonical token, and by number (keys list their modifiers by number).
#[derive(Debug, Clone, Default)]
pub struct Mods {
    pub by_token: HashMap<String, ModInfo>,
    pub by_number: HashMap<i32, String>,
}

impl Mods {
    pub fn is_empty(&self) -> bool {
        self.by_token.is_empty()
    }

    pub fn get(&self, number: &i32) -> Option<&String> {
        self.by_number.get(number)
    }
}

fn attrs(e: &quick_xml::events::BytesStart) -> HashMap<String, String> {
    e.attributes()
        .flatten()
        .map(|a| {
            (
                String::from_utf8_lossy(a.key.as_ref()).into_owned(),
                a.unescape_value()
                    .map(|v| v.into_owned())
                    .unwrap_or_default(),
            )
        })
        .collect()
}

/// Adds the modifiers in one XML file.
pub fn parse(xml: &str, out: &mut Mods) {
    let mut r = Reader::from_str(xml);
    // inside a DungeonModifier: its attributes, name, bonuses, and depth below it
    let mut cur: Option<(HashMap<String, String>, Option<String>, ModInfo)> = None;
    let mut depth = 0usize;
    let mut in_display = false;
    // depth of the modifier's first <Mutators>
    let mut muts: Option<usize> = None;
    let mut seen_muts = false;
    let finish =
        |a: HashMap<String, String>, name: Option<String>, mut m: ModInfo, out: &mut Mods| {
            let id = a
                .get("id")
                .map(|v| v.trim().to_string())
                .unwrap_or_default();
            if id.is_empty() {
                return;
            }
            m.name = name
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| guess_name(&id));
            m.token = id.clone();
            if let Some(ty) = a.get("type").and_then(|t| number(t)) {
                out.by_number.insert(ty, m.name.clone());
            }
            out.by_token.insert(canonical(&id), m);
        };
    let mutator = |e: &quick_xml::events::BytesStart, m: &mut ModInfo| {
        let a = attrs(e);
        // per-item lines (a specific potion's drop, say) aren't a general bonus
        if a.contains_key("itemId") || a.contains_key("excludeLabels") {
            return;
        }
        let pct = percent(a.get("amount").map(String::as_str).unwrap_or(""));
        match e.name().as_ref() {
            b"EntityStatMultiplier"
                if a.get("stat")
                    .is_some_and(|s| s.trim().eq_ignore_ascii_case("XP")) =>
            {
                m.xp += pct
            }
            b"EntityDropMultiplier" => m.loot += pct,
            b"EntityDustMultiplier" => m.dust += pct,
            _ => {}
        }
    };
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                if let Some(c) = cur.as_mut() {
                    depth += 1;
                    in_display = depth == 1 && e.name().as_ref() == b"DisplayId";
                    if depth == 1 && e.name().as_ref() == b"Mutators" && !seen_muts {
                        muts = Some(depth);
                        seen_muts = true;
                    } else if muts.is_some_and(|d| depth == d + 1) {
                        mutator(&e, &mut c.2);
                    }
                } else if e.name().as_ref() == b"DungeonModifier" {
                    cur = Some((attrs(&e), None, ModInfo::default()));
                    depth = 0;
                    muts = None;
                    seen_muts = false;
                }
            }
            Ok(Event::Empty(e)) => match cur.as_mut() {
                Some(c) => {
                    if muts.is_some_and(|d| depth == d) {
                        mutator(&e, &mut c.2);
                    }
                }
                None if e.name().as_ref() == b"DungeonModifier" => {
                    finish(attrs(&e), None, ModInfo::default(), out);
                }
                None => {}
            },
            Ok(Event::Text(t)) if in_display => {
                if let Some(c) = cur.as_mut() {
                    let s = t.unescape().map(|c| c.into_owned()).unwrap_or_default();
                    c.1.get_or_insert_with(String::new).push_str(&s);
                }
            }
            Ok(Event::End(_)) => {
                if cur.is_some() {
                    if depth == 0 {
                        let (a, name, m) = cur.take().unwrap();
                        finish(a, name, m, out);
                    } else {
                        if muts == Some(depth) {
                            muts = None;
                        }
                        depth -= 1;
                    }
                    in_display = false;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_by_number() {
        let mut m = Mods::default();
        parse(
            r#"<Mods><DungeonModifier id="WEAKBOSS_3" type="0x55"><Mutators><X/></Mutators></DungeonModifier>
            <DungeonModifier id="LOOT_BOOST" type="12"><DisplayId>Loot Boost</DisplayId>
              <Mutators><EntityDropMultiplier amount="1.25"/><EntityDropMultiplier amount="2" itemId="0x1"/>
              <EntityStatMultiplier stat="XP" amount="1.1"></EntityStatMultiplier><EntityDustMultiplier amount="1.05"/></Mutators>
              <Mutators><EntityDropMultiplier amount="9"/></Mutators></DungeonModifier>
            <DungeonModifier id="NO_NUMBER"/></Mods>"#,
            &mut m,
        );
        assert_eq!(m.get(&0x55).map(String::as_str), Some("Weakboss III"));
        assert_eq!(m.get(&12).map(String::as_str), Some("Loot Boost"));
        assert_eq!(m.by_number.len(), 2);
        let lb = &m.by_token["LOOTBOOST"];
        assert_eq!(
            (lb.loot, lb.xp, lb.dust),
            (25, 10, 5),
            "only the first Mutators, no per-item lines"
        );
        assert_eq!(m.by_token["NONUMBER"].name, "No Number");
        assert_eq!(guess_name("SOME_THING_9"), "Some Thing 9");
    }
}
