//! Watches your character's slots (equipment, inventory, backpack) for an item going up in rarity where it sits: the
//! same item in the same slot with more enchantment slots than before. The UPE contest adds the difference when you
//! upgrade an item you already scored. A different item arriving in a slot (a trade, a pick-up) is never an upgrade.
//!
//! Port of the pup's `UpgradeWatch` (2.34.18 rules): an upgrade only counts once it has held for [`SETTLE_MS`],
//! because the game can send a slot's new rarity data a tick before the new item itself; not when the item's
//! enchantments changed (a different copy) or another copy of it went down by as much at the same moment (two copies
//! swapping places). After a gap in the packets it starts over ([`UpgradeWatch::forget`]).

use wbp_proto::packets::{Stat, StatValue};

use crate::enchant::{entries, keeps_enchants, Rarity};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Upgrade {
    pub item: i32,
    pub slot: usize,
    pub from: Rarity,
    pub to: Rarity,
}

/// Equipment, inventory and backpack slots.
pub const SLOTS: usize = 20;
/// How long an upgrade must hold (same item, same slot, still that rarity) before it counts.
pub const SETTLE_MS: i64 = 2500;
/// The stat with every slot's extra item data.
pub const UNIQUE_DATA: u8 = 80;

/// The slot for a stat: equipment and inventory 8-19, backpack 131-138.
pub fn slot_of(stat: u8) -> Option<usize> {
    match stat {
        8..=19 => Some(stat as usize - 8),
        131..=138 => Some(12 + stat as usize - 131),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct UpgradeWatch {
    /// what's in each slot (-2: not known yet)
    items: [i32; SLOTS],
    rarity: [Option<Rarity>; SLOTS],
    /// each slot's raw extra data, to tell an upgrade (its enchantments kept) from a different copy
    entry: [Option<String>; SLOTS],
    pending: Vec<(Upgrade, i64)>,
    char_id: i32,
}

impl Default for UpgradeWatch {
    fn default() -> Self {
        UpgradeWatch {
            items: [-2; SLOTS],
            rarity: [None; SLOTS],
            entry: Default::default(),
            pending: Vec::new(),
            char_id: -1,
        }
    }
}

impl UpgradeWatch {
    pub fn new() -> UpgradeWatch {
        UpgradeWatch::default()
    }

    /// A new character: start over (the old one's slots mean nothing now).
    pub fn character(&mut self, char_id: i32) {
        if char_id == self.char_id {
            return;
        }
        self.char_id = char_id;
        self.forget();
    }

    /// Forgets what's in each slot, keeping the character: after a gap in the packets changes were missed, so the
    /// old picture can't be compared with new data. It fills in again as slots change.
    pub fn forget(&mut self) {
        self.items = [-2; SLOTS];
        self.rarity = [None; SLOTS];
        self.entry = Default::default();
        self.pending.clear();
    }

    /// Takes one stats update for your character (at `now`, in ms); gives any upgrades that have now held long
    /// enough.
    pub fn update(&mut self, stats: &[Stat], now: i64) -> Vec<Upgrade> {
        let before = self.items;
        let mut unique: Option<&str> = None;
        for s in stats {
            if let Some(slot) = slot_of(s.id) {
                // a text stat in a slot's place reads as 0, as in the Java
                self.items[slot] = s.int().unwrap_or(0);
            } else if s.id == UNIQUE_DATA {
                if let StatValue::Text(t) = &s.value {
                    unique = Some(t);
                }
            }
        }
        let Some(unique) = unique else {
            // an item moved without new rarity data: forget that slot's rarity so it isn't compared wrongly later
            for (i, was) in before.iter().enumerate() {
                if self.items[i] != *was {
                    self.rarity[i] = None;
                    self.entry[i] = None;
                }
            }
            return self.due(now);
        };
        let parts = entries(unique);
        let (mut ups, mut downs) = (Vec::new(), Vec::new());
        for (i, was_item) in before.iter().enumerate() {
            let part = parts.get(i).copied().unwrap_or("");
            let now_r = Rarity::of(part);
            let same_item = self.items[i] > 0 && self.items[i] == *was_item;
            if let (true, Some(was)) = (same_item, self.rarity[i]) {
                let u = Upgrade {
                    item: self.items[i],
                    slot: i,
                    from: was,
                    to: now_r,
                };
                if now_r > was && keeps_enchants(self.entry[i].as_deref(), Some(part)) {
                    ups.push(u);
                } else if now_r < was {
                    downs.push(u);
                }
            }
            let has = self.items[i] > 0;
            self.rarity[i] = has.then_some(now_r);
            self.entry[i] = has.then(|| part.to_string());
        }
        for u in ups {
            let swapped = downs
                .iter()
                .any(|d| d.item == u.item && d.from == u.to && d.to == u.from);
            if !swapped {
                self.pending.push((u, now + SETTLE_MS));
            }
        }
        self.due(now)
    }

    /// Upgrades that have held long enough (call it every tick too, so they come even when nothing else changes).
    pub fn due(&mut self, now: i64) -> Vec<Upgrade> {
        let mut out = Vec::new();
        let (items, rarity) = (&self.items, &self.rarity);
        self.pending.retain(|(u, due)| {
            let holds = items[u.slot] == u.item && rarity[u.slot].is_some_and(|r| r >= u.to);
            if !holds {
                return false; // the item moved on, or the data was for whatever came next
            }
            if now >= *due {
                out.push(*u);
                return false;
            }
            true
        });
        out
    }
}

/// Ticks come several times a second: a longer gap means packets were missed.
pub const TICK_GAP_MS: i64 = 5000;

/// Your character's upgrades from the game's packets: which character you're on, its stat changes, and gaps in the
/// ticks (the part of the pup's `MeTracker` that drives its `UpgradeWatch`).
#[derive(Debug, Clone)]
pub struct MyUpgrades {
    pub watch: UpgradeWatch,
    my_id: i32,
    /// your character's number on the account (-1 until known)
    pub char_id: i32,
    seen_me: bool,
    last_tick_at: i64,
    last_tick_id: i32,
}

impl Default for MyUpgrades {
    fn default() -> Self {
        MyUpgrades {
            watch: UpgradeWatch::new(),
            my_id: -1,
            char_id: -1,
            seen_me: false,
            last_tick_at: 0,
            last_tick_id: -1,
        }
    }
}

impl MyUpgrades {
    pub fn new() -> MyUpgrades {
        MyUpgrades::default()
    }

    pub fn create_success(&mut self, c: &wbp_proto::packets::CreateSuccess) {
        self.my_id = c.object_id;
        self.char_id = c.char_id;
        self.watch.character(c.char_id);
        self.seen_me = false;
    }

    pub fn update(&mut self, u: &wbp_proto::packets::Update, now: i64) -> Vec<Upgrade> {
        let mut out = Vec::new();
        if self.my_id == -1 {
            return out;
        }
        for o in &u.new_objects {
            if o.status.id == self.my_id {
                self.seen_me = true;
                out.extend(self.watch.update(&o.status.stats, now));
            }
        }
        out
    }

    pub fn new_tick(&mut self, t: &wbp_proto::packets::NewTick, now: i64) -> Vec<Upgrade> {
        // the next tick in order was only read late (the pup was busy), so nothing was missed: keep the picture
        let next_in_order =
            self.last_tick_id >= 0 && t.tick_id == self.last_tick_id.wrapping_add(1);
        if self.last_tick_at > 0 && now - self.last_tick_at > TICK_GAP_MS && !next_in_order {
            self.watch.forget();
        }
        self.last_tick_at = now;
        self.last_tick_id = t.tick_id;
        let mut out = self.watch.due(now);
        for s in &t.statuses {
            if s.stats.is_empty() {
                continue;
            }
            if s.id == self.my_id && self.seen_me {
                out.extend(self.watch.update(&s.stats, now));
            }
        }
        out
    }
}
