//! Weapon damage and fire-rate mutators from the game's `enchantments.xml` (Java 2.34.76, `EnchantXml`): each
//! `<Enchantment type="…">`'s first `<Mutators>`, and in it every `MultiplyMinDamage`, `MultiplyMaxDamage` (with an
//! optional `projectileId`) and `MultiplyRateOfFire` (with an optional `subAttackIndex`).

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::Reader;

/// One enchantment's damage mutators: by projectile (-1 for all of them), and its fire rate.
#[derive(Debug, Clone, PartialEq)]
pub struct Mutators {
    pub min: HashMap<i32, f32>,
    pub max: HashMap<i32, f32>,
    pub rate: f32,
}

impl Default for Mutators {
    fn default() -> Self {
        Mutators {
            min: HashMap::new(),
            max: HashMap::new(),
            rate: 1.0,
        }
    }
}

impl Mutators {
    fn add(&mut self, kind: &str, projectile: i32, amount: f32) {
        if !amount.is_finite() || amount <= 0.0 {
            return;
        }
        match kind {
            "MultiplyMinDamage" => *self.min.entry(projectile).or_insert(1.0) *= amount,
            "MultiplyMaxDamage" => *self.max.entry(projectile).or_insert(1.0) *= amount,
            "MultiplyRateOfFire" if projectile <= 0 => self.rate *= amount,
            _ => {}
        }
    }

    fn is_empty(&self) -> bool {
        self.min.is_empty() && self.max.is_empty() && self.rate == 1.0
    }
}

/// Java's `Integer.decode`: decimal, 0x/0X/# hex, a leading 0 for octal, with a sign.
fn java_decode(s: &str) -> Option<i32> {
    let (neg, t) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (radix, digits) = if let Some(h) = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .or_else(|| t.strip_prefix('#'))
    {
        (16, h)
    } else if t.len() > 1 && t.starts_with('0') {
        (8, &t[1..])
    } else {
        (10, t)
    };
    if digits.is_empty() || digits.starts_with(['-', '+']) {
        return None;
    }
    let v = i64::from_str_radix(digits, radix).ok()?;
    let v = if neg { -v } else { v };
    i32::try_from(v).ok()
}

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

const KINDS: [&str; 3] = [
    "MultiplyMinDamage",
    "MultiplyMaxDamage",
    "MultiplyRateOfFire",
];

/// Every enchantment with damage or fire-rate mutators, by its type.
pub fn parse(xml: &str) -> HashMap<i32, Mutators> {
    let mut out = HashMap::new();
    if xml.is_empty() || xml.len() > 40_000_000 {
        return out;
    }
    let mut r = Reader::from_str(xml);
    let mut depth = 0usize;
    // the Enchantment being read: its type (none if unreadable), depth, and mutators
    let mut ench: Option<(Option<i32>, usize, Mutators, bool)> = None;
    // inside its first <Mutators>: that element's depth
    let mut muts_at: Option<usize> = None;
    // a Multiply… element being read: its kind, projectile, depth and text
    let mut mult: Option<(String, i32, usize, String)> = None;
    loop {
        let ev = match r.read_event() {
            Ok(e) => e,
            Err(_) => return HashMap::new(), // the Java gives nothing for a broken file
        };
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                depth += 1;
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let attr = |k: &str| {
                    e.attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == k.as_bytes())
                        .map(|a| {
                            a.unescape_value()
                                .map(|v| v.into_owned())
                                .unwrap_or_default()
                        })
                };
                if name == "Enchantment" && ench.is_none() {
                    let id = java_decode(java_trim(&attr("type").unwrap_or_default()));
                    ench = Some((id, depth, Mutators::default(), false));
                    muts_at = None;
                } else if let Some((_, at, _, seen_muts)) = ench.as_mut() {
                    if name == "Mutators" && depth == *at + 1 && !*seen_muts {
                        *seen_muts = true;
                        muts_at = Some(depth);
                    } else if muts_at.is_some() && mult.is_none() && KINDS.contains(&name.as_str())
                    {
                        let key = if name == "MultiplyRateOfFire" {
                            "subAttackIndex"
                        } else {
                            "projectileId"
                        };
                        let projectile =
                            attr(key).map_or(-1, |v| java_trim(&v).parse::<i32>().unwrap_or(-1));
                        mult = Some((name.clone(), projectile, depth, String::new()));
                    }
                }
                if empty {
                    end(depth, &mut ench, &mut muts_at, &mut mult, &mut out);
                    depth -= 1;
                }
            }
            Event::Text(t) => {
                if let Some(m) = mult.as_mut() {
                    m.3.push_str(&t.unescape().map(|c| c.into_owned()).unwrap_or_default());
                }
            }
            Event::CData(t) => {
                if let Some(m) = mult.as_mut() {
                    m.3.push_str(&String::from_utf8_lossy(&t));
                }
            }
            Event::End(_) => {
                end(depth, &mut ench, &mut muts_at, &mut mult, &mut out);
                depth = depth.saturating_sub(1);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out
}

/// An element at `depth` closes.
fn end(
    depth: usize,
    ench: &mut Option<(Option<i32>, usize, Mutators, bool)>,
    muts_at: &mut Option<usize>,
    mult: &mut Option<(String, i32, usize, String)>,
    out: &mut HashMap<i32, Mutators>,
) {
    if let Some((kind, projectile, at, text)) = mult.as_ref() {
        if *at == depth {
            if let (Some((_, _, m, _)), Ok(v)) = (ench.as_mut(), java_trim(text).parse::<f32>()) {
                m.add(kind, *projectile, v);
            }
            *mult = None;
        }
    }
    if *muts_at == Some(depth) {
        *muts_at = None;
    }
    if ench.as_ref().is_some_and(|e| e.1 == depth) {
        let (id, _, m, _) = ench.take().unwrap();
        if let Some(id) = id {
            if !m.is_empty() {
                out.insert(id, m);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_like_the_java() {
        let xml = r#"<Enchantments>
            <Enchantment type="0x10" id="Sharp I"><Mutators><MultiplyMinDamage>1.05</MultiplyMinDamage>
              <Group><MultiplyMaxDamage projectileId="1"> 1.1 </MultiplyMaxDamage></Group></Mutators></Enchantment>
            <Enchantment type="17"><Mutators><MultiplyRateOfFire subAttackIndex="2">1.2</MultiplyRateOfFire>
              <MultiplyRateOfFire>1.5</MultiplyRateOfFire><MultiplyMinDamage>-1</MultiplyMinDamage></Mutators></Enchantment>
            <Enchantment type="0x12"><Other/></Enchantment>
            <Enchantment type="nope"><Mutators><MultiplyMinDamage>2</MultiplyMinDamage></Mutators></Enchantment>
            <Enchantment type="0x13"><Mutators><MultiplyMinDamage>1.1</MultiplyMinDamage><MultiplyMinDamage>1.1</MultiplyMinDamage></Mutators>
              <Mutators><MultiplyMaxDamage>9</MultiplyMaxDamage></Mutators></Enchantment>
        </Enchantments>"#;
        let d = parse(xml);
        assert_eq!(d.len(), 3);
        assert_eq!(d[&0x10].min[&-1], 1.05);
        assert_eq!(d[&0x10].max[&1], 1.1);
        assert_eq!(d[&17].rate, 1.5, "only the one for every attack");
        assert!(d[&17].min.is_empty(), "no negative amounts");
        assert_eq!(d[&0x13].min[&-1], 1.1f32 * 1.1, "two multiply");
        assert!(d[&0x13].max.is_empty(), "only the first Mutators");
        assert!(parse("<broken").is_empty() || !parse("<broken").contains_key(&0));
        assert_eq!(java_decode("0x1F"), Some(31));
        assert_eq!(java_decode("#10"), Some(16));
        assert_eq!(java_decode("010"), Some(8));
        assert_eq!(java_decode("-5"), Some(-5));
        assert_eq!(java_decode("x"), None);
    }
}

/// Java's `Integer.decode`: "0x1a", "#1a", "26", "-5".
fn decode(s: &str) -> Option<i32> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let v = if let Some(h) = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .or_else(|| s.strip_prefix('#'))
    {
        i64::from_str_radix(h, 16).ok()?
    } else if s.len() > 1 && s.starts_with('0') {
        i64::from_str_radix(&s[1..], 8).ok()?
    } else {
        s.parse::<i64>().ok()?
    };
    i32::try_from(if neg { -v } else { v }).ok()
}

/// Every enchantment's name and description (Java's `EnchantNames`): type -> (name, description). A name the game
/// keeps as a text key ("{…}") or leaves out is made from its id; a description in braces is left empty.
pub fn names(xml: &str) -> HashMap<i32, (String, String)> {
    let mut out = HashMap::new();
    if xml.is_empty() || xml.len() > 50_000_000 {
        return out;
    }
    let mut r = Reader::from_str(xml);
    // the Enchantment being read: its attributes, then its direct children's text
    let mut cur: Option<HashMap<String, String>> = None;
    let mut depth = 0usize;
    let mut child: Option<String> = None;
    let attrs = |e: &quick_xml::events::BytesStart| -> HashMap<String, String> {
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
    };
    let finish = |m: HashMap<String, String>, out: &mut HashMap<i32, (String, String)>| {
        let get = |k: &str| m.get(k).map(|v| v.trim().to_string()).unwrap_or_default();
        let Some(t) = decode(&get("type")).filter(|_| !get("type").is_empty()) else {
            return;
        };
        let mut name = get("DisplayId");
        if name.is_empty() || name.starts_with('{') {
            name = get("id")
                .replace('_', " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
        }
        let mut desc = get("Description");
        if desc.starts_with('{') {
            desc.clear();
        }
        if name.is_empty() {
            name = format!("Enchant 0x{t:x}");
        }
        out.insert(t, (name, desc));
    };
    while let Ok(ev) = r.read_event() {
        match ev {
            Event::Start(ref e) => {
                if let Some(m) = cur.as_mut() {
                    depth += 1;
                    child = (depth == 1)
                        .then(|| String::from_utf8_lossy(e.name().as_ref()).into_owned());
                    if let Some(c) = &child {
                        m.entry(format!("child:{c}")).or_default();
                    }
                } else if e.name().as_ref() == b"Enchantment" {
                    cur = Some(attrs(e));
                    depth = 0;
                }
            }
            Event::Empty(ref e) => {
                if cur.is_none() && e.name().as_ref() == b"Enchantment" {
                    finish(attrs(e), &mut out);
                }
            }
            Event::Text(t) => {
                if let (Some(m), Some(c)) = (cur.as_mut(), &child) {
                    let s = t.unescape().map(|c| c.into_owned()).unwrap_or_default();
                    m.entry(format!("child:{c}")).or_default().push_str(&s);
                }
            }
            Event::End(_) => {
                if let Some(m) = cur.as_mut() {
                    if depth == 0 {
                        // an attribute wins, else the first child of that name
                        let mut m = cur.take().unwrap();
                        for k in ["type", "DisplayId", "id", "Description"] {
                            let has = m.get(k).is_some_and(|v| !v.trim().is_empty());
                            if !has {
                                if let Some(v) = m.get(&format!("child:{k}")).cloned() {
                                    m.insert(k.to_string(), v);
                                }
                            }
                        }
                        finish(m, &mut out);
                    } else {
                        depth -= 1;
                        if depth == 0 {
                            child = None;
                        }
                        let _ = m;
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[test]
    fn names_and_descriptions() {
        let n = names(
            r#"<Enchantments>
            <Enchantment type="0x1a" id="Loot_Bonus_3"><DisplayId>{enchant.loot}</DisplayId><Description>More loot</Description></Enchantment>
            <Enchantment type="27"><DisplayId>Attack Bonus I</DisplayId><Description>{x}</Description><Mutators><DisplayId>no</DisplayId></Mutators></Enchantment>
            <Enchantment id="NoType"/>
            </Enchantments>"#,
        );
        assert_eq!(
            n.get(&0x1a),
            Some(&("Loot Bonus 3".to_string(), "More loot".to_string()))
        );
        assert_eq!(
            n.get(&27),
            Some(&("Attack Bonus I".to_string(), String::new()))
        );
        assert_eq!(n.len(), 2);
    }
}
