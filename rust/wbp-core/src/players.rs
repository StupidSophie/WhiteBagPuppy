//! You and the other players in view: their stats as the game sends them (the parts of the pup's `MeTracker` and
//! `PlayersTracker` that death posts need: name, level, fame, guild, class and gear).

use std::collections::HashMap;

use wbp_proto::packets::{CreateSuccess, NewTick, ObjectStatus, StatValue, Update};

use crate::deaths::clean_name;

/// Stat numbers.
pub mod stat {
    pub const LEVEL: u8 = 7;
    /// Equipment slots 0-3 are stats 8-11.
    pub const GEAR: u8 = 8;
    pub const NAME: u8 = 31;
    pub const ACCOUNT_ID: u8 = 38;
    pub const FAME: u8 = 57;
    pub const GUILD: u8 = 62;
    pub const UNIQUE_DATA: u8 = 80;
    pub const SKIN: u8 = 25;
    pub const STARS: u8 = 30;
    pub const TEX1: u8 = 32;
    pub const TEX2: u8 = 33;
    /// the account's fame (FAME is the character's)
    pub const ACCOUNT_FAME: u8 = 39;
    /// 0 initiate, 10 member, 20 officer, 30 leader, 40 founder
    pub const GUILD_RANK: u8 = 63;
}

/// The classes' object types, for when the game files aren't read (the Java's `PlayersTracker.CLASSES`).
pub const CLASSES: [i32; 18] = [
    768, 775, 782, 784, 785, 796, 797, 798, 799, 800, 801, 802, 803, 804, 805, 806, 817, 818,
];

/// An object in view: its type, where it is, and its stats so far.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Thing {
    pub object_type: i32,
    pub x: f32,
    pub y: f32,
    pub ints: HashMap<u8, i32>,
    pub strings: HashMap<u8, String>,
}

impl Thing {
    pub fn new(object_type: i32) -> Thing {
        Thing {
            object_type,
            x: f32::NAN,
            y: f32::NAN,
            ..Default::default()
        }
    }

    /// Takes a status update (a position of 0, 0 isn't one).
    pub fn apply(&mut self, s: &ObjectStatus) {
        if s.pos.x != 0.0 || s.pos.y != 0.0 {
            self.x = s.pos.x;
            self.y = s.pos.y;
        }
        for st in &s.stats {
            match &st.value {
                StatValue::Text(t) => {
                    self.strings.insert(st.id, t.clone());
                }
                StatValue::Int(v) => {
                    self.ints.insert(st.id, *v);
                }
            }
        }
    }

    pub fn int(&self, stat: u8) -> Option<i32> {
        self.ints.get(&stat).copied()
    }

    pub fn text(&self, stat: u8) -> &str {
        self.strings.get(&stat).map(String::as_str).unwrap_or("")
    }

    /// The name without the ids after it.
    pub fn name(&self) -> String {
        clean_name(self.text(stat::NAME))
    }

    /// Equipment slots 0-3 (-1 where empty or not known).
    /// How they look (Java 2.34.54, `lookOf`): their skin (0 for none, or when it's just the class) and their
    /// clothing and accessory dyes (the TEX1 and TEX2 stats).
    pub fn look(&self) -> [i32; 3] {
        let skin = self.int(25).unwrap_or(-1);
        [
            if skin > 0 && skin != self.object_type {
                skin
            } else {
                0
            },
            self.int(32).unwrap_or(0),
            self.int(33).unwrap_or(0),
        ]
    }

    pub fn gear(&self) -> [i32; 4] {
        [0, 1, 2, 3].map(|k| self.int(stat::GEAR + k).unwrap_or(-1))
    }

    /// Each slot's extra item data (rarity), if sent.
    pub fn gear_data(&self) -> Option<Vec<String>> {
        let raw = self.text(stat::UNIQUE_DATA);
        (!raw.is_empty()).then(|| raw.split(',').map(String::from).collect())
    }
}

/// Your own character.
#[derive(Debug, Clone, Default)]
pub struct Me {
    pub my_id: i32,
    pub char_id: i32,
    /// Your character, once its first update came after loading in.
    pub me: Option<Thing>,
}

impl Me {
    pub fn new() -> Me {
        Me {
            my_id: -1,
            char_id: -1,
            me: None,
        }
    }

    pub fn create_success(&mut self, c: &CreateSuccess) {
        self.my_id = c.object_id;
        self.char_id = c.char_id;
        self.me = None;
    }

    pub fn update(&mut self, u: &Update) {
        if self.my_id == -1 {
            return;
        }
        for o in &u.new_objects {
            if o.status.id == self.my_id {
                let t = self.me.get_or_insert_with(|| Thing::new(o.kind as i32));
                t.object_type = o.kind as i32;
                t.apply(&o.status);
            }
        }
    }

    pub fn new_tick(&mut self, n: &NewTick) {
        for s in &n.statuses {
            if s.id == self.my_id && !s.stats.is_empty() {
                if let Some(t) = self.me.as_mut() {
                    t.apply(s);
                }
            }
        }
    }

    pub fn name(&self) -> String {
        self.me.as_ref().map(Thing::name).unwrap_or_default()
    }

    pub fn guild(&self) -> String {
        self.me
            .as_ref()
            .map(|t| t.text(stat::GUILD).to_string())
            .unwrap_or_default()
    }
}

/// A guild player who was in view.
#[derive(Debug, Clone, PartialEq)]
pub struct Passer {
    pub name: String,
    pub guild: String,
    pub class_type: i32,
    pub map: String,
}

/// Recently gone players stay findable this long (ms).
const GONE_MS: i64 = 60_000;

/// The other players in view, and those who left in the last minute.
pub struct Players {
    my_id: i32,
    players: HashMap<i32, Thing>,
    gone: Vec<(String, Thing, i64)>,
    /// guild players seen since `take_passed` (Java 2.34.x `PlayersTracker.passed`), by lower-case name, oldest first
    passed: Vec<(String, Passer)>,
    /// the area you're in, for who walked past
    pub map: String,
    /// Whether an object type is a player class (from the game files); the class list without them.
    pub is_player: Box<dyn Fn(i32) -> bool + Send + Sync>,
}

impl Default for Players {
    fn default() -> Self {
        Players {
            my_id: -1,
            players: HashMap::new(),
            gone: Vec::new(),
            passed: Vec::new(),
            map: String::new(),
            is_player: Box::new(|t| CLASSES.contains(&t)),
        }
    }
}

impl Players {
    pub fn new() -> Players {
        Players::default()
    }

    /// A new map: who was where doesn't matter now.
    pub fn create_success(&mut self, c: &CreateSuccess) {
        self.my_id = c.object_id;
        self.players.clear();
        self.gone.clear();
    }

    pub fn update(&mut self, u: &Update, now: i64) {
        for o in &u.new_objects {
            if o.status.id == self.my_id || !(self.is_player)(o.kind as i32) {
                continue;
            }
            let mut t = Thing::new(o.kind as i32);
            t.apply(&o.status);
            let n = t.name();
            if !n.is_empty() {
                self.gone.retain(|(g, _, _)| !g.eq_ignore_ascii_case(&n)); // back again
            }
            self.note_passed(&t);
            self.players.insert(o.status.id, t);
        }
        for id in &u.drops {
            if let Some(t) = self.players.remove(id) {
                let n = t.name();
                if !n.is_empty() {
                    self.gone.insert(0, (n, t, now));
                    self.gone.truncate(40);
                }
            }
        }
    }

    pub fn new_tick(&mut self, n: &NewTick) {
        for s in &n.statuses {
            if let Some(t) = self.players.get_mut(&s.id) {
                if !s.stats.is_empty() {
                    t.apply(s);
                    let t = t.clone();
                    self.note_passed(&t); // the name or guild may only arrive now
                }
            }
        }
    }

    fn note_passed(&mut self, t: &Thing) {
        let (g, n) = (t.text(stat::GUILD).trim().to_string(), t.name());
        if g.is_empty() || n.is_empty() {
            return;
        }
        let k = n.to_lowercase();
        let known = self.passed.iter().position(|(p, _)| *p == k);
        if self.passed.len() >= 200 && known.is_none() {
            return;
        }
        let p = Passer {
            name: n,
            guild: g,
            class_type: t.object_type,
            map: self.map.clone(),
        };
        match known {
            Some(i) => self.passed[i].1 = p, // stays where it was first seen, as a LinkedHashMap
            None => self.passed.push((k, p)),
        }
    }

    /// Everyone in a guild who was in view since this was last asked (then forgotten), oldest first.
    pub fn take_passed(&mut self) -> Vec<Passer> {
        std::mem::take(&mut self.passed)
            .into_iter()
            .map(|(_, p)| p)
            .collect()
    }

    /// The players in view.
    pub fn in_view(&self) -> impl Iterator<Item = &Thing> {
        self.players.values()
    }

    /// A player by name: in view, or gone in the last minute.
    pub fn find(&self, name: &str, now: i64) -> Option<&Thing> {
        self.players
            .values()
            .find(|t| t.name().eq_ignore_ascii_case(name))
            .or_else(|| {
                self.gone
                    .iter()
                    .find(|(g, _, at)| g.eq_ignore_ascii_case(name) && now - at < GONE_MS)
                    .map(|(_, t, _)| t)
            })
    }
}
