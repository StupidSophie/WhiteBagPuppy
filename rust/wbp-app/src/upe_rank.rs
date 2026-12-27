//! Your place on the guild's UPE leaderboard, from Biscuit (Java `UpeRank`): the bot keeps the leaderboard, the pup
//! only knows its own points. Asked through your Biscuit link (GET /pup/upe-rank?code=...&name=...) about every two
//! minutes while a contest character is set. Its answer also carries Biscuit's own scoring of the run, which is
//! what the guild scoreboard counts.

use serde_json::Value;

/// One answer from Biscuit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Info {
    pub rank: i32,
    pub of: i32,
    pub total: i32,
    pub title: String,
    pub ahead_name: String,
    pub ahead_total: i32,
    pub behind_name: String,
    pub behind_total: i32,
    /// the run Biscuit scored (character number), -1 from an older Biscuit
    pub char_id: i32,
    /// its items as [name, points, why], best first (none from an older Biscuit)
    pub items: Option<Vec<[String; 3]>>,
}

/// The UPE season Biscuit is running (start in Unix seconds, 0 if not known).
#[derive(Debug, Clone, PartialEq)]
pub struct Season {
    pub name: String,
    pub start: i64,
    pub open: bool,
}

fn num(o: &Value, k: &str) -> i32 {
    o.get(k).and_then(Value::as_i64).map_or(0, |v| v as i32)
}

fn text(o: &Value, k: &str) -> String {
    match o.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

impl Info {
    pub fn parse(o: &Value) -> Info {
        let (a, b) = (
            o.get("ahead").filter(|v| v.is_object()),
            o.get("behind").filter(|v| v.is_object()),
        );
        let items = o.get("items").and_then(Value::as_array).map(|list| {
            list.iter()
                .filter(|x| x.is_object())
                .map(|x| {
                    let mut why = text(x, "how");
                    if x.get("hand").and_then(Value::as_bool).unwrap_or(false) {
                        why = if why.is_empty() {
                            "added by hand".into()
                        } else {
                            format!("{why}, added by hand")
                        };
                    }
                    [text(x, "name"), num(x, "pts").to_string(), why]
                })
                .collect()
        });
        Info {
            rank: num(o, "rank"),
            of: num(o, "of"),
            total: num(o, "total"),
            title: text(o, "title"),
            ahead_name: a.map(|a| text(a, "name")).unwrap_or_default(),
            ahead_total: a.map_or(0, |a| num(a, "total")),
            behind_name: b.map(|b| text(b, "name")).unwrap_or_default(),
            behind_total: b.map_or(0, |b| num(b, "total")),
            char_id: o
                .get("char")
                .filter(|c| !c.is_null())
                .map_or(-1, |_| num(o, "char")),
            items,
        }
    }

    /// "2nd place · 30 behind Moonpie", "UPE leader · 12 ahead of Sophie", "Not on the board yet".
    pub fn line(&self) -> String {
        if self.rank <= 0 {
            "Not on the board yet".into()
        } else if !self.ahead_name.is_empty() {
            format!(
                "{} · {} behind {}",
                self.title,
                self.ahead_total - self.total,
                self.ahead_name
            )
        } else if !self.behind_name.is_empty() {
            format!(
                "{} · {} ahead of {}",
                self.title,
                self.total - self.behind_total,
                self.behind_name
            )
        } else {
            self.title.clone()
        }
    }

    /// Biscuit has scored this run (so its count is the one to show).
    pub fn scored(&self, char_id: i32) -> bool {
        self.items.is_some() && self.rank > 0 && self.char_id == char_id
    }
}

/// Biscuit's answer: the rank, and the season if it said.
pub fn parse(body: &str) -> Option<(Info, Option<Season>)> {
    let root: Value = serde_json::from_str(body).ok()?;
    if !root.is_object() {
        return None;
    }
    let season = root
        .get("season")
        .filter(|s| s.is_object())
        .map(|s| Season {
            name: text(s, "name"),
            start: s.get("start").and_then(Value::as_i64).unwrap_or(0),
            open: s.get("open").and_then(Value::as_bool).unwrap_or(true),
        });
    Some((Info::parse(&root), season))
}

/// Where to ask, from your Biscuit link (none without one).
pub fn url(biscuit_link: &str, name: &str) -> Option<String> {
    let (base, code) = crate::doctor::base_and_code(biscuit_link)?;
    if name.is_empty() {
        return None;
    }
    // as Java's URLEncoder: spaces as +
    let mut n = String::new();
    for b in name.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => {
                n.push(b as char)
            }
            b' ' => n.push('+'),
            _ => n.push_str(&format!("%{b:02X}")),
        }
    }
    Some(format!("{base}/pup/upe-rank?code={code}&name={n}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biscuits_answer() {
        let (i, s) = parse(r#"{"rank":2,"of":14,"total":310,"title":"2nd place","ahead":{"name":"Moonpie","total":340},"behind":null,"char":7,
            "items":[{"name":"Doom Bow","pts":120,"how":"T0 UT"},{"name":"Ring","pts":20,"hand":true}],
            "season":{"name":"Winter UPE","start":1766000000,"open":true}}"#)
        .unwrap();
        assert_eq!((i.rank, i.of, i.total, i.char_id), (2, 14, 310, 7));
        assert_eq!(i.line(), "2nd place · 30 behind Moonpie");
        assert_eq!(
            i.items.as_ref().unwrap()[1],
            ["Ring".to_string(), "20".into(), "added by hand".into()]
        );
        assert!(i.scored(7) && !i.scored(8));
        assert_eq!(s.unwrap().start, 1766000000);
        let (old, none) = parse(r#"{"rank":0}"#).unwrap();
        assert_eq!(
            (
                old.line().as_str(),
                old.char_id,
                old.items.is_none(),
                none.is_none()
            ),
            ("Not on the board yet", -1, true, true)
        );
        let lead = Info {
            rank: 1,
            title: "UPE leader".into(),
            total: 50,
            behind_name: "Sophie".into(),
            behind_total: 38,
            ..Default::default()
        };
        assert_eq!(lead.line(), "UPE leader · 12 ahead of Sophie");
        assert_eq!(
            url("https://femcore.gay/pup/post?code=ab-12", "Sir Pup").as_deref(),
            Some("https://femcore.gay/pup/upe-rank?code=ab-12&name=Sir+Pup")
        );
        assert!(url("https://discord.com/api/webhooks/1/x", "a").is_none());
    }
}
