//! Daily and weekly recaps (Java `Recap`): bags, best drops, runs, the luckiest dungeon, fame and time played, one
//! post per game account, built from the logs next to the app. Due at a set hour (and day, for the weekly one); if
//! the app was closed then, it goes out the next time it's open. The schedule is kept in the shared settings
//! (recap.mode, recap.day, recap.hour, recap.bags, recap.last.daily / weekly).

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Datelike, Duration, Local, TimeZone};
use wbp_core::bags::BagKind;
use wbp_core::lootlog::Entry;

use crate::badges::Logs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Daily,
    Weekly,
}

impl Period {
    pub const ALL: [Period; 2] = [Period::Daily, Period::Weekly];

    pub fn label(self) -> &'static str {
        match self {
            Period::Daily => "Daily",
            Period::Weekly => "Weekly",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Period::Daily => "daily",
            Period::Weekly => "weekly",
        }
    }

    fn days(self) -> i64 {
        match self {
            Period::Daily => 1,
            Period::Weekly => 7,
        }
    }
}

type Settings = BTreeMap<String, String>;

fn get<'a>(s: &'a Settings, k: &str, d: &'a str) -> &'a str {
    s.get(k).map(String::as_str).unwrap_or(d)
}

fn clamp(v: &str, lo: i64, hi: i64) -> i64 {
    v.trim().parse::<i64>().map_or(lo, |n| n.clamp(lo, hi))
}

/// "off", "daily", "weekly" or "both".
pub fn mode(s: &Settings) -> String {
    get(s, "recap.mode", "off").to_string()
}

/// 1 Monday ... 7 Sunday.
pub fn day(s: &Settings) -> i64 {
    clamp(get(s, "recap.day", "7"), 1, 7)
}

pub fn hour(s: &Settings) -> i64 {
    clamp(get(s, "recap.hour", "20"), 0, 23)
}

/// When the latest recap of this kind was due (it covers the day or week before), Unix seconds.
pub fn last_due(p: Period, day: i64, hour: i64, now: DateTime<Local>) -> i64 {
    let at = |d: chrono::NaiveDate| {
        Local
            .from_local_datetime(&d.and_hms_opt(hour as u32, 0, 0).unwrap())
            .earliest()
            .map_or(0, |t| t.timestamp())
    };
    let today = now.date_naive();
    let n = now.timestamp();
    match p {
        Period::Daily => {
            let t = at(today);
            if t > n {
                at(today - Duration::days(1))
            } else {
                t
            }
        }
        Period::Weekly => {
            let diff = now.weekday().number_from_monday() as i64 - day;
            let d = today - Duration::days(if diff < 0 { diff + 7 } else { diff });
            let t = at(d);
            if t > n {
                at(d - Duration::days(7))
            } else {
                t
            }
        }
    }
}

/// A link to a Discord bot's recap inbox (https://host/recap?key=... or ?code=...), which posts with buttons.
pub fn is_bot_url(url: &str) -> bool {
    let u = url.trim();
    let Some(rest) = u
        .get(..8)
        .filter(|p| p.eq_ignore_ascii_case("https://"))
        .map(|_| &u[8..])
    else {
        return false;
    };
    let Some(slash) = rest.find('/') else {
        return false;
    };
    let host = &rest[..slash];
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':')
    {
        return false;
    }
    let Some(q) = rest[slash..].strip_prefix("/recap?") else {
        return false;
    };
    if q.chars().any(char::is_whitespace) {
        return false;
    }
    q.split('&').any(|kv| {
        kv.split_once('=').is_some_and(|(k, v)| {
            (k.eq_ignore_ascii_case("key") || k.eq_ignore_ascii_case("code")) && v.len() >= 8
        })
    })
}

/// A bot recap link from a Biscuit link (https://x/pup/post?code=C becomes https://x/recap?code=C).
pub fn from_biscuit_link(link: &str) -> Option<String> {
    if !wbp_post::message::is_biscuit_link(link) {
        return None;
    }
    let t = link.trim();
    let p = t.find("/pup/post?")?;
    let q = &t[p + "/pup/post?".len()..];
    let code = q.split('&').find_map(|kv| kv.strip_prefix("code="))?;
    let code: String = code
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    (!code.is_empty()).then(|| format!("{}/recap?code={code}", &t[..p]))
}

/// Where recaps go: made from the Biscuit link, else a saved recap link ("" if neither).
pub fn link(s: &Settings) -> String {
    let h: HashMap<String, String> = s.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    if let Some(b) = wbp_post::links::biscuit_link_in(&h).and_then(|b| from_biscuit_link(&b)) {
        return b;
    }
    let u = get(s, "recap.url", "").trim().to_string();
    if wbp_post::message::is_valid_url(&u) || is_bot_url(&u) {
        u
    } else {
        String::new()
    }
}

/// The bot for the friends leaderboard: from the Biscuit link, else a saved bot recap link.
pub fn bot_link(s: &Settings) -> String {
    let l = link(s);
    if is_bot_url(&l) {
        l
    } else {
        String::new()
    }
}

/// Which recaps are due now, and the settings to save (Java `Recap.tick`): a recap just turned on goes out at its
/// next due time.
pub fn due(s: &mut Settings, now: DateTime<Local>) -> Vec<(Period, i64)> {
    let m = mode(s);
    if m == "off" || link(s).is_empty() {
        return Vec::new();
    }
    let (d, h) = (day(s), hour(s));
    let mut out = Vec::new();
    for p in Period::ALL {
        if !(m == "both" || m == p.key()) {
            continue;
        }
        let due = last_due(p, d, h, now);
        let key = format!("recap.last.{}", p.key());
        match s.get(&key) {
            None => {
                s.insert(key, due.to_string());
            }
            Some(last) => {
                if last.trim().parse::<i64>().unwrap_or(0) < due {
                    out.push((p, due));
                    s.insert(key, due.to_string());
                }
            }
        }
    }
    out
}

pub const COLOURS: [BagKind; 7] = [
    BagKind::White,
    BagKind::Red,
    BagKind::Orange,
    BagKind::Gold,
    BagKind::Egg,
    BagKind::Blue,
    BagKind::Cyan,
];

/// The bag colours in the recap (recap.bags; white, red and orange unless changed).
pub fn bag_filter(s: &Settings) -> Vec<BagKind> {
    let v = get(s, "recap.bags", "white,red,orange").to_lowercase();
    let on: Vec<&str> = v.split(',').map(str::trim).collect();
    COLOURS
        .into_iter()
        .filter(|c| on.contains(&c.name().to_lowercase().as_str()))
        .collect()
}

pub fn set_bag_filter(s: &mut Settings, on: &[BagKind]) {
    let names: Vec<String> = COLOURS
        .iter()
        .filter(|c| on.contains(c))
        .map(|c| c.name().to_lowercase())
        .collect();
    s.insert("recap.bags".into(), names.join(","));
}

fn colour(e: &Entry) -> Option<BagKind> {
    e.kind.map(|k| k.colour())
}

fn acct<'a>(a: &'a str, legacy: &'a str) -> &'a str {
    if a.is_empty() {
        legacy
    } else {
        a
    }
}

fn within(t: i64, start: i64, end: i64) -> bool {
    t >= start && t < end
}

/// Every account with something to report in the window.
pub fn accounts(l: &Logs, start: i64, end: i64, legacy: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |a: &str| {
        if !a.is_empty() && !out.iter().any(|x| x == a) {
            out.push(a.to_string());
        }
    };
    l.bags
        .iter()
        .filter(|e| within(e.at, start, end))
        .for_each(|e| add(acct(&e.account, legacy)));
    l.runs
        .iter()
        .filter(|r| within(r.at, start, end))
        .for_each(|r| add(acct(&r.account, legacy)));
    l.play
        .iter()
        .filter(|p| p.within(start, end) > 0)
        .for_each(|p| add(acct(&p.account, legacy)));
    l.fame
        .iter()
        .filter(|f| within(f.start, start, end))
        .for_each(|f| add(acct(&f.account, legacy)));
    if out.is_empty()
        && (l.bags.iter().any(|e| within(e.at, start, end))
            || l.fame.iter().any(|f| within(f.start, start, end)))
    {
        out.push(String::new()); // nothing tied to an account: one recap for everything
    }
    out
}

/// One bag in the pictures.
#[derive(Debug, Clone)]
pub struct PictureBag {
    pub kind: BagKind,
    pub title: String,
    /// item and its rarity (0 none .. 4 divine)
    pub items: Vec<(i32, i32)>,
}

/// A recap: its text, and the bags for its pictures (best first).
#[derive(Debug, Clone)]
pub struct Built {
    pub text: String,
    pub bags: Vec<PictureBag>,
    /// how many bags had items (more than the pictures show when there are lots)
    pub picked: usize,
}

pub const MAX_PAGES: usize = 10;
pub const MAX_BAGS: usize = 60;
pub const MAX_UPLOAD: usize = 7 * 1024 * 1024;

fn played(secs: i64) -> String {
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    if h > 0 {
        format!("{h} h {m} m")
    } else {
        format!("{m} m")
    }
}

fn pick(whites: i64, runs: i64, divines: i64) -> String {
    if divines > 0 {
        "*howls at the moon* a DIVINE item!! best pup ever ✨".into()
    } else if whites >= 5 {
        format!("*happy howl* {whites} white bags, what a haul!! 🐾")
    } else if whites >= 1 {
        format!(
            "*wags tail* {} fetched~ good pup! 🦴",
            if whites == 1 {
                "a white bag".to_string()
            } else {
                format!("{whites} white bags")
            }
        )
    } else if runs >= 10 {
        "*sad puppy eyes* no whites this time... next one for sure! 🐶".into()
    } else {
        "*yawns and stretches* a quiet one~ 🐾".into()
    }
}

/// Everything a recap needs that isn't the logs: the account's name (with its title), the game's items for the
/// Collection, and which dungeons never drop whites.
pub struct Extra<'a> {
    pub name: String,
    pub titled: String,
    pub items: Option<&'a wbp_items::Items>,
    pub book: Option<&'a crate::collection::Book>,
    pub skip: std::collections::HashSet<String>,
}

/// The recap for one account (Java `Recap.build`); None when there's nothing to say.
#[allow(clippy::too_many_arguments)]
pub fn build(
    p: Period,
    start: i64,
    end: i64,
    account: &str,
    legacy: &str,
    shown: &[BagKind],
    bot: bool,
    l: &Logs,
    x: &Extra,
) -> Option<Built> {
    let mine = |a: &str| acct(a, legacy) == account;
    // bags
    let mut bags: Vec<(BagKind, i64)> = COLOURS.iter().map(|c| (*c, 0)).collect();
    let mut picked: Vec<&Entry> = Vec::new();
    let mut rarities = [0i64; 5];
    let mut whites_by: Vec<(String, i64)> = Vec::new();
    let mut whites = 0;
    for e in l
        .bags
        .iter()
        .filter(|e| within(e.at, start, end) && mine(&e.account))
    {
        let c = colour(e);
        if c == Some(BagKind::White) {
            whites += 1;
            match whites_by.iter_mut().find(|w| w.0 == e.map) {
                Some(w) => w.1 += 1,
                None => whites_by.push((e.map.clone(), 1)),
            }
        }
        let Some(c) = c.filter(|c| shown.contains(c)) else {
            continue;
        };
        if let Some(b) = bags.iter_mut().find(|b| b.0 == c) {
            b.1 += 1;
        }
        if !e.items.is_empty() {
            picked.push(e);
        }
        if c == BagKind::White {
            for i in 0..e.items.len() {
                rarities[e.rarity.get(i).copied().unwrap_or(0).clamp(0, 4) as usize] += 1;
            }
        }
    }
    let rank = |e: &Entry| {
        COLOURS
            .iter()
            .position(|c| Some(*c) == colour(e))
            .unwrap_or(99)
    };
    let max_r = |e: &Entry| e.rarity.iter().copied().max().unwrap_or(0);
    picked.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then(max_r(b).cmp(&max_r(a)))
            .then(a.at.cmp(&b.at))
    });
    // runs
    let mut runs_by: Vec<(String, i64)> = Vec::new();
    let mut runs = 0;
    for r in l
        .runs
        .iter()
        .filter(|r| within(r.at, start, end) && mine(&r.account))
    {
        runs += 1;
        match runs_by.iter_mut().find(|w| w.0 == r.map) {
            Some(w) => w.1 += 1,
            None => runs_by.push((r.map.clone(), 1)),
        }
    }
    // fame, time played, the name and classes
    let (mut fame, mut played_secs, mut best_rate) = (0i64, 0i64, 0i64);
    let mut best_area: Option<String> = None;
    let mut name = String::new();
    let mut class_time: Vec<(String, i64)> = Vec::new();
    let add_class =
        |v: &mut Vec<(String, i64)>, c: &str, s: i64| match v.iter_mut().find(|x| x.0 == c) {
            Some(x) => x.1 += s,
            None => v.push((c.to_string(), s)),
        };
    for f in l
        .fame
        .iter()
        .filter(|f| within(f.start, start, end) && mine(&f.account))
    {
        fame += f.gained;
        let secs = (f.end - f.start).max(0);
        played_secs += secs;
        if !f.character.is_empty() {
            name = f.character.clone();
        }
        if !f.class.is_empty() {
            add_class(&mut class_time, &f.class, secs);
        }
        if secs >= 300 && f.gained > 0 {
            let rate = (f.gained as f64 / (secs as f64 / 3600.0)).round() as i64;
            if rate > best_rate {
                best_rate = rate;
                best_area = Some(f.area.clone());
            }
        }
    }
    if name.is_empty() {
        name = x.name.clone();
    }
    if !x.titled.is_empty() && (name.is_empty() || x.titled.starts_with(&name)) {
        name = x.titled.clone();
    }
    let mut logged = 0;
    let mut logged_class: Vec<(String, i64)> = Vec::new();
    for pl in l.play.iter().filter(|pl| mine(&pl.account)) {
        let secs = pl.within(start, end);
        if secs <= 0 {
            continue;
        }
        logged += secs;
        if !pl.class.is_empty() {
            add_class(&mut logged_class, &pl.class, secs);
        }
    }
    if logged > 0 {
        played_secs = logged;
        class_time = logged_class;
    }
    let bag_total: i64 = bags.iter().map(|b| b.1).sum();
    if bag_total == 0 && whites == 0 && runs == 0 && fame == 0 && played_secs < 60 {
        return None;
    }
    // the bags for the pictures
    let fmt = if p == Period::Daily {
        "%-I:%M %p"
    } else {
        "%a %-I:%M %p"
    };
    let pics: Vec<PictureBag> = picked
        .iter()
        .take(MAX_BAGS)
        .map(|e| {
            let at = Local
                .timestamp_opt(e.at, 0)
                .single()
                .map(|t| t.format(fmt).to_string().to_lowercase())
                .unwrap_or_default();
            PictureBag {
                kind: colour(e).unwrap_or(BagKind::White),
                title: format!("{}  ·  {at}", e.map),
                items: e
                    .items
                    .iter()
                    .enumerate()
                    .map(|(k, &id)| (id, e.rarity.get(k).copied().unwrap_or(0).clamp(0, 4)))
                    .collect(),
            }
        })
        .collect();
    // the post
    let day_of = |t: i64| {
        Local
            .timestamp_opt(t, 0)
            .single()
            .unwrap_or_else(Local::now)
    };
    let (from, to) = (day_of(start), day_of(end - 1));
    let when = if p == Period::Daily {
        to.format("%A %-d %b").to_string()
    } else {
        format!("{} to {}", from.format("%-d %b"), to.format("%-d %b"))
    };
    let mut sb = String::new();
    sb += &format!(
        "## 🐶 {} recap{}\n",
        p.label(),
        if name.is_empty() {
            String::new()
        } else {
            format!(" · {name}")
        }
    );
    sb += &format!("-# {when}\n");
    if !class_time.is_empty() {
        let mut cs = class_time.clone();
        cs.sort_by_key(|c| std::cmp::Reverse(c.1));
        let parts: Vec<String> = cs
            .iter()
            .map(|(c, s)| {
                if *s >= 60 {
                    format!("{c} ({})", played(*s))
                } else {
                    c.clone()
                }
            })
            .collect();
        sb += &format!("🧙 **Played as:** {}\n", parts.join(", "));
    }
    let bag_parts: Vec<String> = bags
        .iter()
        .filter(|b| b.1 > 0)
        .map(|(c, n)| format!("{n} {}", c.name().to_lowercase()))
        .collect();
    let rp: Vec<String> = (1..=4)
        .rev()
        .filter(|&r| rarities[r] > 0)
        .map(|r| {
            format!(
                "{} {}",
                rarities[r],
                wbp_core::enchant::Rarity::ALL[r].label()
            )
        })
        .collect();
    let rar = if rp.is_empty() {
        String::new()
    } else {
        format!(" (white bag items: {})", rp.join(", "))
    };
    sb += &format!(
        "🎒 **Bags:** {}{rar}\n",
        if bag_parts.is_empty() {
            "none".to_string()
        } else {
            bag_parts.join(", ")
        }
    );
    if runs > 0 {
        let mut rs = runs_by.clone();
        rs.sort_by_key(|r| std::cmp::Reverse(r.1));
        let top: Vec<String> = rs
            .iter()
            .take(3)
            .map(|(m, n)| format!("{m} ×{n}"))
            .collect();
        sb += &format!("🏰 **Runs:** {runs} (most played: {})\n", top.join(", "));
        let mut lucky: Option<(f64, String)> = None;
        for (m, w) in &whites_by {
            let Some(r) = runs_by
                .iter()
                .find(|r| r.0 == *m)
                .map(|r| r.1)
                .filter(|r| *r > 0)
            else {
                continue;
            };
            let per = r as f64 / *w as f64;
            if per >= 1.0 && lucky.as_ref().is_none_or(|l| per < l.0) {
                lucky = Some((per, m.clone()));
            }
        }
        if let Some((per, m)) = lucky {
            let n = if per == per.round() {
                format!("{}", per as i64)
            } else {
                format!("{per:.1}")
            };
            sb += &format!(
                "🍀 **Luckiest dungeon:** 1 white per {n} {m}{}\n",
                if per == 1.0 { " run" } else { " runs" }
            );
        }
    }
    // new for the collection: items looted for the first time ever in this period
    if let (Some(book), Some(items)) = (x.book, x.items) {
        let mine_all: Vec<Entry> = l
            .bags
            .iter()
            .filter(|e| mine(&e.account) && e.at < end)
            .cloned()
            .collect();
        let mut fresh: Vec<String> = book
            .found(items, &mine_all, &[])
            .iter()
            .filter(|(_, f)| within(f.first, start, end))
            .map(|(i, _)| book.items[*i].name.clone())
            .collect();
        if !fresh.is_empty() {
            fresh.sort();
            let more = if fresh.len() > 6 {
                format!(", +{} more", fresh.len() - 6)
            } else {
                String::new()
            };
            sb += &format!(
                "📖 **New for your collection:** {} ({}{more})\n",
                fresh.len(),
                fresh[..fresh.len().min(6)].join(", ")
            );
        }
    }
    // dry streaks (from all of this account's runs, not just this period)
    {
        let all_runs: Vec<wbp_core::runlog::Run> = l
            .runs
            .iter()
            .filter(|r| mine(&r.account) && r.at < end)
            .cloned()
            .collect();
        let all_bags: Vec<Entry> = l
            .bags
            .iter()
            .filter(|e| mine(&e.account) && e.at < end)
            .cloned()
            .collect();
        let streaks = wbp_core::drystreak::compute(&all_runs, &all_bags, &x.skip);
        let mut broke: Option<(i64, String)> = None;
        for st in streaks.iter().filter(|s| !s.map.is_empty()) {
            for &(at, n) in &st.broken {
                if within(at, start, end) && broke.as_ref().is_none_or(|b| n > b.0) {
                    broke = Some((n, st.map.clone()));
                }
            }
        }
        if let Some((n, m)) = broke.filter(|b| b.0 >= 5) {
            sb += &format!("🎉 **Streak broken:** a white after {n} runs of {m}\n");
        }
        if let Some(st) = wbp_core::drystreak::worst(&streaks)
            .into_iter()
            .find(|s| runs_by.iter().any(|r| r.0 == s.map) && s.current >= 5)
        {
            sb += &format!(
                "🏜️ **Dry streak:** {} runs of {} without a white{}\n",
                st.current,
                st.map,
                if st.is_record() {
                    " (longest yet!)"
                } else {
                    ""
                }
            );
        }
    }
    if fame > 0 {
        sb += &format!("🏆 **Fame:** +{}", crate::fame_dungeons::thousands(fame));
        if played_secs >= 600 {
            sb += &format!(
                " (about {} per hour)",
                crate::fame_dungeons::thousands(
                    (fame as f64 / (played_secs as f64 / 3600.0)).round() as i64
                )
            );
        }
        if let Some(a) = &best_area {
            sb += &format!(", best run {a}");
        }
        sb.push('\n');
    }
    if played_secs >= 60 {
        sb += &format!("⏱️ **Played:** {}\n", played(played_secs));
    }
    // (the Loot line and the closing bark are added by `finish`, once it's known how many pictures there are)
    let _ = bot;
    Some(Built {
        text: sb,
        bags: pics,
        picked: picked.len(),
    })
}

/// The post's JSON once the pictures are made: the Loot line, the bark, as plain text so the pictures sit under it.
#[allow(clippy::too_many_arguments)]
pub fn finish(
    b: &Built,
    pictures: usize,
    shown_bags: usize,
    bot: bool,
    l: &Logs,
    start: i64,
    end: i64,
    account: &str,
    legacy: &str,
) -> String {
    let mut sb = b.text.clone();
    if pictures > 0 {
        sb += &format!(
            "📸 **Loot:** {}",
            if shown_bags == 1 {
                "1 bag".to_string()
            } else {
                format!("{shown_bags} bags")
            }
        );
        if b.picked > shown_bags {
            sb += &format!(" (the best {shown_bags} of {})", b.picked);
        }
        if pictures > 1 {
            sb += if bot {
                ". Use ◀ ▶ under the picture to flip through"
            } else {
                ". Click a picture, then use the arrows to flip through"
            };
        }
        sb.push('\n');
    }
    let mine = |a: &str| acct(a, legacy) == account;
    let bags: Vec<&Entry> = l
        .bags
        .iter()
        .filter(|e| within(e.at, start, end) && mine(&e.account))
        .collect();
    let whites = bags
        .iter()
        .filter(|e| colour(e) == Some(BagKind::White))
        .count() as i64;
    let divines = bags
        .iter()
        .filter(|e| colour(e) == Some(BagKind::White))
        .map(|e| {
            (0..e.items.len())
                .filter(|&i| e.rarity.get(i).copied().unwrap_or(0) >= 4)
                .count() as i64
        })
        .sum();
    let runs = l
        .runs
        .iter()
        .filter(|r| within(r.at, start, end) && mine(&r.account))
        .count() as i64;
    sb += &format!("\n{}", pick(whites, runs, divines));
    let mut text = sb.trim().to_string();
    if text.chars().count() > 1990 {
        text = text.chars().take(1990).collect::<String>() + "…";
    }
    format!(
        "{{\"username\":{},\"allowed_mentions\":{{\"parse\":[]}},\"content\":{}}}",
        wbp_post::message::json_str(&wbp_core::app_name::get()),
        wbp_post::message::json_str(&text)
    )
}

/// The bags split across at most 10 pictures (several to a picture when there are lots): page sizes.
pub fn pages(n: usize) -> (usize, usize) {
    if n == 0 {
        return (1, 0);
    }
    let per = n.div_ceil(MAX_PAGES).max(1);
    (per, n.div_ceil(per))
}

/// A post: its JSON, and its pictures (name, PNG).
pub type Post = (String, Vec<(String, Vec<u8>)>);

/// The recap posts for the period ending at `end` (one per account): JSON and pictures, ready to send.
pub fn posts(
    p: Period,
    end: i64,
    s: &Settings,
    dir: &std::path::Path,
    game: Option<&wbp_items::GameFiles>,
) -> Vec<Post> {
    let start = end - p.days() * 86_400;
    let legacy = get(s, "accounts.legacyOwner", "").to_string();
    let bot = is_bot_url(&link(s));
    let shown = bag_filter(s);
    let l = Logs::read(dir);
    let book = game.map(|g| crate::collection::Book::of(&g.items));
    let names = wbp_core::history::read_names(&dir.join("names.txt"));
    let skip = wbp_core::drystreak::skip_list(get(s, "dryStreak.skip", ""));
    let mut out = Vec::new();
    for account in accounts(&l, start, end, &legacy) {
        let (name, titled) = match names.iter().find(|n| n.0 == account) {
            Some((_, raw, codes)) => {
                let n = wbp_core::history::clean_name(raw);
                let t = game
                    .map(|g| crate::titles::titled(&n, codes, &g.items))
                    .unwrap_or_else(|| n.clone());
                (n, t)
            }
            None => (String::new(), String::new()),
        };
        let x = Extra {
            name,
            titled,
            items: game.map(|g| &g.items),
            book: book.as_ref(),
            skip: skip.clone(),
        };
        let Some(b) = build(p, start, end, &account, &legacy, &shown, bot, &l, &x) else {
            continue;
        };
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        if let Some(g) = game {
            let (per, n) = pages(b.bags.len());
            // the items as the bag cards show them
            let posts: Vec<Vec<wbp_post::message::PostItem>> = b
                .bags
                .iter()
                .map(|bag| {
                    bag.items
                        .iter()
                        .map(|&(id, r)| {
                            let info = g.items.info(id);
                            wbp_post::message::PostItem {
                                id,
                                name: info.name.clone(),
                                badge: info.badge.clone(),
                                enchant: wbp_core::enchant::Rarity::ALL[r as usize],
                                shiny: false,
                            }
                        })
                        .collect()
                })
                .collect();
            let sprites: Vec<Vec<Option<std::sync::Arc<wbp_items::Sprite>>>> = b
                .bags
                .iter()
                .map(|bag| bag.items.iter().map(|&(id, _)| g.sprite(id)).collect())
                .collect();
            let bag_sprites: Vec<Option<std::sync::Arc<wbp_items::Sprite>>> = b
                .bags
                .iter()
                .map(|bag| g.sprite(bag.kind.object_type()))
                .collect();
            let cards: Vec<wbp_post::card::RecapBag> = b
                .bags
                .iter()
                .enumerate()
                .map(|(k, bag)| wbp_post::card::RecapBag {
                    bag: bag_sprites[k].as_deref(),
                    colour: bag.kind.color(),
                    title: bag.title.clone(),
                    items: posts[k]
                        .iter()
                        .zip(&sprites[k])
                        .map(|(i, sp)| wbp_post::card::CardItem {
                            item: i,
                            rarity: g.items.info(i.id).rarity,
                            sprite: sp.as_deref(),
                        })
                        .collect(),
                })
                .collect();
            for pg in 0..n {
                let part = &cards[pg * per..((pg + 1) * per).min(cards.len())];
                match wbp_post::card::recap_png(part, pg + 1, n) {
                    Some(png) => files.push((format!("loot-{}.png", pg + 1), png)),
                    None => {
                        files.clear(); // no item pictures (the game files have none)
                        break;
                    }
                }
            }
            // well under Discord's upload limit: the last pictures go if needed
            let mut total = 0;
            files.retain(|f| {
                let keep = total + f.1.len() <= MAX_UPLOAD;
                if keep {
                    total += f.1.len();
                }
                keep
            });
        }
        let shown_bags = if files.is_empty() { 0 } else { b.bags.len() };
        let json = finish(
            &b,
            files.len(),
            shown_bags,
            bot,
            &l,
            start,
            end,
            &account,
            &legacy,
        );
        out.push((json, files));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_times() {
        let now = Local.with_ymd_and_hms(2026, 12, 27, 21, 30, 0).unwrap(); // a Sunday
        let at = |d: u32, h: u32| {
            Local
                .with_ymd_and_hms(2026, 12, d, h, 0, 0)
                .unwrap()
                .timestamp()
        };
        assert_eq!(last_due(Period::Daily, 7, 20, now), at(27, 20));
        assert_eq!(last_due(Period::Daily, 7, 22, now), at(26, 22));
        assert_eq!(last_due(Period::Weekly, 7, 20, now), at(27, 20));
        assert_eq!(last_due(Period::Weekly, 7, 22, now), at(20, 22));
        assert_eq!(last_due(Period::Weekly, 1, 9, now), at(21, 9));
        let mut s = Settings::new();
        s.insert("recap.mode".into(), "both".into());
        s.insert(
            "recap.url".into(),
            "https://bot.example.com/recap?key=abcdefgh12".into(),
        );
        assert!(due(&mut s, now).is_empty()); // just turned on: from the next one
        assert!(s.contains_key("recap.last.daily"));
        assert!(due(&mut s, now + Duration::days(1))
            .iter()
            .any(|d| d.0 == Period::Daily));
    }

    #[test]
    fn links() {
        assert_eq!(
            from_biscuit_link("https://biscuit.example.com/pup/post?code=abcDEF12").as_deref(),
            Some("https://biscuit.example.com/recap?code=abcDEF12")
        );
        assert!(is_bot_url(
            "https://bot.example.com:8443/recap?key=12345678"
        ));
        assert!(!is_bot_url("https://bot.example.com/recap?key=123"));
        assert!(!is_bot_url("http://bot.example.com/recap?key=12345678"));
        assert_eq!(pages(25), (3, 9));
        assert_eq!(pages(5), (1, 5));
    }
}
