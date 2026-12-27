//! A weapon's theoretical damage per second, from the game's item data (Java `WeaponDps`, `WeaponProcXml`,
//! `EnchantXml.Bonus`, 2.34.76): shots per second = (1.5 + 6.5 × DEX / 75) × rate of fire; each shot rolls
//! min..max-1, times (ATT + 25) × 0.02 × the exaltation damage bonus, then loses the target's DEF (never below 10% of
//! the shot). The weapon's damage and fire-rate enchantments, unconditional poison and bleeding, and the extra
//! projectiles some weapons fire are counted; anything conditional is left out rather than guessed.

use std::collections::HashMap;

use wbp_items::dom::{self, El};
use wbp_items::Items;

/// The weapon slot types: sword, dagger, bow, wand, staff, katana.
pub const WEAPON_SLOTS: [i32; 6] = [1, 2, 3, 8, 17, 24];

pub const WEAK: i32 = 0x4;
pub const DAMAGING: i32 = 0x40000;

/// The game's main-weapon multiplier, with its float maths (Java `DpsDamage.attackMultiplier`).
pub fn attack_multiplier(attack: i32, exalt_bonus: i32, condition: i32) -> f32 {
    if condition & WEAK != 0 {
        return 0.5;
    }
    let mut m = (attack.max(0) + 25) as f32 * 0.02f32;
    if condition & DAMAGING != 0 {
        m *= 1.25f32;
    }
    m * ((1000 + exalt_bonus) as f32 / 1000f32)
}

/// A weapon's damage and fire-rate enchantments (Java `EnchantXml.Bonus`): by projectile (-1 for all).
#[derive(Debug, Clone, Default)]
pub struct Bonus {
    min: HashMap<i32, f32>,
    max: HashMap<i32, f32>,
    rate: Option<f32>,
}

impl Bonus {
    pub fn min(&self, p: i32) -> f32 {
        self.min.get(&-1).copied().unwrap_or(1.0)
            * if p < 0 {
                1.0
            } else {
                self.min.get(&p).copied().unwrap_or(1.0)
            }
    }
    pub fn max(&self, p: i32) -> f32 {
        self.max.get(&-1).copied().unwrap_or(1.0)
            * if p < 0 {
                1.0
            } else {
                self.max.get(&p).copied().unwrap_or(1.0)
            }
    }
    pub fn rate(&self) -> f32 {
        self.rate.unwrap_or(1.0)
    }

    /// The bonus of a weapon's code (its enchantments), from the game's enchantment mutators.
    pub fn of(code: Option<&str>, enchants: &HashMap<i32, wbp_items::enchants::Mutators>) -> Bonus {
        let mut b = Bonus::default();
        for t in wbp_core::enchant::slots(code).unwrap_or_default() {
            let Some(m) = enchants.get(&t) else { continue };
            for (p, v) in &m.min {
                *b.min.entry(*p).or_insert(1.0) *= v;
            }
            for (p, v) in &m.max {
                *b.max.entry(*p).or_insert(1.0) *= v;
            }
            if m.rate != 1.0 {
                b.rate = Some(b.rate() * m.rate);
            }
        }
        b
    }
}

/// The game's order: round the enchantment-adjusted base range, then apply mastery (Java `scaleDamage`).
pub fn scale_damage(base: i32, enchant: f32, mastery: f32) -> i32 {
    ((base as f32 * enchant).round() * mastery) as i32
}

/// One kind of projectile the weapon fires.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub min: i32,
    pub max: i32,
    pub armor_piercing: bool,
}

/// Expected damage of one projectile against this DEF.
pub fn avg_hit(s: Shot, mult: f64, def: i32) -> f64 {
    let lo = s.min;
    let hi = if s.max > s.min { s.max - 1 } else { s.min };
    let mut sum = 0.0;
    for d in lo..=hi {
        let shot = (d as f64 * mult) as i32;
        let floor = shot * 2 / 20;
        sum += if s.armor_piercing {
            shot
        } else {
            floor.max(shot - def.max(0))
        } as f64;
    }
    sum / (hi - lo + 1) as f64
}

/// How often a proc goes off: its chance per trigger, held back by its cooldown.
pub fn activation_rate(chance: f32, cooldown: f32, trigger_rate: f64) -> f64 {
    let p = chance.clamp(0.0, 1.0) as f64;
    if p <= 0.0 || trigger_rate <= 0.0 {
        return 0.0;
    }
    if cooldown <= 0.0 {
        return trigger_rate * p;
    }
    let locked = (cooldown as f64 * trigger_rate).ceil().max(1.0);
    trigger_rate / (locked + (1.0 - p) / p)
}

/// A poison proc, or projectile bleeding.
#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub trigger: String,
    pub scaling_stat: String,
    pub scaling_min: f32,
    pub impact: f32,
    pub total: f32,
    pub duration: f32,
    pub stat_mod_damage: f32,
    pub stat_mod_impact: f32,
    pub chance: f32,
    pub cooldown: f32,
    pub bleeding: bool,
    pub bleed_per_second: f32,
}

impl Proc {
    /// A stat the lookup doesn't know (-1) isn't guessed.
    pub fn delivered(&self, stat_of: &dyn Fn(&str) -> i32) -> i32 {
        if self.bleeding {
            return 0;
        }
        let stat = if self.scaling_stat.is_empty() {
            0
        } else {
            let v = stat_of(&self.scaling_stat);
            if v < 0 {
                return 0;
            }
            v
        };
        let bonus = (stat as f32 - self.scaling_min).max(0.0);
        let impact = (self.impact + self.stat_mod_impact / 10.0f32 * bonus)
            .round()
            .max(0.0) as i32;
        let total = (self.total + self.stat_mod_damage / 10.0f32 * bonus)
            .round()
            .max(0.0) as i32;
        let dot = (total - impact).max(0);
        if self.duration <= 0.0 || dot == 0 {
            return impact + dot;
        }
        // poison ticks every 0.2 s and the last tick, at expiry, doesn't land
        let ticks = ((self.duration / 0.2f32 - 0.0001f32).floor() as i32).max(0);
        let delivered = (dot as f32 * (0.2f32 * ticks as f32 / self.duration))
            .round()
            .max(0.0) as i32;
        impact + delivered
    }

    pub fn dps(&self, stat_of: &dyn Fn(&str) -> i32, shots_per_second: f64) -> f64 {
        if self.bleeding {
            return self.bleed_per_second as f64 * self.duration as f64 * shots_per_second.max(0.0);
        }
        self.delivered(stat_of) as f64
            * activation_rate(self.chance, self.cooldown, shots_per_second)
    }
}

/// A proc-made volley of projectiles (BulletCreate).
#[derive(Debug, Clone, PartialEq)]
pub struct Burst {
    pub min_damage: i32,
    pub max_damage: i32,
    pub shots: i32,
    pub armor_piercing: bool,
    pub chance: f32,
    pub cooldown: f32,
    pub scaling_stat: String,
    pub stat_min: f32,
    pub stat_mod_damage: f32,
    pub stat_mod_num_shots: f32,
}

impl Burst {
    pub fn min(&self, stat: i32) -> i32 {
        (self.min_damage as f32 + self.stat_mod_damage * (stat as f32 - self.stat_min).max(0.0))
            .round()
            .max(0.0) as i32
    }
    pub fn max(&self, stat: i32) -> i32 {
        (self.max_damage as f32 + self.stat_mod_damage * (stat as f32 - self.stat_min).max(0.0))
            .round()
            .max(0.0) as i32
    }
    pub fn shot_count(&self, stat: i32) -> i32 {
        (self.shots
            + ((self.stat_mod_num_shots * (stat as f32 - self.stat_min).max(0.0)) as f64 + 0.000001)
                .floor() as i32)
            .max(0)
    }
    pub fn dps(
        &self,
        attack_mult: f64,
        mastery: f32,
        shots_per_second: f64,
        def: i32,
        stat: i32,
    ) -> f64 {
        let rate = activation_rate(self.chance, self.cooldown, shots_per_second);
        let min = ((self.min(stat) as f32 * mastery) as i32).max(0);
        let max = ((self.max(stat) as f32 * mastery) as i32).max(0);
        let shot = Shot {
            min,
            max,
            armor_piercing: self.armor_piercing,
        };
        avg_hit(shot, attack_mult, def) * self.shot_count(stat) as f64 * rate
    }
}

fn supported_stat(s: &str) -> bool {
    matches!(
        s,
        "" | "ATT"
            | "ATTACK"
            | "DEX"
            | "DEXTERITY"
            | "WIS"
            | "WISDOM"
            | "DEF"
            | "DEFENSE"
            | "SPD"
            | "SPEED"
            | "VIT"
            | "VITALITY"
            | "MAXMP"
            | "MAXMANA"
            | "MP"
            | "MAHMP"
            | "MAXHP"
            | "MAX_HP"
            | "HP"
    )
}

/// Java's `Integer.decode`.
pub fn decode(s: &str) -> Option<i32> {
    let s = s.trim();
    match s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .or_else(|| s.strip_prefix('#'))
    {
        Some(h) => i64::from_str_radix(h, 16)
            .ok()
            .and_then(|v| i32::try_from(v).ok()),
        None => s.parse().ok(),
    }
}

/// The weapon's procs and proc-made projectiles, from its XML.
pub fn procs_of(item: &El, items: &Items) -> (Vec<Proc>, Vec<Burst>) {
    let (mut procs, mut bursts) = (Vec::new(), Vec::new());
    for e in item.elements() {
        let tag = e.name.as_str();
        if tag != "OnPlayerShootActivate" && tag != "OnEnemyHitActivate" {
            continue;
        }
        bullet_creates(e, items, &mut bursts);
        if e.text().trim() != "PoisonGrenade" {
            continue;
        }
        // these need a condition or a particular worn item: not a steady-state contribution
        if !e.attr("requiredConditions").trim().is_empty() || !e.attr("mustWear").trim().is_empty()
        {
            continue;
        }
        let impact = e.num("impactDamage", 0.0);
        let total = e.num("totalDamage", 0.0);
        if total <= 0.0 && impact <= 0.0 {
            continue;
        }
        procs.push(Proc {
            trigger: tag.to_string(),
            scaling_stat: e.attr("scalingStat").trim().to_uppercase(),
            scaling_min: e.num("statModScalingMin", 0.0),
            impact,
            total,
            duration: e.num("duration", 0.0).max(0.0),
            stat_mod_damage: e.num("statModDamage", 0.0),
            stat_mod_impact: e.num("statModImpactDamage", 0.0),
            chance: e.num("proc", 1.0).clamp(0.0, 1.0),
            cooldown: e.num("cooldown", 0.0).max(0.0),
            bleeding: false,
            bleed_per_second: 0.0,
        });
    }
    // a projectile's Bleeding stacks once per landed shot: keep the strongest
    let (mut best, mut best_dur, mut best_total) = (0f32, 0f32, 0f32);
    for p in item.all("Projectile") {
        for effect in p.elements() {
            if effect.name != "ConditionEffect" || effect.text().trim() != "Bleeding" {
                continue;
            }
            let duration = effect.num("duration", 0.0).max(0.0);
            let damage = effect
                .num(
                    if effect.has_attr("bleedDamage") {
                        "bleedDamage"
                    } else {
                        "amount"
                    },
                    20.0,
                )
                .max(0.0);
            let total = damage * duration;
            if duration > 0.0 && damage > 0.0 && total > best_total {
                (best, best_dur, best_total) = (damage, duration, total);
            }
        }
    }
    if best_total > 0.0 {
        procs.push(Proc {
            trigger: "OnEnemyHitActivate".into(),
            scaling_stat: String::new(),
            scaling_min: 0.0,
            impact: 0.0,
            total: 0.0,
            duration: best_dur,
            stat_mod_damage: 0.0,
            stat_mod_impact: 0.0,
            chance: 1.0,
            cooldown: 0.0,
            bleeding: true,
            bleed_per_second: best,
        });
    }
    (procs, bursts)
}

fn child_number(p: &El, tag: &str, fallback: i32) -> i32 {
    match p.child(tag) {
        Some(c) => c
            .text()
            .trim()
            .parse::<f32>()
            .map_or(fallback, |v| v as i32),
        None => fallback,
    }
}

fn bullet_creates(trigger: &El, items: &Items, out: &mut Vec<Burst>) {
    if !trigger.attr("requiredConditions").trim().is_empty()
        || !trigger.attr("mustWear").trim().is_empty()
    {
        return;
    }
    let chance = trigger.num("proc", 1.0).clamp(0.0, 1.0);
    let cooldown = trigger.num("cooldown", 0.0).max(0.0);
    for a in trigger.all("Activate") {
        if a.text().trim() != "BulletCreate"
            || a.has_attr("requiredConditions")
            || a.has_attr("mustWear")
        {
            continue;
        }
        let stat = a.attr("scalingStat").trim().to_uppercase();
        if !supported_stat(&stat) {
            continue;
        }
        let Some(id) = decode(a.attr("type")) else {
            continue;
        };
        let Some(obj) = items.object(id).and_then(|o| dom::parse(&o.xml)) else {
            continue;
        };
        let Some(p) = obj.child("Projectile") else {
            continue;
        };
        let (mut min, mut max) = (
            child_number(p, "MinDamage", -1),
            child_number(p, "MaxDamage", -1),
        );
        if min < 0 || max < 0 {
            let fixed = child_number(p, "Damage", -1);
            if fixed < 0 {
                continue;
            }
            (min, max) = (fixed, fixed);
        }
        out.push(Burst {
            min_damage: min,
            max_damage: max,
            shots: (a.num("numShots", 1.0) as i32).max(1),
            armor_piercing: p.child("ArmorPiercing").is_some(),
            chance,
            cooldown,
            scaling_stat: stat,
            stat_min: a.num("statModScalingMin", 0.0),
            stat_mod_damage: a.num("statModDamage", 0.0),
            stat_mod_num_shots: a.num("statModNumShots", 0.0),
        });
    }
}

/// A weapon, as the calculator sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Weapon {
    pub id: i32,
    pub slot_type: i32,
    pub projectiles: i32,
    pub rate_of_fire: f64,
    pub shots: Vec<Shot>,
    pub procs: Vec<Proc>,
    pub bursts: Vec<Burst>,
}

/// What the numbers are worked out from.
#[derive(Debug, Clone, Copy)]
pub struct Stats {
    pub att: i32,
    pub dex: i32,
    pub exalt: i32,
    pub condition: i32,
    pub mastery: f32,
    pub wisdom: i32,
    pub def: i32,
}

impl Weapon {
    /// This item as a weapon, or none (not a weapon, or no projectiles).
    pub fn of(id: i32, items: &Items) -> Option<Weapon> {
        let o = items.object(id)?;
        let slot = o.slot();
        if !WEAPON_SLOTS.contains(&slot) {
            return None;
        }
        let e = dom::parse(&o.xml)?;
        let num = |s: String, d: f64| {
            if s.is_empty() {
                d
            } else {
                s.parse().unwrap_or(d)
            }
        };
        let rof = num(e.child_text("RateOfFire"), 1.0);
        let count = num(e.child_text("NumProjectiles"), 1.0) as i32;
        let mut shots = Vec::new();
        for p in e.elements().filter(|p| p.name == "Projectile") {
            let (mut min, mut max) = (
                num(p.child_text("MinDamage"), -1.0) as i32,
                num(p.child_text("MaxDamage"), -1.0) as i32,
            );
            if min < 0 || max < 0 {
                let d = num(p.child_text("Damage"), -1.0) as i32;
                if d < 0 {
                    continue;
                }
                (min, max) = (d, d);
            }
            shots.push(Shot {
                min,
                max,
                armor_piercing: p.child("ArmorPiercing").is_some(),
            });
        }
        if shots.is_empty() {
            return None;
        }
        let (procs, bursts) = procs_of(&e, items);
        Some(Weapon {
            id,
            slot_type: slot,
            projectiles: count.max(1),
            rate_of_fire: rof,
            shots,
            procs,
            bursts,
        })
    }

    pub fn shots_per_second(&self, dex: i32, enchant_rate: f32) -> f64 {
        (1.5 + 6.5 * (dex.max(0) as f64 / 75.0)) * self.rate_of_fire * enchant_rate as f64
    }

    /// Damage per second against an enemy with this DEF, if every projectile hits. `stat_of` is any stat a proc
    /// scales with (ATT and WIS come from `s`), -1 when not known.
    pub fn dps(&self, s: &Stats, bonus: &Bonus, stat_of: &dyn Fn(&str) -> i32) -> f64 {
        let mult = attack_multiplier(s.att, s.exalt, s.condition) as f64;
        let mut per_volley = 0.0;
        for (i, sh) in self.shots.iter().enumerate() {
            let shot = Shot {
                min: scale_damage(sh.min, bonus.min(i as i32), s.mastery),
                max: scale_damage(sh.max, bonus.max(i as i32), s.mastery),
                armor_piercing: sh.armor_piercing,
            };
            per_volley += avg_hit(shot, mult, s.def) * self.projectiles as f64;
        }
        let rate = self.shots_per_second(s.dex, bonus.rate());
        let stats = with_att_wis(stat_of, s.att, s.wisdom);
        let mut procs = 0.0;
        for p in &self.procs {
            procs += p.dps(&stats, rate);
        }
        for b in &self.bursts {
            let v = stat_of(&b.scaling_stat);
            if !b.scaling_stat.is_empty() && v < 0 {
                continue;
            }
            procs += b.dps(mult, s.mastery, rate, s.def, v);
        }
        per_volley * rate + procs
    }

    /// "Poison proc +12.3 DPS · Bleeding +4.0 DPS · Extra projectiles +8.1 DPS", or "".
    pub fn proc_text(&self, s: &Stats, bonus: &Bonus, stat_of: &dyn Fn(&str) -> i32) -> String {
        let rate = self.shots_per_second(s.dex, bonus.rate());
        let stats = with_att_wis(stat_of, s.att, s.wisdom);
        let (mut poison, mut bleeding, mut projectile) = (0.0, 0.0, 0.0);
        for p in &self.procs {
            if p.bleeding {
                bleeding += p.dps(&stats, rate);
            } else {
                poison += p.dps(&stats, rate);
            }
        }
        for b in &self.bursts {
            let v = stat_of(&b.scaling_stat);
            if !b.scaling_stat.is_empty() && v < 0 {
                continue;
            }
            projectile += b.dps(
                attack_multiplier(s.att, s.exalt, s.condition) as f64,
                s.mastery,
                rate,
                s.def,
                v,
            );
        }
        let mut out = Vec::new();
        if poison > 0.0 {
            out.push(format!("Poison proc +{poison:.1} DPS"));
        }
        if bleeding > 0.0 {
            out.push(format!("Bleeding +{bleeding:.1} DPS"));
        }
        if projectile > 0.0 {
            out.push(format!("Extra projectiles +{projectile:.1} DPS"));
        }
        out.join(" · ")
    }

    /// "45–70 ×2" for the first kind of shot (plus "+1 more shot" when there are others).
    pub fn damage_text(&self) -> String {
        let s = self.shots[0];
        let d = if s.min == s.max {
            s.min.to_string()
        } else {
            format!("{}–{}", s.min, s.max)
        };
        format!(
            "{d}{}{}{}",
            if self.projectiles > 1 {
                format!(" ×{}", self.projectiles)
            } else {
                String::new()
            },
            if s.armor_piercing {
                " (armor piercing)"
            } else {
                ""
            },
            match self.shots.len() {
                1 => String::new(),
                2 => "  +1 more shot".to_string(),
                n => format!("  +{} more shots", n - 1),
            }
        )
    }
}

/// ATT and WIS from the numbers given; every other stat from the lookup.
fn with_att_wis<'a>(
    lookup: &'a dyn Fn(&str) -> i32,
    att: i32,
    wis: i32,
) -> impl Fn(&str) -> i32 + 'a {
    move |s: &str| match s {
        "ATT" | "ATTACK" => att,
        "WIS" | "WISDOM" => wis,
        _ => lookup(s),
    }
}

/// The same numbers as the Java's `WeaponDps` for a set of made-up weapons (its output kept in tests/data).
#[cfg(test)]
mod java {
    use super::*;

    #[test]
    fn weapons_match_the_java() {
        let xml = include_bytes!("../tests/data/weapons.xml");
        let items = Items::from_xml([&xml[..]]);
        let stats = [
            [50, 50, 0, 0, 40, 0],
            [75, 75, 100, 0, 75, 25],
            [30, 10, 0, 0x4, 60, 50],
            [90, 60, 50, 0x40000, 80, 10],
        ];
        let mut out = Vec::new();
        for id in 0x5001..=0x5006 {
            let Some(w) = Weapon::of(id, &items) else {
                out.push(format!("{id} none"));
                continue;
            };
            out.push(format!(
                "{id} {} procs={} bursts={}",
                w.damage_text(),
                w.procs.len(),
                w.bursts.len()
            ));
            for s in stats {
                for m in [1.0f32, 1.075f32] {
                    let look = |st: &str| match st {
                        "DEX" => s[1],
                        "WIS" => s[4],
                        _ => -1,
                    };
                    let st = Stats {
                        att: s[0],
                        dex: s[1],
                        exalt: s[2],
                        condition: s[3],
                        mastery: m,
                        wisdom: s[4],
                        def: s[5],
                    };
                    let b = Bonus::default();
                    out.push(format!(
                        "{:.6}|{}",
                        w.dps(&st, &b, &look),
                        w.proc_text(&st, &b, &look)
                    ));
                }
            }
        }
        let want: Vec<&str> = include_str!("../tests/data/weapons-java.txt")
            .lines()
            .collect();
        assert_eq!(out.len(), want.len(), "{out:#?}");
        for (k, (a, b)) in out.iter().zip(&want).enumerate() {
            assert_eq!(a, b, "line {k}");
        }
    }
}
