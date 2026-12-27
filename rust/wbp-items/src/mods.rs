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

/// Adds the modifiers in one XML file to `out` (number -> name).
pub fn parse(xml: &str, out: &mut HashMap<i32, String>) {
    let mut r = Reader::from_str(xml);
    // inside a DungeonModifier: its id, number, and depth below it
    let mut cur: Option<(String, Option<i32>, Option<String>)> = None;
    let mut depth = 0usize;
    let mut in_display = false;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                if cur.is_some() {
                    depth += 1;
                    in_display = depth == 1 && e.name().as_ref() == b"DisplayId";
                } else if e.name().as_ref() == b"DungeonModifier" {
                    let mut id = String::new();
                    let mut ty = None;
                    for a in e.attributes().flatten() {
                        let v = String::from_utf8_lossy(&a.value).to_string();
                        match a.key.as_ref() {
                            b"id" => id = v.trim().to_string(),
                            b"type" => ty = number(&v),
                            _ => {}
                        }
                    }
                    cur = Some((id, ty, None));
                    depth = 0;
                }
            }
            Ok(Event::Text(t)) if in_display => {
                if let Some(c) = cur.as_mut() {
                    let s = t.unescape().map(|c| c.into_owned()).unwrap_or_default();
                    c.2.get_or_insert_with(String::new).push_str(&s);
                }
            }
            Ok(Event::End(_)) => {
                if cur.is_some() {
                    if depth == 0 {
                        let (id, ty, name) = cur.take().unwrap();
                        if let (false, Some(ty)) = (id.is_empty(), ty) {
                            let name = name
                                .map(|n| n.trim().to_string())
                                .filter(|n| !n.is_empty())
                                .unwrap_or_else(|| guess_name(&id));
                            out.insert(ty, name);
                        }
                    } else {
                        depth -= 1;
                    }
                    in_display = false;
                }
            }
            Ok(Event::Empty(e)) if cur.is_none() && e.name().as_ref() == b"DungeonModifier" => {
                let mut id = String::new();
                let mut ty = None;
                for a in e.attributes().flatten() {
                    let v = String::from_utf8_lossy(&a.value).to_string();
                    match a.key.as_ref() {
                        b"id" => id = v.trim().to_string(),
                        b"type" => ty = number(&v),
                        _ => {}
                    }
                }
                if let (false, Some(ty)) = (id.is_empty(), ty) {
                    out.insert(ty, guess_name(&id));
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
        let mut m = HashMap::new();
        parse(
            r#"<Mods><DungeonModifier id="WEAKBOSS_3" type="0x55"><Mutators><X/></Mutators></DungeonModifier>
            <DungeonModifier id="LOOT_BOOST" type="12"><DisplayId>Loot Boost</DisplayId></DungeonModifier>
            <DungeonModifier id="NO_NUMBER"/></Mods>"#,
            &mut m,
        );
        assert_eq!(m.get(&0x55).map(String::as_str), Some("Weakboss III"));
        assert_eq!(m.get(&12).map(String::as_str), Some("Loot Boost"));
        assert_eq!(m.len(), 2);
        assert_eq!(guess_name("SOME_THING_9"), "Some Thing 9");
    }
}
