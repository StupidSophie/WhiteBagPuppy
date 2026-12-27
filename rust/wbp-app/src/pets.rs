//! Pets (Java `PetInfo` and `MeTracker`'s pet parts): which pet is yours, and what it can do. The game doesn't send
//! your own pet's abilities while you play, so (like Puppy) they come two ways: from pets seen with full details (in
//! the Pet Yard every pet is yours), and from your character list, which the game's server hands out while you're in
//! the Pet Yard or the Daily Quest Room. What's learned is kept in pet-cache.txt, shared with the Java pup.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use wbp_core::players::Thing;
use wbp_proto::packets::{NewTick, ObjectStatus, Update};

pub const CACHE: &str = "pet-cache.txt";

/// The pet stats the game sends.
pub mod stat {
    pub const SKIN: u8 = 25;
    pub const ACCOUNT_ID: u8 = 38;
    pub const OWNER_ACCOUNT_ID: u8 = 54;
    pub const INSTANCE_ID: u8 = 81;
    pub const RARITY: u8 = 84;
    pub const MAX_ABILITY_POWER: u8 = 85;
    pub const ABILITY_POINT: [u8; 3] = [87, 88, 89];
    pub const ABILITY_POWER: [u8; 3] = [90, 91, 92];
    pub const ABILITY_TYPE: [u8; 3] = [93, 94, 95];
    /// any of these on an object makes it a pet (PET_*)
    pub fn is_pet(id: u8) -> bool {
        (81..=95).contains(&id)
    }
}

/// A pet's details, including its abilities.
#[derive(Debug, Clone, PartialEq)]
pub struct Pet {
    pub instance_id: i32,
    pub kind: i32,
    pub skin: i32,
    pub rarity: i32,
    pub max_level: i32,
    pub name: String,
    pub ability_type: [i32; 3],
    pub ability_level: [i32; 3],
    /// feed points put into each ability so far (-1 if unknown)
    pub ability_points: [i32; 3],
    /// when it was learned (Unix ms)
    pub learned_at: i64,
}

impl Default for Pet {
    fn default() -> Self {
        Pet {
            instance_id: -1,
            kind: -1,
            skin: -1,
            rarity: -1,
            max_level: -1,
            name: String::new(),
            ability_type: [-1; 3],
            ability_level: [-1; 3],
            ability_points: [-1; 3],
            learned_at: 0,
        }
    }
}

const FEED_MULT: [f64; 3] = [1.0, 0.65, 0.3];

impl Pet {
    pub fn has_abilities(&self) -> bool {
        self.ability_level.iter().any(|l| *l >= 0)
    }

    /// The ability slot is unlocked: the 2nd at max level 50+, the 3rd at 90+.
    pub fn unlocked(&self, slot: usize) -> bool {
        slot == 0 || (slot == 1 && self.max_level >= 50) || (slot == 2 && self.max_level >= 90)
    }

    /// Feed points still needed to take this ability to the pet's max level (maths from Puppy), or none if unknown.
    pub fn feed_points_to_max(&self, slot: usize) -> Option<i64> {
        if self.ability_points[slot] < 0 || self.max_level <= 0 {
            return None;
        }
        let m = FEED_MULT[slot];
        let have = self.ability_points[slot] as f64 / m;
        let need = (20.0 / m) * (1.08f64.powi(self.max_level - 1) - 1.0) / 0.08;
        Some((need - have).ceil().max(0.0) as i64)
    }

    fn same(&self, o: &Pet) -> bool {
        self.ability_points == o.ability_points
            && self.skin == o.skin
            && self.rarity == o.rarity
            && self.max_level == o.max_level
            && self.ability_type == o.ability_type
            && self.ability_level == o.ability_level
    }

    /// From a pet seen with full details (none without its abilities).
    pub fn of_thing(t: &Thing, now_ms: i64) -> Option<Pet> {
        t.int(stat::ABILITY_POWER[0]).filter(|v| *v >= 0)?;
        let i = |s: u8| t.int(s).unwrap_or(-1);
        Some(Pet {
            instance_id: i(stat::INSTANCE_ID),
            kind: t.object_type,
            skin: i(stat::SKIN),
            rarity: i(stat::RARITY),
            max_level: i(stat::MAX_ABILITY_POWER),
            name: String::new(),
            ability_type: stat::ABILITY_TYPE.map(i),
            ability_level: stat::ABILITY_POWER.map(i),
            ability_points: stat::ABILITY_POINT.map(i),
            learned_at: now_ms,
        })
    }
}

/// Fame cost of one feed, by the pet's max level.
pub fn feed_fame(max_level: i32) -> Option<i64> {
    match max_level {
        30 => Some(15),
        50 => Some(50),
        70 => Some(175),
        90 => Some(625),
        100 => Some(1750),
        _ => None,
    }
}

/// Pet ability names by id (ids as used by Puppy).
pub fn ability_name(kind: i32, slot: usize) -> String {
    match kind {
        402 => "Attack Close",
        404 => "Attack Mid",
        405 => "Attack Far",
        406 => "Electric",
        407 => "Heal",
        408 => "Magic Heal",
        409 => "Savage",
        410 => "Decoy",
        411 => "Rising Fury",
        _ => return format!("Ability {}", slot + 1),
    }
    .into()
}

pub fn rarity_name(r: i32) -> &'static str {
    match r {
        0 => "Common",
        1 => "Uncommon",
        2 => "Rare",
        3 => "Legendary",
        4 => "Divine",
        _ => "",
    }
}

// ------------------------------------------------------------------------------------------------ pet-cache.txt

/// Everything remembered: pets by instance id, which pet each character has out ("accountId:charId"), and the feed
/// power of your food (for the feeding planner).
#[derive(Debug, Clone, PartialEq)]
pub struct Cache {
    pub feed_power: i32,
    pub of_char: BTreeMap<String, i32>,
    pub pets: BTreeMap<i32, Pet>,
}

impl Default for Cache {
    fn default() -> Self {
        Cache {
            feed_power: 500,
            of_char: BTreeMap::new(),
            pets: BTreeMap::new(),
        }
    }
}

fn int(s: &str) -> Option<i32> {
    s.trim().parse().ok()
}

impl Cache {
    pub fn load(path: &Path) -> Cache {
        let mut c = Cache::default();
        for line in std::fs::read_to_string(path).unwrap_or_default().lines() {
            let f: Vec<&str> = line.split('|').collect();
            match f[0] {
                "feed" if f.len() >= 2 => {
                    if let Some(v) = int(f[1]) {
                        c.feed_power = v;
                    }
                }
                "char" if f.len() >= 3 => {
                    if let Some(v) = int(f[2]) {
                        c.of_char.insert(f[1].to_string(), v);
                    }
                }
                "pet" if f.len() >= 14 => {
                    // a bad line is skipped
                    let read = || -> Option<Pet> {
                        let mut p = Pet {
                            instance_id: int(f[1])?,
                            kind: int(f[2])?,
                            skin: int(f[3])?,
                            rarity: int(f[4])?,
                            max_level: int(f[5])?,
                            learned_at: f[12].trim().parse().ok()?,
                            name: f[13].to_string(),
                            ..Default::default()
                        };
                        for i in 0..3 {
                            p.ability_type[i] = int(f[6 + i * 2])?;
                            p.ability_level[i] = int(f[7 + i * 2])?;
                        }
                        for i in 0..3 {
                            if let Some(v) = f.get(14 + i) {
                                p.ability_points[i] = int(v)?;
                            }
                        }
                        Some(p)
                    };
                    if let Some(p) = read() {
                        c.pets.insert(p.instance_id, p);
                    }
                }
                _ => {}
            }
        }
        c
    }

    pub fn save(&self, path: &Path) {
        let mut out = format!("feed|{}\n", self.feed_power);
        for (k, v) in &self.of_char {
            out += &format!("char|{}|{v}\n", k.replace('|', "/"));
        }
        for p in self.pets.values() {
            out += &format!(
                "pet|{}|{}|{}|{}|{}",
                p.instance_id, p.kind, p.skin, p.rarity, p.max_level
            );
            for i in 0..3 {
                out += &format!("|{}|{}", p.ability_type[i], p.ability_level[i]);
            }
            out += &format!(
                "|{}|{}",
                p.learned_at,
                p.name.replace('|', "/").replace('\n', " ")
            );
            for i in 0..3 {
                out += &format!("|{}", p.ability_points[i]);
            }
            out.push('\n');
        }
        let _ = std::fs::write(path, out);
    }

    /// Remembers a pet with its abilities; true if it changed what was known.
    pub fn remember(&mut self, p: Pet) -> bool {
        if p.instance_id < 0 || !p.has_abilities() {
            return false;
        }
        if self.pets.get(&p.instance_id).is_some_and(|o| o.same(&p)) {
            return false;
        }
        self.pets.insert(p.instance_id, p);
        true
    }

    /// The pet this character has out, if known.
    pub fn of(&self, account: &str, char_id: i32) -> Option<&Pet> {
        self.of_char
            .get(&format!("{account}:{char_id}"))
            .and_then(|i| self.pets.get(i))
    }
}

/// Changes pet-cache.txt as it is on disk now (the Java pup writes it too), so neither pup loses what the other
/// learned. Returns the cache after the change.
pub fn update_file(path: &Path, change: impl FnOnce(&mut Cache) -> bool) -> Cache {
    let mut c = Cache::load(path);
    if change(&mut c) {
        c.save(path);
    }
    c
}

/// Reads the character list the game's server gave (its pets) into the cache; how many characters' pets it read.
pub fn read_char_list(xml: &str, account: &str, now_ms: i64, c: &mut Cache) -> usize {
    let Some(root) = wbp_items::dom::parse(xml) else {
        return 0;
    };
    let num = |s: &str| int(s).unwrap_or(-1);
    let mut found = 0;
    for ch in root.all("Char") {
        let char_id = num(ch.attr("id"));
        let Some(pe) = ch.all("Pet").into_iter().next() else {
            continue;
        };
        if char_id < 0 {
            continue;
        }
        let mut p = Pet {
            instance_id: num(pe.attr("instanceId")),
            kind: num(pe.attr("type")),
            skin: num(pe.attr("skin")),
            rarity: num(pe.attr("rarity")),
            max_level: num(pe.attr("maxAbilityPower")),
            name: pe.attr("name").to_string(),
            learned_at: now_ms,
            ..Default::default()
        };
        for (i, a) in pe.all("Ability").into_iter().take(3).enumerate() {
            p.ability_type[i] = num(a.attr("type"));
            p.ability_level[i] = num(a.attr("power"));
            p.ability_points[i] = num(a.attr("points"));
        }
        if p.instance_id < 0 {
            continue;
        }
        c.of_char
            .insert(format!("{account}:{char_id}"), p.instance_id);
        c.pets.insert(p.instance_id, p);
        found += 1;
    }
    found
}

/// Asks the game's server for your character list with the login token your game client already uses (the same
/// request Puppy makes). The token goes only to the game's own server. The list's text, or none on failure.
pub fn fetch_char_list(token: &str) -> Option<String> {
    let enc: String = token
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => {
                (b as char).to_string()
            }
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    let params = format!(
        "do_login=true&accessToken={enc}&game_net=Unity&play_platform=Unity&game_net_user_id"
    );
    let r = ureq::post(&format!(
        "https://www.realmofthemadgod.com/char/list?{params}"
    ))
    .timeout(std::time::Duration::from_secs(12))
    .set("Content-Type", "text/plain; charset=utf-8")
    .send_string(&params)
    .ok()?;
    if r.status() != 200 {
        return None;
    }
    r.into_string().ok()
}

/// The places the game's server hands out the character list in.
pub fn list_place(map: &str) -> bool {
    map == "Pet Yard" || map == "Daily Quest Room"
}

// ------------------------------------------------------------------------------------------------ the pets in view

/// One object that might be a pet: its stats, and how close it has stayed to you.
#[derive(Debug, Clone)]
struct Seen {
    t: Thing,
    near: f64,
    samples: u32,
}

/// The pets in view, to tell which is yours (Java `MeTracker.pet`).
#[derive(Debug, Default)]
pub struct Watch {
    others: HashMap<i32, Seen>,
    /// the game's active-pet id (ACTIVEPETUPDATE)
    pub active_instance: Option<i32>,
}

fn might_be_pet(s: &ObjectStatus) -> bool {
    s.stats
        .iter()
        .any(|st| st.id == stat::OWNER_ACCOUNT_ID || stat::is_pet(st.id))
}

impl Watch {
    pub fn map_info(&mut self) {
        self.others.clear();
    }

    /// New objects: anything that might be a pet is watched. In the Pet Yard every pet is yours: those with full
    /// details are given back to be remembered.
    pub fn update(
        &mut self,
        u: &Update,
        my_id: i32,
        is_pet_class: &dyn Fn(i32) -> bool,
        pet_yard: bool,
        now_ms: i64,
    ) -> Vec<Pet> {
        let mut learned = Vec::new();
        for o in &u.new_objects {
            if o.status.id == my_id || !(is_pet_class(o.kind as i32) || might_be_pet(&o.status)) {
                continue;
            }
            let mut t = Thing::new(o.kind as i32);
            t.apply(&o.status);
            if pet_yard {
                learned.extend(Pet::of_thing(&t, now_ms));
            }
            self.others.insert(
                o.status.id,
                Seen {
                    t,
                    near: f64::NAN,
                    samples: 0,
                },
            );
        }
        for id in &u.drops {
            self.others.remove(id);
        }
        learned
    }

    /// Stat changes, and how close each pet is to you (smoothed over time). `me`: your position.
    pub fn new_tick(&mut self, t: &NewTick, me: Option<(f32, f32)>) {
        for s in &t.statuses {
            if let Some(x) = self.others.get_mut(&s.id) {
                x.t.apply(s);
            }
        }
        let Some((mx, my)) = me.filter(|(x, _)| !x.is_nan()) else {
            return;
        };
        for x in self.others.values_mut() {
            if x.t.x.is_nan() {
                continue;
            }
            let d = ((x.t.x - mx) as f64).hypot((x.t.y - my) as f64);
            x.near = if x.near.is_nan() {
                d
            } else {
                x.near * 0.85 + d * 0.15
            };
            x.samples += 1;
        }
    }

    /// Your pet if it's in view. Best match: the game's active-pet id, then your account as owner, then the pet that
    /// has stayed closest to you (your pet follows you around; other people's don't).
    pub fn pet(&self, my_account: &str, is_pet_class: &dyn Fn(i32) -> bool) -> Option<Thing> {
        let mut best: Option<(&Seen, f64)> = None;
        for s in self.others.values() {
            let score = if self.active_instance.is_some()
                && s.t.int(stat::INSTANCE_ID) == self.active_instance
            {
                1000.0
            } else if !my_account.is_empty() && s.t.text(stat::OWNER_ACCOUNT_ID) == my_account {
                500.0
            } else if is_pet_class(s.t.object_type) && s.samples >= 8 && s.near < 3.0 {
                100.0 - s.near
            } else {
                0.0
            };
            if score > 0.0 && best.is_none_or(|(_, b)| score > b) {
                best = Some((s, score));
            }
        }
        best.map(|(s, _)| s.t.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_reads_as_the_java_writes_it() {
        let text = "feed|650\nchar|acc:7|1234\npet|1234|32613|33000|3|90|402|85|407|60|410|-1|1765000000000|Gummy Bear|9000|500|-1\n";
        let dir = std::env::temp_dir().join(format!("wbp-pets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(CACHE);
        std::fs::write(&f, text).unwrap();
        let c = Cache::load(&f);
        assert_eq!(c.feed_power, 650);
        let p = c.of("acc", 7).unwrap();
        assert_eq!(
            (p.max_level, p.ability_level, p.ability_points[1]),
            (90, [85, 60, -1], 500)
        );
        c.save(&f);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), text);
        let mut d = c.clone();
        assert!(!d.remember(p.clone()));
        let mut q = p.clone();
        q.ability_level[0] = 86;
        assert!(d.remember(q));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_character_list_and_the_planner() {
        let xml = r#"<?xml version="1.0"?><Chars><Char id="7"><ObjectType>782</ObjectType><Pet name="Gummy Bear" type="32613" instanceId="1234" rarity="3" maxAbilityPower="90" skin="33000"><Abilities><Ability type="402" power="85" points="9000"/><Ability type="407" power="60" points="500"/></Abilities></Pet></Char><Char id="8"/></Chars>"#;
        let mut c = Cache::default();
        assert_eq!(read_char_list(xml, "acc", 5, &mut c), 1);
        let p = c.of("acc", 7).unwrap();
        assert_eq!(
            (p.kind, p.skin, p.ability_type, p.name.as_str()),
            (32613, 33000, [402, 407, -1], "Gummy Bear")
        );
        assert!(p.unlocked(1) && p.unlocked(2));
        // 20 * (1.08^89 - 1) / 0.08 at full rate
        let need = p.feed_points_to_max(0).unwrap();
        let want = ((20.0 * (1.08f64.powi(89) - 1.0) / 0.08) - 9000.0).ceil() as i64;
        assert_eq!(need, want);
        assert_eq!(feed_fame(90), Some(625));
        // the Java's own answers for the same points (PetInfo.feedPointsToMax)
        let java = [
            (30, [0, 2430, 6932]),
            (50, [1607, 15550, 35357]),
            (70, [41354, 76698, 167845]),
            (90, [226610, 361708, 785367]),
            (100, [499954, 782237, 1696514]),
        ];
        for (max, want) in java {
            let q = Pet {
                max_level: max,
                ability_points: [9000, 500, 0],
                ..Default::default()
            };
            assert_eq!(
                [0, 1, 2].map(|k| q.feed_points_to_max(k).unwrap()),
                want,
                "max {max}"
            );
        }
        assert_eq!(ability_name(407, 1), "Heal");
        assert_eq!(ability_name(1, 2), "Ability 3");
        assert_eq!(rarity_name(3), "Legendary");
    }
}
