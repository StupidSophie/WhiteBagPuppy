//! The widget bar under the header (Java `WidgetBar`): little chips with your character, account fame, gold, rank,
//! enchanting dust, forge fire, forge materials, play time and the dungeon's modifiers, read from what the game sends
//! about you. Right-click it to choose the chips ("widgets.hidden"); Home turns it off ("widgets.on").

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::theme::rgb;

/// id, name in the menu
const WIDGETS: [(&str, &str); 9] = [
    ("char", "Character"),
    ("fame", "Account fame"),
    ("gold", "Gold"),
    ("rank", "Rank"),
    ("dust", "Enchanting dust"),
    ("fire", "Forge fire"),
    ("materials", "Forge materials"),
    ("time", "Play time"),
    ("mods", "Dungeon mods"),
];

mod stat {
    pub const FAME: u8 = 39;
    pub const CREDITS: u8 = 35;
    pub const NUM_STARS: u8 = 30;
    pub const DUST: u8 = 127;
    pub const DUST_AMOUNT: u8 = 147;
    pub const FORGE_FIRE: u8 = 120;
    pub const MATERIAL: u8 = 71;
    pub const MATERIAL_CAP: u8 = 72;
}

/// What a chip shows: a picture (an object type) or a coloured dot (a star for the rank), its text, coloured dot and
/// number pairs after it, and its tooltip.
struct Chip {
    sprite: Option<i32>,
    dot: Option<Color32>,
    star: bool,
    text: String,
    parts: Vec<(Color32, String)>,
    tip: String,
}

impl Chip {
    fn dot(c: u32, text: String, tip: &str) -> Chip {
        Chip {
            sprite: None,
            dot: Some(rgb(c)),
            star: false,
            text,
            parts: vec![],
            tip: tip.into(),
        }
    }
}

/// "1:1935,4:1990,5:1800" -> amounts by slot (0..9), or none when the game hasn't sent it.
pub fn slots(s: &str) -> Option<[i64; 10]> {
    if s.trim().is_empty() {
        return None;
    }
    let mut out = [0i64; 10];
    for part in s.split(',') {
        let kv: Vec<&str> = part.split(':').collect();
        if kv.len() != 2 {
            continue;
        }
        if let (Ok(i), Ok(v)) = (kv[0].trim().parse::<usize>(), kv[1].trim().parse::<i64>()) {
            if i < out.len() {
                out[i] = v;
            }
        }
    }
    Some(out)
}

fn num(v: i64) -> String {
    crate::fights::thousands(v)
}

fn of(cap: Option<[i64; 10]>, i: usize) -> String {
    match cap {
        Some(c) if c[i] > 0 => format!(" / {}", num(c[i])),
        _ => String::new(),
    }
}

/// "12 min", "3 h 5 min" (Java `AboutMe.duration`).
pub fn duration(ms: u64) -> String {
    let m = ms / 60_000;
    if m < 60 {
        format!("{m} min")
    } else {
        format!("{} h {} min", m / 60, m % 60)
    }
}

/// The rank badge colours: light blue, blue, red, orange, yellow, white.
pub fn star_colour(stars: i32) -> Color32 {
    let tiers = [
        (95, 0xE0E0E0),
        (76, 0xE6C800),
        (57, 0xF6921D),
        (38, 0xC0262C),
        (19, 0x304CDA),
        (0, 0x8997DD),
    ];
    rgb(tiers
        .iter()
        .find(|(n, _)| stars >= *n)
        .map_or(0x8997DD, |t| t.1))
}

/// Play time: this session, today and in total (ms), for the account you're on.
fn play_time(app: &mut PupApp) -> (u64, u64, u64) {
    let open = app
        .state
        .play
        .filter(|(_, last)| last.elapsed().as_secs() <= 120)
        .map_or(0, |(start, last)| {
            last.duration_since(start).as_millis() as u64
        });
    let key = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    let dir = crate::live::data_dir(&app.settings);
    let mut c = std::mem::take(&mut app.ui_state.widget_play);
    let (today, total) = *c.get(
        app.state.files_version,
        &key,
        std::time::Duration::from_secs(60),
        || {
            let midnight = chrono::Local::now()
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .and_then(|t| t.and_local_timezone(chrono::Local).earliest())
                .map_or(0, |t| t.timestamp());
            let (mut today, mut total) = (0u64, 0u64);
            for p in wbp_core::history::read_play(&dir.join("play-log.txt"))
                .iter()
                .filter(|p| p.account == key)
            {
                today += p.within(midnight, i64::MAX).max(0) as u64 * 1000;
                total += (p.end - p.start).max(0) as u64 * 1000;
            }
            (today, total)
        },
    );
    app.ui_state.widget_play = c;
    (app.state.play_done_ms + open, today + open, total + open)
}

fn chips(app: &mut PupApp, hidden: &[String]) -> Vec<Chip> {
    let Some((_, c)) = app.state.me.get(&app.state.playing).cloned() else {
        return vec![];
    };
    let files = app.files.clone();
    let mut out = Vec::new();
    for (id, _) in WIDGETS {
        if hidden.iter().any(|h| h == id) {
            continue;
        }
        let chip = match id {
            "char" => {
                let cls = crate::me::object_name(&files, c.object_type, "Character");
                let s = |k: u8| c.int(k).unwrap_or(0);
                use wbp_core::characters::stat as st;
                Some(Chip {
                    sprite: Some(c.object_type),
                    dot: None,
                    star: false,
                    text: format!("Lv {} {cls}", c.int(st::LEVEL).unwrap_or(1)),
                    parts: vec![],
                    tip: format!(
                        "{}\nATT {}  DEF {}  SPD {}\nDEX {}  VIT {}  WIS {}\nHP {}  MP {}",
                        wbp_core::dps::clean_name(&c.name()),
                        s(st::ATTACK),
                        s(st::DEFENSE),
                        s(st::SPEED),
                        s(st::DEXTERITY),
                        s(st::VITALITY),
                        s(st::WISDOM),
                        s(st::MAX_HP),
                        s(st::MAX_MP)
                    ),
                })
            }
            "fame" => c
                .int(stat::FAME)
                .filter(|v| *v >= 0)
                .map(|v| Chip::dot(0xEBB43C, format!("{} fame", num(v as i64)), "Your account fame")),
            "gold" => c
                .int(stat::CREDITS)
                .filter(|v| *v >= 0)
                .map(|v| Chip::dot(0xF2C94C, format!("{} gold", num(v as i64)), "Your gold")),
            "rank" => c.int(stat::NUM_STARS).filter(|v| *v >= 0).map(|v| Chip {
                sprite: None,
                dot: Some(star_colour(v)),
                star: true,
                text: v.to_string(),
                parts: vec![],
                tip: format!("Your rank: {v} stars"),
            }),
            "dust" => slots(c.text(stat::DUST)).map(|have| {
                let cap = slots(c.text(stat::DUST_AMOUNT));
                // the game's slots: 1 green (common), 5 red (rare), 4 purple (legendary)
                Chip {
                    sprite: None,
                    dot: None,
                    star: false,
                    text: "Dust".into(),
                    parts: vec![(rgb(0x4CC46A), num(have[1])), (rgb(0xE0483E), num(have[5])), (rgb(0x9B5CFF), num(have[4]))],
                    tip: format!(
                        "Enchanting dust\nGreen {}{}\nRed {}{}\nPurple {}{}",
                        num(have[1]),
                        of(cap, 1),
                        num(have[5]),
                        of(cap, 5),
                        num(have[4]),
                        of(cap, 4)
                    ),
                }
            }),
            "fire" => c
                .int(stat::FORGE_FIRE)
                .filter(|v| *v >= 0)
                .map(|v| Chip::dot(0xFF7A3C, format!("{} fire", num(v as i64)), "Forge fire")),
            "materials" => slots(c.text(stat::MATERIAL)).map(|m| {
                let cap = slots(c.text(stat::MATERIAL_CAP));
                // slots 1 common, 2 rare, 3 legendary, 4 mythical, in the game's order and colours
                Chip {
                    sprite: None,
                    dot: None,
                    star: false,
                    text: "Materials".into(),
                    parts: vec![
                        (rgb(0x5B6CFF), num(m[4])),
                        (rgb(0xD8342E), num(m[3])),
                        (rgb(0xE8B12A), num(m[2])),
                        (rgb(0xB9BDC6), num(m[1])),
                    ],
                    tip: format!(
                        "Forge materials\nMythical (blue) {}{}\nLegendary (red) {}{}\nRare (gold) {}{}\nCommon (silver) {}{}",
                        num(m[4]),
                        of(cap, 4),
                        num(m[3]),
                        of(cap, 3),
                        num(m[2]),
                        of(cap, 2),
                        num(m[1]),
                        of(cap, 1)
                    ),
                }
            }),
            "time" => {
                let (session, today, total) = play_time(app);
                Some(Chip::dot(
                    0x2FB5A5,
                    format!("{} today", duration(today)),
                    &format!("Play time: {} this session, {} in total", duration(session), duration(total)),
                ))
            }
            "mods" => app.state.here().and_then(|w| w.here.clone()).filter(|h| !h.mods.is_empty()).map(|h| {
                let t = if h.loot != 0 {
                    format!("{:+}% loot", h.loot)
                } else if h.xp != 0 {
                    format!("{:+}% XP", h.xp)
                } else {
                    format!("{} mod{}", h.mods.len(), if h.mods.len() == 1 { "" } else { "s" })
                };
                let mut tip = format!("{}{}", h.map, if h.grade.is_empty() { String::new() } else { format!("  ·  grade {}", h.grade) });
                for m in &h.mods {
                    let b = wbp_app::callout::bonus(m.loot, m.xp, m.dust);
                    tip += &format!(
                        "\n{}{}",
                        m.name,
                        if b.is_empty() { if m.known { String::new() } else { " (bonus unknown)".into() } } else { format!(": {b}") }
                    );
                }
                tip += &format!("\n\nTotal: {}", h.total_text());
                Chip::dot(if h.loot > 0 { 0xE8B12A } else { 0x9B8FB0 }, t, &tip)
            }),
            _ => None,
        };
        out.extend(chip);
    }
    out
}

/// A five-pointed star around `c`.
fn star(c: Pos2, r: f32, colour: Color32) -> Shape {
    let pts: Vec<Pos2> = (0..10)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            let rr = if i % 2 == 0 { r } else { r * 0.45 };
            c + Vec2::new(a.cos() * rr, a.sin() * rr)
        })
        .collect();
    // a convex fan from the middle, so the points fill
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(c, colour);
    for p in &pts {
        mesh.colored_vertex(*p, colour);
    }
    for i in 0..10u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 10);
    }
    Shape::mesh(mesh)
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    if app.settings.get_or("widgets.on", "true") != "true" {
        return;
    }
    let hidden: Vec<String> = app
        .settings
        .get_or("widgets.hidden", "")
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let chips = chips(app, &hidden);
    if chips.is_empty() {
        return;
    }
    let pal = app.pal;
    let files = app.files.clone();
    let mut toggle: Option<&str> = None;
    let bar = ui
        .horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
            for c in &chips {
                let font = draw::bold(12.0);
                let text_w = ui.fonts_mut(|f| {
                    f.layout_no_wrap(c.text.clone(), font.clone(), pal.ink)
                        .size()
                        .x
                });
                let parts_w: f32 = c
                    .parts
                    .iter()
                    .map(|(_, t)| {
                        14.0 + ui.fonts_mut(|f| {
                            f.layout_no_wrap(t.clone(), font.clone(), pal.ink).size().x
                        }) + 4.0
                    })
                    .sum();
                let lead = if c.sprite.is_some() {
                    24.0
                } else if c.dot.is_some() {
                    16.0
                } else {
                    0.0
                };
                let size = Vec2::new(10.0 + lead + text_w + parts_w + 10.0, 26.0);
                let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter();
                p.rect(
                    r,
                    draw::rr(13.0),
                    pal.sheet,
                    Stroke::new(1.0, pal.line),
                    egui::StrokeKind::Inside,
                );
                let mut x = r.left() + 10.0;
                if let Some(t) = c.sprite {
                    crate::fights::sprite(
                        ui,
                        &mut app.pics,
                        &files,
                        t,
                        Rect::from_center_size(Pos2::new(x + 9.0, r.center().y), Vec2::splat(20.0)),
                        255,
                    );
                    x += 24.0;
                } else if let Some(d) = c.dot {
                    let at = Pos2::new(x + 5.0, r.center().y);
                    if c.star {
                        p.add(star(at, 6.5, d));
                    } else {
                        p.circle_filled(at, 4.5, d);
                    }
                    x += 16.0;
                }
                p.text(
                    Pos2::new(x, r.center().y),
                    Align2::LEFT_CENTER,
                    &c.text,
                    font.clone(),
                    pal.ink,
                );
                x += text_w;
                for (colour, t) in &c.parts {
                    x += 8.0;
                    p.circle_filled(Pos2::new(x + 3.0, r.center().y), 4.0, *colour);
                    x += 10.0;
                    p.text(
                        Pos2::new(x, r.center().y),
                        Align2::LEFT_CENTER,
                        t,
                        font.clone(),
                        pal.muted,
                    );
                    x += ui
                        .fonts_mut(|f| f.layout_no_wrap(t.clone(), font.clone(), pal.ink).size().x);
                }
                resp.on_hover_text(&c.tip);
            }
        })
        .response;
    // right-click: which chips show
    bar.interact(Sense::click()).context_menu(|ui| {
        ui.label(
            egui::RichText::new("Show")
                .font(draw::bold(12.0))
                .color(pal.muted),
        );
        for (id, name) in WIDGETS {
            let mut on = !hidden.iter().any(|h| h == id);
            if ui.checkbox(&mut on, name).changed() {
                toggle = Some(id);
            }
        }
    });
    if let Some(id) = toggle {
        let mut h = hidden;
        if let Some(i) = h.iter().position(|x| x == id) {
            h.remove(i);
        } else {
            h.push(id.to_string());
        }
        app.settings.set("widgets.hidden", h.join(","));
        app.save_settings();
    }
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_java_reads_them() {
        let s = slots("1:1935,4:1990,5:1800,x,12:3").unwrap();
        assert_eq!((s[1], s[4], s[5]), (1935, 1990, 1800));
        assert!(slots(" ").is_none());
        assert_eq!(duration(59 * 60_000), "59 min");
        assert_eq!(duration(185 * 60_000), "3 h 5 min");
        assert_eq!(star_colour(20), rgb(0x304CDA));
        assert_eq!(star_colour(95), rgb(0xE0E0E0));
    }
}
