//! Deaths: the game's notice for a guildmate's death (the gravestone message at the top left, "Name died at level 20,
//! killed by Inferno"), which arrives wherever they are, and your own character's DEATH packet.
//!
//! Port of the pup's `DeathNotice` and the death part of `Account`.

use std::sync::OnceLock;

use regex::Regex;
use wbp_proto::game::{Death, Notification};

/// NOTIFICATION's kind for a player's death.
pub const PLAYER_DEATH: i8 = 7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathNotice {
    pub name: String,
    /// -1 when not given (the game's JSON always says 1, so it isn't used)
    pub level: i32,
    pub killer: String,
    /// the gravestone picture's object type, or -1
    pub grave: i32,
}

/// "Sophie,a19d,9a12" -> "Sophie": a name with ids after a comma (as the pup's `DpsTracker.cleanName`).
pub fn clean_name(n: &str) -> String {
    let out = match n.find(',') {
        Some(c) => java_trim(&n[..c]),
        None => java_trim(n),
    };
    if out.is_empty() {
        java_trim(n).to_string()
    } else {
        out.to_string()
    }
}

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).unwrap())
}

/// "{s.inferno}" / "Inferno" -> "Inferno"
pub fn clean_killer(s: &str) -> String {
    static KEY: OnceLock<Regex> = OnceLock::new();
    let t: String = s.chars().filter(|&c| c != '{' && c != '}').collect();
    let mut t = java_trim(&t).to_string();
    if re(&KEY, r"^[a-zA-Z]+\.[A-Za-z0-9_.]+$").is_match(&t) {
        let last = t.rfind('.').unwrap();
        t = t[last + 1..].replace('_', " ");
        let mut c = t.chars();
        if let Some(f) = c.next() {
            t = f.to_uppercase().chain(c).collect();
        }
    }
    t
}

/// Java's `\s` (ASCII whitespace).
const WS: &str = r"[ \t\n\x0B\x0C\r]";
/// Java's `.`: anything but a line ending.
const ANY: &str = r"[^\n\r\x{85}\x{2028}\x{2029}]";

/// A phrase matched without regard to ASCII case (Java's CASE_INSENSITIVE), not Unicode's.
fn ascii_ci(phrase: &str) -> String {
    phrase
        .chars()
        .map(|c| {
            if c.is_ascii_alphabetic() {
                format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase())
            } else {
                regex::escape(&c.to_string())
            }
        })
        .collect()
}

/// The notice in a NOTIFICATION, or None when it isn't a death or can't be read.
pub fn death_notice(n: &Notification) -> Option<DeathNotice> {
    if n.effect != PLAYER_DEATH {
        return None;
    }
    let msg = n.message.as_deref()?;
    let msg = java_trim(msg);
    if msg.starts_with('{') {
        if let Some(d) = from_json(msg, n.picture_type) {
            return Some(d);
        }
    }
    static TAG: OnceLock<Regex> = OnceLock::new();
    static TEXT: OnceLock<Regex> = OnceLock::new();
    let plain = re(&TAG, "<[^>]*>").replace_all(msg, "");
    let text = TEXT.get_or_init(|| {
        let (died, killed) = (ascii_ci("died at level"), ascii_ci("killed by"));
        Regex::new(&format!(
            r"^{WS}*([^ \t\n\x0B\x0C\r]+)(?:{WS}+{ANY}*?)?{WS}+{died}{WS}+([0-9]+){WS}*,?{WS}*{killed}{WS}+({ANY}+?)\.?{WS}*$"
        ))
        .unwrap()
    });
    let m = text.captures(&plain)?;
    Some(DeathNotice {
        name: clean_name(&m[1]),
        level: m[2].parse().ok()?,
        killer: clean_killer(&m[3]),
        grave: n.picture_type,
    })
}

/// A JSON object's fields in order, each as its raw text; a repeated key keeps its first place and takes the last
/// value (as Gson's `JsonObject`). Raw text keeps numbers as written ("1e2"), as Gson's `getAsString` gives them.
struct Fields(Vec<(String, Box<serde_json::value::RawValue>)>);

impl<'de> serde::Deserialize<'de> for Fields {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Fields, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Fields;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<Fields, A::Error> {
                let mut out: Vec<(String, Box<serde_json::value::RawValue>)> = Vec::new();
                while let Some((k, v)) =
                    m.next_entry::<String, Box<serde_json::value::RawValue>>()?
                {
                    match out.iter_mut().find(|(have, _)| *have == k) {
                        Some(slot) => slot.1 = v,
                        None => out.push((k, v)),
                    }
                }
                Ok(Fields(out))
            }
        }
        d.deserialize_map(V)
    }
}

/// A JSON value as Gson's `getAsString` gives it, for strings, numbers and true/false; none for the rest.
fn primitive(raw: &serde_json::value::RawValue) -> Option<String> {
    let t = raw.get().trim();
    match t.as_bytes().first()? {
        b'"' => serde_json::from_str::<String>(t).ok(),
        b'{' | b'[' | b'n' => None,
        _ => Some(t.to_string()), // a number as written, or true/false
    }
}

/// The game's `{"k":..,"t":{..}}` form.
fn from_json(msg: &str, grave: i32) -> Option<DeathNotice> {
    // the game leaves a comma before the closing brace, which a strict reader refuses
    static COMMA: OnceLock<Regex> = OnceLock::new();
    let fixed = re(&COMMA, &format!(r",{WS}*([}}\]])")).replace_all(msg, "$1");
    let outer: Fields = serde_json::from_str(&fixed).ok()?;
    let inner = outer
        .0
        .iter()
        .find(|(k, _)| k == "t")
        .filter(|(_, v)| v.get().trim_start().starts_with('{'))
        .and_then(|(_, v)| serde_json::from_str::<Fields>(v.get()).ok());
    let t = inner.as_ref().unwrap_or(&outer);
    let (mut name, mut killer, mut level) = (String::new(), String::new(), -1i32);
    for (key, value) in &t.0 {
        let Some(v) = primitive(value) else {
            continue;
        };
        let v = java_trim(&v).to_string();
        let k = key.to_lowercase();
        if k.contains("level") || k == "lvl" {
            let digits: String = v.chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(l) = digits.parse::<i32>() {
                level = l;
            }
        } else if k.contains("kill") || k.contains("enemy") || k == "by" || k.contains("source") {
            killer = clean_killer(&v);
        } else if k.contains("name") || k.contains("player") {
            name = v;
        }
    }
    // "Sophie,a19d,9a12": the name, then ids (Java's split: a leading separator gives an empty first part)
    let name = name
        .split([',', ' ', '\t', '\n', '\x0B', '\x0C', '\r'])
        .next()
        .unwrap_or("")
        .to_string();
    if level <= 1 {
        level = -1;
    }
    if name.is_empty() {
        return None;
    }
    Some(DeathNotice {
        name: clean_name(&name),
        level,
        killer,
        grave,
    })
}

/// One of your own characters died (the DEATH packet, sent only to the player who died).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyDeath {
    pub account_id: String,
    /// the character, or the one being played if the packet didn't say
    pub char_id: i32,
    pub killed_by: String,
    pub total_fame: i32,
    /// "Ancestor +20", one per fame bonus
    pub bonuses: Vec<String>,
}

pub fn my_death(d: &Death, playing_char: i32) -> MyDeath {
    MyDeath {
        account_id: d.account_id.clone(),
        char_id: if d.char_id >= 0 {
            d.char_id
        } else {
            playing_char
        },
        killed_by: clean_name(&d.killed_by),
        total_fame: d.total_fame,
        bonuses: d
            .fame_data
            .iter()
            .filter(|f| !f.achievement.is_empty())
            .map(|f| {
                if f.fame_added != 0 {
                    format!("{} +{}", f.achievement, f.fame_added)
                } else {
                    f.achievement.clone()
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(msg: &str) -> Option<DeathNotice> {
        death_notice(&Notification {
            effect: PLAYER_DEATH,
            message: Some(msg.into()),
            picture_type: 0x0723,
            ..Default::default()
        })
    }

    #[test]
    fn text_and_json() {
        let d = notice("Sophie died at level 20, killed by Inferno.").unwrap();
        assert_eq!(
            (d.name.as_str(), d.level, d.killer.as_str(), d.grave),
            ("Sophie", 20, "Inferno", 0x723)
        );
        let d =
            notice("<b>Kiinguu</b> the Wizard died at level 5 killed by {s.lord_ruthven}").unwrap();
        assert_eq!(
            (d.name.as_str(), d.level, d.killer.as_str()),
            ("Kiinguu", 5, "Lord ruthven")
        );
        let d = notice(r#"{"k":"s.player_died","t":{"player":"Sophie,a19d,9a12","level":"1","enemy":"{s.inferno}",},}"#).unwrap();
        assert_eq!(
            (d.name.as_str(), d.level, d.killer.as_str()),
            ("Sophie", -1, "Inferno")
        );
        assert_eq!(notice("Someone left the realm"), None);
    }
}
