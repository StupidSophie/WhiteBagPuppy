//! Dungeon modifiers and the dungeon callout (Java `DungeonMods` and `DungeonCallout`, 2.34.63-2.34.80).
//!
//! The modifiers a dungeon has and the loot, XP and dust bonuses they give (from the game's mods.xml), and the short
//! call the pup puts on your clipboard when you load in, like "/p Join USE snake 25% lb synd Resilient IV bork bork
//! awoooo good luck friend": you paste it in game and press Enter yourself (the pup never types or sends anything).
//! The nicknames and modifier calls are the ones players use, after RealmHound's dungeon callouts (MIT licence).
//!
//! Settings: callout.on, callout.to (p / g / none), callout.join, callout.name (short / full / none),
//! callout.server, callout.serverName, callout.loot, callout.dust, callout.mods, callout.modnames, callout.min,
//! callout.puppy, callout.toast.

use std::sync::atomic::{AtomicUsize, Ordering};

pub use crate::callout_tables::{MOD_CALLS, NICK, PUPPY};
use wbp_items::mods::{canonical, guess_name, Mods};

/// The game's chat limit.
pub const MAX: usize = 128;

/// "Work it out", then the servers to pick from in the callout settings (any other name can be typed).
pub const WORK_IT_OUT: &str = "Work it out";
pub const SERVERS: [&str; 20] = [
    "USEast",
    "USEast2",
    "USEast3",
    "USWest",
    "USWest3",
    "USWest4",
    "USSouth",
    "USSouth3",
    "USSouthWest",
    "USMidWest",
    "USMidWest2",
    "USNorthWest",
    "EUWest",
    "EUWest2",
    "EUNorth",
    "EUEast",
    "EUSouthWest",
    "EUSouth",
    "Asia",
    "Australia",
];

/// One modifier where you are: its id, name and bonuses; `known` false when mods.xml doesn't have it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mod {
    pub token: String,
    pub name: String,
    pub loot: i32,
    pub xp: i32,
    pub dust: i32,
    pub known: bool,
}

/// A modifier by its token (WEAKBOSS_3), from mods.xml, or a readable guess when it isn't there.
pub fn lookup(token: &str, mods: Option<&Mods>) -> Mod {
    match mods.and_then(|m| m.by_token.get(&canonical(token))) {
        Some(m) => Mod {
            token: token.to_string(),
            name: m.name.clone(),
            loot: m.loot,
            xp: m.xp,
            dust: m.dust,
            known: true,
        },
        None => Mod {
            token: token.to_string(),
            name: guess_name(token),
            loot: 0,
            xp: 0,
            dust: 0,
            known: false,
        },
    }
}

/// "+10% loot, +5% XP" or "" when it gives nothing.
pub fn bonus(loot: i32, xp: i32, dust: i32) -> String {
    let mut parts = Vec::new();
    if loot != 0 {
        parts.push(format!("{loot:+}% loot"));
    }
    if xp != 0 {
        parts.push(format!("{xp:+}% XP"));
    }
    if dust != 0 {
        parts.push(format!("{dust:+}% dust"));
    }
    parts.join(", ")
}

/// The modifiers of the dungeon you're in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Here {
    pub map: String,
    pub mods: Vec<Mod>,
    /// the dungeon's grade (S, A...) when the game sends one, else ""
    pub grade: String,
    pub loot: i32,
    pub xp: i32,
    pub dust: i32,
}

impl Here {
    /// From the map's modifier lists (each "TOKEN;TOKEN" with maybe "|grade" on the end) and its grade.
    pub fn of(map: &str, lists: &[String], grade: Option<&str>, mods: Option<&Mods>) -> Here {
        let mut grade = grade.unwrap_or("").trim().to_string();
        let mut out = Vec::new();
        for raw in lists {
            for part in raw.split(';') {
                let mut token = part;
                if let Some(bar) = token.find('|') {
                    let g = token[bar + 1..].trim();
                    if !g.is_empty() && grade.is_empty() {
                        grade = g.to_string();
                    }
                    token = &token[..bar];
                }
                let token = token.trim();
                if !token.is_empty() {
                    out.push(lookup(token, mods));
                }
            }
        }
        let (loot, xp, dust) = out
            .iter()
            .fold((0, 0, 0), |(l, x, d), m| (l + m.loot, x + m.xp, d + m.dust));
        Here {
            map: map.to_string(),
            mods: out,
            grade,
            loot,
            xp,
            dust,
        }
    }

    pub fn tokens(&self) -> Vec<String> {
        self.mods.iter().map(|m| m.token.clone()).collect()
    }

    /// "+10% loot, +15% XP, +3% dust" or "no bonus".
    pub fn total_text(&self) -> String {
        let b = bonus(self.loot, self.xp, self.dust);
        if b.is_empty() {
            "no bonus".into()
        } else {
            b
        }
    }

    /// The diary line: the modifiers, each one's bonus, and the total.
    pub fn diary(&self) -> String {
        let each: Vec<String> = self
            .mods
            .iter()
            .map(|m| {
                let t = bonus(m.loot, m.xp, m.dust);
                if t.is_empty() {
                    m.name.clone()
                } else {
                    format!("{} ({t})", m.name)
                }
            })
            .collect();
        format!(
            "{}. Total: {}{}",
            each.join(", "),
            self.total_text(),
            if self.grade.is_empty() {
                String::new()
            } else {
                format!("  ·  grade {}", self.grade)
            }
        )
    }
}

/// The server as players write it: USEast is USE, EUWest2 is EUW2, USSouthWest is USSW; Asia and Australia stay.
pub fn server_short(server: &str) -> String {
    let caps = server.chars().filter(|c| c.is_uppercase()).count();
    if caps < 2 {
        return server.to_string();
    }
    server
        .chars()
        .filter(|c| c.is_uppercase() || c.is_ascii_digit())
        .collect()
}

fn called(c: &str, start: &str) -> bool {
    c == start || (c.starts_with(start) && c[start.len()..].chars().all(|x| x.is_ascii_digit()))
}

/// The calls for the modifiers players care about, in the dungeon's order, each once.
pub fn mod_calls(tokens: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tokens {
        let c = canonical(t);
        for (start, call) in MOD_CALLS {
            if called(&c, start) && !out.iter().any(|o| o == call) {
                out.push(call.to_string());
            }
        }
    }
    out
}

fn has_call(token: &str) -> bool {
    let c = canonical(token);
    MOD_CALLS.iter().any(|(start, _)| called(&c, start))
}

const ROMAN: [&str; 9] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII"];

/// "Resilient IV" -> ("Resilient", "IV"), when it ends in a numeral after a space.
fn tiered(name: &str) -> Option<(&str, &str)> {
    let k = name.rfind(char::is_whitespace)?;
    let (head, tail) = (name[..k].trim_end(), &name[k + 1..]);
    let numeral = !tail.is_empty()
        && (tail.chars().all(|c| matches!(c, 'I' | 'V' | 'X'))
            || tail.chars().all(|c| c.is_ascii_digit()));
    (numeral && !head.is_empty()).then_some((head, tail))
}

/// The modifiers' own names as the game shows them ("Resilient IV"), in the dungeon's order, each once; ones with a
/// call word are left out when those are on. With tiers off, just "Resilient".
pub fn mod_names(
    tokens: &[String],
    skip_called: bool,
    tiers: bool,
    mods: Option<&Mods>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tokens {
        if t.trim().is_empty() || (skip_called && has_call(t)) {
            continue;
        }
        let full = lookup(t, mods).name.trim().to_string();
        let (name, tier) = match tiered(&full) {
            Some((n, tier)) => (n.to_string(), tier.to_string()),
            None => {
                // the token's own number on the end ("SOUVENIR_2")
                let tt = t.trim();
                let digits: String = tt
                    .chars()
                    .rev()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                let tier = match digits.parse::<usize>() {
                    Ok(n) if n > 0 && n < ROMAN.len() => ROMAN[n].to_string(),
                    Ok(n) => n.to_string(),
                    Err(_) => String::new(),
                };
                (full.clone(), tier)
            }
        };
        let label = if tiers && !tier.is_empty() {
            format!("{name} {tier}")
        } else {
            name
        };
        if !label.is_empty() && !out.contains(&label) {
            out.push(label);
        }
    }
    out
}

/// Joins the names to fit in room: with tiers, then without, then the first ones and "+N more". "" if none fit.
pub fn fit_names(tokens: &[String], skip_called: bool, room: i32, mods: Option<&Mods>) -> String {
    let full = mod_names(tokens, skip_called, true, mods);
    if full.is_empty() || room <= 0 {
        return String::new();
    }
    let room = room as usize;
    let all = full.join(", ");
    if all.chars().count() <= room {
        return all;
    }
    let bare = mod_names(tokens, skip_called, false, mods);
    let plain = bare.join(", ");
    if plain.chars().count() <= room {
        return plain;
    }
    for k in (1..bare.len()).rev() {
        let part = format!("{} +{} more", bare[..k].join(", "), bare.len() - k);
        if part.chars().count() <= room {
            return part;
        }
    }
    String::new()
}

/// The call without a puppy line, or none when there's nothing to call (the dungeon name left out and no extras).
pub fn call(
    s: &dyn Fn(&str) -> Option<String>,
    map: &str,
    server: &str,
    tokens: &[String],
    loot: i32,
    dust: i32,
    mods: Option<&Mods>,
) -> Option<String> {
    let get = |k: &str, d: &str| s(k).unwrap_or_else(|| d.to_string());
    let mut parts: Vec<String> = Vec::new();
    match get("callout.to", "p").as_str() {
        "p" => parts.push("/p".into()),
        "g" => parts.push("/g".into()),
        _ => {}
    }
    // 2.34.69: "/p Join USE Snake Pit": says what the call is for
    if get("callout.join", "true") != "false" {
        parts.push("Join".into());
    }
    if get("callout.server", "false") == "true" {
        // 2.34.78: the server you picked, else the one the pup worked out
        let picked = get("callout.serverName", "").trim().to_string();
        let sv = server_short(if picked.is_empty() { server } else { &picked });
        if !sv.is_empty() {
            parts.push(sv);
        }
    }
    let name_style = get("callout.name", "short");
    let body = parts.len();
    if name_style != "none" && !map.is_empty() {
        let lower = map.to_lowercase();
        let nick = (name_style == "short")
            .then(|| NICK.iter().find(|(n, _)| *n == lower).map(|(_, k)| *k))
            .flatten();
        parts.push(nick.unwrap_or(map).to_string());
    }
    let min: i32 = get("callout.min", "10").trim().parse().unwrap_or(10);
    if get("callout.loot", "true") != "false" && loot > 0 && loot >= min {
        parts.push(format!("{loot}% lb"));
    }
    if get("callout.dust", "false") == "true" && dust > 0 && dust >= min {
        parts.push(format!("{dust}% db"));
    }
    let calls = get("callout.mods", "true") != "false";
    if calls {
        parts.extend(mod_calls(tokens));
    }
    if get("callout.modnames", "true") != "false" {
        let room = MAX as i32 - parts.join(" ").chars().count() as i32 - 1;
        let names = fit_names(tokens, calls, room, mods);
        if !names.is_empty() {
            parts.push(names);
        }
    }
    (parts.len() != body).then(|| parts.join(" "))
}

static LAST_PUPPY: AtomicUsize = AtomicUsize::new(usize::MAX);

/// A random puppy line that fits after the call (never the same one twice running), or "" if none fits.
pub fn puppy_line(call: &str) -> String {
    let room = MAX as i64 - call.chars().count() as i64 - 1;
    let last = LAST_PUPPY.load(Ordering::Relaxed);
    let fits: Vec<usize> = (0..PUPPY.len())
        .filter(|i| (PUPPY[*i].chars().count() as i64) <= room && *i != last)
        .collect();
    if fits.is_empty() {
        return String::new();
    }
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(7, |d| d.as_nanos() as usize);
    let pick = fits[(seed ^ (seed >> 17)) % fits.len()];
    LAST_PUPPY.store(pick, Ordering::Relaxed);
    PUPPY[pick].to_string()
}

/// The whole callout for where you are, or none.
pub fn build(
    s: &dyn Fn(&str) -> Option<String>,
    map: &str,
    server: &str,
    here: Option<&Here>,
    mods: Option<&Mods>,
) -> Option<String> {
    let (tokens, loot, dust) = here.map_or((vec![], 0, 0), |h| (h.tokens(), h.loot, h.dust));
    let mut c = call(s, map, server, &tokens, loot, dust, mods)?;
    if s("callout.puppy").as_deref() != Some("false") {
        let p = puppy_line(&c);
        if !p.is_empty() {
            c = format!("{c} {p}");
        }
    }
    Some(c.chars().take(MAX).collect())
}

/// Places that aren't runs (Java's `RunLog.HUBS`).
const HUBS: [&str; 15] = [
    "nexus",
    "guild hall",
    "pet yard",
    "daily quest room",
    "daily login room",
    "cloth bazaar",
    "nexus explanation",
    "vault explanation",
    "guild explanation",
    "kitchen",
    "exalted kitchen",
    "random realm",
    "interregnum daily quest room",
    "court of oryx",
    "",
];

/// Places in between dungeons (the nexus, your vault, the pet yard at any level, guild halls...).
pub fn is_hub(map: &str) -> bool {
    let m = map.trim().to_lowercase();
    // "Pet Yard 3", "Guild Hall 2" -> the place itself
    let base = match m.rfind(char::is_whitespace) {
        Some(k)
            if m[k + 1..]
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, 'i' | 'v' | 'x'))
                && k + 1 < m.len() =>
        {
            m[..k].trim_end().to_string()
        }
        _ => m.clone(),
    };
    HUBS.contains(&m.as_str())
        || HUBS.contains(&base.as_str())
        || m.contains("guild hall")
        || m.starts_with("pet yard")
        || m.starts_with("nexus")
        || m.ends_with("quest room")
        || m.contains("tutorial")
        || m.contains("character select")
}

pub fn is_realm(map: &str) -> bool {
    let m = map.trim().to_lowercase();
    m.contains("realm of the mad god") || m == "realm" || m == "the realm" || m == "rotmg"
}

/// A real dungeon: not the realm, not your vault, not a hub.
pub fn is_dungeon(map: &str) -> bool {
    !is_realm(map) && !map.trim().eq_ignore_ascii_case("vault") && !is_hub(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn settings(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k: &str| m.get(k).cloned()
    }

    #[test]
    fn the_call() {
        let tokens: Vec<String> = ["MERCA", "RESILIENT_4", "VIGOROUS_1"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let s = settings(&[("callout.server", "true")]);
        assert_eq!(
            call(&s, "Snake Pit", "USEast", &tokens, 25, 10, None).unwrap(),
            "/p Join USE snake 25% lb synd Resilient IV, Vigorous I"
        );
        let s = settings(&[
            ("callout.to", "none"),
            ("callout.join", "false"),
            ("callout.name", "full"),
            ("callout.dust", "true"),
            ("callout.min", "25"),
        ]);
        assert_eq!(
            call(&s, "Snake Pit", "", &tokens, 25, 10, None).unwrap(),
            "Snake Pit 25% lb synd Resilient IV, Vigorous I"
        );
        let s = settings(&[
            ("callout.name", "none"),
            ("callout.mods", "false"),
            ("callout.modnames", "false"),
            ("callout.loot", "false"),
        ]);
        assert_eq!(
            call(&s, "Snake Pit", "", &tokens, 25, 10, None),
            None,
            "nothing to call"
        );
        assert_eq!(server_short("USSouthWest"), "USSW");
        assert_eq!(server_short("EUWest2"), "EUW2");
        assert_eq!(server_short("Asia"), "Asia");
        assert_eq!(
            mod_calls(&["SOUVENIR_1".into(), "SOUVENIR2".into(), "MERCB".into()]),
            ["souv", "synd"]
        );
        let built = build(&settings(&[]), "The Shatters", "", None, None).unwrap();
        assert!(built.starts_with("/p Join shatts "), "{built}");
        assert!(built.chars().count() <= MAX);
        assert!(is_dungeon("Snake Pit"));
        assert!(!is_dungeon("Nexus"));
        assert!(!is_dungeon("Pet Yard 3"));
        assert!(!is_dungeon("Realm of the Mad God"));
        assert!(!is_dungeon("Vault"));
        let h = Here::of("Snake Pit", &["MERCA;RESILIENT_4|B".into()], None, None);
        assert_eq!(h.grade, "B");
        assert_eq!(
            h.diary(),
            "Merca, Resilient IV. Total: no bonus  ·  grade B"
        );
    }
}

/// The same calls as the Java's `DungeonCallout.call` (its output, without game files, kept in tests/data).
#[cfg(test)]
mod java {
    use super::*;

    #[test]
    fn calls_match_the_java() {
        let tokens: Vec<String> = [
            "MERCA",
            "RESILIENT_4",
            "VIGOROUS_1",
            "SOUVENIR_2",
            "NOBLEBOSS",
            "WEAKBOSS_3",
            "GENEROUS",
            "SKINHUNTER",
            "LOOT_BOOST_2",
            "SQUARED",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let cases: [&[&str]; 8] = [
            &[],
            &["callout.server", "true"],
            &["callout.to", "g", "callout.name", "full"],
            &[
                "callout.to",
                "none",
                "callout.join",
                "false",
                "callout.dust",
                "true",
                "callout.min",
                "0",
            ],
            &["callout.mods", "false"],
            &["callout.modnames", "false"],
            &[
                "callout.name",
                "none",
                "callout.loot",
                "false",
                "callout.mods",
                "false",
                "callout.modnames",
                "false",
            ],
            &[
                "callout.serverName",
                "EUSouthWest",
                "callout.server",
                "true",
            ],
        ];
        let maps = [
            "Snake Pit",
            "The Shatters",
            "Lost Halls",
            "Puppet Master's Theater",
            "Some New Place",
        ];
        let mut out = Vec::new();
        for c in cases {
            let pairs: Vec<(String, String)> = c
                .chunks(2)
                .map(|p| (p[0].to_string(), p[1].to_string()))
                .collect();
            let s = move |k: &str| pairs.iter().find(|(p, _)| p == k).map(|(_, v)| v.clone());
            for m in maps {
                for n in [0, 2, 10] {
                    out.push(
                        call(&s, m, "USEast2", &tokens[..n], 25, 10, None)
                            .unwrap_or_else(|| "null".into()),
                    );
                }
            }
        }
        for s in [
            "USEast",
            "USSouthWest",
            "EUWest2",
            "Asia",
            "Australia",
            "USMidWest2",
        ] {
            out.push(server_short(s));
        }
        let java = include_str!("../tests/data/callout-java.txt");
        let want: Vec<&str> = java.lines().collect();
        assert_eq!(out.len(), want.len());
        for (k, (a, b)) in out.iter().zip(want).enumerate() {
            assert_eq!(a, b, "line {k}");
        }
    }
}
