//! The friends leaderboard (Java `Leaderboard`): this account's totals (per day and hour for the last week or so,
//! and all time) sent to the bot behind the recap link, which keeps a leaderboard in Discord. Only the in-game name
//! and counts are sent.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Duration, TimeZone, Utc};
use sha2::{Digest, Sha256};
use wbp_core::bags::BagKind;
use wbp_core::lootlog::Entry;

use crate::badges::Logs;

/// The bot's stats address from the recap link (…/recap?key=… becomes …/pup/stats?key=…).
pub fn stats_url(recap_url: &str) -> Option<String> {
    if !crate::recap::is_bot_url(recap_url) {
        return None;
    }
    let t = recap_url.trim();
    let at = t.to_lowercase().find("/recap?")?;
    Some(format!(
        "{}/pup/stats?{}",
        &t[..at],
        &t[at + "/recap?".len()..]
    ))
}

/// A stable id for the account that doesn't give its real id away.
pub fn id_of(account: &str) -> String {
    let h = Sha256::digest(format!("whitebagpup:{account}").as_bytes());
    h[..8].iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Debug, Default, Clone)]
struct Day {
    whites: i64,
    bags: i64,
    runs: i64,
    bosses: i64,
    events: i64,
    fame: i64,
    seconds: i64,
    /// by colour, in the order the Java's EnumMap writes them
    colours: BTreeMap<usize, i64>,
}

fn day_key(t: i64) -> String {
    Utc.timestamp_opt(t, 0)
        .single()
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn hour_key(t: i64) -> String {
    Utc.timestamp_opt(t, 0)
        .single()
        .map(|d| d.format("%Y-%m-%dT%H").to_string())
        .unwrap_or_default()
}

/// The Java's BagType order (for the colours' keys and their order).
const BAG_TYPES: [(&str, BagKind); 7] = [
    ("white", BagKind::White),
    ("red", BagKind::Red),
    ("orange", BagKind::Orange),
    ("gold", BagKind::Gold),
    ("egg", BagKind::Egg),
    ("blue", BagKind::Blue),
    ("cyan", BagKind::Cyan),
];

fn colour_index(e: &Entry) -> Option<usize> {
    let c = e.kind?.colour();
    BAG_TYPES.iter().position(|b| b.1 == c)
}

/// "UT" or "ST" when the item can make a bag white (Java `whiteTier`).
fn white_tier(items: &wbp_items::Items, id: i32) -> Option<&'static str> {
    let info = items.info(id);
    if info.unknown {
        return None;
    }
    match info.badge.as_str() {
        "UT" => return Some("UT"),
        "ST" => return Some("ST"),
        "Potion" | "Consumable" => return None,
        _ => {}
    }
    let labels = items.object(id)?.labels.to_uppercase();
    let (mut ut, mut st) = (false, false);
    for l in labels
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(str::trim)
    {
        match l {
            "CONSUMABLE" | "SIGIL" => return None,
            "UT" | "TAB_UT" => ut = true,
            "ST" | "TAB_ST" => st = true,
            _ => {}
        }
    }
    if st && !ut {
        Some("ST")
    } else if ut {
        Some("UT")
    } else {
        None
    }
}

/// The item that made a white bag white, as "id:enchant:tag".
fn white_item(items: &wbp_items::Items, e: &Entry) -> Option<String> {
    let tiers: Vec<Option<&str>> = e.items.iter().map(|&id| white_tier(items, id)).collect();
    for want in ["UT", "ST"] {
        if let Some(i) = tiers.iter().position(|t| *t == Some(want)) {
            let ench = e.rarity.get(i).copied().unwrap_or(0).clamp(0, 4);
            return Some(format!("{}:{ench}:{want}", e.items[i]));
        }
    }
    None
}

fn numbers(j: &mut String, slots: &[(String, &Day)]) {
    j.push('{');
    for (k, (key, d)) in slots.iter().enumerate() {
        if k > 0 {
            j.push(',');
        }
        j.push_str(&format!(
            "\"{key}\":{{\"whites\":{},\"bags\":{},\"runs\":{},\"bosses\":{},\"events\":{},\"fame\":{},\"minutes\":{}",
            d.whites,
            d.bags,
            d.runs,
            d.bosses,
            d.events,
            d.fame,
            d.seconds / 60
        ));
        for (c, n) in &d.colours {
            j.push_str(&format!(",\"{}\":{n}", BAG_TYPES[*c].0));
        }
        j.push('}');
    }
    j.push('}');
}

/// Everything else the payload needs: the name and titled name, the game's items, the characters (whether a bag's
/// looter was seasonal), the version, and now.
pub struct Extra<'a> {
    pub name: String,
    pub titled: String,
    pub items: Option<&'a wbp_items::Items>,
    pub book: Option<&'a crate::collection::Book>,
    pub chars: Vec<wbp_core::characters::Char>,
    pub version: String,
    pub now: i64,
}

/// The JSON the bot gets for this account (Java `Leaderboard.payload`), or None when there's nothing to send yet.
pub fn payload(account: &str, mine: &dyn Fn(&str) -> bool, l: &Logs, x: &Extra) -> Option<String> {
    if account.is_empty() || x.name.trim().is_empty() {
        return None;
    }
    let today = Utc.timestamp_opt(x.now, 0).single()?.date_naive();
    let mut days: Vec<(String, Day)> = (0..=8)
        .rev()
        .map(|i| ((today - Duration::days(i)).to_string(), Day::default()))
        .collect();
    let first_day = (today - Duration::days(8))
        .and_hms_opt(0, 0, 0)?
        .and_utc()
        .timestamp();
    let mut hours: BTreeMap<String, Day> = BTreeMap::new();
    let mut life = Day::default();
    // in the day and the hour it happened (nothing older than the first day)
    let slots = |days: &mut Vec<(String, Day)>,
                 hours: &mut BTreeMap<String, Day>,
                 at: i64,
                 f: &dyn Fn(&mut Day)| {
        if at < first_day {
            return;
        }
        let k = day_key(at);
        if let Some(d) = days.iter_mut().find(|d| d.0 == k) {
            f(&mut d.1);
        }
        f(hours.entry(hour_key(at)).or_default());
    };
    let mut bags: Vec<Entry> = Vec::new();
    let mut white_keys: BTreeSet<String> = BTreeSet::new();
    let mut white_items: Vec<(String, String)> = Vec::new();
    let seasonal = |e: &Entry| {
        if e.seasonal >= 0 {
            return e.seasonal == 1;
        }
        e.char_id >= 0
            && x.chars
                .iter()
                .any(|c| c.account == e.account && c.char_id == e.char_id && c.seasonal)
    };
    for e in l.bags.iter().filter(|e| mine(&e.account)) {
        bags.push(e.clone());
        let ci = colour_index(e);
        let white = ci == Some(0);
        if white && white_keys.len() < 20000 {
            let key = format!("{}-{}", e.at, e.items.first().copied().unwrap_or(0));
            white_keys.insert(if seasonal(e) {
                format!("{key}s")
            } else {
                key.clone()
            });
            if let Some(it) = x.items.and_then(|i| white_item(i, e)) {
                white_items.retain(|w| w.0 != key);
                white_items.push((key, it));
                if white_items.len() > 5000 {
                    white_items.remove(0);
                }
            }
        }
        let add = |d: &mut Day| {
            d.bags += 1;
            if white {
                d.whites += 1;
            }
            if let Some(c) = ci {
                *d.colours.entry(c).or_insert(0) += 1;
            }
        };
        add(&mut life);
        slots(&mut days, &mut hours, e.at, &add);
    }
    for r in l
        .runs
        .iter()
        .filter(|r| mine(&r.account) && wbp_core::runlog::is_dungeon(&r.map))
    {
        life.runs += 1;
        slots(&mut days, &mut hours, r.at, &|d| d.runs += 1);
    }
    let events = wbp_core::fightlog::event_names();
    let kills: Vec<&wbp_core::fightlog::Dps> = l
        .dps
        .iter()
        .filter(|d| mine(&d.account) && d.killed)
        .collect();
    for k in wbp_core::fightlog::one_each(&kills, &events) {
        let ev = !wbp_core::fightlog::event_of(k, &events).is_empty();
        let boss = ev || k.kind.is_empty() || k.kind == "BOSS";
        let add = |d: &mut Day| {
            if ev {
                d.events += 1;
            }
            if boss {
                d.bosses += 1;
            }
        };
        add(&mut life);
        slots(&mut days, &mut hours, k.at, &add);
    }
    for f in l.fame.iter().filter(|f| mine(&f.account)) {
        life.fame += f.gained;
        let g = f.gained;
        slots(&mut days, &mut hours, f.end, &|d| d.fame += g);
    }
    for p in l.play.iter().filter(|p| mine(&p.account)) {
        let s = (p.end - p.start).max(0);
        life.seconds += s;
        if p.end >= first_day {
            slots(&mut days, &mut hours, p.start.max(first_day), &|d| {
                d.seconds += s
            });
        }
    }
    let badges = crate::badges::unlocked(&l.unlocks, account).len();
    let collection = match (x.book, x.items) {
        (Some(b), Some(i)) => {
            let owned: Vec<crate::collection::Sighting> = l
                .owned
                .iter()
                .filter(|o| mine(&o.account))
                .cloned()
                .collect();
            b.found(i, &bags, &owned).len()
        }
        _ => 0,
    };
    let js = wbp_post::message::json_str;
    let mut j = format!(
        "{{\"id\":{},\"name\":{}",
        js(&id_of(account)),
        js(x.name.trim())
    );
    if !x.titled.is_empty() && x.titled != x.name.trim() {
        j += &format!(",\"title\":{}", js(&x.titled));
    }
    j += &format!(",\"version\":{},\"days\":", js(&x.version));
    numbers(
        &mut j,
        &days.iter().map(|(k, d)| (k.clone(), d)).collect::<Vec<_>>(),
    );
    j += ",\"hours\":";
    numbers(
        &mut j,
        &hours
            .iter()
            .map(|(k, d)| (k.clone(), d))
            .collect::<Vec<_>>(),
    );
    let mut a = String::new();
    numbers(&mut a, &[("all".into(), &life)]);
    let inner = &a[a.find(":{").unwrap() + 2..a.len() - 2];
    j += ",\"whiteItems\":{";
    j += &white_items
        .iter()
        .map(|(k, v)| format!("\"{k}\":\"{v}\""))
        .collect::<Vec<_>>()
        .join(",");
    j += "},\"whiteBags\":[";
    j += &white_keys
        .iter()
        .map(|k| format!("\"{k}\""))
        .collect::<Vec<_>>()
        .join(",");
    j += &format!("],\"all\":{{{inner},\"badges\":{badges},\"collection\":{collection}}}}}");
    Some(j)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_and_ids() {
        assert_eq!(
            stats_url("https://bot.example.com/recap?key=abcdefgh12").as_deref(),
            Some("https://bot.example.com/pup/stats?key=abcdefgh12")
        );
        assert_eq!(stats_url("https://discord.com/api/webhooks/1/x"), None);
        assert_eq!(id_of("acc").len(), 16);
    }
}
