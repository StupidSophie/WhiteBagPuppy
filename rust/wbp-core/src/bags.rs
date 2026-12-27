//! Loot bags: each new bag is held for a moment while its items arrive, then reported (straight away if it leaves
//! view). When a bag gets more than 8 items the game spills the rest into a second bag right next to it; the two are
//! reported as one.
//!
//! Port of the pup's `BagTracker`, `BagDrop` and `BagType`. Time is given (in ms) rather than read from a clock:
//! [`BagTracker::poll`] reports the bags whose wait is over, so a game session can be replayed exactly.

use std::collections::HashSet;

use wbp_proto::packets::{CreateSuccess, MapInfo, NewTick, ObjectStatus, StatValue, Update};

use crate::deaths::clean_name;
use crate::enchant::{entries, Rarity};

/// How long a bag waits for its items.
pub const COLLECT_MS: i64 = 900;
/// A bag and its overflow appear within this long of each other...
pub const OVERFLOW_MS: i64 = 2500;
/// ...and this many tiles apart.
pub const OVERFLOW_TILES: f64 = 2.5;
const NAME_STAT: u8 = 31;
const UNIQUE_DATA: u8 = 80;
/// A bag's 8 slots are stats 8 to 15.
const FIRST_SLOT: u8 = 8;
const SLOTS: usize = 8;

/// The loot bags the pup knows, by their game object type (`BagType` in the Java).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BagKind {
    White,
    BoostedWhite,
    Red,
    BoostedRed,
    Orange,
    BoostedOrange,
    Gold,
    BoostedGold,
    Egg,
    BoostedEgg,
    Blue,
    BoostedBlue,
    Cyan,
    BoostedCyan,
}

impl BagKind {
    pub const ALL: [BagKind; 14] = [
        BagKind::White,
        BagKind::BoostedWhite,
        BagKind::Red,
        BagKind::BoostedRed,
        BagKind::Orange,
        BagKind::BoostedOrange,
        BagKind::Gold,
        BagKind::BoostedGold,
        BagKind::Egg,
        BagKind::BoostedEgg,
        BagKind::Blue,
        BagKind::BoostedBlue,
        BagKind::Cyan,
        BagKind::BoostedCyan,
    ];

    const INFO: [(i32, &'static str, &'static str, u32); 14] = [
        (1292, "White", "⚪", 0xF5F5F5),
        (1296, "Boosted White", "⚪", 0xF5F5F5),
        (1708, "Red", "🔴", 0xE53935),
        (1728, "Boosted Red", "🔴", 0xE53935),
        (1295, "Orange", "🟠", 0xFB8C00),
        (1727, "Boosted Orange", "🟠", 0xFB8C00),
        (1294, "Gold", "🟡", 0xFDD835),
        (1724, "Boosted Gold", "🟡", 0xFDD835),
        (1288, "Egg Basket", "🥚", 0xF8BBD0),
        (1723, "Boosted Egg Basket", "🥚", 0xF8BBD0),
        (1291, "Blue", "🔵", 0x1E88E5),
        (1726, "Boosted Blue", "🔵", 0x1E88E5),
        (1289, "Cyan", "🩵", 0x26C6DA),
        (1725, "Boosted Cyan", "🩵", 0x26C6DA),
    ];

    pub fn by_object_type(t: i32) -> Option<BagKind> {
        BagKind::ALL
            .into_iter()
            .find(|k| BagKind::INFO[*k as usize].0 == t)
    }

    pub fn object_type(self) -> i32 {
        BagKind::INFO[self as usize].0
    }

    pub fn name(self) -> &'static str {
        BagKind::INFO[self as usize].1
    }

    pub fn emoji(self) -> &'static str {
        BagKind::INFO[self as usize].2
    }

    pub fn color(self) -> u32 {
        BagKind::INFO[self as usize].3
    }

    /// On by default: the white bags.
    pub fn default_on(self) -> bool {
        matches!(self, BagKind::White | BagKind::BoostedWhite)
    }

    /// The colour without "boosted".
    pub fn colour(self) -> BagKind {
        BagKind::ALL[self as usize & !1]
    }

    /// Which bag of an overflow pair the post is for: the rarer colour.
    fn rank(self) -> i32 {
        match self.colour() {
            BagKind::White => 60,
            BagKind::Red => 50,
            BagKind::Orange => 40,
            BagKind::Gold => 30,
            BagKind::Cyan => 25,
            BagKind::Blue => 20,
            BagKind::Egg => 10,
            _ => 0,
        }
    }
}

/// One loot bag, with the items it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct BagDrop {
    pub object_id: i32,
    pub kind: BagKind,
    /// The map it dropped in: "" when the pup didn't see you arrive, unless guessed from its items (`map_guessed`).
    pub map_name: String,
    /// True if `map_name` was worked out from the items (Java 2.34.34).
    pub map_guessed: bool,
    pub player_name: String,
    /// When it appeared (ms).
    pub seen_ms: i64,
    /// Where it landed (NaN if not known).
    pub x: f64,
    pub y: f64,
    slots: [i32; SLOTS],
    enchants: [Rarity; SLOTS],
    /// Items from its overflow bag.
    extra: Vec<(i32, Rarity)>,
    /// Each slot's item code (Java 2.34.67: a key's grade and modifiers are in it), then the overflow's.
    codes: Vec<String>,
    extra_codes: Vec<String>,
    sent: bool,
    /// A quiet bag (Java 2.34.66: brown, pink, purple, soulbound): its name, like "Purple". Never posted or logged,
    /// only looked inside for a Divine item (its `kind` means nothing).
    pub quiet: Option<String>,
    /// "Loot Bonus III on Doom Bow" when an item has an enchant from your enchant alerts (Java 2.34.63)
    pub enchant_alert: Option<String>,
}

/// Bags the pup doesn't post or log, but still looks inside (Java 2.34.66, `BagType.quietName`; ids as RealmHound's
/// LootBagType).
pub fn quiet_name(object_type: i32) -> Option<&'static str> {
    Some(match object_type {
        1280 => "Brown",
        1709 => "Boosted Brown",
        1286 => "Pink",
        1710 => "Boosted Pink",
        1287 => "Purple",
        1722 => "Boosted Purple",
        1283 => "Soulbound",
        _ => return None,
    })
}

/// How long an item you dropped from your inventory makes its bag yours, not loot (ms).
pub const YOU_DROPPED_MS: i64 = 6000;

/// True if every item in the bag is one you dropped in the last few seconds, each drop counting for one item (Java
/// 2.34.66, `allYours`).
pub fn all_yours(items: &[i32], dropped: &[(i32, i64)], now: i64) -> bool {
    if items.is_empty() {
        return false;
    }
    let mut left: Vec<(i32, i64)> = dropped
        .iter()
        .copied()
        .filter(|d| now - d.1 <= YOU_DROPPED_MS)
        .collect();
    for id in items {
        match left.iter().position(|d| d.0 == *id) {
            Some(k) => {
                left.remove(k);
            }
            None => return false,
        }
    }
    true
}

impl BagDrop {
    fn new(
        object_id: i32,
        kind: BagKind,
        map_name: &str,
        player_name: &str,
        seen_ms: i64,
    ) -> BagDrop {
        BagDrop {
            object_id,
            kind,
            map_name: map_name.to_string(),
            map_guessed: false,
            player_name: player_name.to_string(),
            seen_ms,
            x: f64::NAN,
            y: f64::NAN,
            slots: [-1; SLOTS],
            enchants: [Rarity::None; SLOTS],
            extra: Vec::new(),
            codes: vec![String::new(); SLOTS],
            extra_codes: Vec::new(),
            sent: false,
            quiet: None,
            enchant_alert: None,
        }
    }

    fn apply(&mut self, status: &ObjectStatus) {
        for s in &status.stats {
            let slot = s.id.wrapping_sub(FIRST_SLOT) as usize;
            if s.id >= FIRST_SLOT && slot < SLOTS {
                self.slots[slot] = s.int().unwrap_or(0);
            } else if s.id == UNIQUE_DATA {
                if let StatValue::Text(t) = &s.value {
                    // one entry per bag slot: the item's enchantment slots, which set its rarity
                    let parts = entries(t);
                    for (i, e) in self.enchants.iter_mut().enumerate() {
                        *e = parts.get(i).map_or(Rarity::None, |p| Rarity::of(p));
                    }
                    for (i, c) in self.codes.iter_mut().enumerate() {
                        *c = parts.get(i).map(|p| p.to_string()).unwrap_or_default();
                    }
                }
            }
        }
    }

    /// A bag made from a list of items (the first 8 in its slots, the rest as overflow): for a post made again from
    /// what was saved, or a test.
    pub fn with_items(
        object_id: i32,
        kind: BagKind,
        map_name: &str,
        player_name: &str,
        seen_ms: i64,
        items: &[(i32, Rarity)],
    ) -> BagDrop {
        let mut d = BagDrop::new(object_id, kind, map_name, player_name, seen_ms);
        for (k, &(id, r)) in items.iter().enumerate() {
            if k < SLOTS {
                d.slots[k] = id;
                d.enchants[k] = r;
            } else {
                d.extra.push((id, r));
                d.extra_codes.push(String::new());
            }
        }
        d
    }

    /// Items in the bag itself (not counting overflow).
    pub fn filled_slots(&self) -> usize {
        self.slots.iter().filter(|&&id| id > 0).count()
    }

    fn absorb(&mut self, other: &BagDrop) {
        for i in 0..SLOTS {
            if other.slots[i] > 0 {
                self.extra.push((other.slots[i], other.enchants[i]));
                self.extra_codes.push(other.codes[i].clone());
            }
        }
        self.extra.extend_from_slice(&other.extra);
        self.extra_codes.extend_from_slice(&other.extra_codes);
    }

    /// Each item's enchantments (their types), in the same order as `items()` (for enchant alerts).
    pub fn item_enchants(&self) -> Vec<Vec<i32>> {
        self.codes()
            .iter()
            .map(|c| {
                crate::enchant::slots((!c.is_empty()).then_some(c.as_str()))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|t| *t >= 0)
                    .collect()
            })
            .collect()
    }

    /// Each item's code, in the same order as `items()` ("" where there's none).
    pub fn codes(&self) -> Vec<String> {
        let mut out: Vec<String> = (0..SLOTS)
            .filter(|&i| self.slots[i] > 0)
            .map(|i| self.codes[i].clone())
            .collect();
        out.extend(self.extra_codes.iter().cloned());
        out
    }

    /// Every item (the bag's, then its overflow's) with the rarity this copy rolled.
    pub fn items(&self) -> Vec<(i32, Rarity)> {
        let mut out: Vec<(i32, Rarity)> = (0..SLOTS)
            .filter(|&i| self.slots[i] > 0)
            .map(|i| (self.slots[i], self.enchants[i]))
            .collect();
        out.extend_from_slice(&self.extra);
        out
    }
}

/// Two bags that appeared together side by side, at least one of them full: a bag and its overflow.
fn overflow_pair(a: &BagDrop, b: &BagDrop) -> bool {
    if a.x.is_nan() || b.x.is_nan() {
        return false;
    }
    if (a.seen_ms - b.seen_ms).abs() > OVERFLOW_MS {
        return false;
    }
    if (a.x - b.x).hypot(a.y - b.y) > OVERFLOW_TILES {
        return false;
    }
    a.filled_slots() >= 8 || b.filled_slots() >= 8
}

/// A bag ready to report.
#[derive(Debug, Clone, PartialEq)]
pub struct Delivery {
    pub drop: BagDrop,
    /// One of the bag colours being posted (or, with shinies from every bag on, it holds a shiny).
    pub watched: bool,
}

/// Map names sometimes come as text keys like "{s.nexus}"; tidy those up (the Java's `BagTracker.cleanName`).
pub fn clean_map_name(name: &str, display: &str) -> String {
    let trim = |s: &str| s.trim_matches(|c: char| c <= ' ').to_string();
    let mut n = trim(name);
    if n.is_empty() || n.starts_with('{') {
        let d = trim(display);
        if !d.is_empty() && !d.starts_with('{') {
            n = d;
        }
    }
    if n.starts_with('{') && n.ends_with('}') && n.len() >= 2 {
        let mut inner = n[1..n.len() - 1].to_string();
        if let Some(dot) = inner.rfind('.') {
            inner = inner[dot + 1..].to_string();
        }
        let inner = inner.replace('_', " ");
        let words: Vec<String> = inner
            .split(' ')
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut c = w.chars();
                let f = c.next().unwrap();
                // Java upper-cases one UTF-16 unit, never into two letters
                let mut up = f.to_uppercase();
                let f = match (up.next(), up.next()) {
                    (Some(u), None) if (f as u32) < 0x10000 => u,
                    _ => f,
                };
                std::iter::once(f).chain(c).collect()
            })
            .collect();
        n = words.join(" ");
    }
    n
}

pub struct BagTracker {
    seen: HashSet<i32>,
    /// waiting for their items, in the order they appeared
    pending: Vec<BagDrop>,
    /// reported in the last moment, for spotting an overflow that comes after its bag was reported
    recent: Vec<BagDrop>,
    map_name: String,
    /// Where the bags probably are when the pup didn't see you arrive: from an item that drops in one place only.
    guessed_map: String,
    player_name: String,
    my_object_id: i32,
    /// The bag colours to post (white by default).
    pub watched: HashSet<BagKind>,
    /// "Shiny only": then a bag of any colour with a shiny item is posted too.
    pub shiny_any_bag: bool,
    /// Whether an item is shiny (from the game files); none: nothing is.
    pub is_shiny: Option<Box<dyn Fn(i32) -> bool + Send + Sync>>,
    /// quiet bags waiting for their items
    quiet_pending: Vec<BagDrop>,
    /// items you dropped from your inventory just now: (item, when)
    you_dropped: Vec<(i32, i64)>,
}

impl Default for BagTracker {
    fn default() -> Self {
        BagTracker {
            seen: HashSet::new(),
            pending: Vec::new(),
            recent: Vec::new(),
            map_name: String::new(),
            guessed_map: String::new(),
            player_name: String::new(),
            my_object_id: -1,
            watched: [BagKind::White, BagKind::BoostedWhite].into(),
            shiny_any_bag: false,
            is_shiny: None,
            quiet_pending: Vec::new(),
            you_dropped: Vec::new(),
        }
    }
}

impl BagTracker {
    pub fn new() -> BagTracker {
        BagTracker::default()
    }

    pub fn map_name(&self) -> &str {
        &self.map_name
    }

    /// A bag from where the pup didn't see you arrive (it started, or listened again, mid-dungeon): the place its
    /// items come from, given their names, or the last such guess here (the Java's `BagTracker.deliver`).
    pub fn guess_place<'a>(
        &mut self,
        drop: &mut BagDrop,
        names: impl IntoIterator<Item = &'a str>,
    ) {
        if !drop.map_name.is_empty() {
            return;
        }
        let g = crate::lootbook::guess_map(names);
        if !g.is_empty() {
            self.guessed_map = g;
        }
        if !self.guessed_map.is_empty() {
            drop.map_name = self.guessed_map.clone();
            drop.map_guessed = true;
        }
    }

    /// Entering an area: bags from the last one are forgotten.
    pub fn map_info(&mut self, m: &MapInfo) {
        self.map_name = clean_map_name(&m.name, &m.display_name);
        self.guessed_map.clear(); // a real area change: no more guessing
        self.seen.clear();
        self.pending.clear();
        self.recent.clear();
        self.my_object_id = -1;
    }

    pub fn create_success(&mut self, c: &CreateSuccess) {
        self.my_object_id = c.object_id;
    }

    /// You dropped an item from your inventory (INVDROP): remembered for a few seconds, so its bag isn't news.
    pub fn you_dropped(&mut self, item: i32, now: i64) {
        if item > 0 {
            self.you_dropped.push((item, now));
        }
    }

    /// True if you dropped this item from your inventory in the last few seconds (Java 2.34.67).
    pub fn dropped_recently(&self, item: i32, now: i64) -> bool {
        self.you_dropped
            .iter()
            .any(|d| d.0 == item && now - d.1 <= YOU_DROPPED_MS)
    }

    /// A quiet bag's items are in: handed over for its Divine check, unless it's only what you dropped yourself.
    fn flush_quiet(&mut self, id: i32, now: i64) -> Option<Delivery> {
        let k = self.quiet_pending.iter().position(|d| d.object_id == id)?;
        let mut q = self.quiet_pending.remove(k);
        self.you_dropped.retain(|d| now - d.1 <= YOU_DROPPED_MS);
        let ids: Vec<i32> = q.items().iter().map(|(i, _)| *i).collect();
        if all_yours(&ids, &self.you_dropped, now) {
            // you dropped it yourself: those drops are used up by this bag
            for id in ids {
                if let Some(k) = self.you_dropped.iter().position(|d| d.0 == id) {
                    self.you_dropped.remove(k);
                }
            }
            return None;
        }
        if q.map_name.is_empty() {
            q.map_name = self.guessed_map.clone();
        }
        Some(Delivery {
            drop: q,
            watched: false,
        })
    }

    /// New objects (bags among them) and objects leaving view. Gives bags reported now: one that left view, and any
    /// whose wait is over.
    pub fn update(&mut self, u: &Update, now: i64) -> Vec<Delivery> {
        let mut out = self.poll(now);
        for o in &u.new_objects {
            let s = &o.status;
            if s.id == self.my_object_id {
                self.read_player_name(s);
            }
            let Some(kind) = BagKind::by_object_type(o.kind as i32) else {
                // 2.34.66: a quiet bag (brown, pink, purple...): only looked inside
                if let Some(name) = quiet_name(o.kind as i32) {
                    if self.seen.insert(s.id) {
                        let mut q = BagDrop::new(
                            s.id,
                            BagKind::White,
                            &self.map_name,
                            &self.player_name,
                            now,
                        );
                        q.quiet = Some(name.to_string());
                        q.apply(s);
                        self.quiet_pending.push(q);
                    }
                }
                continue;
            };
            if !self.seen.insert(s.id) {
                continue;
            }
            let mut drop = BagDrop::new(s.id, kind, &self.map_name, &self.player_name, now);
            drop.apply(s);
            drop.x = s.pos.x as f64;
            drop.y = s.pos.y as f64;
            self.pending.push(drop);
        }
        for id in &u.drops {
            if self.pending.iter().any(|d| d.object_id == *id) {
                out.extend(self.flush(*id, now)); // the bag left view: report what it has
            }
            if self.quiet_pending.iter().any(|d| d.object_id == *id) {
                out.extend(self.flush_quiet(*id, now));
            }
        }
        out
    }

    /// Stat changes: items landing in a waiting bag.
    pub fn new_tick(&mut self, t: &NewTick, now: i64) -> Vec<Delivery> {
        let out = self.poll(now);
        if !self.pending.is_empty() || !self.quiet_pending.is_empty() {
            for s in &t.statuses {
                if let Some(d) = self
                    .pending
                    .iter_mut()
                    .chain(self.quiet_pending.iter_mut())
                    .find(|d| d.object_id == s.id)
                {
                    d.apply(s);
                }
            }
        }
        out
    }

    /// Bags whose wait is over by `now`, each reported as at the moment its wait ended (as the Java's timer).
    pub fn poll(&mut self, now: i64) -> Vec<Delivery> {
        let mut out = Vec::new();
        while let Some((id, due)) = self
            .pending
            .iter()
            .map(|d| (d.object_id, d.seen_ms + COLLECT_MS))
            .filter(|(_, due)| *due <= now)
            .min_by_key(|(_, due)| *due)
        {
            out.extend(self.flush(id, due));
        }
        while let Some((id, due)) = self
            .quiet_pending
            .iter()
            .map(|d| (d.object_id, d.seen_ms + COLLECT_MS))
            .filter(|(_, due)| *due <= now)
            .min_by_key(|(_, due)| *due)
        {
            out.extend(self.flush_quiet(id, due));
        }
        out
    }

    fn take(&mut self, id: i32) -> Option<BagDrop> {
        let k = self.pending.iter().position(|d| d.object_id == id)?;
        Some(self.pending.remove(k))
    }

    fn flush(&mut self, id: i32, now: i64) -> Option<Delivery> {
        let mut drop = self.take(id)?;
        if drop.sent {
            return None;
        }
        self.recent.retain(|b| now - b.seen_ms <= OVERFLOW_MS * 2);
        // the overflow of a bag already reported: nothing more to report
        if self.recent.iter().any(|b| overflow_pair(b, &drop)) {
            return None;
        }
        // a bag and its overflow both still waiting: report them once, as the main bag with every item
        let mut group = vec![drop.clone()];
        let mut k = 0;
        while k < self.pending.len() {
            if overflow_pair(&drop, &self.pending[k]) {
                group.push(self.pending.remove(k));
            } else {
                k += 1;
            }
        }
        if group.len() > 1 {
            let mut main = 0;
            for (i, b) in group.iter().enumerate() {
                let m = &group[main];
                if b.kind.rank() > m.kind.rank()
                    || (b.kind.rank() == m.kind.rank() && b.filled_slots() > m.filled_slots())
                {
                    main = i;
                }
            }
            let mut merged = group[main].clone();
            for (i, b) in group.iter().enumerate() {
                if i != main {
                    merged.absorb(b);
                }
            }
            drop = merged;
        }
        drop.sent = true;
        for mut b in group {
            b.sent = true;
            self.recent.push(b);
        }
        let shiny = self.shiny_any_bag
            && self
                .is_shiny
                .as_ref()
                .is_some_and(|f| drop.items().iter().any(|(id, _)| f(*id)));
        Some(Delivery {
            watched: self.watched.contains(&drop.kind) || shiny,
            drop,
        })
    }

    fn read_player_name(&mut self, s: &ObjectStatus) {
        for st in &s.stats {
            if st.id == NAME_STAT {
                if let StatValue::Text(t) = &st.value {
                    if !t.is_empty() {
                        self.player_name = clean_name(t);
                    }
                }
            }
        }
    }
}
