//! Your ability's damage per use, for the DPS calculator (Java `AbilityUseXml`, 2.34.76): poison, hex blasts,
//! projectile volleys, lightning, traps, vampire blasts, damage novas, summons, Hivemaster's bees and Kensei's dash
//! trail, read from the item's XML. Deliberately separate from weapon DPS: no cooldown is guessed, and effects set off
//! by other things (getting hit, hitting enemies) are shown per trigger, never as DPS.

use wbp_items::dom::{self, El};
use wbp_items::Items;

fn attr<'a>(e: &'a El, k: &str, fallback: &'a str) -> &'a str {
    let v = e.attr(k).trim();
    if v.is_empty() {
        fallback
    } else {
        v
    }
}

fn number(e: &El, k: &str, fallback: f32) -> f32 {
    let v = e.attr(k).trim();
    if v.is_empty() {
        fallback
    } else {
        v.parse().unwrap_or(fallback)
    }
}

/// Java's `Integer.parseInt` of a child's text.
fn child_number(p: &El, tag: &str, fallback: i32) -> i32 {
    p.child(tag)
        .map_or(fallback, |c| c.text().trim().parse().unwrap_or(fallback))
}

fn conditional(e: &El) -> bool {
    !e.attr("requiredConditions").trim().is_empty() || !e.attr("mustWear").trim().is_empty()
}

/// The element or anything around it needs a condition.
fn conditional_in_tree(e: &El, ancestors: &[&El]) -> bool {
    conditional(e) || ancestors.iter().any(|a| conditional(a))
}

/// Inside a gear proc's trigger (not guaranteed damage from using the ability).
fn inside_proc_trigger(ancestors: &[&El]) -> bool {
    ancestors.iter().any(|a| {
        a.name.starts_with("OnPlayer")
            || matches!(
                a.name.as_str(),
                "OnDetonateHexActivate" | "OnConditionEndActivate" | "OnSwitchAbilityActivate"
            )
    })
}

/// Every element with this name inside `root`, with the elements around it (root first).
fn all_with<'a>(root: &'a El, tag: &str) -> Vec<(&'a El, Vec<&'a El>)> {
    fn walk<'a>(
        e: &'a El,
        tag: &str,
        path: &mut Vec<&'a El>,
        out: &mut Vec<(&'a El, Vec<&'a El>)>,
    ) {
        path.push(e);
        for k in e.elements() {
            if k.name == tag {
                out.push((k, path.clone()));
            }
            walk(k, tag, path, out);
        }
        path.pop();
    }
    let mut out = Vec::new();
    walk(root, tag, &mut Vec::new(), &mut out);
    out
}

fn bonus(stat: i32, min: f32) -> f32 {
    (stat as f32 - min).max(0.0)
}

fn round(v: f32) -> i32 {
    // Java's Math.round(float): floor(x + 0.5)
    (v + 0.5).floor() as i32
}

#[derive(Debug, Clone, PartialEq)]
pub struct Burst {
    pub min_hex: i32,
    pub max_hex: i32,
    pub min_damage: i32,
    pub max_damage: i32,
    pub base_shots: i32,
    pub scaling_stat: String,
    pub stat_min: f32,
    pub stat_mod_damage: f32,
    pub stat_mod_num_shots: f32,
    pub armor_piercing: bool,
}

impl Burst {
    pub fn min(&self, s: i32) -> i32 {
        round(self.min_damage as f32 + self.stat_mod_damage * bonus(s, self.stat_min)).max(0)
    }
    pub fn max(&self, s: i32) -> i32 {
        round(self.max_damage as f32 + self.stat_mod_damage * bonus(s, self.stat_min)).max(0)
    }
    pub fn shots(&self, s: i32) -> i32 {
        (self.base_shots + (self.stat_mod_num_shots * bonus(s, self.stat_min)).floor() as i32)
            .max(0)
    }
    pub fn hex_gated(&self) -> bool {
        self.min_hex > 0 || self.max_hex < 100
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Poison {
    pub trigger: String,
    pub scaling_stat: String,
    pub stat_min: i32,
    pub impact: f32,
    pub total: f32,
    pub duration: f32,
    pub stat_mod_damage: f32,
    pub stat_mod_impact: f32,
}

impl Poison {
    pub fn impact(&self, s: i32) -> i32 {
        round(self.impact + self.stat_mod_impact / 10.0 * bonus(s, self.stat_min as f32)).max(0)
    }
    pub fn total(&self, s: i32) -> i32 {
        round(self.total + self.stat_mod_damage / 10.0 * bonus(s, self.stat_min as f32)).max(0)
    }
    pub fn delivered(&self, s: i32) -> i32 {
        let hit = self.impact(s);
        let dot = (self.total(s) - hit).max(0);
        if self.duration <= 0.0 || dot == 0 {
            return hit + dot;
        }
        let ticks = ((self.duration / 0.2 - 0.0001).floor() as i32).max(0);
        hit + round(dot as f32 * (0.2 * ticks as f32 / self.duration)).max(0)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lightning {
    pub total_damage: f32,
    pub decr_damage: f32,
    pub max_targets: i32,
    pub wis_damage_base: f32,
    pub wis_min: f32,
    pub wis_per_target: f32,
    pub aoe_damage: f32,
    pub aoe_activation_count: i32,
    pub aoe_max_targets: i32,
    pub aoe_range: f32,
    pub scaling_stat: String,
    pub stat_min: f32,
    pub stat_mod_damage: f32,
    pub stat_mod_per_target: f32,
    pub stat_mod_radius: f32,
}

impl Lightning {
    fn wis_bonus(&self, wis: i32) -> f32 {
        bonus(
            wis,
            if self.wis_min > 0.0 {
                self.wis_min
            } else {
                self.stat_min
            },
        )
    }
    pub fn chain_damage(&self, wis: i32) -> i32 {
        (round(self.total_damage)
            + (self.wis_damage_base / 10.0 * self.wis_bonus(wis)).floor() as i32)
            .max(0)
    }
    pub fn chain_targets(&self, wis: i32) -> i32 {
        self.max_targets.max(0)
            + if self.wis_per_target > 0.0 {
                (self.wis_bonus(wis) / self.wis_per_target).floor() as i32
            } else {
                0
            }
    }
    pub fn chain_total(&self, wis: i32) -> i32 {
        let (d, n, fall) = (
            self.chain_damage(wis),
            self.chain_targets(wis),
            (self.decr_damage as i32).max(0),
        );
        (0..n).map(|i| (d - fall * i).max(0)).sum()
    }
    pub fn has_shockblast(&self) -> bool {
        self.aoe_damage > 0.0 && self.aoe_activation_count > 0
    }
    pub fn shock_per_trigger(&self, s: i32) -> i32 {
        ((self.aoe_damage + self.stat_mod_damage / 10.0 * bonus(s, self.stat_min)).floor() as i32)
            .max(0)
    }
    pub fn shock_per_enemy(&self, s: i32) -> i32 {
        self.shock_per_trigger(s) * self.aoe_activation_count.max(0)
    }
    pub fn shock_targets(&self, wis: i32) -> i32 {
        self.aoe_max_targets.max(0)
            + if self.stat_mod_per_target > 0.0 {
                (self.wis_bonus(wis) * self.stat_mod_per_target / 100.0).floor() as i32
            } else {
                0
            }
    }
    pub fn shock_total(&self, s: i32, wis: i32) -> i32 {
        self.shock_per_enemy(s) * self.shock_targets(wis)
    }
    pub fn shock_radius(&self, wis: i32) -> f32 {
        self.aoe_range + self.stat_mod_radius * self.wis_bonus(wis)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trap {
    pub total_damage: f32,
    pub bomb_damage: f32,
    pub scaling_stat: String,
    pub stat_min: f32,
    pub stat_mod_trap: f32,
    pub stat_mod_bomb: f32,
}

impl Trap {
    pub fn trap_damage(&self, s: i32) -> i32 {
        round(self.total_damage + self.stat_mod_trap * bonus(s, self.stat_min)).max(0)
    }
    pub fn bomb_damage(&self, s: i32) -> i32 {
        round(self.bomb_damage + self.stat_mod_bomb * bonus(s, self.stat_min)).max(0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Summon {
    pub summon_name: String,
    pub projectile_name: String,
    pub scaling_stat: String,
    pub stat_min: f32,
    pub stat_mod_damage: f32,
    pub min_damage: i32,
    pub max_damage: i32,
    pub armor_piercing: bool,
}

impl Summon {
    pub fn min(&self, s: i32) -> i32 {
        round(self.min_damage as f32 + self.stat_mod_damage * bonus(s, self.stat_min)).max(0)
    }
    pub fn max(&self, s: i32) -> i32 {
        round(self.max_damage as f32 + self.stat_mod_damage * bonus(s, self.stat_min)).max(0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VampireBlast {
    pub total_damage: f32,
    pub heal: f32,
    pub ignore_def: f32,
    pub radius: f32,
    pub wis_damage_base: f32,
    pub wis_min: f32,
}

impl VampireBlast {
    pub fn damage(&self, wis: i32) -> i32 {
        round(self.total_damage + self.wis_damage_base * bonus(wis, self.wis_min)).max(0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DamageNova {
    pub activation_count: f32,
    pub min_damage: f32,
    pub max_damage: f32,
    pub radius: f32,
    pub scaling_stat: String,
    pub stat_min: f32,
    pub stat_mod_damage: f32,
    pub stat_mod_activation_count: f32,
    pub stat_mod_radius: f32,
}

impl DamageNova {
    pub fn per_hit(&self, s: i32) -> i32 {
        round(
            (self.min_damage + self.max_damage) / 2.0
                + self.stat_mod_damage * bonus(s, self.stat_min),
        )
        .max(0)
    }
    pub fn waves(&self, s: i32) -> i32 {
        ((self.activation_count
            + (self.stat_mod_activation_count * bonus(s, self.stat_min)).floor()) as i32)
            .max(0)
    }
    pub fn range(&self, s: i32) -> f32 {
        self.radius + self.stat_mod_radius * bonus(s, self.stat_min)
    }
    pub fn total(&self, s: i32) -> i32 {
        self.per_hit(s) * self.waves(s)
    }
}

/// Hivemaster's bees: their attack as the item's tooltip declares it.
#[derive(Debug, Clone, PartialEq)]
pub struct Bees {
    pub count: i32,
    pub damage: i32,
    pub interval: f32,
    pub range: i32,
    pub duration: f32,
    pub utility: String,
}

/// Everything an ability does that hurts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Damage {
    pub scaling_stat: String,
    pub stat_min: i32,
    pub impact: f32,
    pub total: f32,
    pub duration: f32,
    pub stat_mod_damage: f32,
    pub stat_mod_impact: f32,
    pub hex_base: f32,
    pub hex_per_stack: f32,
    pub hex_stack_multiplier: f32,
    pub hex_stat_mod_base: f32,
    pub hex_stat_mod_stack: f32,
    pub bursts: Vec<Burst>,
    pub triggered_bursts: Vec<(String, Burst)>,
    pub triggered_poisons: Vec<Poison>,
    pub triggered_novas: Vec<(String, DamageNova)>,
    pub triggered_blasts: Vec<(String, VampireBlast)>,
    pub lightning: Vec<Lightning>,
    pub traps: Vec<Trap>,
    pub summons: Vec<Summon>,
    pub triggered_summons: Vec<(String, Summon)>,
    pub vampire_blasts: Vec<VampireBlast>,
    pub damage_novas: Vec<DamageNova>,
    pub bees: Option<Bees>,
    pub dash_trail: i32,
}

impl Damage {
    pub fn poison(&self) -> Poison {
        Poison {
            trigger: String::new(),
            scaling_stat: self.scaling_stat.clone(),
            stat_min: self.stat_min,
            impact: self.impact,
            total: self.total,
            duration: self.duration,
            stat_mod_damage: self.stat_mod_damage,
            stat_mod_impact: self.stat_mod_impact,
        }
    }
    pub fn poison_delivered(&self, s: i32) -> i32 {
        self.poison().delivered(s)
    }
    pub fn hex_base_at(&self, s: i32) -> i32 {
        round(self.hex_base + self.hex_stat_mod_base * bonus(s, self.stat_min as f32)).max(0)
    }
    pub fn hex_per_stack_at(&self, s: i32) -> i32 {
        round(self.hex_per_stack + self.hex_stat_mod_stack * bonus(s, self.stat_min as f32)).max(0)
    }
    pub fn has_poison(&self) -> bool {
        self.total > 0.0 || self.impact > 0.0
    }
    pub fn has_hex(&self) -> bool {
        self.hex_base > 0.0 || self.hex_per_stack > 0.0
    }
    fn anything(&self) -> bool {
        self.has_poison()
            || self.has_hex()
            || !self.bursts.is_empty()
            || !self.triggered_bursts.is_empty()
            || !self.triggered_poisons.is_empty()
            || !self.triggered_novas.is_empty()
            || !self.triggered_blasts.is_empty()
            || !self.lightning.is_empty()
            || !self.traps.is_empty()
            || !self.summons.is_empty()
            || !self.triggered_summons.is_empty()
            || !self.vampire_blasts.is_empty()
            || !self.damage_novas.is_empty()
            || self.bees.is_some()
            || self.dash_trail > 0
    }
}

/// Java's `merge`: two poison/hex effects with the same scaling add up; otherwise the first stays.
fn merge(a: Option<Damage>, b: Damage) -> Option<Damage> {
    let Some(a) = a else { return Some(b) };
    if !a.scaling_stat.eq_ignore_ascii_case(&b.scaling_stat) || a.stat_min != b.stat_min {
        return Some(a);
    }
    let mut m = Damage {
        scaling_stat: a.scaling_stat.clone(),
        stat_min: a.stat_min,
        impact: a.impact + b.impact,
        total: a.total + b.total,
        duration: a.duration.max(b.duration),
        stat_mod_damage: a.stat_mod_damage + b.stat_mod_damage,
        stat_mod_impact: a.stat_mod_impact + b.stat_mod_impact,
        hex_base: a.hex_base + b.hex_base,
        hex_per_stack: a.hex_per_stack + b.hex_per_stack,
        hex_stack_multiplier: a.hex_stack_multiplier.max(b.hex_stack_multiplier),
        hex_stat_mod_base: a.hex_stat_mod_base + b.hex_stat_mod_base,
        hex_stat_mod_stack: a.hex_stat_mod_stack + b.hex_stat_mod_stack,
        ..Default::default()
    };
    m.bursts = [a.bursts, b.bursts].concat();
    m.triggered_bursts = [a.triggered_bursts, b.triggered_bursts].concat();
    m.lightning = [a.lightning, b.lightning].concat();
    m.traps = [a.traps, b.traps].concat();
    m.summons = [a.summons, b.summons].concat();
    m.triggered_summons = [a.triggered_summons, b.triggered_summons].concat();
    m.vampire_blasts = [a.vampire_blasts, b.vampire_blasts].concat();
    m.damage_novas = [a.damage_novas, b.damage_novas].concat();
    m.bees = a.bees.or(b.bees);
    m.dash_trail = a.dash_trail.max(b.dash_trail);
    Some(m)
}

fn summon_projectiles(creature: &El, effect: &El, trigger: Option<&El>, name: &str) -> Vec<Summon> {
    let projectiles = creature.all("Projectile");
    let shown_name = |p: &El| attr(p, "displayId", &p.child_text("DisplayId")).to_string();
    let has_names = projectiles.iter().any(|p| !shown_name(p).is_empty());
    let pick = |k: &str| match trigger {
        Some(t) => attr(effect, k, attr(t, k, "")).to_string(),
        None => attr(effect, k, "").to_string(),
    };
    let num = |k: &str| match trigger {
        Some(t) => number(effect, k, number(t, k, 0.0)),
        None => number(effect, k, 0.0),
    };
    let mut summon_name = creature.child_text("DisplayId");
    if summon_name.is_empty() {
        summon_name = name.to_string();
    }
    let mut out = Vec::new();
    for p in projectiles {
        let ignore = attr(p, "ignoreOnTooltip", "false");
        if ignore.eq_ignore_ascii_case("true") || attr(p, "ignoreOnTooltip", "0") == "1" {
            continue;
        }
        let pname = shown_name(p);
        if has_names && pname.is_empty() {
            continue;
        }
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
        if min <= 0 && max <= 0 {
            continue;
        }
        out.push(Summon {
            summon_name: summon_name.clone(),
            projectile_name: pname,
            scaling_stat: pick("scalingStat"),
            stat_min: num("statModScalingMin"),
            stat_mod_damage: num("statModDamage"),
            min_damage: min,
            max_damage: max,
            armor_piercing: p.child("ArmorPiercing").is_some(),
        });
    }
    out
}

fn add_projectile_effect(
    effect: &El,
    (min_hex, max_hex): (i32, i32),
    own: Option<&El>,
    default_shots: i32,
    items: &Items,
    out: &mut Vec<Burst>,
) {
    if conditional(effect) {
        return;
    }
    let kind = effect.text().trim().to_string();
    if !matches!(
        kind.as_str(),
        "Shoot" | "BulletNova" | "BulletCreate" | "ShurikenAbility"
    ) {
        return;
    }
    let external;
    let mut projectile = own;
    if kind == "BulletCreate" && !effect.attr("type").trim().is_empty() {
        external = crate::weapon::decode(effect.attr("type"))
            .and_then(|id| items.object(id))
            .and_then(|o| dom::parse(&o.xml));
        projectile = external.as_ref().and_then(|o| o.child("Projectile"));
    }
    let Some(p) = projectile else { return };
    let (mut min, mut max) = (
        child_number(p, "MinDamage", -1),
        child_number(p, "MaxDamage", -1),
    );
    if min < 0 || max < 0 {
        let fixed = child_number(p, "Damage", -1);
        if fixed < 0 {
            return;
        }
        (min, max) = (fixed, fixed);
    }
    // a hold-state Shuriken with no damaging projectile: no zero-damage row
    if kind == "ShurikenAbility" && max <= 0 {
        return;
    }
    out.push(Burst {
        min_hex,
        max_hex,
        min_damage: min,
        max_damage: max,
        base_shots: (number(effect, "numShots", default_shots as f32) as i32).max(0),
        scaling_stat: attr(effect, "scalingStat", "").to_string(),
        stat_min: number(effect, "statModScalingMin", 0.0),
        stat_mod_damage: number(effect, "statModDamage", 0.0),
        stat_mod_num_shots: number(effect, "statModNumShots", 0.0),
        armor_piercing: p.child("ArmorPiercing").is_some(),
    });
}

fn is_bee(name: &str) -> bool {
    let n = name.strip_suffix(" Shiny").unwrap_or(name);
    matches!(
        n,
        "EH Ability Bee 1" | "EH Ability Bee 2" | "EH Ability Bee 3"
    )
}

/// What this item does that hurts, per use; none if nothing it does is read.
pub fn of(xml: &str, items: &Items) -> Option<Damage> {
    let item = dom::parse(xml)?;
    let mut found: Option<Damage> = None;
    let blank = || Some(Damage::default());
    // poison and hex blasts on using the ability (or detonating hexes)
    for trigger in item.elements() {
        let tag = trigger.name.as_str();
        if (tag != "OnPlayerAbilityActivate" && tag != "OnDetonateHexActivate")
            || conditional(trigger)
        {
            continue;
        }
        let mut effects: Vec<&El> = Vec::new();
        let tt = trigger.text();
        if matches!(tt.trim(), "PoisonGrenade" | "DetonateHex") {
            effects.push(trigger);
        }
        effects.extend(trigger.all("Activate"));
        for effect in effects {
            if conditional(effect) {
                continue;
            }
            let kind = effect.text().trim().to_string();
            let stat = attr(effect, "scalingStat", attr(trigger, "scalingStat", "")).to_string();
            let n = |k: &str| number(effect, k, number(trigger, k, 0.0));
            let floor = n("statModScalingMin") as i32;
            if kind == "PoisonGrenade" {
                let (impact, total) = (n("impactDamage"), n("totalDamage"));
                if impact > 0.0 || total > 0.0 {
                    found = merge(
                        found,
                        Damage {
                            scaling_stat: stat,
                            stat_min: floor,
                            impact,
                            total,
                            duration: n("duration"),
                            stat_mod_damage: n("statModDamage"),
                            stat_mod_impact: n("statModImpactDamage"),
                            ..Default::default()
                        },
                    );
                }
            } else if kind == "DetonateHex" {
                let (base, per) = (n("baseDamage"), n("stackDamage"));
                if base > 0.0 || per > 0.0 {
                    found = merge(
                        found,
                        Damage {
                            scaling_stat: stat,
                            stat_min: floor,
                            hex_base: base,
                            hex_per_stack: per,
                            hex_stack_multiplier: n("stackMultiplier"),
                            hex_stat_mod_base: n("statModBaseDamage"),
                            hex_stat_mod_stack: n("statModStackDamage"),
                            ..Default::default()
                        },
                    );
                }
            }
        }
    }
    // lightning and traps, straight on the item
    for e in item.elements() {
        if e.name != "Activate" || conditional(e) {
            continue;
        }
        match e.text().trim() {
            "Lightning" => {
                let l = Lightning {
                    total_damage: number(e, "totalDamage", 0.0),
                    decr_damage: number(e, "decrDamage", 0.0),
                    max_targets: number(e, "maxTargets", 1.0) as i32,
                    wis_damage_base: number(e, "wisDamageBase", 0.0),
                    wis_min: number(e, "wisMin", 0.0),
                    wis_per_target: number(e, "wisPerTarget", 0.0),
                    aoe_damage: number(e, "aoeDamage", 0.0),
                    aoe_activation_count: number(e, "aoeActivationCount", 0.0) as i32,
                    aoe_max_targets: number(e, "aoeMaxTargets", 0.0) as i32,
                    aoe_range: number(e, "aoeRange", 0.0),
                    scaling_stat: attr(e, "scalingStat", "").to_string(),
                    stat_min: number(e, "statModScalingMin", 0.0),
                    stat_mod_damage: number(e, "statModDamage", 0.0),
                    stat_mod_per_target: number(e, "statModPerTarget", 0.0),
                    stat_mod_radius: number(e, "statModRadius", 0.0),
                };
                found = found.or_else(blank);
                found.as_mut().unwrap().lightning.push(l);
            }
            "Trap" => {
                let t = Trap {
                    total_damage: number(e, "totalDamage", 0.0),
                    bomb_damage: number(e, "bombDamage", 0.0),
                    scaling_stat: attr(e, "scalingStat", "").to_string(),
                    stat_min: number(e, "statModScalingMin", 0.0),
                    stat_mod_trap: number(e, "statModTrapDamage", 0.0),
                    stat_mod_bomb: number(e, "statModBombDamage", 0.0),
                };
                if t.total_damage > 0.0 || t.bomb_damage > 0.0 {
                    found = found.or_else(blank);
                    found.as_mut().unwrap().traps.push(t);
                }
            }
            _ => {}
        }
    }
    // vampire blasts and damage novas, anywhere outside a gear proc
    let activates = all_with(&item, "Activate");
    for (effect, up) in &activates {
        if conditional_in_tree(effect, up) || inside_proc_trigger(up) {
            continue;
        }
        match effect.text().trim() {
            "VampireBlast" => {
                let b = vampire(effect, None);
                if b.total_damage > 0.0 {
                    found = found.or_else(blank);
                    found.as_mut().unwrap().vampire_blasts.push(b);
                }
            }
            "DamageNova" => {
                let n = nova(effect, None);
                if n.min_damage > 0.0 || n.max_damage > 0.0 {
                    found = found.or_else(blank);
                    found.as_mut().unwrap().damage_novas.push(n);
                }
            }
            _ => {}
        }
    }
    // summons: what each one's projectiles hit for (it attacks over time: per hit only)
    let mut seen = std::collections::HashSet::new();
    let mut bees = 0;
    for (effect, up) in &activates {
        if conditional_in_tree(effect, up) || inside_proc_trigger(up) {
            continue;
        }
        let kind = effect.text().trim().to_string();
        if kind != "SpawnCreep" && kind != "RaiseDead" {
            continue;
        }
        let name = attr(
            effect,
            if kind == "SpawnCreep" {
                "objectId"
            } else {
                "undeadId"
            },
            "",
        )
        .trim()
        .to_string();
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        if is_bee(&name) {
            bees += 1;
        }
        let Some(creature) = items.by_name(&name).and_then(|o| dom::parse(&o.xml)) else {
            continue;
        };
        let s = summon_projectiles(&creature, effect, None, &name);
        if !s.is_empty() {
            found = found.or_else(blank);
            found.as_mut().unwrap().summons.extend(s);
        }
    }
    // summons set off by gear procs, kept apart
    let mut seen = std::collections::HashSet::new();
    for trigger in item.elements() {
        let tag = trigger.name.as_str();
        if !matches!(
            tag,
            "OnPlayerAbilityActivate"
                | "OnPlayerHitActivate"
                | "OnEnemyHitActivate"
                | "OnSwitchAbilityActivate"
                | "OnDetonateHexActivate"
        ) || conditional_in_tree(trigger, &[&item])
        {
            continue;
        }
        for effect in trigger.all("Activate") {
            let kind = effect.text().trim().to_string();
            if kind != "SpawnCreep" && kind != "RaiseDead" {
                continue;
            }
            let name = attr(
                effect,
                if kind == "SpawnCreep" {
                    "objectId"
                } else {
                    "undeadId"
                },
                "",
            )
            .trim()
            .to_string();
            if name.is_empty() || !seen.insert(format!("{tag}|{name}")) {
                continue;
            }
            let Some(creature) = items.by_name(&name).and_then(|o| dom::parse(&o.xml)) else {
                continue;
            };
            let s = summon_projectiles(&creature, effect, Some(trigger), &name);
            if !s.is_empty() {
                found = found.or_else(blank);
                found
                    .as_mut()
                    .unwrap()
                    .triggered_summons
                    .extend(s.into_iter().map(|x| (tag.to_string(), x)));
            }
        }
    }
    // Hivemaster's bees: their attack is only in the item's tooltip
    if bees > 0 {
        let (mut attack, mut range, mut utility, mut summon) =
            (String::new(), String::new(), String::new(), String::new());
        if let Some(tip) = item.child("ExtraTooltipData") {
            for info in tip.all("EffectInfo") {
                let (label, d) = (
                    info.attr("name").trim(),
                    info.attr("description").trim().to_string(),
                );
                if label.eq_ignore_ascii_case("Bee Attack") {
                    attack = d;
                } else if label.eq_ignore_ascii_case("Bee Range") {
                    range = d;
                } else if label.eq_ignore_ascii_case("Red Bee Effect") {
                    utility = d;
                } else if label.is_empty() && d.to_lowercase().contains("summon 3 bees") {
                    summon = d;
                }
            }
        }
        let re = |p: &str| regex::Regex::new(p).ok();
        if let Some(c) = re(r"(?i)(\d+)\s+damage\s+every\s+([0-9.]+)\s+seconds")
            .and_then(|r| r.captures(&attack))
        {
            let damage = c[1].parse().unwrap_or(0);
            let interval = c[2].parse().unwrap_or(0.0);
            let range = re(r"(?i)([0-9.]+)\s+sqrs")
                .and_then(|r| r.captures(&range))
                .and_then(|c| c[1].parse::<f32>().ok())
                .map_or(0, round);
            let duration = re(r"(?i)for\s+([0-9.]+)\s+seconds")
                .and_then(|r| r.captures(&summon))
                .and_then(|c| c[1].parse().ok())
                .unwrap_or(0.0);
            found = found.or_else(blank);
            found.as_mut().unwrap().bees = Some(Bees {
                count: bees,
                damage,
                interval,
                range,
                duration,
                utility,
            });
        }
    }
    // Kensei's dash trail: only under StartUse
    if let Some(dash) = item.child("StartUse").and_then(|s| s.child("Activate")) {
        if dash.text().trim() == "Dash" {
            let d = number(dash, "damage", 0.0) as i32;
            if d > 0 {
                found = found.or_else(blank);
                let f = found.as_mut().unwrap();
                f.dash_trail = f.dash_trail.max(d);
            }
        }
    }
    // projectile volleys: the item's own Shoot / BulletNova / BulletCreate / Shuriken, and hex-gated novas
    let own = item.child("Projectile");
    let default_shots = child_number(&item, "NumProjectiles", 1).max(1);
    let mut bursts = Vec::new();
    for e in item.elements() {
        if e.name == "Activate" {
            add_projectile_effect(e, (0, 100), own, default_shots, items, &mut bursts);
        } else if e.name == "OnDetonateHexActivate" {
            if conditional(e) {
                continue;
            }
            let hex = (
                number(e, "minHex", 0.0) as i32,
                number(e, "maxHex", 100.0) as i32,
            );
            if e.text().trim() == "BulletNova" {
                add_projectile_effect(e, hex, own, default_shots, items, &mut bursts);
            }
            for a in e.all("Activate") {
                if a.text().trim() == "BulletNova" {
                    let h = (
                        number(a, "minHex", number(e, "minHex", 0.0)) as i32,
                        number(a, "maxHex", number(e, "maxHex", 100.0)) as i32,
                    );
                    add_projectile_effect(a, h, own, default_shots, items, &mut bursts);
                }
            }
        }
    }
    if !bursts.is_empty() {
        found = found.or_else(blank);
        found.as_mut().unwrap().bursts.extend(bursts);
    }
    // projectiles set off by gear procs: per trigger, never DPS
    for trigger in item.elements() {
        let tag = trigger.name.as_str();
        if !matches!(
            tag,
            "OnPlayerHitActivate"
                | "OnPlayerAbilityActivate"
                | "OnPlayerShootActivate"
                | "OnEnemyHitActivate"
                | "OnDetonateHexActivate"
        ) || conditional_in_tree(trigger, &[&item])
        {
            continue;
        }
        let hex = if tag == "OnDetonateHexActivate" {
            (
                number(trigger, "minHex", 0.0) as i32,
                number(trigger, "maxHex", 100.0) as i32,
            )
        } else {
            (0, 100)
        };
        for a in trigger.all("Activate") {
            let mut t = Vec::new();
            add_projectile_effect(a, hex, own, default_shots, items, &mut t);
            if !t.is_empty() {
                found = found.or_else(blank);
                found
                    .as_mut()
                    .unwrap()
                    .triggered_bursts
                    .extend(t.into_iter().map(|b| (tag.to_string(), b)));
            }
        }
    }
    // poison, damage novas and vampire blasts set off by getting hit or using the ability: per trigger
    for trigger in item.elements() {
        let tag = trigger.name.as_str();
        if (tag != "OnPlayerHitActivate" && tag != "OnPlayerAbilityActivate")
            || conditional_in_tree(trigger, &[&item])
        {
            continue;
        }
        let inner = all_with(trigger, "Activate");
        let inner_up = |e: &El| -> Vec<&El> {
            inner
                .iter()
                .find(|(x, _)| std::ptr::eq(*x, e))
                .map(|(_, up)| {
                    let mut v = vec![&item];
                    v.extend(up.iter().copied());
                    v
                })
                .unwrap_or_else(|| vec![&item])
        };
        let effects_of = |kind: &str| -> Vec<(&El, Vec<&El>)> {
            let mut v: Vec<(&El, Vec<&El>)> = Vec::new();
            if trigger.text().trim() == kind && inner.is_empty() {
                v.push((trigger, vec![&item]));
            }
            for (a, _) in &inner {
                if a.text().trim() == kind {
                    v.push((a, inner_up(a)));
                }
            }
            v
        };
        for (effect, up) in effects_of("PoisonGrenade") {
            if conditional_in_tree(effect, &up) {
                continue;
            }
            let n = |k: &str| number(effect, k, number(trigger, k, 0.0));
            let (impact, total) = (n("impactDamage"), n("totalDamage"));
            if impact <= 0.0 && total <= 0.0 {
                continue;
            }
            let p = Poison {
                trigger: tag.to_string(),
                scaling_stat: attr(effect, "scalingStat", attr(trigger, "scalingStat", ""))
                    .to_string(),
                stat_min: n("statModScalingMin") as i32,
                impact,
                total,
                duration: n("duration"),
                stat_mod_damage: n("statModDamage"),
                stat_mod_impact: n("statModImpactDamage"),
            };
            found = found.or_else(blank);
            found.as_mut().unwrap().triggered_poisons.push(p);
        }
        for (effect, up) in effects_of("DamageNova") {
            if conditional_in_tree(effect, &up) {
                continue;
            }
            let nv = nova(effect, Some(trigger));
            if nv.min_damage <= 0.0 && nv.max_damage <= 0.0 {
                continue;
            }
            found = found.or_else(blank);
            found
                .as_mut()
                .unwrap()
                .triggered_novas
                .push((tag.to_string(), nv));
        }
        for (effect, up) in effects_of("VampireBlast") {
            if conditional_in_tree(effect, &up) {
                continue;
            }
            let b = vampire(effect, Some(trigger));
            if b.total_damage <= 0.0 {
                continue;
            }
            found = found.or_else(blank);
            found
                .as_mut()
                .unwrap()
                .triggered_blasts
                .push((tag.to_string(), b));
        }
    }
    found.filter(Damage::anything)
}

fn vampire(e: &El, t: Option<&El>) -> VampireBlast {
    let n = |k: &str| number(e, k, t.map_or(0.0, |t| number(t, k, 0.0)));
    VampireBlast {
        total_damage: n("totalDamage"),
        heal: n("heal"),
        ignore_def: n("ignoreDef"),
        radius: n("radius"),
        wis_damage_base: n("wisDamageBase"),
        wis_min: n("wisMin"),
    }
}

fn nova(e: &El, t: Option<&El>) -> DamageNova {
    let n = |k: &str, d: f32| number(e, k, t.map_or(d, |t| number(t, k, d)));
    DamageNova {
        activation_count: n("activationCount", 1.0),
        min_damage: n("minDamage", 0.0),
        max_damage: n("maxDamage", 0.0),
        radius: n("radius", 0.0),
        scaling_stat: attr(
            e,
            "scalingStat",
            t.map_or("", |t| attr(t, "scalingStat", "")),
        )
        .to_string(),
        stat_min: n("statModScalingMin", 0.0),
        stat_mod_damage: n("statModDamage", 0.0),
        stat_mod_activation_count: n("statModActivationCount", 0.0),
        stat_mod_radius: n("statModRadius", 0.0),
    }
}

/// The same readout as the Java's `AbilityUseXml` for a set of made-up abilities (its output kept in tests/data).
#[cfg(test)]
mod java {
    use super::*;

    fn f(v: f32) -> String {
        format!("{v:.3}")
    }

    #[test]
    fn abilities_match_the_java() {
        let xml = include_bytes!("../tests/data/abilities.xml");
        let items = Items::from_xml([&xml[..]]);
        let mut out = Vec::new();
        for id in 0x6001..=0x6008 {
            let Some(d) = items.object(id).and_then(|o| of(&o.xml, &items)) else {
                out.push(format!("{id} none"));
                continue;
            };
            out.push(format!(
                "{id} poison={} hex={} dash={} bursts={} tb={} tp={} tn={} tv={} l={} t={} s={} ts={} v={} n={}{}",
                d.has_poison(),
                d.has_hex(),
                d.dash_trail,
                d.bursts.len(),
                d.triggered_bursts.len(),
                d.triggered_poisons.len(),
                d.triggered_novas.len(),
                d.triggered_blasts.len(),
                d.lightning.len(),
                d.traps.len(),
                d.summons.len(),
                d.triggered_summons.len(),
                d.vampire_blasts.len(),
                d.damage_novas.len(),
                d.bees
                    .as_ref()
                    .map(|b| format!(" bees={},{},{},{},{},{}", b.count, b.damage, f(b.interval), b.range, f(b.duration), b.utility))
                    .unwrap_or_default()
            ));
            for s in [0, 45, 60, 90] {
                let mut b = format!("  {s}:");
                if d.has_poison() {
                    b += &format!(" pd={}", d.poison_delivered(s));
                }
                if d.has_hex() {
                    b += &format!(" hb={} hp={}", d.hex_base_at(s), d.hex_per_stack_at(s));
                }
                for x in &d.bursts {
                    b += &format!(
                        " B[{},{}x{}{}{}]",
                        x.min(s),
                        x.max(s),
                        x.shots(s),
                        if x.armor_piercing { "ap" } else { "" },
                        if x.hex_gated() {
                            format!(" hex{}-{}", x.min_hex, x.max_hex)
                        } else {
                            String::new()
                        }
                    );
                }
                for (t, x) in &d.triggered_bursts {
                    b += &format!(" TB[{t} {}x{}]", x.min(s), x.shots(s));
                }
                for x in &d.triggered_poisons {
                    b += &format!(" TP[{} {}/{}]", x.trigger, x.impact(s), x.delivered(s));
                }
                for (_, x) in &d.triggered_novas {
                    b += &format!(" TN[{}x{}]", x.per_hit(s), x.waves(s));
                }
                for (_, x) in &d.triggered_blasts {
                    b += &format!(" TV[{}]", x.damage(s));
                }
                for x in &d.lightning {
                    b += &format!(
                        " L[{},{},{},{},{},{},{}]",
                        x.chain_damage(s),
                        x.chain_targets(s),
                        x.chain_total(s),
                        x.shock_per_enemy(s),
                        x.shock_targets(s),
                        x.shock_total(s, s),
                        f(x.shock_radius(s))
                    );
                }
                for x in &d.traps {
                    b += &format!(" T[{},{}]", x.trap_damage(s), x.bomb_damage(s));
                }
                for x in &d.summons {
                    b += &format!(
                        " S[{}|{}|{}-{}]",
                        x.summon_name,
                        x.projectile_name,
                        x.min(s),
                        x.max(s)
                    );
                }
                for (t, x) in &d.triggered_summons {
                    b += &format!(" TS[{t} {}]", x.min(s));
                }
                for x in &d.vampire_blasts {
                    b += &format!(" V[{}]", x.damage(s));
                }
                for x in &d.damage_novas {
                    b += &format!(
                        " N[{}x{}={},{}]",
                        x.per_hit(s),
                        x.waves(s),
                        x.total(s),
                        f(x.range(s))
                    );
                }
                out.push(b);
            }
        }
        let want: Vec<&str> = include_str!("../tests/data/abilities-java.txt")
            .lines()
            .collect();
        assert_eq!(out.len(), want.len(), "{out:#?}");
        for (k, (a, b)) in out.iter().zip(&want).enumerate() {
            assert_eq!(a, b, "line {k}");
        }
    }
}
