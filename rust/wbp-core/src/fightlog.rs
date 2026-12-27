//! The fight files the Java pup keeps: `fights-log.txt` (every board in full, one JSON line each: `FightLog`) and
//! `dps-log.txt` (your line on each boss: `History.Dps`), read and written the same way so both pups share them.

use std::path::Path;

use serde_json::{json, Map, Value};

use crate::dps::{Board, Kind, Row};

/// One saved fight.
#[derive(Debug, Clone, PartialEq)]
pub struct Fight {
    /// when it ended (ms)
    pub at: i64,
    pub account: String,
    pub map: String,
    pub board: Board,
}

/// A board as its `fights-log.txt` line.
pub fn line(f: &Fight) -> String {
    let b = &f.board;
    let mut o = Map::new();
    o.insert("at".into(), json!(f.at));
    o.insert("acc".into(), json!(f.account));
    o.insert("map".into(), json!(f.map));
    o.insert("title".into(), json!(b.title));
    o.insert("kind".into(), json!(b.kind.java_name()));
    o.insert("killed".into(), json!(b.killed));
    o.insert("sec".into(), json!(b.seconds));
    o.insert("total".into(), json!(b.total));
    o.insert("maxHp".into(), json!(b.max_hp));
    if b.taken_dmg >= 0 {
        o.insert("td".into(), json!(b.taken_dmg));
        o.insert("th".into(), json!(b.taken_hits));
    }
    if b.has_guard {
        o.insert("guard".into(), json!(true));
    }
    if !b.keys.is_empty() {
        o.insert("keys".into(), json!(b.keys));
    }
    if !b.key_map.is_empty() {
        o.insert("km".into(), json!(b.key_map));
    }
    if b.enemy_type > 0 {
        o.insert("et".into(), json!(b.enemy_type));
    }
    let rows: Vec<Value> = b
        .rows
        .iter()
        .map(|r| {
            let mut j = Map::new();
            j.insert("n".into(), json!(r.name));
            if r.you {
                j.insert("y".into(), json!(true));
            }
            j.insert("d".into(), json!(r.damage));
            j.insert("p".into(), json!(r.percent));
            j.insert("s".into(), json!(r.dps));
            if r.class_type > 0 {
                j.insert("c".into(), json!(r.class_type));
            }
            if r.skin > 0 {
                j.insert("sk".into(), json!(r.skin));
            }
            if r.tex1 != 0 {
                j.insert("t1".into(), json!(r.tex1));
            }
            if r.tex2 != 0 {
                j.insert("t2".into(), json!(r.tex2));
            }
            if let Some(g) = &r.gear {
                j.insert("g".into(), json!(g));
            }
            if let Some(g) = &r.gear_data {
                j.insert("gd".into(), json!(g));
            }
            if r.gone_ms > 0 {
                j.insert("gone".into(), json!(r.gone_ms));
                if r.died {
                    j.insert("died".into(), json!(true));
                }
            }
            if r.taken_dmg >= 0 {
                j.insert("td".into(), json!(r.taken_dmg));
                j.insert("th".into(), json!(r.taken_hits));
            }
            if r.hits > 0 {
                j.insert("hc".into(), json!(r.hits));
            }
            if r.guard_hits > 0 {
                j.insert("gh".into(), json!(r.guard_hits));
                j.insert("gdm".into(), json!(r.guard_dmg));
            }
            Value::Object(j)
        })
        .collect();
    o.insert("rows".into(), Value::Array(rows));
    Value::Object(o).to_string()
}

fn i64_of(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))
}

/// A `fights-log.txt` line (none if it isn't one).
pub fn parse(l: &str) -> Option<Fight> {
    let o: Value = serde_json::from_str(l).ok()?;
    let g = |k: &str| o.get(k);
    let mut rows = Vec::new();
    for j in g("rows")?.as_array()? {
        let h = |k: &str| j.get(k);
        let mut r = Row {
            name: h("n")?.as_str()?.to_string(),
            you: h("y").and_then(Value::as_bool).unwrap_or(false),
            damage: i64_of(h("d")?)?,
            percent: h("p")?.as_f64()?,
            dps: h("s")?.as_f64()?,
            taken_dmg: -1,
            taken_hits: -1,
            class_type: -1,
            skin: -1,
            ..Default::default()
        };
        if let Some(v) = h("c").and_then(i64_of) {
            r.class_type = v as i32;
        }
        if let Some(v) = h("sk").and_then(i64_of) {
            r.skin = v as i32;
        }
        r.tex1 = h("t1").and_then(i64_of).unwrap_or(0) as i32;
        r.tex2 = h("t2").and_then(i64_of).unwrap_or(0) as i32;
        r.gear = h("g")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(i64_of).map(|v| v as i32).collect());
        r.gear_data = h("gd").and_then(Value::as_array).map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect()
        });
        if let Some(v) = h("gone").and_then(i64_of) {
            r.gone_ms = v;
            r.died = h("died").and_then(Value::as_bool).unwrap_or(false);
        }
        if let Some(v) = h("td").and_then(i64_of) {
            r.taken_dmg = v;
            r.taken_hits = h("th").and_then(i64_of).unwrap_or(0);
        }
        // all their hits (Java 2.34.74), -1 for fights saved before
        r.hits = h("hc").and_then(i64_of).unwrap_or(-1);
        if let Some(v) = h("gh").and_then(i64_of) {
            r.guard_hits = v;
            r.guard_dmg = h("gdm").and_then(i64_of).unwrap_or(0);
        }
        rows.push(r);
    }
    let at = i64_of(g("at")?)?;
    let map = g("map").and_then(Value::as_str).unwrap_or("").to_string();
    let b = Board {
        kind: Kind::of_java(g("kind").and_then(Value::as_str).unwrap_or("")),
        taken_dmg: g("td").and_then(i64_of).unwrap_or(-1),
        taken_hits: g("th").and_then(i64_of).unwrap_or(-1),
        has_guard: g("guard").is_some(),
        title: g("title")?.as_str()?.to_string(),
        max_hp: i64_of(g("maxHp")?)? as i32,
        seconds: g("sec")?.as_f64()?,
        killed: g("killed")?.as_bool()?,
        total: i64_of(g("total")?)?,
        rows,
        saved_early: false,
        end_ms: at,
        keys: g("keys").and_then(Value::as_str).unwrap_or("").to_string(),
        key_map: g("km")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        enemy_type: g("et").and_then(i64_of).unwrap_or(-1) as i32,
        map: map.clone(),
    };
    Some(Fight {
        at,
        account: g("acc").and_then(Value::as_str).unwrap_or("").to_string(),
        map,
        board: b,
    })
}

pub fn read_fights(path: &Path) -> Vec<Fight> {
    std::fs::read_to_string(path)
        .map(|t| t.lines().filter_map(parse).collect())
        .unwrap_or_default()
}

/// Your line on one boss (`dps-log.txt`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dps {
    /// Unix seconds
    pub at: i64,
    pub account: String,
    pub map: String,
    pub boss: String,
    pub damage: i64,
    /// your % of its damage
    pub share: f64,
    pub rank: i32,
    pub players: i32,
    pub killed: bool,
    /// BOSS, MINIBOSS, OTHER, or "" for old lines
    pub kind: String,
    pub seconds: f64,
}

fn clean(s: &str) -> String {
    s.replace('|', "/").replace('\n', " ")
}

impl Dps {
    pub fn line(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{:.1}|{}|{}|{}|{}|{:.1}",
            self.at,
            clean(&self.account),
            clean(&self.map),
            clean(&self.boss),
            self.damage,
            self.share,
            self.rank,
            self.players,
            if self.killed { 1 } else { 0 },
            self.kind,
            self.seconds
        )
    }

    pub fn parse(l: &str) -> Option<Dps> {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 8 {
            return None;
        }
        let mut d = Dps {
            at: f[0].parse().ok()?,
            account: f[1].into(),
            map: f[2].into(),
            boss: f[3].into(),
            damage: f[4].parse().ok()?,
            share: f[5].parse().ok()?,
            rank: f[6].parse().ok()?,
            players: f[7].parse().ok()?,
            killed: true,
            ..Default::default()
        };
        if f.len() > 10 {
            d.killed = f[8] == "1";
            d.kind = f[9].into();
            d.seconds = f[10].parse().ok()?;
        }
        Some(d)
    }
}

pub fn read_dps(path: &Path) -> Vec<Dps> {
    std::fs::read_to_string(path)
        .map(|t| t.lines().filter_map(Dps::parse).collect())
        .unwrap_or_default()
}

fn append(path: &Path, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        for l in lines {
            let _ = writeln!(f, "{l}");
        }
    }
}

/// Saves a finished run's boards (or a realm boss that just died) to both files, as `History.addRun` and
/// `FightLog.add`: your line on each board, and each board in full.
pub fn save_run(
    dir: &Path,
    account: &str,
    map: &str,
    start_ms: i64,
    boards: &[Board],
    now_ms: i64,
) {
    let (mut dps, mut fights) = (Vec::new(), Vec::new());
    for b in boards {
        if b.kind == Kind::WholeRun || b.saved_early {
            continue;
        }
        for (i, r) in b.rows.iter().enumerate().filter(|(_, r)| r.you) {
            dps.push(
                Dps {
                    at: (if b.end_ms > 0 { b.end_ms } else { start_ms }) / 1000,
                    account: account.into(),
                    map: map.into(),
                    boss: b.title.clone(),
                    damage: r.damage,
                    share: r.percent,
                    rank: i as i32 + 1,
                    players: b.rows.len() as i32,
                    killed: b.killed,
                    kind: b.kind.java_name().into(),
                    seconds: b.seconds,
                }
                .line(),
            );
        }
        if !b.rows.is_empty() {
            fights.push(line(&Fight {
                at: if b.end_ms > 0 { b.end_ms } else { now_ms },
                account: account.into(),
                map: map.into(),
                board: b.clone(),
            }));
        }
    }
    append(&dir.join("dps-log.txt"), &dps);
    append(&dir.join("fights-log.txt"), &fights);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dps_line_as_the_java_writes_it() {
        let l = "1765000000|acc|Lost Halls|Marble Colossus|123456|33.3|1|5|1|BOSS|95.2";
        let d = Dps::parse(l).unwrap();
        assert_eq!(d.line(), l);
        let old = Dps::parse("1|a|m|b|5|1.0|2|3").unwrap();
        assert!(old.killed && old.kind.is_empty());
    }

    #[test]
    fn a_fight_line_as_gson_writes_it_reads_back() {
        // a line as the Java pup wrote it (Gson: doubles with ".0", big ones as 1.0E7)
        let java = r#"{"at":1765000000123,"acc":"acc","map":"Lost Halls","title":"Marble Colossus","kind":"BOSS","killed":true,"sec":95.25,"total":1.0E7,"maxHp":5000000,"td":1200,"th":7,"keys":"Inc: Katy","km":{"Inc":"Katy"},"et":45363,"rows":[{"n":"Sophie (you)","y":true,"d":4000000,"p":40.0,"s":42000.5,"c":782,"g":[1,2,3,-1],"gd":["","","",""],"td":300,"th":2},{"n":"Bob","d":6000000,"p":60.0,"s":63000.0,"gone":1765000000000,"died":true}]}"#;
        let f = parse(java).unwrap();
        assert_eq!(f.board.total, 10_000_000);
        assert_eq!(f.board.rows.len(), 2);
        assert!(f.board.rows[0].you && f.board.rows[1].died);
        assert_eq!(f.board.key_map.get("Inc").map(String::as_str), Some("Katy"));
        // and what Rust writes reads back the same
        assert_eq!(parse(&line(&f)).unwrap(), f);
    }
}

/// Starred and removed fights in Fights > History (Java 2.34.77, `FightMarks`), kept in fight-marks.txt as "star" or
/// "removed", a tab and the fight's key. fights-log.txt itself is never changed, so a removed fight can be put back.
#[derive(Debug, Default, Clone)]
pub struct Marks {
    pub starred: Vec<String>,
    pub removed: Vec<String>,
}

impl Marks {
    /// One fight: when it ended, the account and the board's title.
    pub fn key(f: &Fight) -> String {
        format!("{}|{}|{}", f.at, f.account, f.board.title)
    }

    pub fn load(file: &Path) -> Marks {
        let mut m = Marks::default();
        for l in std::fs::read_to_string(file).unwrap_or_default().lines() {
            let Some(tab) = l.find('\t').filter(|t| *t > 0) else {
                continue;
            };
            let (what, k) = (&l[..tab], l[tab + 1..].to_string());
            let list = match what {
                "star" => &mut m.starred,
                "removed" => &mut m.removed,
                _ => continue,
            };
            if !list.contains(&k) {
                list.push(k);
            }
        }
        m
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let mut out = String::new();
        for k in &self.starred {
            out += &format!("star\t{k}\n");
        }
        for k in &self.removed {
            out += &format!("removed\t{k}\n");
        }
        std::fs::write(file, out)
    }

    pub fn is_starred(&self, key: &str) -> bool {
        self.starred.iter().any(|k| k == key)
    }

    pub fn is_removed(&self, key: &str) -> bool {
        self.removed.iter().any(|k| k == key)
    }

    pub fn star(&mut self, key: &str, on: bool) {
        self.starred.retain(|k| k != key);
        if on {
            self.starred.push(key.to_string());
        }
    }

    pub fn remove(&mut self, key: &str, on: bool) {
        self.removed.retain(|k| k != key);
        if on {
            self.removed.push(key.to_string());
        }
    }
}

/// Newest first, or by the top player's DPS, the fight's length or how many were in it (newest first on a tie):
/// Fights > History's sort (Java 2.34.77).
pub fn sort_fights(fights: &mut [&Fight], how: usize) {
    let top = |f: &Fight| f.board.rows.iter().map(|r| r.dps).fold(0.0, f64::max);
    fights.sort_by(|a, b| {
        let by = match how {
            1 => top(b).total_cmp(&top(a)),
            2 => b.board.seconds.total_cmp(&a.board.seconds),
            3 => b.board.rows.len().cmp(&a.board.rows.len()),
            _ => std::cmp::Ordering::Equal,
        };
        by.then(b.at.cmp(&a.at))
    });
}

#[cfg(test)]
mod marks_tests {
    use super::*;

    #[test]
    fn marks_and_sorting() {
        let f = |at: i64, secs: f64, dps: f64, n: usize| Fight {
            at,
            account: "a".into(),
            map: String::new(),
            board: Board {
                title: format!("B{at}"),
                seconds: secs,
                rows: (0..n)
                    .map(|_| crate::dps::Row {
                        dps,
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            },
        };
        let all = [
            f(1, 50.0, 10.0, 3),
            f(2, 10.0, 90.0, 1),
            f(3, 30.0, 10.0, 8),
        ];
        let mut v: Vec<&Fight> = all.iter().collect();
        sort_fights(&mut v, 0);
        assert_eq!(v.iter().map(|f| f.at).collect::<Vec<_>>(), [3, 2, 1]);
        sort_fights(&mut v, 1);
        assert_eq!(v[0].at, 2);
        assert_eq!(v[1].at, 3, "a tie: newest first");
        sort_fights(&mut v, 2);
        assert_eq!(v[0].at, 1);
        sort_fights(&mut v, 3);
        assert_eq!(v[0].at, 3);
        let file = std::env::temp_dir().join(format!("wbp-marks-{}.txt", std::process::id()));
        let mut m = Marks::default();
        m.star(&Marks::key(&all[0]), true);
        m.remove(&Marks::key(&all[1]), true);
        m.save(&file).unwrap();
        let back = Marks::load(&file);
        assert!(back.is_starred("1|a|B1"));
        assert!(back.is_removed("2|a|B2"));
        let _ = std::fs::remove_file(&file);
    }
}

/// The realm events Boss Kills knows (Java `KillsPage.eventNames`, with the realm feeds off: the usual event
/// bosses), tidied for matching.
pub fn event_names() -> Vec<String> {
    crate::realm_events::DEFAULT_EVENTS
        .iter()
        .map(|n| crate::realm_events::norm(n))
        .filter(|k| k.len() >= 4 && !k.contains("chest") && !k.contains("gift"))
        .collect()
}

/// The realm event this fight was part of (its name on the event list), or "": the boss is on the list, or in the
/// realm its name has one in it ("Cube God's tentacle").
pub fn event_of(d: &Dps, events: &[String]) -> String {
    let n = crate::realm_events::norm(&d.boss);
    if events.contains(&n) {
        return n;
    }
    if crate::realm_events::norm(&d.map).contains("realm") {
        if let Some(e) = events
            .iter()
            .find(|e| e.len() >= 6 && crate::realm_events::contains_word(&n, e))
        {
            return e.clone();
        }
    }
    String::new()
}

/// One entry per kill (Java `KillsPage.oneEach`): the boss itself always counts; the extra parts of an event (a
/// god's tentacles, the towers around a boss) only when its main boss wasn't killed around the same time, and then
/// once per few minutes, so one event isn't counted several times.
pub fn one_each<'a>(kills: &[&'a Dps], events: &[String]) -> Vec<&'a Dps> {
    let mut sorted: Vec<&Dps> = kills.to_vec();
    sorted.sort_by_key(|d| d.at);
    let mut mains: std::collections::HashMap<String, Vec<i64>> = Default::default();
    for d in &sorted {
        let ev = event_of(d, events);
        if !ev.is_empty() && crate::realm_events::norm(&d.boss) == ev {
            mains
                .entry(format!("{}|{ev}", d.account))
                .or_default()
                .push(d.at);
        }
    }
    let mut out = Vec::new();
    let (mut last_part, mut last_main): (
        std::collections::HashMap<String, i64>,
        std::collections::HashMap<String, i64>,
    ) = Default::default();
    for d in sorted {
        let ev = event_of(d, events);
        if ev.is_empty() {
            out.push(d);
            continue;
        }
        let k = format!("{}|{ev}", d.account);
        if crate::realm_events::norm(&d.boss) == ev {
            // several of the same dying within seconds (the Pentaract's towers) are one event
            if last_main
                .get(&k)
                .is_some_and(|p| d.at > *p && d.at - p <= 15)
            {
                continue;
            }
            last_main.insert(k, d.at);
            out.push(d);
            continue;
        }
        if mains
            .get(&k)
            .is_some_and(|ts| ts.iter().any(|t| (t - d.at).abs() <= 180))
        {
            continue; // a part of an event whose boss is already counted
        }
        if last_part.get(&k).is_some_and(|p| d.at - p <= 180) {
            continue; // another part of the same event
        }
        last_part.insert(k, d.at);
        out.push(d);
    }
    out
}

/// Bosses hidden from Boss Kills (boss-filter.txt, one name per line, case ignored).
pub fn read_hidden(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

pub fn write_hidden(file: &Path, hidden: &[String]) {
    let mut h: Vec<String> = hidden.to_vec();
    h.sort_by_key(|s| s.to_lowercase());
    h.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    let _ = std::fs::write(file, h.join("\n") + if h.is_empty() { "" } else { "\n" });
}

#[cfg(test)]
mod kills_tests {
    use super::*;

    #[test]
    fn one_count_per_event() {
        let k = |at: i64, boss: &str| Dps {
            at,
            account: "a".into(),
            map: "Realm of the Mad God".into(),
            boss: boss.into(),
            killed: true,
            ..Default::default()
        };
        let ev = event_names();
        let all = [
            k(100, "Cube God"),
            k(105, "Cube God"),             // the same one, seconds later
            k(150, "Cube God Tentacle"),    // a part, its boss counted
            k(1000, "Pentaract Tower Eye"), // a part with no boss: counts once
            k(1050, "Pentaract Tower Eye"),
            k(2000, "Pirate King"),
        ];
        let refs: Vec<&Dps> = all.iter().collect();
        let got: Vec<i64> = one_each(&refs, &ev).iter().map(|d| d.at).collect();
        assert_eq!(got, [100, 1000, 2000]);
        assert_eq!(event_of(&all[2], &ev), "cube god");
        assert_eq!(event_of(&all[5], &ev), "");
    }
}
