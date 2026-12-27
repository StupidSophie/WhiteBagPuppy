//! Fights > DPS Calc (Java `DpsCalcPage`, 2.34.76): your weapon's damage per second from your ATT and DEX against
//! enemies with different DEF (with Exaltation Mastery, your weapon's enchantments, poison, bleeding and extra
//! projectiles), your ability's damage per use, how your other weapons compare, and any weapon by name.

use eframe::egui::{self, RichText, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;
use wbp_app::ability::{self, Damage};
use wbp_app::weapon::{Bonus, Stats, Weapon};
use wbp_core::players::Thing;

const DEFS: [i32; 5] = [0, 10, 25, 50, 75];

mod stat {
    pub const MAX_HP: u8 = 0;
    pub const MAX_MP: u8 = 3;
    pub const ATTACK: u8 = 20;
    pub const DEFENSE: u8 = 21;
    pub const SPEED: u8 = 22;
    pub const VITALITY: u8 = 26;
    pub const WISDOM: u8 = 27;
    pub const DEXTERITY: u8 = 28;
    pub const CONDITION: u8 = 29;
    pub const EXALT_DAMAGE: u8 = 113;
}

/// A stat an effect scales with, from your character; -1 when it's one the pup doesn't know (never guessed), 0 for
/// none (Java's `abilityStat`).
fn stat_of(c: Option<&Thing>, s: &str) -> i32 {
    let s = s.trim().to_uppercase();
    if s.is_empty() {
        return 0;
    }
    let id = match s.as_str() {
        "ATT" | "ATTACK" => stat::ATTACK,
        "DEX" | "DEXTERITY" => stat::DEXTERITY,
        "WIS" | "WISDOM" => stat::WISDOM,
        "DEF" | "DEFENSE" => stat::DEFENSE,
        "SPD" | "SPEED" => stat::SPEED,
        "VIT" | "VITALITY" => stat::VITALITY,
        "MAXMP" | "MAXMANA" | "MP" | "MAHMP" => stat::MAX_MP,
        "MAXHP" | "MAX_HP" | "HP" => stat::MAX_HP,
        _ => return -1,
    };
    match c {
        Some(t) => t.int(id).unwrap_or(0).max(0),
        None => -1,
    }
}

fn fmt(v: f64) -> String {
    let n = v.round() as i64;
    let d = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (k, ch) in d.chars().enumerate() {
        if k > 0 && (d.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

fn pct(v: f64, base: f64) -> String {
    let p = (v / base - 1.0) * 100.0;
    if p.abs() < 0.5 {
        "same".into()
    } else {
        format!("{p:+.0}%")
    }
}

fn table(ui: &mut egui::Ui, pal: &crate::theme::Palette, id: &str, rows: &[Vec<String>]) {
    egui::Grid::new(id)
        .striped(true)
        .spacing(Vec2::new(22.0, 6.0))
        .show(ui, |ui| {
            for (k, r) in rows.iter().enumerate() {
                for c in r {
                    if k == 0 {
                        ui.label(
                            RichText::new(c.to_uppercase())
                                .font(draw::bold(11.0))
                                .color(pal.muted),
                        );
                    } else {
                        ui.label(RichText::new(c).font(draw::text(13.0)).color(pal.ink));
                    }
                }
                ui.end_row();
            }
        });
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let me = app.state.me.get(&app.state.playing).map(|(_, t)| t.clone());
    let mastery = app
        .state
        .mastery
        .get(&app.state.playing)
        .copied()
        .unwrap_or(1.0);
    let c = me.as_ref();
    // the boxes follow your character until you type in them
    if !app.ui_state.calc_typed {
        if let Some(t) = c {
            app.ui_state.calc_att = t.int(stat::ATTACK).unwrap_or(0).max(0).to_string();
            app.ui_state.calc_dex = t.int(stat::DEXTERITY).unwrap_or(0).max(0).to_string();
        }
    }
    let files = app.files.clone();
    let Some(g) = files.get() else {
        widgets::card(ui, &pal, w, true, |ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "fights", "DPS calculator");
            widgets::hint(
                ui,
                &pal,
                "The calculator needs the game files: they're read when the pup starts watching.",
            );
        });
        return;
    };
    let name = |id: i32| g.items.info(id).name;
    widgets::card(ui, &pal, w, true, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "fights", "DPS calculator");
        let st = &mut app.ui_state;
        ui.horizontal(|ui| {
            let field = |ui: &mut egui::Ui, label: &str, v: &mut String| -> bool {
                ui.label(RichText::new(label).font(draw::bold(13.0)).color(pal.ink));
                ui.add(
                    egui::TextEdit::singleline(v)
                        .hint_text("0")
                        .desired_width(48.0),
                )
                .changed()
            };
            if field(ui, "ATT", &mut st.calc_att) | field(ui, "DEX", &mut st.calc_dex) {
                st.calc_typed = true;
            }
            field(ui, "Enemy DEF", &mut st.calc_def);
            if ui
                .button(RichText::new("Use my character").font(draw::bold(12.5)))
                .clicked()
            {
                st.calc_typed = false;
            }
        });
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut st.calc_compare)
                .hint_text("Compare any weapon by name")
                .desired_width(300.0)
                .margin(egui::Margin::symmetric(10, 7)),
        );
    });
    let st = &app.ui_state;
    let num = |s: &str, d: i32| s.trim().parse().unwrap_or(d);
    let (a, d, enemy) = (
        num(&st.calc_att, 50),
        num(&st.calc_dex, 50),
        num(&st.calc_def, 0).max(0),
    );
    let int = |id: u8| c.and_then(|t| t.int(id)).unwrap_or(0);
    let stats = |def: i32| Stats {
        att: a,
        dex: d,
        exalt: int(stat::EXALT_DAMAGE).max(0),
        condition: int(stat::CONDITION),
        mastery,
        wisdom: int(stat::WISDOM).max(0),
        def,
    };
    let look = |s: &str| stat_of(c, s);
    let weapon = c.and_then(|t| Weapon::of(t.gear()[0], &g.items));
    let bonus = Bonus::of(
        c.and_then(|t| t.gear_data())
            .and_then(|v| v.first().cloned())
            .as_deref(),
        &g.enchants,
    );
    let none = Bonus::default();
    ui.add_space(14.0);
    widgets::card(ui, &pal, w, false, |ui| {
        let class = c.map(|t| name(t.object_type)).unwrap_or_default();
        widgets::card_title(ui, &pal, &mut app.pics, "fights", "Your weapon");
        if !class.is_empty() {
            widgets::hint(ui, &pal, &class);
        }
        ui.add_space(6.0);
        match &weapon {
            None => widgets::hint(
                ui,
                &pal,
                if c.is_none() {
                    "Load in on a character and your weapon's damage shows up here. You can still compare weapons below."
                } else {
                    "No weapon equipped, or the pup couldn't read its stats from the game files yet."
                },
            ),
            Some(wp) => {
                ui.horizontal(|ui| {
                    if let Some(sp) = g.sprite(wp.id) {
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
                        app.pics.sprite(ui, wp.id, &sp, r, 255);
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(name(wp.id))
                                .font(draw::bold(14.0))
                                .color(pal.ink),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}  ·  {:.2} shots a second",
                                wp.damage_text(),
                                wp.shots_per_second(d, bonus.rate())
                            ))
                            .font(draw::text(13.0))
                            .color(pal.ink),
                        );
                        let procs = wp.proc_text(&stats(enemy), &bonus, &look);
                        if !procs.is_empty() {
                            ui.label(RichText::new(procs).font(draw::text(13.0)).color(pal.ink));
                        }
                    });
                });
                ui.add_space(8.0);
                let mut rows = vec![vec!["Enemy DEF".to_string(), "DPS".to_string()]];
                let mut shown = false;
                for x in DEFS {
                    shown |= x == enemy;
                    let label = if x == enemy {
                        format!("{x}  (yours)")
                    } else {
                        x.to_string()
                    };
                    rows.push(vec![label, fmt(wp.dps(&stats(x), &bonus, &look))]);
                }
                if !shown {
                    rows.push(vec![
                        format!("{enemy}  (yours)"),
                        fmt(wp.dps(&stats(enemy), &bonus, &look)),
                    ]);
                }
                table(ui, &pal, "calc-defs", &rows);
            }
        }
        // the equipped ability: damage per use, never a guessed DPS
        let ab_id = c.map_or(-1, |t| t.gear()[1]);
        let dmg = (ab_id > 0)
            .then(|| g.items.object(ab_id))
            .flatten()
            .and_then(|o| ability::of(&o.xml, &g.items));
        if let Some(dm) = dmg {
            ui.add_space(14.0);
            ui.label(
                RichText::new(format!("Your ability · {}", name(ab_id)))
                    .font(draw::heavy(15.0))
                    .color(pal.ink),
            );
            ui.add_space(4.0);
            for line in ability_lines(&dm, c) {
                widgets::hint(ui, &pal, &line);
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Per activation, not DPS. The pup does not invent an ability cooldown or assume every target is hit.")
                    .font(draw::text(11.5))
                    .color(pal.muted),
            );
        }
        ui.add_space(8.0);
        let exalt = int(stat::EXALT_DAMAGE) > 0;
        widgets::hint(
            ui,
            &pal,
            &format!(
                "Damage per second if every shot hits, at ATT {a} and DEX {d}{}{}. Weak and Damaging are included when \
                 active. Your equipped weapon's damage and fire-rate enchantments are included when game data is \
                 available, and its unconditional poison, bleeding and extra projectiles are estimated from its item \
                 data; your ability's damage is shown separately per use, without guessed cooldowns; conditional and \
                 unsupported effects are left out. Other weapons are compared with their own procs but no enchantments. \
                 Type your own ATT, DEX or enemy DEF above to try other numbers.",
                if exalt { " with your exaltation damage bonus" } else { "" },
                if mastery > 1.0 { format!(" and {:.1}% Exaltation Mastery", (mastery - 1.0) * 100.0) } else { String::new() }
            ),
        );
    });
    // your other weapons (on your characters), best first for this enemy
    let slot = weapon.as_ref().map_or(-1, |w| w.slot_type);
    let v = app.state.files_version;
    if !matches!(&app.ui_state.chars, Some((ver, at, _)) if *ver == v && at.elapsed().as_secs() < 10)
    {
        let mut c = wbp_core::characters::read_chars(
            &crate::live::data_dir(&app.settings).join("character-items.txt"),
        );
        c.sort_by_key(|x| std::cmp::Reverse(x.at));
        app.ui_state.chars = Some((v, std::time::Instant::now(), c));
    }
    let chars = app
        .ui_state
        .chars
        .as_ref()
        .map(|(_, _, c)| c.clone())
        .unwrap_or_default();
    let mut yours: Vec<(i32, String)> = Vec::new();
    for ch in &chars {
        let who = match (ch.name.is_empty(), name(ch.class_type)) {
            (false, k) if !k.is_empty() => format!("{} ({k})", ch.name),
            (false, _) => ch.name.clone(),
            (true, k) if !k.is_empty() => k,
            _ => "a character".to_string(),
        };
        for id in ch.gear.iter().chain(&ch.bags) {
            if *id > 0 && !yours.iter().any(|(y, _)| y == id) {
                yours.push((*id, who.clone()));
            }
        }
    }
    let mut ranked: Vec<(Weapon, String, f64)> = yours
        .into_iter()
        .filter_map(|(id, at)| {
            let wp = Weapon::of(id, &g.items)?;
            if (slot > 0 && wp.slot_type != slot) || weapon.as_ref().is_some_and(|x| x.id == wp.id)
            {
                return None;
            }
            let v = wp.dps(&stats(enemy), &none, &look);
            Some((wp, at, v))
        })
        .collect();
    ranked.sort_by(|x, y| y.2.total_cmp(&x.2));
    let base = weapon
        .as_ref()
        .map_or(0.0, |w| w.dps(&stats(enemy), &none, &look));
    if !ranked.is_empty() {
        ui.add_space(14.0);
        widgets::card(ui, &pal, w, false, |ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "fights", "Your other weapons");
            widgets::hint(ui, &pal, &format!("vs DEF {enemy}"));
            ui.add_space(6.0);
            let mut rows = vec![vec![
                "Weapon".into(),
                "DPS".into(),
                "vs yours".into(),
                "Where".into(),
            ]];
            for (wp, at, v) in ranked.iter().take(12) {
                rows.push(vec![
                    name(wp.id),
                    fmt(*v),
                    if base > 0.0 {
                        pct(*v, base)
                    } else {
                        String::new()
                    },
                    at.clone(),
                ]);
            }
            table(ui, &pal, "calc-yours", &rows);
        });
    }
    // any weapon by name
    let q = app.ui_state.calc_compare.trim().to_lowercase();
    if !q.is_empty() {
        let mut found: Vec<(Weapon, String, f64)> = g
            .items
            .item_ids()
            .into_iter()
            .filter_map(|id| {
                let n = name(id);
                if !n.to_lowercase().contains(&q) {
                    return None;
                }
                let wp = Weapon::of(id, &g.items)?;
                let v = wp.dps(&stats(enemy), &none, &look);
                Some((wp, n, v))
            })
            .collect();
        found.sort_by(|x, y| y.2.total_cmp(&x.2));
        ui.add_space(14.0);
        widgets::card(ui, &pal, w, false, |ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "fights", "Compare");
            widgets::hint(ui, &pal, &format!("vs DEF {enemy}"));
            ui.add_space(6.0);
            if found.is_empty() {
                widgets::hint(
                    ui,
                    &pal,
                    &format!(
                        "No weapon called \"{}\" in the game files.",
                        app.ui_state.calc_compare.trim()
                    ),
                );
                return;
            }
            let mut rows = vec![vec![
                "Weapon".into(),
                "Damage".into(),
                "DPS".into(),
                "vs yours".into(),
            ]];
            for (wp, n, v) in found.iter().take(15) {
                rows.push(vec![
                    n.clone(),
                    wp.damage_text(),
                    fmt(*v),
                    if base > 0.0 {
                        pct(*v, base)
                    } else {
                        String::new()
                    },
                ]);
            }
            table(ui, &pal, "calc-compare", &rows);
            if found.len() > 15 {
                ui.label(
                    RichText::new(format!(
                        "...and {} more: type more of the name",
                        found.len() - 15
                    ))
                    .font(draw::text(11.5))
                    .color(pal.muted),
                );
            }
        });
    }
}

/// The ability's lines (Java `DpsCalcPage`'s ability section): each effect's damage per use or per trigger.
pub fn ability_lines(d: &Damage, c: Option<&Thing>) -> Vec<String> {
    let mut out = Vec::new();
    let r = |a: i32, b: i32| {
        if a == b {
            fmt(a as f64)
        } else {
            format!("{}–{}", fmt(a as f64), fmt(b as f64))
        }
    };
    let st = |s: &str| stat_of(c, s);
    if d.dash_trail > 0 {
        out.push(format!(
            "Dash trail: {} damage per dash activation, before enemy DEF.",
            fmt(d.dash_trail as f64)
        ));
    }
    if let Some(b) = &d.bees {
        let mut a = format!(
            "Hivemaster bee attack: {} damage every {:.1} seconds; {} bees summoned",
            fmt(b.damage as f64),
            b.interval,
            b.count
        );
        if b.duration > 0.0 {
            a += &format!(" for {:.0} seconds", b.duration);
        }
        if b.range > 0 {
            a += &format!(" · {} tile range", b.range);
        }
        out.push(a + ". Read directly from the item's tooltip; not converted into DPS.");
        if !b.utility.is_empty() {
            out.push(format!("Red bee utility effect: {}", b.utility));
        }
    }
    let s = st(&d.scaling_stat);
    if s < 0 {
        out.push("This ability has a damage effect, but its scaling stat is not supported yet. The pup is leaving the number out rather than guessing.".into());
        return out;
    }
    if d.has_poison() {
        out.push(format!(
            "Poison: about {} damage per use to one enemy (impact + DoT that lands before expiry). Poison is armor-piercing.",
            fmt(d.poison_delivered(s) as f64)
        ));
    }
    if d.has_hex() {
        let mut v = format!(
            "Hex blast: {} base damage + {} per consumed hex stack",
            fmt(d.hex_base_at(s) as f64),
            fmt(d.hex_per_stack_at(s) as f64)
        );
        if d.hex_stack_multiplier != 0.0 {
            v += " (with the item stack multiplier)";
        }
        out.push(v + ". Actual damage depends on the hex stacks consumed.");
    }
    for b in &d.bursts {
        let x = st(&b.scaling_stat);
        if x < 0 {
            out.push("This ability also fires a projectile volley, but its scaling stat is not supported yet. The pup is leaving that number out rather than guessing.".into());
            continue;
        }
        let n = b.shots(x);
        if n <= 0 {
            continue;
        }
        let (lo, hi) = (b.min(x), b.max(x));
        let mut v = format!(
            "Projectile volley: {} per projectile ×{n} ({}–{} total if every projectile hits one enemy)",
            r(lo, hi),
            fmt((lo as i64 * n as i64) as f64),
            fmt((hi as i64 * n as i64) as f64)
        );
        if b.armor_piercing {
            v += " · armor piercing";
        }
        if b.hex_gated() {
            v += &format!(" · when consuming {}–{} hex stacks", b.min_hex, b.max_hex);
        }
        out.push(v + ". Damage is shown before enemy DEF.");
    }
    if !d.triggered_bursts.is_empty() {
        out.push("Triggered projectile effects (not included in DPS; proc frequency is not established):".into());
        for (t, b) in &d.triggered_bursts {
            let x = st(&b.scaling_stat);
            if x < 0 {
                out.push(format!("{t}: projectile damage has an unsupported scaling stat, so its value is omitted."));
                continue;
            }
            let n = b.shots(x);
            if n <= 0 {
                continue;
            }
            let (lo, hi) = (b.min(x), b.max(x));
            let mut v = format!(
                "{t}: {} per projectile ×{n} ({}–{} total if every projectile hits one enemy)",
                r(lo, hi),
                fmt((lo as i64 * n as i64) as f64),
                fmt((hi as i64 * n as i64) as f64)
            );
            if b.armor_piercing {
                v += " · armor piercing";
            }
            out.push(v + ". Damage per trigger, before enemy DEF.");
        }
    }
    if !d.triggered_poisons.is_empty() {
        out.push(
            "Triggered poison effects (not included in DPS; proc frequency is not established):"
                .into(),
        );
        for p in &d.triggered_poisons {
            let x = st(&p.scaling_stat);
            if x < 0 {
                out.push(format!(
                    "{}: poison has an unsupported scaling stat, so its value is omitted.",
                    p.trigger
                ));
                continue;
            }
            let (hit, all) = (p.impact(x), p.delivered(x));
            let mut v = format!(
                "{}: {} impact, {} delivered total per enemy",
                p.trigger,
                fmt(hit as f64),
                fmt(all as f64)
            );
            if p.duration > 0.0 && all > hit {
                v += &format!(
                    " ({} DoT over {}s)",
                    fmt((all - hit) as f64),
                    fmt(p.duration as f64)
                );
            }
            out.push(v + " · armor piercing. Damage per trigger, before enemy DEF.");
        }
    }
    if !d.triggered_novas.is_empty() {
        out.push("Triggered Damage Nova effects (not included in DPS; proc frequency is not established):".into());
        for (t, n) in &d.triggered_novas {
            let x = st(&n.scaling_stat);
            if x < 0 {
                out.push(format!(
                    "{t}: Damage Nova has an unsupported scaling stat, so its value is omitted."
                ));
                continue;
            }
            let (waves, per) = (n.waves(x), n.per_hit(x));
            if waves <= 0 || per <= 0 {
                continue;
            }
            let mut v = format!(
                "{t}: {} per wave × {waves} = {} theoretical damage to one enemy",
                fmt(per as f64),
                fmt(n.total(x) as f64)
            );
            if n.range(x) > 0.0 {
                v += &format!(" · {:.2} tile radius", n.range(x));
            }
            out.push(v + ". Damage per trigger if every wave hits; not DPS.");
        }
    }
    for t in &d.traps {
        let x = st(&t.scaling_stat);
        if x < 0 {
            out.push("This trap has a damage effect, but its scaling stat is unsupported; the pup is leaving the number out rather than guessing.".into());
            continue;
        }
        let mut v = format!("Trap: {} damage", fmt(t.trap_damage(x) as f64));
        if t.bomb_damage(x) > 0 {
            v += &format!(
                " + {} bomb damage per trigger",
                fmt(t.bomb_damage(x) as f64)
            );
        }
        out.push(
            v + ". Declared pre-DEF damage; actual hits depend on enemies triggering the trap.",
        );
    }
    let wis = st("WIS");
    let blast = |b: &wbp_app::ability::VampireBlast, lead: &str, tail: &str| {
        let mut v = format!("{lead}{} damage per enemy", fmt(b.damage(wis) as f64));
        if b.ignore_def > 0.0 {
            v += &format!(" · ignores {} DEF", fmt(b.ignore_def as f64));
        }
        if b.heal > 0.0 {
            v += &format!(" · heals {} HP", fmt(b.heal as f64));
        }
        if b.radius > 0.0 {
            v += &format!(" · {:.1} tile radius", b.radius);
        }
        v + tail
    };
    for b in &d.vampire_blasts {
        if wis < 0 {
            out.push("Vampire Blast has damage, but the current WIS value is unavailable.".into());
            continue;
        }
        out.push(blast(
            b,
            "Vampire Blast: ",
            ". Declared per activation; not converted into DPS.",
        ));
    }
    if !d.triggered_blasts.is_empty() {
        out.push("Triggered Vampire Blast effects (not included in DPS; proc frequency is not established):".into());
        for (t, b) in &d.triggered_blasts {
            if wis < 0 {
                out.push(format!("{t}: Vampire Blast uses WIS scaling, but the current WIS value is unavailable."));
                continue;
            }
            out.push(blast(
                b,
                &format!("{t}: "),
                ". Damage per trigger; not DPS.",
            ));
        }
    }
    for n in &d.damage_novas {
        let x = st(&n.scaling_stat);
        if x < 0 {
            out.push("Damage Nova has an unsupported scaling stat; the pup is leaving the number out rather than guessing.".into());
            continue;
        }
        let (waves, per) = (n.waves(x), n.per_hit(x));
        if waves <= 0 || per <= 0 {
            continue;
        }
        let mut v = format!(
            "Damage Nova: {} per wave × {waves} = {} theoretical damage to one enemy",
            fmt(per as f64),
            fmt(n.total(x) as f64)
        );
        if n.range(x) > 0.0 {
            v += &format!(" · {:.2} tile radius", n.range(x));
        }
        out.push(v + " if every wave hits. Declared per activation; not DPS.");
    }
    let summon_line = |sm: &wbp_app::ability::Summon, x: i32, lead: String, tail: &str| {
        let mut v = format!("{lead}{} summon", sm.summon_name);
        if !sm.projectile_name.is_empty() {
            v += &format!(" ({})", sm.projectile_name);
        }
        v += &format!(": {} damage per projectile hit", r(sm.min(x), sm.max(x)));
        if sm.armor_piercing {
            v += " · armor piercing";
        }
        v + tail
    };
    for sm in &d.summons {
        let x = st(&sm.scaling_stat);
        if x < 0 {
            out.push(format!(
                "{} summon has projectile damage, but its scaling stat is unsupported; the pup is leaving the number out rather than guessing.",
                sm.summon_name
            ));
            continue;
        }
        out.push(summon_line(
            sm,
            x,
            String::new(),
            ". This is not a per-use total or DPS: the summon attacks over time, and its hit count/cadence is not declared.",
        ));
    }
    if !d.triggered_summons.is_empty() {
        out.push("Triggered summon projectile effects (not included in DPS; proc frequency and summon attack cadence are not established):".into());
        for (t, sm) in &d.triggered_summons {
            let x = st(&sm.scaling_stat);
            if x < 0 {
                out.push(format!(
                    "{t}: {} summon projectile has an unsupported scaling stat, so its value is omitted.",
                    sm.summon_name
                ));
                continue;
            }
            out.push(summon_line(
                sm,
                x,
                format!("{t}: "),
                ". Damage per summon hit; not a per-trigger total or DPS.",
            ));
        }
    }
    for l in &d.lightning {
        if wis < 0 {
            out.push("This lightning ability uses WIS scaling, but the current WIS value is unavailable.".into());
            continue;
        }
        if l.max_targets > 0 || l.total_damage > 0.0 {
            out.push(format!(
                "Lightning chain: {} on the first enemy; up to {} targets, {} theoretical damage across the full chain (with falloff).",
                fmt(l.chain_damage(wis) as f64),
                fmt(l.chain_targets(wis) as f64),
                fmt(l.chain_total(wis) as f64)
            ));
        }
        if l.has_shockblast() {
            let x = st(&l.scaling_stat);
            if x < 0 {
                out.push("The lightning shockblast has an unsupported scaling stat, so its damage is omitted.".into());
            } else {
                let mut v = format!(
                    "Shockblast: {} per enemy over {} pulses; up to {} targets ({} theoretical total if every pulse hits every target)",
                    fmt(l.shock_per_enemy(x) as f64),
                    fmt(l.aoe_activation_count as f64),
                    fmt(l.shock_targets(wis) as f64),
                    fmt(l.shock_total(x, wis) as f64)
                );
                if l.aoe_range > 0.0 || l.stat_mod_radius > 0.0 {
                    v += &format!("; radius {:.2} tiles", l.shock_radius(wis));
                }
                out.push(v + ".");
            }
        }
    }
    out
}
