//! Damage leaderboards for each run (the Java pup's `DpsTracker`): every enemy hit gets a fight, and every big enemy
//! (a boss or miniboss by the game's labels, or 10,000 HP or more) its own board, then the whole run.
//!
//! Other players' (and their pets' and minions') damage is the server's DAMAGE packets. Yours is worked out shot by
//! shot as the game does: each shot's damage rolled from the weapon's range with the map's dice, times your Attack
//! (Weak, Damaging and the exaltation bonus too), and each hit (your ENEMYHIT) less the enemy's Defense (Armor Broken,
//! Armored, Exposed and Curse included). Shots the server fires for you (abilities) bring their damage. Without the
//! game files your damage is the health loss nobody else's damage explains. Oryx 3's guarded hits are counted apart,
//! and who used the Wine Cellar Incantation and the Oryx runes is noted from the game's messages.
//!
//! Time is passed in (ms), so a recording replays the same.

use std::collections::{BTreeMap, HashMap, VecDeque};

use regex::Regex;
use wbp_proto::game::{
    Damage, EnemyHit, GlobalNotification, Notification, PlayerShoot, ServerPlayerShoot, Text,
};
use wbp_proto::packets::{CreateSuccess, MapInfo, NewTick, Stat, StatValue, Update};

use crate::bags::clean_map_name;

/// Enemies with at least this much max health get a board of their own.
pub const BOSS_HP: i32 = 10_000;
const MAX_RUNS: usize = 30;
const MAX_HP_STAT: u8 = 0;
const HP_STAT: u8 = 1;
const NAME_STAT: u8 = 31;
const ACCOUNT_ID_STAT: u8 = 38;
const ANIMATION_STAT: u8 = 125;
const ATTACK_STAT: u8 = 20;
const DEFENSE_STAT: u8 = 21;
const CONDITION_STAT: u8 = 29;
const NEW_CON_STAT: u8 = 96;
const EXALT_DMG_STAT: u8 = 113;
const SKIN_STAT: u8 = 25;
const TEX1_STAT: u8 = 32;
const TEX2_STAT: u8 = 33;
const UNIQUE_DATA_STAT: u8 = 80;
const WEAK: i32 = 0x4;
const DAMAGING: i32 = 0x40000;
/// Oryx 3 and his guarded animations (from Puppy): hits during them are guarded hits.
const ORYX_3: i32 = 45363;
const ORYX_GUARD: i32 = -935_464_302;
const ORYX_GUARD_EXALTED: i32 = -918_686_683;

/// Your key on a fight's damage.
pub const YOU: &str = "\u{0}you";
pub const UNKNOWN: &str = "Other / unknown";

/// What the tracker needs from the game files.
pub trait GameInfo {
    /// The name the game shows ("Enemy #type" when unknown).
    fn name(&self, t: i32) -> Option<String>;
    fn labels(&self, t: i32) -> String;
    fn class(&self, t: i32) -> String;
    /// A weapon's shot: (min damage, max damage, armor piercing).
    fn projectile(&self, weapon: i32, id: i32) -> Option<(i32, i32, bool)>;
    fn slot_type(&self, t: i32) -> i32;
    /// Its internal name (`id`), such as "Gravestone 1".
    fn id_name(&self, _t: i32) -> String {
        String::new()
    }
    /// A class's stat caps (HP, MP, ATT, DEF, SPD, DEX, VIT, WIS), if it's a class.
    fn class_max(&self, _t: i32) -> Option<[i32; 8]> {
        None
    }
}

/// No game files: names are numbers and your damage is the health nobody else's explains.
pub struct NoInfo;

impl GameInfo for NoInfo {
    fn name(&self, _: i32) -> Option<String> {
        None
    }
    fn labels(&self, _: i32) -> String {
        String::new()
    }
    fn class(&self, _: i32) -> String {
        String::new()
    }
    fn projectile(&self, _: i32, _: i32) -> Option<(i32, i32, bool)> {
        None
    }
    fn slot_type(&self, _: i32) -> i32 {
        -1
    }
}

/// What kind of enemy a board is for (from the game's labels, as Puppy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    Boss,
    Miniboss,
    #[default]
    Other,
    WholeRun,
}

impl Kind {
    pub fn java_name(self) -> &'static str {
        match self {
            Kind::Boss => "BOSS",
            Kind::Miniboss => "MINIBOSS",
            Kind::Other => "OTHER",
            Kind::WholeRun => "WHOLE_RUN",
        }
    }

    pub fn of_java(s: &str) -> Kind {
        match s {
            "BOSS" => Kind::Boss,
            "MINIBOSS" => Kind::Miniboss,
            "WHOLE_RUN" => Kind::WholeRun,
            _ => Kind::Other,
        }
    }
}

/// BOSS or MINIBOSS from an enemy's labels.
pub fn kind_of(info: &dyn GameInfo, t: i32) -> Kind {
    for s in info
        .labels(t)
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
    {
        if s.eq_ignore_ascii_case("BOSS") {
            return Kind::Boss;
        }
        if s.eq_ignore_ascii_case("MINIBOSS") {
            return Kind::Miniboss;
        }
    }
    Kind::Other
}

/// One player's line on a board.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub name: String,
    pub you: bool,
    pub damage: i64,
    pub percent: f64,
    pub dps: f64,
    /// Oryx 3's guarded hits and their damage
    pub guard_hits: i64,
    pub guard_dmg: i64,
    /// every hit they landed (Java 2.34.74, for "N of their hits were guarded"); -1 when not known
    pub hits: i64,
    /// damage taken during the fight and how many hits (-1: unknown)
    pub taken_dmg: i64,
    pub taken_hits: i64,
    /// weapon, ability, armour, ring (-1 empty); none if never seen
    pub gear: Option<Vec<i32>>,
    /// when they died or left during the fight (0: they didn't)
    pub gone_ms: i64,
    pub died: bool,
    /// their class (object type), or -1
    pub class_type: i32,
    pub skin: i32,
    pub tex1: i32,
    pub tex2: i32,
    /// each gear slot's item data (enchantments)
    pub gear_data: Option<Vec<String>>,
}

/// A leaderboard: one big enemy, or the whole run.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Board {
    pub kind: Kind,
    pub taken_dmg: i64,
    pub taken_hits: i64,
    pub has_guard: bool,
    pub title: String,
    pub max_hp: i32,
    pub seconds: f64,
    pub killed: bool,
    pub total: i64,
    pub rows: Vec<Row>,
    pub saved_early: bool,
    /// when it died (its last hit), for kills saved straight away; 0 otherwise
    pub end_ms: i64,
    /// "Inc: Katy  ·  Runes: Shield Bob, ..." or ""
    pub keys: String,
    pub key_map: BTreeMap<String, String>,
    pub enemy_type: i32,
    pub map: String,
}

/// Damage dealt to one enemy.
#[derive(Debug, Clone, Default)]
struct Fight {
    enemy_type: i32,
    enemy_name: String,
    max_hp: i32,
    hp: i64,
    hp_lost: i64,
    first_hit_ms: i64,
    last_hit_ms: i64,
    my_hits: i64,
    killed: bool,
    saved_early: bool,
    from_packets: Vec<(String, i64)>,
    guarded: Vec<(String, [i64; 2])>,
    guard_hp_lost: i64,
    my_guard_hits: i64,
    my_calc: i64,
    my_guard_calc: i64,
    my_calc_hits: i64,
    /// every hit each player landed (Java 2.34.74)
    hit_count: Vec<(String, i64)>,
    /// each player's damage by what they had on when it landed (Java V1): name -> (kit key, damage)
    kit_damage: Vec<(String, Vec<(String, i64)>)>,
}

impl Fight {
    /// Damage this player did, filed under what they have on (`kit`).
    fn credit_kit(&mut self, who: &str, kit: Option<String>, dmg: i64) {
        let (Some(kit), true) = (kit, dmg > 0) else {
            return;
        };
        let pos = match self.kit_damage.iter().position(|(n, _)| n == who) {
            Some(p) => p,
            None => {
                self.kit_damage.push((who.to_string(), Vec::new()));
                self.kit_damage.len() - 1
            }
        };
        merge(&mut self.kit_damage[pos].1, &kit, dmg);
    }
}

fn merge(v: &mut Vec<(String, i64)>, who: &str, d: i64) {
    match v.iter_mut().find(|(k, _)| k == who) {
        Some((_, x)) => *x += d,
        None => v.push((who.to_string(), d)),
    }
}

impl Fight {
    fn touch(&mut self, now: i64) {
        if self.first_hit_ms == 0 {
            self.first_hit_ms = now;
        }
        self.last_hit_ms = self.last_hit_ms.max(now);
    }

    fn by_name(&self) -> Vec<(String, i64)> {
        let mut out = self.from_packets.clone();
        let reported: i64 = self.from_packets.iter().map(|(_, v)| v).sum();
        if self.my_calc_hits > 0 {
            let mine = if self.my_hits > self.my_calc_hits {
                (self.my_calc as f64 * self.my_hits as f64 / self.my_calc_hits as f64).round()
                    as i64
            } else {
                self.my_calc
            };
            merge(&mut out, YOU, mine);
            return out;
        }
        let residual = self.hp_lost - reported;
        if residual > 0 && self.my_hits > 0 {
            merge(&mut out, YOU, residual);
        }
        out
    }

    fn guarded_by_name(&self) -> Vec<(String, [i64; 2])> {
        let mut out = self.guarded.clone();
        let reported: i64 = self.guarded.iter().map(|(_, g)| g[1]).sum();
        let mut add = |hits: i64, dmg: i64| match out.iter_mut().find(|(k, _)| k == YOU) {
            Some((_, g)) => {
                g[0] += hits;
                g[1] += dmg;
            }
            None => out.push((YOU.to_string(), [hits, dmg])),
        };
        if self.my_calc_hits > 0 {
            if self.my_guard_calc > 0 || self.my_guard_hits > 0 {
                add(self.my_guard_hits, self.my_guard_calc);
            }
        } else if self.my_guard_hits > 0 {
            add(self.my_guard_hits, (self.guard_hp_lost - reported).max(0));
        }
        out
    }

    fn seconds(&self) -> f64 {
        ((self.last_hit_ms - self.first_hit_ms) as f64 / 1000.0).max(1.0)
    }

    fn total(&self) -> i64 {
        self.by_name().iter().map(|(_, v)| v).sum()
    }
}

/// Everything from one visit to a map.
#[derive(Debug, Clone, Default)]
pub struct Run {
    pub map_name: String,
    pub start_ms: i64,
    fights: Vec<Fight>,
    you_name: String,
    taken: Vec<(i64, i64)>,
    hit_times: Vec<i64>,
    taken_by: HashMap<String, Vec<(i64, i64)>>,
    gear: HashMap<String, Vec<i32>>,
    gone: HashMap<String, (i64, bool)>,
    classes: HashMap<String, i32>,
    skins: HashMap<String, i32>,
    dyes: HashMap<String, [i32; 2]>,
    gear_data: HashMap<String, Vec<String>>,
    /// the gear (and item data) behind each kit key (Java V1)
    kit_gear: HashMap<String, Vec<i32>>,
    kit_data: HashMap<String, Vec<String>>,
    used: Vec<(String, String)>,
    opened_with: Vec<(String, String)>,
    last_used_ms: i64,
}

fn put(v: &mut Vec<(String, String)>, k: &str, val: &str) {
    match v.iter_mut().find(|(x, _)| x == k) {
        Some((_, x)) => *x = val.to_string(),
        None => v.push((k.to_string(), val.to_string())),
    }
}

impl Run {
    fn new(map_name: String, start_ms: i64) -> Run {
        Run {
            map_name,
            start_ms,
            you_name: "You".into(),
            ..Default::default()
        }
    }

    fn key_list(&self) -> Vec<(String, String)> {
        let mut all = self.opened_with.clone();
        for (k, v) in &self.used {
            put(&mut all, k, v);
        }
        all
    }

    fn keys_line(&self) -> String {
        let all = self.key_list();
        let get = |k: &str| all.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
        let mut b = String::new();
        if let Some(i) = get("Inc") {
            b.push_str(&format!("Inc: {i}"));
        }
        let mut r = String::new();
        for k in ["Shield", "Sword", "Helm", "Rune"] {
            if let Some(v) = get(k) {
                if !r.is_empty() {
                    r.push_str(", ");
                }
                if k != "Rune" {
                    r.push_str(k);
                    r.push(' ');
                }
                r.push_str(&v);
            }
        }
        if !r.is_empty() {
            if !b.is_empty() {
                b.push_str("  \u{b7}  ");
            }
            b.push_str("Runes: ");
            b.push_str(&r);
        }
        b
    }

    /// The key for what this player has on right now (none if not seen yet), remembering the gear behind it.
    fn kit_now(&mut self, who: &str) -> Option<String> {
        let g = self.gear.get(who)?.clone();
        let d = self.gear_data.get(who).cloned();
        let key = format!(
            "{g:?}{}",
            d.as_ref()
                .map_or(String::new(), |d| format!("|{}", d.join(",")))
        );
        self.kit_gear.entry(key.clone()).or_insert(g);
        if let Some(d) = d {
            self.kit_data.entry(key.clone()).or_insert(d);
        }
        Some(key)
    }

    /// The kit this player did the most damage with in these fights (none if their gear was never seen), so a board
    /// shows what did the work, not what they had on at the end (Java V1, `bestKit`).
    fn best_kit<'a>(
        &self,
        who: &str,
        fights: impl IntoIterator<Item = &'a Fight>,
    ) -> Option<String> {
        let mut sum: Vec<(String, i64)> = Vec::new();
        for f in fights {
            if let Some((_, k)) = f.kit_damage.iter().find(|(n, _)| n == who) {
                for (kit, d) in k {
                    merge(&mut sum, kit, *d);
                }
            }
        }
        let mut best: Option<String> = None;
        let mut most = 0;
        for (kit, d) in sum {
            if d > most {
                most = d;
                best = Some(kit);
            }
        }
        best
    }

    fn taken_between(&self, from: i64, to: i64) -> (i64, i64) {
        let dmg = self
            .taken
            .iter()
            .filter(|(t, _)| *t >= from && *t <= to)
            .map(|(_, d)| d)
            .sum();
        let hits = self
            .hit_times
            .iter()
            .filter(|t| **t >= from && **t <= to)
            .count() as i64;
        (dmg, hits)
    }

    fn taken_by(&self, who: &str, from: i64, to: i64) -> (i64, i64) {
        if who == YOU {
            return self.taken_between(from, to);
        }
        match self.taken_by.get(who) {
            None => (0, 0),
            Some(l) => l
                .iter()
                .filter(|(t, _)| *t >= from && *t <= to)
                .fold((0, 0), |(d, h), (_, x)| (d + x, h + 1)),
        }
    }

    pub fn has_damage(&self) -> bool {
        self.fights.iter().any(|f| f.total() > 0)
    }

    fn board_of(&self, f: &Fight, any: bool, info: &dyn GameInfo) -> Option<Board> {
        let by = f.by_name();
        let t = by.iter().map(|(_, v)| v).sum();
        self.board_from(f, &by, t, any, info)
    }

    /// A fight's board from its damage by player (`by`, totalling `t`), worked out once by the caller.
    fn board_from(
        &self,
        f: &Fight,
        by: &[(String, i64)],
        t: i64,
        any: bool,
        info: &dyn GameInfo,
    ) -> Option<Board> {
        if t <= 0 {
            return None;
        }
        let kind = kind_of(info, f.enemy_type);
        if !any && kind == Kind::Other && f.max_hp < BOSS_HP {
            return None;
        }
        let guard = f.guarded_by_name();
        let mut rows = self.rows(
            by,
            t,
            f.seconds(),
            &guard,
            (f.first_hit_ms, f.last_hit_ms),
            f.killed,
            std::slice::from_ref(f),
        );
        for r in rows.iter_mut() {
            // your own hits come from your shots (the server doesn't send damage packets for them)
            let count = |n: &str| {
                f.hit_count
                    .iter()
                    .find(|(k, _)| k == n)
                    .map_or(0, |(_, v)| *v)
            };
            let n = if r.you {
                f.my_hits.max(count(YOU))
            } else {
                count(&r.name)
            };
            if n > 0 {
                r.hits = n.max(r.guard_hits);
            }
        }
        let (td, th) = self.taken_between(f.first_hit_ms, f.last_hit_ms);
        Some(Board {
            kind,
            taken_dmg: td,
            taken_hits: th,
            has_guard: !guard.is_empty(),
            title: f.enemy_name.clone(),
            max_hp: f.max_hp,
            seconds: f.seconds(),
            killed: f.killed,
            total: t,
            rows,
            saved_early: f.saved_early,
            enemy_type: f.enemy_type,
            map: self.map_name.clone(),
            ..Default::default()
        })
    }

    /// The big enemies' boards in the order they were fought, then the whole run.
    pub fn boards(&self, info: &dyn GameInfo) -> Vec<Board> {
        let mut out = Vec::new();
        let mut all: Vec<(String, i64)> = Vec::new();
        let mut all_guard: Vec<(String, [i64; 2])> = Vec::new();
        let (mut all_total, mut first, mut last) = (0i64, i64::MAX, 0i64);
        let mut sorted: Vec<&Fight> = self.fights.iter().collect();
        sorted.sort_by_key(|f| f.first_hit_ms);
        for f in sorted {
            let by = f.by_name();
            let t: i64 = by.iter().map(|(_, v)| v).sum();
            if t <= 0 {
                continue;
            }
            for (k, v) in &by {
                merge(&mut all, k, *v);
            }
            for (k, g) in f.guarded_by_name() {
                match all_guard.iter_mut().find(|(x, _)| *x == k) {
                    Some((_, a)) => {
                        a[0] += g[0];
                        a[1] += g[1];
                    }
                    None => all_guard.push((k, g)),
                }
            }
            all_total += t;
            first = first.min(f.first_hit_ms);
            last = last.max(f.last_hit_ms);
            if let Some(b) = self.board_from(f, &by, t, false, info) {
                out.push(b);
            }
        }
        if all_total > 0 {
            let secs = ((last - first) as f64 / 1000.0).max(1.0);
            let rows = self.rows(
                &all,
                all_total,
                secs,
                &all_guard,
                (i64::MIN, i64::MAX),
                false,
                &self.fights,
            );
            let (td, th) = self.taken_between(i64::MIN, i64::MAX);
            out.push(Board {
                kind: Kind::WholeRun,
                taken_dmg: td,
                taken_hits: th,
                has_guard: !all_guard.is_empty(),
                title: "Whole run (every enemy)".into(),
                max_hp: 0,
                seconds: secs,
                killed: false,
                total: all_total,
                rows,
                enemy_type: -1,
                ..Default::default()
            });
        }
        let k = self.keys_line();
        if !k.is_empty() {
            let km: BTreeMap<String, String> = self.key_list().into_iter().collect();
            let mut boss = false;
            for b in out.iter_mut().filter(|b| b.kind == Kind::Boss) {
                b.keys = k.clone();
                b.key_map = km.clone();
                boss = true;
            }
            if !boss {
                if let Some(b) = out.first_mut() {
                    b.keys = k;
                    b.key_map = km;
                }
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn rows(
        &self,
        by_name: &[(String, i64)],
        total: i64,
        secs: f64,
        guard: &[(String, [i64; 2])],
        (from, to): (i64, i64),
        killed: bool,
        fights: &[Fight],
    ) -> Vec<Row> {
        let mut rows = Vec::new();
        for (who, dmg) in by_name {
            if *dmg <= 0 {
                continue;
            }
            let you = who == YOU;
            let mut r = Row {
                name: if you {
                    format!("{} (you)", self.you_name)
                } else {
                    who.clone()
                },
                you,
                damage: *dmg,
                percent: 100.0 * *dmg as f64 / total as f64,
                dps: *dmg as f64 / secs,
                taken_dmg: -1,
                taken_hits: -1,
                hits: -1,
                class_type: -1,
                skin: -1,
                ..Default::default()
            };
            if let Some((_, g)) = guard.iter().find(|(k, _)| k == who) {
                r.guard_hits = g[0];
                r.guard_dmg = g[1];
            }
            if who != UNKNOWN {
                (r.taken_dmg, r.taken_hits) = self.taken_by(who, from, to);
                let ct = self.classes.get(who).copied();
                if let Some(c) = ct {
                    r.class_type = c;
                }
                if let Some(&sk) = self.skins.get(who) {
                    if sk > 0 && ct != Some(sk) {
                        r.skin = sk;
                    }
                }
                if let Some(d) = self.dyes.get(who) {
                    r.tex1 = d[0];
                    r.tex2 = d[1];
                }
                // the gear they did the most damage in here (Java V1); what they had on last if that's not known
                match self.best_kit(who, fights) {
                    Some(kit) => {
                        r.gear = self.kit_gear.get(&kit).cloned();
                        r.gear_data = self.kit_data.get(&kit).cloned();
                    }
                    None => {
                        r.gear = self.gear.get(who).cloned();
                        r.gear_data = self.gear_data.get(who).cloned();
                    }
                }
                if let Some(&(at, died)) = self.gone.get(who) {
                    let grace = if killed {
                        if died {
                            3_000
                        } else {
                            0
                        }
                    } else {
                        15_000
                    };
                    if at >= from && (to == i64::MAX || at <= to.saturating_add(grace)) {
                        r.gone_ms = at;
                        r.died = died;
                    }
                }
            }
            rows.push(r);
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.damage));
        rows
    }
}

/// The game's damage dice, seeded per map.
#[derive(Debug, Clone)]
pub struct Rng {
    seed: i64,
}

impl Rng {
    pub fn new(seed: i32) -> Rng {
        Rng { seed: seed as i64 }
    }

    /// The next number (the game's own sequence).
    pub fn roll(&mut self) -> i64 {
        let right16 = (self.seed >> 16).wrapping_mul(0x41A7);
        let left = (self.seed & 0xFFFF).wrapping_mul(0x41A7);
        let right15 = right16 >> 15;
        let right_and = (right16 & 0x7FFF) << 16;
        let sum = left.wrapping_add(right_and).wrapping_add(right15);
        let v = if sum <= 0x7FFF_FFFF {
            sum
        } else {
            ((sum as i32).wrapping_sub(0x7FFF_FFFF)) as u32 as i64
        };
        self.seed = v;
        v
    }
}

/// The game's defence rule: at least 10% of the damage gets through.
pub fn damage_with_defense(
    damage: i32,
    armor_piercing: bool,
    defence: i32,
    cond: i32,
    cond2: i32,
) -> i32 {
    if damage == 0 {
        return 0;
    }
    let mut defence = defence;
    if armor_piercing || cond & 0x400_0000 != 0 {
        defence = 0;
    } else if cond & 0x200_0000 != 0 {
        defence = (defence as f64 * 1.5) as i32;
    }
    if cond2 & 0x20000 != 0 {
        defence -= 20;
    }
    let mut dmg = ((damage * 2) / 20).max(damage - defence);
    if cond & 0x100_0000 != 0 {
        dmg = 0;
    }
    if cond2 & 0x8 != 0 {
        dmg = (dmg as f64 * 0.9) as i32;
    }
    if cond2 & 0x40 != 0 {
        dmg = (dmg as f64 * 1.25) as i32;
    }
    dmg
}

fn is_main_weapon(slot: i32) -> bool {
    matches!(slot, 1 | 2 | 3 | 8 | 17 | 24)
}

/// "Name,title code" -> "Name".
pub fn clean_name(n: &str) -> String {
    let out = n.split(',').next().unwrap_or("").trim();
    if out.is_empty() {
        n.trim().to_string()
    } else {
        out.to_string()
    }
}

fn int(stats: &[Stat], id: u8) -> Option<i32> {
    stats.iter().find_map(|s| match (&s.value, s.id == id) {
        (StatValue::Int(v), true) => Some(*v),
        _ => None,
    })
}

fn text(stats: &[Stat], id: u8) -> Option<String> {
    stats.iter().find_map(|s| match (&s.value, s.id == id) {
        (StatValue::Text(t), true) if !t.is_empty() => Some(t.clone()),
        _ => None,
    })
}

/// A run's map is the realm (kills are saved as soon as they die there: a realm visit can last hours).
pub fn is_realm(map: &str) -> bool {
    let m = map.trim().to_lowercase();
    m.contains("realm of the mad god") || m == "realm" || m == "the realm" || m == "rotmg"
}

/// Something to save: a finished run's boards, or a realm boss that just died.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub map: String,
    pub start_ms: i64,
    pub boards: Vec<Board>,
}

/// The tracker.
/// A weapon's enchantment damage and fire-rate multipliers (Java 2.34.76, `EnchantXml.Bonus`): by projectile, -1
/// for every projectile.
#[derive(Debug, Clone, PartialEq)]
pub struct ShotBonus {
    pub min: HashMap<i32, f32>,
    pub max: HashMap<i32, f32>,
    pub rate: f32,
}

impl Default for ShotBonus {
    fn default() -> Self {
        ShotBonus {
            min: HashMap::new(),
            max: HashMap::new(),
            rate: 1.0,
        }
    }
}

impl ShotBonus {
    pub fn min(&self, projectile: i32) -> f32 {
        self.min.get(&-1).copied().unwrap_or(1.0)
            * if projectile < 0 {
                1.0
            } else {
                self.min.get(&projectile).copied().unwrap_or(1.0)
            }
    }

    pub fn max(&self, projectile: i32) -> f32 {
        self.max.get(&-1).copied().unwrap_or(1.0)
            * if projectile < 0 {
                1.0
            } else {
                self.max.get(&projectile).copied().unwrap_or(1.0)
            }
    }

    /// Adds one enchantment's multipliers (the Java's `combine`).
    pub fn add(&mut self, min: &HashMap<i32, f32>, max: &HashMap<i32, f32>, rate: f32) {
        for (k, v) in min {
            *self.min.entry(*k).or_insert(1.0) *= v;
        }
        for (k, v) in max {
            *self.max.entry(*k).or_insert(1.0) *= v;
        }
        self.rate *= rate;
    }
}

/// Exaltation Mastery's weapon damage multiplier from a class's eight exaltation progress values (Java 2.34.76,
/// `DpsDamage.masteryMultiplier`): each stat's tier by the game's thresholds, the lowest of the eight, at most 4
/// levels of 2.5%. Missing data is neutral.
pub fn mastery_multiplier(progress: Option<&[i32]>) -> f32 {
    let Some(p) = progress.filter(|p| p.len() >= 8) else {
        return 1.0;
    };
    let mut level = 5;
    for &raw in &p[..8] {
        let raw = raw.max(0);
        let l = if raw >= 75 {
            5
        } else if raw >= 50 {
            4
        } else if raw >= 30 {
            3
        } else if raw >= 15 {
            2
        } else if raw >= 5 {
            1
        } else {
            0
        };
        level = level.min(l);
    }
    1.0 + level.min(4) as f32 * 0.025
}

/// A shot's damage scaled the way the game does it when it fires: one float multiply and a truncation, no rounding
/// (100 x 1.05 is 104.99..., so 104) (the Java's `EnchantXml.scaleShotDamage`).
pub fn scale_shot_damage(base: i32, enchant: f32, mastery: f32) -> i32 {
    (base as f32 * enchant * mastery) as i32
}

/// The tooltip's and calculator's order: the enchanted range rounded, then mastery (`EnchantXml.scaleDamage`).
pub fn scale_damage(base: i32, enchant: f32, mastery: f32) -> i32 {
    ((base as f32 * enchant + 0.5).floor() as i32 as f32 * mastery) as i32
}

#[derive(Default)]
pub struct DpsTracker {
    runs: Vec<Run>,
    current: Option<Run>,
    my_id: i32,
    my_name: String,
    player_names: HashMap<i32, String>,
    minion_owner: HashMap<i32, i32>,
    /// id -> (type, max HP, HP)
    enemies: HashMap<i32, [i32; 3]>,
    /// enemy id -> its fight's place in the current run
    fights: HashMap<i32, usize>,
    animation: HashMap<i32, i32>,
    my_hp: i32,
    rng: Option<Rng>,
    my_attack: i32,
    my_cond: i32,
    my_exalt: i32,
    /// Exaltation Mastery (none: x1)
    my_mastery: Option<f32>,
    /// your weapon's damage enchantments
    my_weapon_bonus: ShotBonus,
    enemy_def: HashMap<i32, [i32; 3]>,
    shots: HashMap<i32, (i32, bool)>,
    shot_order: VecDeque<i32>,
    enemy_pos: HashMap<i32, (f32, f32)>,
    /// enemies that just went: (time, x, y, type)
    deaths: VecDeque<(i64, f32, f32, i32)>,
    /// runs ended, and realm bosses killed, to save
    pub saved: Vec<Saved>,
    /// changed since last asked
    pub changed: bool,
}

impl DpsTracker {
    pub fn new() -> DpsTracker {
        DpsTracker {
            my_id: -1,
            my_name: "You".into(),
            my_hp: -1,
            my_attack: -1,
            ..Default::default()
        }
    }

    /// Runs with damage, newest first (the one in progress too).
    pub fn runs(&self) -> Vec<&Run> {
        let mut out: Vec<&Run> = Vec::new();
        if let Some(c) = &self.current {
            if c.has_damage() {
                out.push(c);
            }
        }
        out.extend(self.runs.iter().rev());
        out
    }

    /// The run in progress, if it has damage.
    pub fn current(&self) -> Option<&Run> {
        self.current.as_ref().filter(|c| c.has_damage())
    }

    /// The runs that have ended, newest first (they don't change any more).
    pub fn finished(&self) -> impl Iterator<Item = &Run> {
        self.runs.iter().rev()
    }

    /// The toughest enemy that died in the last `within` ms (the boss whose bag just dropped).
    pub fn last_kill(&self, now: i64, within: i64) -> Option<String> {
        let c = self.current.as_ref()?;
        c.fights
            .iter()
            .filter(|f| f.killed && now - f.last_hit_ms <= within)
            .max_by_key(|f| f.max_hp)
            .map(|f| f.enemy_name.clone())
    }

    pub fn map_info(&mut self, m: &MapInfo, now: i64, info: &dyn GameInfo) {
        let before = self.current.take();
        if let Some(b) = &before {
            self.end_run(b.clone(), info);
        }
        let mut run = Run::new(clean_map_name(&m.name, &m.display_name), now);
        if let Some(b) = before {
            if !b.used.is_empty() && now - b.last_used_ms < 5 * 60_000 {
                run.opened_with = b.used.clone();
            }
        }
        run.you_name = self.my_name.clone();
        self.current = Some(run);
        self.my_id = -1;
        self.player_names.clear();
        self.minion_owner.clear();
        self.enemies.clear();
        self.enemy_pos.clear();
        self.deaths.clear();
        self.fights.clear();
        self.animation.clear();
        self.my_hp = -1;
        self.rng = Some(Rng::new(m.seed));
        self.shots.clear();
        self.shot_order.clear();
        self.enemy_def.clear();
        self.changed = true;
    }

    fn end_run(&mut self, run: Run, info: &dyn GameInfo) {
        if run.has_damage() {
            self.saved.push(Saved {
                map: run.map_name.clone(),
                start_ms: run.start_ms,
                boards: run.boards(info),
            });
            self.runs.push(run);
            if self.runs.len() > MAX_RUNS {
                self.runs.remove(0);
            }
        }
    }

    /// Ends the run in progress (the pup is closing).
    pub fn flush(&mut self, info: &dyn GameInfo) {
        if let Some(r) = self.current.take() {
            self.end_run(r, info);
        }
    }

    pub fn create_success(&mut self, c: &CreateSuccess) {
        self.my_id = c.object_id;
    }

    fn set_my_name(&mut self, n: &str) {
        self.my_name = n.to_string();
        if let Some(c) = self.current.as_mut() {
            c.you_name = n.to_string();
        }
    }

    fn who(&self, id: i32) -> Option<String> {
        if id == self.my_id && self.my_id != -1 {
            Some(YOU.to_string())
        } else {
            self.player_names.get(&id).cloned()
        }
    }

    /// What a player has on, for the boards.
    fn read_gear(&mut self, id: i32, stats: &[Stat]) {
        let Some(who) = self.who(id) else { return };
        let Some(c) = self.current.as_mut() else {
            return;
        };
        for s in stats {
            match (&s.value, s.id) {
                (StatValue::Int(v), SKIN_STAT) if *v > 0 => {
                    c.skins.insert(who.clone(), *v);
                }
                (StatValue::Int(v), TEX1_STAT) => c.dyes.entry(who.clone()).or_default()[0] = *v,
                (StatValue::Int(v), TEX2_STAT) => c.dyes.entry(who.clone()).or_default()[1] = *v,
                (StatValue::Text(t), UNIQUE_DATA_STAT) => {
                    let parts: Vec<&str> = t.split(',').collect();
                    c.gear_data.insert(
                        who.clone(),
                        (0..4)
                            .map(|k| parts.get(k).unwrap_or(&"").to_string())
                            .collect(),
                    );
                }
                (StatValue::Int(v), k @ 8..=11) => {
                    c.gear.entry(who.clone()).or_insert_with(|| vec![-1; 4])[(k - 8) as usize] = *v;
                }
                _ => {}
            }
        }
    }

    fn read_my_stats(&mut self, stats: &[Stat]) {
        self.my_attack = int(stats, ATTACK_STAT).unwrap_or(self.my_attack);
        self.my_cond = int(stats, CONDITION_STAT).unwrap_or(self.my_cond);
        self.my_exalt = int(stats, EXALT_DMG_STAT).unwrap_or(self.my_exalt);
    }

    fn read_enemy_stats(&mut self, id: i32, stats: &[Stat]) {
        let d = self.enemy_def.entry(id).or_default();
        d[0] = int(stats, DEFENSE_STAT).unwrap_or(d[0]);
        d[1] = int(stats, CONDITION_STAT).unwrap_or(d[1]);
        d[2] = int(stats, NEW_CON_STAT).unwrap_or(d[2]);
    }

    fn is_player(info: &dyn GameInfo, t: i32, stats: &[Stat]) -> bool {
        info.class(t) == "Player" || text(stats, ACCOUNT_ID_STAT).is_some()
    }

    pub fn update(&mut self, u: &Update, now: i64, info: &dyn GameInfo) {
        for o in &u.new_objects {
            let id = o.status.id;
            let t = o.kind as i32;
            let stats = &o.status.stats;
            if Self::is_player(info, t, stats) {
                if let Some(n) = text(stats, NAME_STAT).map(|n| clean_name(&n)) {
                    self.player_names.insert(id, n.clone());
                    if id == self.my_id {
                        self.set_my_name(&n);
                    }
                }
                self.read_gear(id, stats);
                if let Some(who) = self.who(id) {
                    if let Some(c) = self.current.as_mut() {
                        c.classes.insert(who, t);
                    }
                }
                if id == self.my_id {
                    self.my_hp = int(stats, HP_STAT).unwrap_or(self.my_hp);
                    self.read_my_stats(stats);
                }
                continue;
            }
            if let Some(a) = int(stats, ANIMATION_STAT) {
                self.animation.insert(id, a);
            }
            let max_hp = int(stats, MAX_HP_STAT).unwrap_or(-1);
            if max_hp <= 0 {
                continue;
            }
            let hp = int(stats, HP_STAT).unwrap_or(max_hp);
            self.enemies.insert(id, [t, max_hp, hp]);
            self.enemy_pos.insert(id, (o.status.pos.x, o.status.pos.y));
            self.read_enemy_stats(id, stats);
        }
        for id in &u.drops {
            let f = self.fights.remove(id);
            let e = self.enemies.remove(id);
            let where_ = self.enemy_pos.remove(id);
            if let (Some(e), Some((x, y))) = (e, where_) {
                self.deaths.push_back((now, x, y, e[0]));
                while self.deaths.len() > 60 {
                    self.deaths.pop_front();
                }
            }
            if let (Some(k), Some(c)) = (f, self.current.as_mut()) {
                let fi = &mut c.fights[k];
                // gone from view: a kill if it was nearly dead or we landed the killing blow
                if fi.killed
                    || (e.is_some()
                        && fi.hp >= 0
                        && fi.hp as f64 <= (fi.max_hp as f64 * 0.03).max(1.0))
                {
                    fi.killed = true;
                    if fi.hp > 0 {
                        fi.hp_lost += fi.hp;
                    }
                    fi.hp = 0;
                    fi.touch(now);
                    self.save_kill_now(k, info);
                }
                self.changed = true;
            }
        }
    }

    pub fn new_tick(&mut self, t: &NewTick, now: i64) {
        for s in &t.statuses {
            let id = s.id;
            let renamed = text(&s.stats, NAME_STAT).map(|n| clean_name(&n));
            if let (Some(slot), Some(n)) = (self.player_names.get_mut(&id), renamed) {
                *slot = n.clone();
                if id == self.my_id {
                    self.set_my_name(&n);
                }
            }
            if self.player_names.contains_key(&id) || id == self.my_id {
                self.read_gear(id, &s.stats);
            }
            if id == self.my_id && self.my_id != -1 {
                if let Some(hp) = int(&s.stats, HP_STAT) {
                    if self.my_hp >= 0 && hp < self.my_hp {
                        if let Some(c) = self.current.as_mut() {
                            c.taken.push((now, (self.my_hp - hp) as i64));
                        }
                    }
                    self.my_hp = hp;
                }
                self.read_my_stats(&s.stats);
                continue;
            }
            let Some(mut e) = self.enemies.get(&id).copied() else {
                continue;
            };
            self.enemy_pos.insert(id, (s.pos.x, s.pos.y));
            self.read_enemy_stats(id, &s.stats);
            if let Some(a) = int(&s.stats, ANIMATION_STAT) {
                self.animation.insert(id, a);
            }
            let max_hp = int(&s.stats, MAX_HP_STAT).unwrap_or(e[1]);
            e[1] = max_hp;
            let guarded = self.guarded(id);
            if let (Some(&k), Some(c)) = (self.fights.get(&id), self.current.as_mut()) {
                c.fights[k].max_hp = max_hp;
            }
            if let Some(hp) = int(&s.stats, HP_STAT) {
                if let (Some(&k), Some(c)) = (self.fights.get(&id), self.current.as_mut()) {
                    let f = &mut c.fights[k];
                    if f.hp >= 0 && (hp as i64) < f.hp {
                        f.hp_lost += f.hp - hp as i64;
                        if guarded {
                            f.guard_hp_lost += f.hp - hp as i64;
                        }
                        f.touch(now);
                        self.changed = true;
                    }
                    f.hp = hp as i64;
                }
                e[2] = hp;
            }
            self.enemies.insert(id, e);
        }
    }

    fn guarded(&self, enemy: i32) -> bool {
        self.enemies.get(&enemy).is_some_and(|e| e[0] == ORYX_3)
            && matches!(self.animation.get(&enemy), Some(&a) if a == ORYX_GUARD || a == ORYX_GUARD_EXALTED)
    }

    fn fight(&mut self, enemy: i32, info: &dyn GameInfo) -> Option<usize> {
        if let Some(&k) = self.fights.get(&enemy) {
            return Some(k);
        }
        let e = *self.enemies.get(&enemy)?;
        let c = self.current.as_mut()?;
        c.fights.push(Fight {
            enemy_type: e[0],
            enemy_name: info
                .name(e[0])
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| format!("Enemy #{}", e[0])),
            max_hp: e[1],
            hp: e[2] as i64,
            ..Default::default()
        });
        let k = c.fights.len() - 1;
        self.fights.insert(enemy, k);
        Some(k)
    }

    pub fn damage(&mut self, d: &Damage, now: i64, info: &dyn GameInfo) {
        if d.damage_amount == 0 {
            return;
        }
        let amount = d.damage_amount as i64;
        if d.target_id != self.my_id {
            if let Some(n) = self.player_names.get(&d.target_id).cloned() {
                // another player got hit: the server shows their damage number to everyone
                if let Some(c) = self.current.as_mut() {
                    c.taken_by.entry(n).or_default().push((now, amount));
                }
                return;
            }
        }
        let Some(k) = self.fight(d.target_id, info) else {
            return;
        };
        let attacker = self
            .minion_owner
            .get(&d.object_id)
            .copied()
            .unwrap_or(d.object_id);
        let Some(who) = self.who(attacker) else {
            return; // not a player (or a pet or minion of one we know)
        };
        let guarded = self.guarded(d.target_id);
        let c = self.current.as_mut().unwrap();
        let kit = c.kit_now(&who);
        let f = &mut c.fights[k];
        merge(&mut f.from_packets, &who, amount);
        merge(&mut f.hit_count, &who, 1);
        f.credit_kit(&who, kit, amount);
        f.touch(now);
        if guarded {
            match f.guarded.iter_mut().find(|(x, _)| *x == who) {
                Some((_, g)) => {
                    g[0] += 1;
                    g[1] += amount;
                }
                None => f.guarded.push((who, [1, amount])),
            }
        }
        self.changed = true;
    }

    pub fn enemy_hit(&mut self, h: &EnemyHit, now: i64, info: &dyn GameInfo) {
        let Some(k) = self.fight(h.target_id, info) else {
            return;
        };
        let guard = self.guarded(h.target_id);
        let shot = if h.shooter_id == self.my_id || self.my_id == -1 {
            self.find_shot(h.bullet_id as u16 as i32)
        } else {
            None
        };
        let def = self
            .enemy_def
            .get(&h.target_id)
            .copied()
            .unwrap_or_default();
        let c = self.current.as_mut().unwrap();
        let kit = c.kit_now(YOU);
        let f = &mut c.fights[k];
        f.my_hits += 1;
        if guard {
            f.my_guard_hits += 1;
        }
        if let Some((dmg, ap)) = shot {
            let dmg = damage_with_defense(dmg, ap, def[0], def[1], def[2]) as i64;
            f.my_calc += dmg;
            f.my_calc_hits += 1;
            f.credit_kit(YOU, kit, dmg);
            if guard {
                f.my_guard_calc += dmg;
            }
            self.changed = true;
        } else {
            f.credit_kit(YOU, kit, 1); // a shot that couldn't be worked out still says what you hit with
        }
        f.touch(now);
        if h.kill {
            f.killed = true;
        }
    }

    fn remember_shot(&mut self, b: i32, v: (i32, bool)) {
        if self.shots.insert(b, v).is_none() {
            self.shot_order.push_back(b);
            while self.shot_order.len() > 2048 {
                if let Some(old) = self.shot_order.pop_front() {
                    self.shots.remove(&old);
                }
            }
        }
    }

    pub fn server_player_shoot(&mut self, p: &ServerPlayerShoot, info: &dyn GameInfo) {
        if p.summoner_id != 0 && p.owner_id != 0 && p.owner_id != p.summoner_id {
            self.minion_owner.insert(p.owner_id, p.summoner_id);
        }
        if p.owner_id == self.my_id && self.my_id != -1 && p.damage > 0 {
            let ap = info
                .projectile(p.container_type, p.bullet_type as i32)
                .is_some_and(|x| x.2);
            for j in 0..(p.bullet_count as i32).max(1) {
                let b = (p.bullet_id as i32 + j) & 0xFFFF;
                self.remember_shot(b, (p.damage as i32, ap));
                self.remember_shot((b % 256) + 256, (p.damage as i32, ap));
            }
        }
    }

    /// Your character's Exaltation Mastery multiplier (neutral when unknown).
    pub fn set_mastery(&mut self, m: f32) {
        self.my_mastery = (m.is_finite() && m >= 1.0).then_some(m);
    }

    /// Your weapon's enchantment multipliers (neutral when unknown).
    pub fn set_weapon_bonus(&mut self, b: ShotBonus) {
        self.my_weapon_bonus = b;
    }

    /// One of your weapon's shots: its damage rolled as the game does.
    pub fn player_shoot(&mut self, p: &PlayerShoot, info: &dyn GameInfo) {
        let weapon = p.weapon_id as i32;
        let proj = (p.projectile_id as i32).max(0);
        let Some((min, max, ap)) = info.projectile(weapon, proj) else {
            return; // not in the game files: health loss instead
        };
        let Some(rng) = self.rng.as_mut() else { return };
        if min < 0 || max < 0 {
            return;
        }
        // Java 2.34.76: mastery and damage enchants scale the range before the seeded roll; whether the dice roll
        // stays tied to the original range, so later shots stay in step
        let mastery = self.my_mastery.unwrap_or(1.0);
        let lo = scale_shot_damage(min, self.my_weapon_bonus.min(proj), mastery);
        let hi = scale_shot_damage(max, self.my_weapon_bonus.max(proj), mastery);
        let mut dmg = if min != max && hi > lo {
            (lo as i64 + rng.roll() % (hi - lo) as i64) as i32
        } else {
            lo
        };
        if min != max && hi <= lo {
            rng.roll();
        }
        if is_main_weapon(info.slot_type(weapon)) {
            dmg = (dmg as f32 * self.attack_multiplier()) as i32;
        }
        self.remember_shot(p.bullet_id as u16 as i32, (dmg, ap));
    }

    fn find_shot(&self, bullet: i32) -> Option<(i32, bool)> {
        let b = bullet & 0xFFFF;
        self.shots
            .get(&b)
            .or_else(|| self.shots.get(&((b % 256) + 256)))
            .copied()
    }

    /// (Attack + 25) x 0.02, x1.25 Damaging, x0.5 Weak, times the exaltation bonus.
    fn attack_multiplier(&self) -> f32 {
        if self.my_cond & WEAK != 0 {
            return 0.5;
        }
        let mut m = (self.my_attack.max(0) + 25) as f32 * 0.02;
        if self.my_cond & DAMAGING != 0 {
            m *= 1.25;
        }
        if self.my_exalt > 0 {
            m *= self.my_exalt as f32 / 1000.0;
        }
        m
    }

    /// You were hit.
    pub fn got_hit(&mut self, now: i64) {
        if let Some(c) = self.current.as_mut() {
            c.hit_times.push(now);
        }
    }

    /// Someone died or left the map (from the players in view).
    pub fn note_gone(&mut self, name: &str, died: bool, at: i64) {
        if let Some(c) = self.current.as_mut() {
            if !name.is_empty() {
                c.gone.insert(name.to_string(), (at, died));
                self.changed = true;
            }
        }
    }

    /// The enemy that died where a bag just appeared (within 4 tiles, in the last 8 s): who dropped it.
    pub fn enemy_near(&self, x: f32, y: f32, now: i64, info: &dyn GameInfo) -> String {
        let mut best: Option<(f32, i32)> = None;
        for &(at, ex, ey, t) in &self.deaths {
            if now - at > 8000 {
                continue;
            }
            let d = ((ex - x).powi(2) + (ey - y).powi(2)).sqrt();
            if d <= best.map_or(4.0, |b| b.0) {
                best = Some((d, t));
            }
        }
        best.and_then(|(_, t)| info.name(t))
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    fn save_kill_now(&mut self, k: usize, info: &dyn GameInfo) {
        let Some(c) = self.current.as_ref() else {
            return;
        };
        if c.fights[k].saved_early || !is_realm(&c.map_name) {
            return;
        }
        let Some(mut b) = c.board_of(&c.fights[k], false, info) else {
            return;
        };
        b.end_ms = c.fights[k].last_hit_ms;
        let (map, start) = (c.map_name.clone(), c.start_ms);
        self.current.as_mut().unwrap().fights[k].saved_early = true;
        self.saved.push(Saved {
            map,
            start_ms: start,
            boards: vec![b],
        });
    }

    // ---- who used the Wine Cellar Incantation and the Oryx runes

    fn used(&mut self, what: &str, who: &str, now: i64) {
        if let Some(c) = self.current.as_mut() {
            put(&mut c.used, what, who);
            c.last_used_ms = now;
            self.changed = true;
        }
    }

    /// The game's own "opened by" announcements (`{"k":"s.dungeon_unlocked_by",...}`). True if it was one.
    fn by_player(&mut self, text: &str, now: i64) -> bool {
        if self.current.is_none() || !text.contains("\"player\"") {
            return false;
        }
        let re = |p: &str| Regex::new(p).unwrap();
        let k = re(r#""k"\s*:\s*"([^"]+)""#);
        let nm = re(r#""name"\s*:\s*"([^"]*)""#);
        let pl = re(r#""player"\s*:\s*"([^"]*)""#);
        let (Some(key), Some(player)) = (k.captures(text), pl.captures(text)) else {
            return false;
        };
        let name = nm
            .captures(text)
            .map(|c| c[1].to_lowercase())
            .unwrap_or_default();
        let who = clean_name(player[1].split(',').next().unwrap_or("").trim());
        if who.is_empty() {
            return false;
        }
        let what = match &key[1] {
            "s.dungeon_unlocked_by" if name.contains("wine cellar") => Some("Inc"),
            "s.something_by_player" if name.contains("monument") => {
                if name.contains("shield") {
                    Some("Shield")
                } else if name.contains("sword") {
                    Some("Sword")
                } else if name.contains("helm") {
                    Some("Helm")
                } else {
                    None
                }
            }
            _ => None,
        };
        match what {
            Some(w) => {
                self.used(w, &who, now);
                true
            }
            None => false,
        }
    }

    fn key_kind(t: &str) -> Option<&'static str> {
        if t.contains("incant") {
            return Some("Inc");
        }
        if t.contains("rune") {
            return Some(if t.contains("shield") {
                "Shield"
            } else if t.contains("sword") {
                "Sword"
            } else if t.contains("helm") {
                "Helm"
            } else {
                "Rune"
            });
        }
        None
    }

    fn not_used(t: &str) -> bool {
        [
            "obtain", "dropp", "loot", "found", "receiv", "bought", "sold", "trade",
        ]
        .iter()
        .any(|w| t.contains(w))
    }

    fn note_key_message(&mut self, text: &str, now: i64) {
        let Some(c) = self.current.as_ref() else {
            return;
        };
        let t = text.to_lowercase();
        let Some(what) = Self::key_kind(&t) else {
            return;
        };
        if Self::not_used(&t) {
            return;
        }
        let mut names: Vec<String> = self.player_names.values().cloned().collect();
        names.extend(c.classes.keys().cloned());
        names.extend(c.gear.keys().cloned());
        if !self.my_name.is_empty() && self.my_name != "You" {
            names.push(self.my_name.clone());
        }
        let mut who: Option<String> = None;
        for n in names {
            if n.chars().count() < 2 || n == YOU {
                continue;
            }
            let pat = format!(
                r"(?:^|[^\p{{L}}\p{{N}}]){}(?:$|[^\p{{L}}\p{{N}}])",
                regex::escape(&n.to_lowercase())
            );
            if Regex::new(&pat).is_ok_and(|r| r.is_match(&t))
                && who.as_ref().is_none_or(|w| n.len() > w.len())
            {
                who = Some(n);
            }
        }
        if let Some(w) = who {
            self.used(what, &w, now);
        }
    }

    /// A chat line: only the game's own messages (never players' chat).
    pub fn text(&mut self, t: &Text, now: i64) {
        if !t.recipient.trim().is_empty() {
            return;
        }
        let sender = t.name.split(',').next().unwrap_or("").trim();
        if !(sender.is_empty() || sender.starts_with('#') || sender.starts_with('*')) {
            return;
        }
        if !self.by_player(&t.text, now) {
            self.note_key_message(&t.text, now);
        }
    }

    pub fn global_notification(&mut self, n: &GlobalNotification, now: i64) {
        if !self.by_player(&n.text, now) {
            self.note_key_message(&n.text, now);
        }
    }

    pub fn notification(&mut self, n: &Notification, now: i64, info: &dyn GameInfo) {
        let msg = n.message.clone().unwrap_or_default();
        if self.by_player(&msg, now) {
            return;
        }
        let pic = if n.picture_type > 0 {
            info.name(n.picture_type).unwrap_or_default()
        } else {
            String::new()
        };
        let name_of = |id: i32| {
            if id == self.my_id && self.my_id != -1 {
                Some(self.my_name.clone())
            } else {
                self.player_names.get(&id).cloned()
            }
        };
        let who = name_of(n.object_id).or_else(|| name_of(n.sender_object_id));
        if let (Some(what), Some(who)) = (Self::key_kind(&pic.to_lowercase()), who) {
            if self.current.is_some() && who != "You" && !Self::not_used(&msg.to_lowercase()) {
                self.used(what, &who, now);
                return;
            }
        }
        self.note_key_message(&msg, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_dice() {
        // the Java's own Rng, run with Java
        for (seed, want) in [
            (
                12345,
                [
                    207482415, 1790989824, 2035175616, 77048696, 24794531, 109854999,
                ],
            ),
            (
                -5,
                [
                    2147399612, 735107402, 476684223, 1517732651, 721906291, 1943910934,
                ],
            ),
            (i32::MAX, [2147483647; 6]),
            (
                i32::MIN,
                [
                    -16807, 1865008398, 524833574, 1162539989, 1003374717, 1677272375,
                ],
            ),
            (
                987654321,
                [
                    1605065384, 1791818921, 937423366, 1334477970, 252032522, 1072845370,
                ],
            ),
            (
                1,
                [
                    16807, 282475249, 1622650073, 984943658, 1144108930, 470211272,
                ],
            ),
        ] {
            let mut r = Rng::new(seed);
            let got: Vec<i64> = (0..6).map(|_| r.roll()).collect();
            assert_eq!(got, want, "seed {seed}");
        }
    }

    #[test]
    fn defence() {
        assert_eq!(damage_with_defense(100, false, 30, 0, 0), 70);
        assert_eq!(damage_with_defense(100, false, 95, 0, 0), 10);
        assert_eq!(damage_with_defense(100, true, 95, 0, 0), 100);
        assert_eq!(damage_with_defense(100, false, 30, 0x2000000, 0), 55);
        assert_eq!(damage_with_defense(100, false, 30, 0, 0x40), 87);
    }
}
