//! Proc cooldowns (Java 2.34.50, `ProcWatch`; one per account): spots when your Protective Matrix armour or Amulet of
//! Restoration procs, from the status effects the game puts on you, and keeps the cooldown for the overlay.
//!
//! * Protective Matrix (all of them, Neo and shiny too): below 50% HP you get Invulnerable and Dazed together.
//! * Amulet of Restoration (Soul Concentration): below 20% HP you get Invulnerable (and 120 HP back).
//! * Coral Juice Refinery (Java 2.34.70): an endless drink with a 15 second cooldown, started when you drink from it
//!   (your game says which item you used), carried anywhere, and kept through portals.
//!
//! Each version is its own item in the game, so the sprite and the cooldown come from the item you wear; the cooldown
//! is the longest one its game data lists, with the known numbers as a fallback. Cooldowns are kept per character and
//! item family (the game shares the cooldown between versions), and reset when you change area or take a portal, as
//! the game does. Only procs that happen while the pup is running are seen.

use std::collections::{HashMap, VecDeque};

use wbp_proto::packets::{NewTick, Stat, StatValue, Update};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Matrix,
    Amulet,
    Refinery,
}

impl Family {
    pub const ALL: [Family; 3] = [Family::Matrix, Family::Amulet, Family::Refinery];

    /// Started by using the item (not by a status effect), carried anywhere, and kept through portals.
    pub fn used(self) -> bool {
        self == Family::Refinery
    }

    /// What its items' names have in them.
    pub fn name_has(self) -> &'static str {
        match self {
            Family::Matrix => "Protective Matrix",
            Family::Amulet => "Amulet of Restoration",
            Family::Refinery => "Coral Juice Refinery",
        }
    }

    /// The cooldown when the game files don't say.
    pub fn fallback_seconds(self) -> i32 {
        match self {
            Family::Matrix => 180,
            Family::Amulet => 1800,
            Family::Refinery => 15,
        }
    }

    /// It procs below this much of your HP.
    pub fn below_hp(self) -> f64 {
        match self {
            Family::Matrix => 0.50,
            Family::Amulet => 0.20,
            Family::Refinery => 0.0,
        }
    }

    /// The Java's name for it ("MATRIX", "AMULET").
    pub fn key(self) -> &'static str {
        match self {
            Family::Matrix => "MATRIX",
            Family::Amulet => "AMULET",
            Family::Refinery => "REFINERY",
        }
    }

    /// Which family an item is in, by its name ("Neo Heavy Protective Matrix (Shiny)" is a Matrix), if any.
    pub fn of(name: &str) -> Option<Family> {
        Family::ALL
            .into_iter()
            .find(|f| name.contains(f.name_has()))
    }

    /// Its cooldown in seconds: the item's own (from the game files), else the known number.
    pub fn cooldown(self, longest_from_files: i32) -> i32 {
        if longest_from_files > 0 {
            longest_from_files
        } else {
            self.fallback_seconds()
        }
    }
}

/// One item on the overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub item_id: i32,
    pub family: Family,
    pub name: String,
    /// when it procced, and when it's ready again (ms; 0 when it hasn't procced)
    pub proc_at: i64,
    pub until: i64,
    pub total_ms: i64,
}

impl Row {
    pub fn left_ms(&self, now: i64) -> i64 {
        (self.until - now).max(0)
    }

    pub fn ready(&self, now: i64) -> bool {
        self.left_ms(now) == 0
    }

    /// How much of the cooldown is still to go, 1 (just procced) to 0 (ready).
    pub fn left_fraction(&self, now: i64) -> f64 {
        if self.total_ms <= 0 {
            0.0
        } else {
            (self.left_ms(now) as f64 / self.total_ms as f64).min(1.0)
        }
    }
}

/// What happened, for the sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// an item procced
    Proc(Family),
    /// a cooldown ran out by itself while you still wear the item (never for a new area's reset)
    Ready(Family),
}

pub const DAZED: i32 = 0x20;
pub const INVULNERABLE: i32 = 0x0100_0000;
const CONDITION_STAT: u8 = 29;
const GEAR: [u8; 4] = [8, 9, 10, 11];
/// Your inventory and backpack (an item you use, like the refinery, can be anywhere you carry it): INVENTORY_4..11
/// and BACKPACK_0..15.
const CARRIED: [u8; 24] = [
    12, 13, 14, 15, 16, 17, 18, 19, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142,
    143, 144, 145, 146,
];
/// How long without hearing about you before the overlay hides (the game's closed, or you logged out).
pub const QUIET_MS: i64 = 8000;

/// True while the game is still telling the pup about you.
pub fn live(last_seen: i64, now: i64) -> bool {
    last_seen > 0 && now - last_seen <= QUIET_MS
}

/// Names an item, and gives its cooldown in seconds for a family.
pub trait ItemLookup {
    fn name(&self, id: i32) -> String;
    fn cooldown(&self, id: i32, family: Family) -> i32;
}

pub struct ProcWatch {
    /// your character ("account.charId"), or none: nothing is kept without one
    character: Option<String>,
    my_id: i32,
    hp: i32,
    max_hp: i32,
    cond: i32,
    gear: [i32; 4],
    carried: [i32; 24],
    /// the last item used of each family started by use, so it shows before the pup has seen your inventory
    last_used: HashMap<Family, i32>,
    /// recent HP readings (time, hp, max hp): the amulet heals as it procs, so the low point can be a tick earlier
    recent_hp: VecDeque<(i64, i32, i32)>,
    last_seen: i64,
    /// key -> (proc at, until)
    store: HashMap<String, (i64, i64)>,
    /// key -> the ready time already told about, so each cooldown is told once
    told_ready: HashMap<String, i64>,
}

impl Default for ProcWatch {
    fn default() -> Self {
        ProcWatch::new()
    }
}

fn int(s: &Stat) -> i32 {
    match s.value {
        StatValue::Int(v) => v,
        StatValue::Text(_) => 0,
    }
}

impl ProcWatch {
    pub fn new() -> ProcWatch {
        ProcWatch {
            character: None,
            my_id: -1,
            hp: -1,
            max_hp: -1,
            cond: -1,
            gear: [-1; 4],
            carried: [-1; 24],
            last_used: HashMap::new(),
            recent_hp: VecDeque::new(),
            last_seen: 0,
            store: HashMap::new(),
            told_ready: HashMap::new(),
        }
    }

    /// Which character you are (none or "" when not known).
    pub fn set_character(&mut self, c: Option<String>) {
        self.character = c.filter(|c| !c.is_empty());
    }

    /// CREATE_SUCCESS: you, in this area.
    pub fn create_success(&mut self, object_id: i32) {
        self.my_id = object_id;
        self.reset_readings();
    }

    /// A new area or a portal: the game resets proc cooldowns then, so every item is ready again.
    pub fn area_changed(&mut self) {
        self.my_id = -1;
        self.reset_readings();
        for f in Family::ALL {
            if f.used() {
                continue; // a drink's cooldown carries on through portals
            }
            if let Some(key) = self.key(f) {
                if self.until(&key) > 0 {
                    self.store.insert(key, (0, 0));
                }
            }
        }
    }

    /// You used an item (USEITEM): starts its cooldown if it's one started by use. You pressed it yourself, so no
    /// proc sound; the ready sound still comes when it's back.
    pub fn used(&mut self, item_id: i32, now: i64, items: &dyn ItemLookup) {
        if item_id <= 0 {
            return;
        }
        let Some(f) = Family::of(&items.name(item_id)).filter(|f| f.used()) else {
            return;
        };
        self.last_seen = now;
        self.last_used.insert(f, item_id);
        let Some(key) = self.key(f) else { return };
        if self.until(&key) > now {
            return;
        }
        let secs = items.cooldown(item_id, f).max(1);
        self.store.insert(key, (now, now + secs as i64 * 1000));
    }

    fn reset_readings(&mut self) {
        self.carried = [-1; 24];
        self.hp = -1;
        self.max_hp = -1;
        self.cond = -1;
        self.recent_hp.clear();
    }

    pub fn update(&mut self, p: &Update, now: i64, items: &dyn ItemLookup) -> Vec<Signal> {
        let mut out = Vec::new();
        for o in &p.new_objects {
            if o.status.id != self.my_id || self.my_id == -1 {
                continue;
            }
            // the first look at you on a map is the starting point, never a proc
            self.cond = -1;
            out.extend(self.read(&o.status.stats, false, now, items));
        }
        out
    }

    pub fn new_tick(&mut self, p: &NewTick, now: i64, items: &dyn ItemLookup) -> Vec<Signal> {
        let mut out = Vec::new();
        // the game sends a tick several times a second in every area, even when nothing about you changed: any tick
        // means you're still playing, so the box stays up
        if self.my_id != -1 {
            self.last_seen = now;
            out.extend(self.check_ready(now, items)); // on every tick, so the ready sound is on time
        }
        for s in &p.statuses {
            if s.id != self.my_id || self.my_id == -1 {
                continue;
            }
            out.extend(self.read(&s.stats, true, now, items));
        }
        out
    }

    /// Your own stats from the game: gear, HP and status effects; a proc when they say so.
    pub fn read(
        &mut self,
        stats: &[Stat],
        can_proc: bool,
        now: i64,
        items: &dyn ItemLookup,
    ) -> Vec<Signal> {
        self.last_seen = now;
        let mut out = self.check_ready(now, items);
        let mut new_cond = self.cond;
        let mut hp_changed = false;
        for d in stats {
            for (k, g) in GEAR.iter().enumerate() {
                if d.id == *g {
                    self.gear[k] = int(d);
                }
            }
            for (k, c) in CARRIED.iter().enumerate() {
                if d.id == *c {
                    self.carried[k] = int(d);
                }
            }
            if d.id == 0 {
                self.max_hp = int(d);
                hp_changed = true;
            }
            if d.id == 1 {
                self.hp = int(d);
                hp_changed = true;
            }
            if d.id == CONDITION_STAT {
                new_cond = int(d);
            }
        }
        if hp_changed && self.hp >= 0 && self.max_hp > 0 {
            self.recent_hp.push_back((now, self.hp, self.max_hp));
            while self.recent_hp.len() > 40
                || self.recent_hp.front().is_some_and(|r| now - r.0 > 2000)
            {
                self.recent_hp.pop_front();
            }
        }
        let before = self.cond;
        self.cond = new_cond;
        if !can_proc || before < 0 || new_cond < 0 {
            return out;
        }
        let invuln_now = new_cond & INVULNERABLE != 0 && before & INVULNERABLE == 0;
        if !invuln_now {
            return out;
        }
        let dazed = new_cond & DAZED != 0;
        let low = self.lowest_fraction(now);
        // Protective Matrix: Invulnerable and Dazed together, below half HP
        if dazed && low <= Family::Matrix.below_hp() + 0.05 {
            if let Some(s) = self.start(Family::Matrix, now, items) {
                out.push(s);
                return out;
            }
        }
        // Amulet of Restoration: Invulnerable below 20% HP (it heals 120 at once, so allow for that)
        let healed = if self.max_hp > 0 {
            120.0 / self.max_hp as f64
        } else {
            0.0
        };
        if low <= Family::Amulet.below_hp() + healed + 0.05 {
            out.extend(self.start(Family::Amulet, now, items));
        }
        out
    }

    /// A cooldown you're still wearing the item for ran out while you stayed in the area: say so once.
    fn check_ready(&mut self, now: i64, items: &dyn ItemLookup) -> Vec<Signal> {
        let mut out = Vec::new();
        for f in Family::ALL {
            let Some(key) = self.key(f) else { continue };
            let until = self.until(&key);
            if until <= 0 || now < until || self.told_ready.get(&key) == Some(&until) {
                continue;
            }
            self.told_ready.insert(key, until);
            if self.worn(f, items) > 0 {
                out.push(Signal::Ready(f));
            }
        }
        out
    }

    /// The lowest your HP has been in the last two seconds, as a fraction (1 when not known).
    fn lowest_fraction(&self, now: i64) -> f64 {
        let mut low = 1.0f64;
        for &(t, hp, max) in &self.recent_hp {
            if now - t <= 2000 && max > 0 {
                low = low.min(hp as f64 / max as f64);
            }
        }
        low
    }

    /// Starts the cooldown when you wear an item of this family and it was ready.
    fn start(&mut self, f: Family, now: i64, items: &dyn ItemLookup) -> Option<Signal> {
        let id = self.worn(f, items);
        if id <= 0 {
            return None;
        }
        let key = self.key(f)?;
        if self.until(&key) > now {
            return None;
        }
        let secs = items.cooldown(id, f).max(1);
        self.store.insert(key, (now, now + secs as i64 * 1000));
        Some(Signal::Proc(f))
    }

    /// The item of this family you have on (or, for one you use, carry), or -1.
    fn worn(&self, f: Family, items: &dyn ItemLookup) -> i32 {
        let of = |id: i32| id > 0 && Family::of(&items.name(id)) == Some(f);
        if let Some(id) = self.gear.iter().copied().find(|&id| of(id)) {
            return id;
        }
        if f.used() {
            if let Some(id) = self.carried.iter().copied().find(|&id| of(id)) {
                return id;
            }
            if let Some(&id) = self.last_used.get(&f) {
                return id;
            }
        }
        -1
    }

    fn key(&self, f: Family) -> Option<String> {
        self.character.as_ref().map(|c| format!("{c}.{}", f.key()))
    }

    fn until(&self, key: &str) -> i64 {
        self.store.get(key).map_or(0, |v| v.1)
    }

    /// When this account last heard about you (the overlay follows the account you're playing).
    pub fn last_seen(&self) -> i64 {
        self.last_seen
    }

    /// What to show: each proc item you wear, with its cooldown.
    pub fn rows(&self, items: &dyn ItemLookup) -> Vec<Row> {
        let mut out = Vec::new();
        for f in Family::ALL {
            let id = self.worn(f, items);
            if id <= 0 {
                continue;
            }
            let (at, until) = self
                .key(f)
                .and_then(|k| self.store.get(&k).copied())
                .unwrap_or((0, 0));
            out.push(Row {
                item_id: id,
                family: f,
                name: items.name(id),
                proc_at: at,
                until,
                total_ms: if until > at { until - at } else { 0 },
            });
        }
        out
    }
}

/// The overlay's times: "2:14", "27:40", "1:02:00".
pub fn clock(ms: i64) -> String {
    let s = (ms + 999) / 1000; // Java: toward zero
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Short time for the compact icons: "2:14" under ten minutes, then "27m".
pub fn short_clock(ms: i64) -> String {
    let s = (ms + 999) / 1000; // Java: toward zero
    if s < 600 {
        clock(ms)
    } else {
        format!("{}m", (s + 59) / 60)
    }
}

/// "procced 46s ago", "procced 12m ago".
pub fn ago(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    let t = if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m", s / 60)
    } else {
        format!("{}h", s / 3600)
    };
    format!("procced {t} ago")
}
