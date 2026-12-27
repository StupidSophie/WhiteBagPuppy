//! Realm events (Java `EventTracker`, Alerts > Realm events, 2.34.63): Cube God, Grand Sphinx, Lord of the Lost
//! Lands... noticed from what the game already tells you: your quest arrow pointing at an event boss, one coming into
//! view, or Oryx or the server announcing it. One tracker per account; the list of events is shared.
//!
//! The list lives in `events.properties` beside the settings (as the Java's): `events` (every event watched, in
//! order) and `ping` (the ones that alert you).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use wbp_proto::game::{GlobalNotification, Notification, QuestObjectId, Text};
use wbp_proto::packets::{MapInfo, Update};

/// Realm events, by the boss's name in the game files.
pub const DEFAULT_EVENTS: [&str; 18] = [
    "Cube God",
    "Skull Shrine",
    "Pentaract Tower",
    "Grand Sphinx",
    "Lord of the Lost Lands",
    "Hermit God",
    "Ghost Ship",
    "Dragon Head",
    "Lucky Ent God",
    "Lucky Djinn",
    "Avatar of the Forgotten King",
    "Killer Bee Nest",
    "Jade Statue",
    "Garnet Statue",
    "Crystal Prisoner",
    "Legion General",
    "Commander Calbrik",
    "UFO",
];

/// Lower case, "{s.Cube_God}" style keys and underscores tidied, single spaces.
pub fn norm(s: &str) -> String {
    s.to_lowercase()
        .replace('_', " ")
        .replace(['{', '}', '"'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// True if `phrase` is in `text` as whole words (no letter or digit right before or after it).
pub fn contains_word(text: &str, phrase: &str) -> bool {
    if phrase.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(k) = text[from..].find(phrase) {
        let at = from + k;
        let end = at + phrase.len();
        let before = text[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);
        let after = text[end..]
            .chars()
            .next()
            .is_some_and(char::is_alphanumeric);
        if !before && !after {
            return true;
        }
        from = at + text[at..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

fn split(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for p in s.split([',', '\n']) {
        let t = p.split_whitespace().collect::<Vec<_>>().join(" ");
        if !t.is_empty() && t.chars().count() <= 80 && seen.insert(norm(&t)) {
            out.push(t);
        }
    }
    out
}

/// Which events are watched, and which of them alert you.
#[derive(Debug, Clone, PartialEq)]
pub struct EventList {
    pub events: Vec<String>,
    pub pinged: HashSet<String>,
    /// the rest of events.properties, kept as it was
    other: Vec<(String, String)>,
}

impl Default for EventList {
    fn default() -> Self {
        EventList {
            events: DEFAULT_EVENTS.iter().map(|s| s.to_string()).collect(),
            pinged: DEFAULT_EVENTS.iter().map(|s| s.to_string()).collect(),
            other: Vec::new(),
        }
    }
}

/// Java's `Properties` file escapes, enough for these values.
fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('u') => {
                    let h: String = it.by_ref().take(4).collect();
                    if let Some(ch) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) {
                        out.push(ch);
                    }
                }
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn escape(v: &str) -> String {
    let mut out = String::new();
    for c in v.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            ':' | '=' | '#' | '!' => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) > 0x7e => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

impl EventList {
    /// From events.properties (the defaults when it's missing).
    pub fn load(file: &Path) -> EventList {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let mut props: Vec<(String, String)> = Vec::new();
        for l in text.lines() {
            let t = l.trim_start();
            if t.is_empty() || t.starts_with('#') || t.starts_with('!') {
                continue;
            }
            let k = t.find(['=', ':']).unwrap_or(t.len());
            let (key, val) = (t[..k].trim(), t.get(k + 1..).unwrap_or("").trim_start());
            props.push((unescape(key), unescape(val)));
        }
        let get = |k: &str| {
            props
                .iter()
                .rev()
                .find(|(p, _)| p == k)
                .map(|(_, v)| v.clone())
        };
        let list = get("events");
        let events = list
            .as_deref()
            .map_or_else(|| EventList::default().events, split);
        let pinged: HashSet<String> = match get("ping") {
            Some(p) => split(&p).into_iter().collect(),
            None => events.iter().cloned().collect(),
        };
        let other = props
            .iter()
            .filter(|(k, _)| k != "events" && k != "ping")
            .cloned()
            .collect();
        let mut out = EventList {
            events,
            pinged,
            other,
        };
        // 2.34.63: the Alien Invasion's two joined the list; added once to a list saved before
        if list.is_some() && get("added.alien").as_deref() != Some("true") {
            for e in ["Commander Calbrik", "UFO"] {
                if !out.events.iter().any(|x| norm(x) == norm(e)) {
                    out.events.push(e.to_string());
                    out.pinged.insert(e.to_string());
                }
            }
            out.other.retain(|(k, _)| k != "added.alien");
            out.other.push(("added.alien".into(), "true".into()));
            let _ = out.save(file);
        }
        out
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let on: Vec<&str> = self
            .events
            .iter()
            .filter(|e| self.pinged.contains(*e))
            .map(String::as_str)
            .collect();
        let mut text =
            String::from("#White Bag Puppy: realm events to watch, and which ones ping you\n");
        for (k, v) in &self.other {
            text += &format!("{}={}\n", escape(k), escape(v));
        }
        text += &format!("events={}\n", escape(&self.events.join(",")));
        text += &format!("ping={}\n", escape(&on.join(",")));
        std::fs::write(file, text)
    }

    pub fn pings(&self, event: &str) -> bool {
        self.pinged.contains(event)
    }

    /// The events that alert you, in list order.
    pub fn enabled(&self) -> Vec<String> {
        self.events
            .iter()
            .filter(|e| self.pinged.contains(*e))
            .cloned()
            .collect()
    }

    fn listed(&self, name: &str) -> Option<String> {
        let n = norm(name);
        self.events.iter().find(|e| norm(e) == n).cloned()
    }

    /// Alerts you for this event, adding it to the list first if it's new (any name from the game).
    pub fn enable(&mut self, name: &str) {
        let t = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() || t.chars().count() > 80 || t.contains(',') {
            return;
        }
        let have = match self.listed(&t) {
            Some(h) => h,
            None => {
                self.events.push(t.clone());
                t
            }
        };
        self.pinged.insert(have);
    }

    /// Stops alerting for this event; one you added yourself leaves the list too (the usual ones stay, just quiet).
    pub fn disable(&mut self, name: &str) {
        let Some(have) = self.listed(name) else {
            return;
        };
        self.pinged.remove(&have);
        if !DEFAULT_EVENTS.iter().any(|d| norm(d) == norm(&have)) {
            self.events.retain(|e| *e != have);
        }
    }
}

/// One event seen.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub first_ms: i64,
    pub last_ms: i64,
    pub map: String,
    /// how it was seen: "your quest arrow", "came into view", "Oryx announced it", "game notification"
    pub how: Vec<String>,
    pub defeated: bool,
}

const SAME_EVENT_MS: i64 = 3 * 60_000;
const DEFEAT: [&str; 8] = [
    "slain",
    "defeated",
    "killed",
    "destroyed",
    "vanquished",
    "dead",
    "fallen",
    "died",
];

/// One account's realm events.
#[derive(Debug, Default)]
pub struct EventTracker {
    pub entries: Vec<Entry>,
    type_of: HashMap<i32, i32>,
    seen_objects: HashSet<i32>,
    pending_quest: Option<i32>,
    /// the map you're in, as entries name it ("Realm of the Mad God (Medusa)")
    pub map: String,
    /// events seen for the first time since last taken (for the alert)
    pub fresh: Vec<Entry>,
    /// something changed since last taken
    pub changed: bool,
}

/// What the tracker needs from the game files: an object's names (its name, display name and id).
pub trait Names {
    fn names(&self, object_type: i32) -> Vec<String>;
}

impl EventTracker {
    pub fn new() -> EventTracker {
        EventTracker::default()
    }

    /// `clean` is the bag tracker's name for the map.
    pub fn map_info(&mut self, m: &MapInfo, clean: &str) {
        self.map = clean.to_string();
        let realm = m.realm_name.trim();
        if !realm.is_empty() && !realm.starts_with('{') {
            self.map = format!("{} ({realm})", self.map);
        }
        self.type_of.clear();
        self.seen_objects.clear();
        self.pending_quest = None;
    }

    fn event_named(list: &EventList, names: &dyn Names, t: i32) -> Option<String> {
        for n in names.names(t) {
            if n.is_empty() {
                continue;
            }
            let k = norm(&n);
            if let Some(e) = list.events.iter().find(|e| norm(e) == k) {
                return Some(e.clone());
            }
        }
        None
    }

    pub fn update(&mut self, u: &Update, list: &EventList, names: &dyn Names, now: i64) {
        for o in &u.new_objects {
            let id = o.status.id;
            let t = o.kind as i32;
            self.type_of.insert(id, t);
            if self.pending_quest == Some(id) {
                self.pending_quest = None;
                if let Some(n) = Self::event_named(list, names, t) {
                    self.seen(&n, "your quest arrow", now);
                }
            }
            if self.seen_objects.insert(id) {
                if let Some(n) = Self::event_named(list, names, t) {
                    self.seen(&n, "came into view", now);
                }
            }
        }
        for id in &u.drops {
            self.type_of.remove(id);
        }
    }

    pub fn quest(&mut self, q: &QuestObjectId, list: &EventList, names: &dyn Names, now: i64) {
        match self.type_of.get(&q.object_id) {
            None => self.pending_quest = Some(q.object_id), // its type arrives when it comes into view
            Some(t) => {
                if let Some(n) = Self::event_named(list, names, *t) {
                    self.seen(&n, "your quest arrow", now);
                }
            }
        }
    }

    pub fn text(&mut self, p: &Text, list: &EventList, now: i64) {
        if !p.recipient.trim().is_empty() {
            return; // whispers
        }
        let sender = p.name.split(',').next().unwrap_or("").trim().to_lowercase();
        if !(sender.is_empty() || sender.starts_with('#')) {
            return; // only Oryx and the server, not players
        }
        self.announcement(&p.text, "Oryx announced it", list, now);
    }

    pub fn notification(&mut self, n: &Notification, list: &EventList, now: i64) {
        if let Some(m) = &n.message {
            self.announcement(m, "game notification", list, now);
        }
    }

    pub fn global(&mut self, g: &GlobalNotification, list: &EventList, now: i64) {
        self.announcement(&g.text, "game notification", list, now);
    }

    fn announcement(&mut self, text: &str, how: &str, list: &EventList, now: i64) {
        if text.is_empty() {
            return;
        }
        let t = norm(text);
        let defeat = DEFEAT.iter().any(|w| contains_word(&t, w));
        for e in &list.events {
            if !contains_word(&t, &norm(e)) {
                continue;
            }
            if defeat {
                self.defeated(e, now);
            } else {
                self.seen(e, how, now);
            }
        }
    }

    fn seen(&mut self, name: &str, how: &str, now: i64) {
        let map = self.map.clone();
        if let Some(r) = self
            .entries
            .iter_mut()
            .rev()
            .find(|e| e.name == name && e.map == map && now - e.last_ms < SAME_EVENT_MS)
        {
            if !r.defeated {
                r.last_ms = now;
                if !r.how.iter().any(|h| h == how) {
                    r.how.push(how.to_string());
                    self.changed = true;
                }
                return;
            }
        }
        let e = Entry {
            name: name.to_string(),
            first_ms: now,
            last_ms: now,
            map,
            how: vec![how.to_string()],
            defeated: false,
        };
        self.entries.push(e.clone());
        if self.entries.len() > 200 {
            self.entries.remove(0);
        }
        self.fresh.push(e);
        self.changed = true;
    }

    fn defeated(&mut self, name: &str, now: i64) {
        let map = self.map.clone();
        if let Some(e) = self
            .entries
            .iter_mut()
            .rev()
            .find(|e| e.name == name && e.map == map && now - e.last_ms < 30 * 60_000)
        {
            if !e.defeated {
                e.defeated = true;
                self.changed = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wbp_proto::packets::{Object, ObjectStatus, Pos};

    struct N;
    impl Names for N {
        fn names(&self, t: i32) -> Vec<String> {
            match t {
                1 => vec!["Cube_God".into(), "{s.Cube_God}".into()],
                _ => vec!["Pirate".into()],
            }
        }
    }

    fn object(id: i32, kind: u16) -> Update {
        Update {
            pos: Pos::default(),
            level_type: 0,
            tiles: vec![],
            new_objects: vec![Object {
                kind,
                status: ObjectStatus {
                    id,
                    pos: Pos::default(),
                    stats: vec![],
                },
            }],
            drops: vec![],
        }
    }

    #[test]
    fn seen_from_the_game() {
        let list = EventList::default();
        let mut t = EventTracker::new();
        t.map = "Realm of the Mad God (Medusa)".into();
        // the quest arrow points somewhere not in view yet; then it comes into view
        t.quest(
            &QuestObjectId {
                object_id: 9,
                list: vec![],
            },
            &list,
            &N,
            0,
        );
        t.update(&object(9, 1), &list, &N, 100);
        assert_eq!(t.entries.len(), 1);
        assert_eq!(t.entries[0].name, "Cube God");
        assert_eq!(t.entries[0].how, ["your quest arrow", "came into view"]);
        assert_eq!(t.fresh.len(), 1);
        // Oryx: "the Cube God has been slain"
        let oryx = |text: &str| Text {
            name: "#Oryx the Mad God".into(),
            text: text.into(),
            ..Default::default()
        };
        t.text(&oryx("The Cube God has been slain!"), &list, 200);
        assert!(t.entries[0].defeated);
        // a player saying it doesn't count
        t.text(
            &Text {
                name: "Sophie".into(),
                text: "Grand Sphinx up".into(),
                ..Default::default()
            },
            &list,
            300,
        );
        assert_eq!(t.entries.len(), 1);
        t.text(&oryx("The Grand Sphinx awakens"), &list, 400);
        assert_eq!(t.entries.len(), 2);
        assert!(!contains_word("cubegod", "cube god"));
        assert!(contains_word("the cube god!", "cube god"));
        assert_eq!(norm("{s.Cube_God}"), "s.cube god");
    }

    #[test]
    fn the_list_is_saved_and_read() {
        let file =
            std::env::temp_dir().join(format!("wbp-events-{}.properties", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut l = EventList::load(&file);
        assert_eq!(l.events.len(), DEFAULT_EVENTS.len());
        l.enable("Lord of the Lost Lands"); // already there
        l.enable("Pumpkin  King");
        l.disable("Cube God");
        l.save(&file).unwrap();
        let back = EventList::load(&file);
        assert_eq!(back.events.last().map(String::as_str), Some("Pumpkin King"));
        assert!(!back.pings("Cube God"));
        assert!(
            back.events.iter().any(|e| e == "Cube God"),
            "the usual ones stay, just quiet"
        );
        let mut b2 = back.clone();
        b2.disable("Pumpkin King");
        assert!(
            !b2.events.iter().any(|e| e == "Pumpkin King"),
            "one you added leaves the list"
        );
        let _ = std::fs::remove_file(&file);
    }
}
