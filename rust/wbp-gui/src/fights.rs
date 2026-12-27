//! Fights: the DPS boards of each run (`LogTabs.BoardView`: a banner with the boss and the team's numbers, a podium
//! for the top three on gold, silver and bronze steps with their gear, who used the incantation and runes, then every
//! player as a row with their damage against 1st shaded behind it), the History of old fights (`fights-log.txt`) and
//! Boss Kills (`dps-log.txt`), shared with the Java pup.

use std::sync::{Arc, OnceLock};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use wbp_core::dps::{Board, Kind, UNKNOWN};
use wbp_core::fightlog::{Dps, Fight};

use crate::app::PupApp;
use crate::draw::{self, Pictures};
use crate::theme::{rgb, Palette};
use crate::widgets::{self, Tone};

type Files = Arc<OnceLock<wbp_items::GameFiles>>;

/// "1.25m", "34.5k", "9,876" (`LogTabs.shortNum`).
pub fn short_num(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}m", n as f64 / 1_000_000.0)
    } else if n >= 10_000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        thousands(n)
    }
}

/// 41%, 4.2%, 0.19%: enough digits to not round small shares to 0 (the Java's `pct`).
fn pct(v: f64) -> String {
    if v >= 10.0 {
        format!("{v:.0}%")
    } else if v >= 1.0 {
        format!("{v:.1}%")
    } else {
        format!("{v:.2}%")
    }
}

/// The hover on a player's guarded damage (Java 2.34.74, `guardShare`): their guarded hits (and what share of all
/// their hits that was), their guarded damage, and how much of the boss's HP that is.
pub fn guard_share(max_hp: i32, r: &wbp_core::dps::Row) -> String {
    let mut t = format!("{}\n", r.name);
    if r.guard_hits <= 0 {
        return t + "No guarded hits";
    }
    t += &format!(
        "{} guarded {}",
        thousands(r.guard_hits),
        if r.guard_hits == 1 { "hit" } else { "hits" }
    );
    if r.hits > 0 {
        t += &format!(
            " out of {} hits ({})",
            thousands(r.hits),
            pct(100.0 * r.guard_hits as f64 / r.hits as f64)
        );
    }
    t += &format!("\n{} guarded damage", thousands(r.guard_dmg));
    if max_hp > 0 {
        t += &format!(
            " ({} of the boss's {} HP)",
            pct(100.0 * r.guard_dmg as f64 / max_hp as f64),
            short_num(max_hp as i64)
        );
    }
    t
}

/// "12,345"
pub fn thousands(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// "1:35" or "42s"
pub fn duration(s: f64) -> String {
    let secs = s.round() as i64;
    if secs >= 60 {
        format!("{}:{:02}", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

fn ordinal(n: usize) -> String {
    let s = if (10..=20).contains(&(n % 100)) {
        "th"
    } else {
        match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{n}{s}")
}

fn gold(p: &Palette) -> Color32 {
    rgb(if p.dark { 0xF2C14E } else { 0xE8B931 })
}
fn silver(p: &Palette) -> Color32 {
    rgb(if p.dark { 0xC9CEDB } else { 0xAEB4C2 })
}
fn bronze(p: &Palette) -> Color32 {
    rgb(if p.dark { 0xD9935A } else { 0xC98A4B })
}

/// An item's (or class's) picture from the game files, fitted into `rect`; nothing if they aren't read.
pub fn sprite(
    ui: &egui::Ui,
    pics: &mut Pictures,
    files: &Files,
    id: i32,
    rect: Rect,
    alpha: u8,
) -> bool {
    match files.get().and_then(|g| g.sprite(id)) {
        Some(sp) if id > 0 => {
            pics.sprite(ui, id, &sp, rect, alpha);
            true
        }
        _ => false,
    }
}

/// An enchantment's colour for an item frame (from its slot data), if it has one.
pub fn enchant_colour(data: Option<&str>) -> Option<Color32> {
    let n = wbp_core::enchant::slots(data)?.len();
    (1..=4)
        .contains(&n)
        .then(|| crate::pages::rarity_colour(wbp_core::enchant::Rarity::ALL[n]))
}

/// A row of item pictures in little frames (coloured by enchantment), `box_` across.
#[allow(clippy::too_many_arguments)]
pub fn gear_row(
    ui: &egui::Ui,
    pics: &mut Pictures,
    files: &Files,
    pal: &Palette,
    gear: &[i32],
    data: Option<&[String]>,
    left: Pos2,
    box_: f32,
    on_colour: bool,
) {
    let p = ui.painter();
    for (k, &id) in gear.iter().enumerate() {
        let r = Rect::from_min_size(
            left + Vec2::new(k as f32 * (box_ + 4.0), 0.0),
            Vec2::splat(box_),
        );
        let frame = data
            .and_then(|d| d.get(k))
            .and_then(|d| enchant_colour(Some(d)));
        p.rect_filled(
            r,
            draw::rr(8.0),
            if on_colour {
                Color32::from_white_alpha(70)
            } else {
                pal.lav_soft
            },
        );
        if let Some(c) = frame {
            p.rect_stroke(
                r.shrink(1.0),
                draw::rr(7.0),
                Stroke::new(2.0, c),
                StrokeKind::Middle,
            );
        }
        if id > 0 && !sprite(ui, pics, files, id, r.shrink(4.0), 255) {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "?",
                draw::bold(11.0),
                pal.muted,
            );
        }
    }
}

const BANNER: f32 = 96.0;
const PODIUM: f32 = 244.0;
const HEADS: f32 = 28.0;
const ROWH: f32 = 52.0;

/// One board, drawn as a results card. `with_banner`: the banner too (History's rows show their own).
pub fn board(ui: &mut egui::Ui, pal: &Palette, pics: &mut Pictures, files: &Files, b: &Board) {
    let w = ui.available_width();
    let podium: Vec<usize> = b
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.damage > 0 && r.name != UNKNOWN)
        .map(|(i, _)| i)
        .take(3)
        .collect();
    let podium = if podium.len() < 2 { vec![] } else { podium };
    let keys = !b.keys.is_empty();
    let h = BANNER
        + 12.0
        + if podium.is_empty() {
            0.0
        } else {
            PODIUM + 10.0
        }
        + if keys { 34.0 } else { 0.0 }
        + HEADS
        + b.rows.len() as f32 * ROWH;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    // scrolled out of view: nothing to draw
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut y = rect.top();
    banner(
        ui,
        pal,
        pics,
        files,
        b,
        Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(w, BANNER)),
    );
    y += BANNER + 12.0;
    if !podium.is_empty() {
        draw_podium(
            ui,
            pal,
            pics,
            files,
            b,
            &podium,
            Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(w, PODIUM)),
        );
        y += PODIUM + 10.0;
    }
    if keys {
        let p = ui.painter();
        let r = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(w, 26.0));
        p.rect_filled(r, draw::rr(13.0), pal.peach_soft);
        p.text(
            Pos2::new(r.left() + 14.0, r.center().y),
            Align2::LEFT_CENTER,
            format!("Who opened the way  ·  {}", b.keys),
            draw::bold(12.0),
            pal.peach_ink,
        );
        y += 34.0;
    }
    table(
        ui,
        pal,
        pics,
        files,
        b,
        Rect::from_min_max(Pos2::new(rect.left(), y), rect.max),
    );
}

fn banner(ui: &egui::Ui, pal: &Palette, pics: &mut Pictures, files: &Files, b: &Board, r: Rect) {
    let p = ui.painter();
    let (a, c, ledge) = if pal.dark {
        (rgb(0xA8467A), rgb(0x6B4BB0), rgb(0x5A2A4A))
    } else {
        (rgb(0xFF8FBE), rgb(0xC59BFF), rgb(0xE874A8))
    };
    p.rect_filled(r.translate(Vec2::new(0.0, 4.0)), draw::rr(24.0), ledge);
    draw::gradient_h(p, r, 24.0, a, c);
    // soft bubbles
    let clip = p.with_clip_rect(r);
    clip.circle_filled(
        Pos2::new(r.right() - 80.0, r.top() + 60.0),
        110.0,
        Color32::from_white_alpha(18),
    );
    clip.circle_filled(
        Pos2::new(r.right() - 260.0, r.bottom() + 20.0),
        70.0,
        Color32::from_white_alpha(18),
    );
    let mut x = r.left() + 20.0;
    if b.enemy_type > 0
        && sprite(
            ui,
            pics,
            files,
            b.enemy_type,
            Rect::from_min_size(Pos2::new(x, r.top() + 16.0), Vec2::splat(64.0)),
            255,
        )
    {
        x += 80.0;
    }
    let whole = b.kind == Kind::WholeRun;
    let kind = if whole {
        "WHOLE RUN"
    } else {
        match (b.kind, b.killed) {
            (Kind::Boss, true) => "BOSS DOWN",
            (Kind::Boss, false) => "BOSS",
            (Kind::Miniboss, _) => "MINIBOSS",
            _ => "FIGHT",
        }
    };
    let players = b.rows.iter().filter(|r| r.name != UNKNOWN).count();
    let ps = if players == 1 { "player" } else { "players" };
    let line = if whole {
        format!(
            "{} damage over {} · {players} {ps}",
            short_num(b.total),
            duration(b.seconds)
        )
    } else {
        format!(
            "{} {} by {players} {ps} · {} HP",
            if b.killed {
                "Defeated in"
            } else {
                "Fought for"
            },
            duration(b.seconds),
            short_num(b.max_hp as i64)
        )
    };
    // the numbers on the right, as many as fit
    let you = b.rows.iter().position(|r| r.you);
    let mut chips: Vec<(String, String, bool)> =
        vec![("TEAM DAMAGE".into(), short_num(b.total), false)];
    if b.seconds > 0.0 {
        chips.push((
            "TEAM DPS".into(),
            short_num((b.total as f64 / b.seconds) as i64),
            false,
        ));
    }
    if let Some(i) = you {
        chips.push((
            "YOU".into(),
            format!("{} · {:.1}%", ordinal(i + 1), b.rows[i].percent),
            true,
        ));
    }
    let mut cx = r.right() - 16.0;
    let mut text_right = r.right();
    for (label, value, mine) in chips.iter().rev() {
        let vw = p
            .layout_no_wrap(value.clone(), draw::heavy(19.0), Color32::WHITE)
            .size()
            .x;
        let lw = p
            .layout_no_wrap(label.clone(), draw::bold(10.0), Color32::WHITE)
            .size()
            .x;
        let cw = vw.max(lw) + 26.0;
        if cx - cw < x + 300.0 {
            break;
        }
        let chip = Rect::from_min_size(Pos2::new(cx - cw, r.top() + 22.0), Vec2::new(cw, 52.0));
        p.rect_filled(
            chip,
            draw::rr(16.0),
            if *mine {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(52)
            },
        );
        let ink = if *mine { rgb(0xC2487E) } else { Color32::WHITE };
        p.text(
            Pos2::new(chip.center().x, chip.top() + 13.0),
            Align2::CENTER_CENTER,
            label,
            draw::bold(10.0),
            ink,
        );
        p.text(
            Pos2::new(chip.center().x, chip.top() + 35.0),
            Align2::CENTER_CENTER,
            value,
            draw::heavy(19.0),
            ink,
        );
        cx -= cw + 8.0;
        text_right = cx;
    }
    let room = text_right - x - 12.0;
    p.text(
        Pos2::new(x, r.top() + 20.0),
        Align2::LEFT_CENTER,
        kind,
        draw::bold(10.0),
        Color32::from_white_alpha(225),
    );
    let t = draw::fit(p, &b.title, &draw::heavy(24.0), room);
    p.text(
        Pos2::new(x, r.top() + 45.0),
        Align2::LEFT_CENTER,
        t,
        draw::heavy(24.0),
        Color32::WHITE,
    );
    let l = draw::fit(p, &line, &draw::text(13.0), room);
    p.text(
        Pos2::new(x, r.top() + 72.0),
        Align2::LEFT_CENTER,
        l,
        draw::text(13.0),
        Color32::WHITE,
    );
}

fn class_name(files: &Files, t: i32) -> String {
    files
        .get()
        .and_then(|g| g.items.object(t))
        .map(|o| {
            if o.display.is_empty() || o.display.starts_with('{') {
                o.id_name.clone()
            } else {
                o.display.clone()
            }
        })
        .unwrap_or_default()
}

fn draw_podium(
    ui: &egui::Ui,
    pal: &Palette,
    pics: &mut Pictures,
    files: &Files,
    b: &Board,
    podium: &[usize],
    r: Rect,
) {
    let p = ui.painter().with_clip_rect(r.expand2(Vec2::new(0.0, 4.0)));
    p.rect_filled(
        r.translate(Vec2::new(0.0, 3.0)),
        draw::rr(22.0),
        pal.card_edge,
    );
    p.rect_filled(r, draw::rr(22.0), pal.sheet);
    let p = ui.painter().with_clip_rect(r);
    let sw = ((r.width() - 48.0) / 3.0).min(260.0);
    let x0 = r.left() + (r.width() - 3.0 * sw - 16.0) / 2.0;
    let order = [1usize, 0, 2];
    let step = [124.0f32, 100.0, 88.0];
    let col = [gold(pal), silver(pal), bronze(pal)];
    let floor = r.bottom();
    for (c, &place) in order.iter().enumerate() {
        if place >= podium.len() {
            continue;
        }
        let row = &b.rows[podium[place]];
        let sx = x0 + c as f32 * (sw + 8.0);
        let mid = sx + sw / 2.0;
        let st = floor - step[place];
        p.rect_filled(
            Rect::from_min_size(Pos2::new(sx, st), Vec2::new(sw, step[place] + 20.0)),
            draw::rr(18.0),
            col[place],
        );
        p.rect_filled(
            Rect::from_min_max(Pos2::new(sx, floor - 6.0), Pos2::new(sx + sw, floor)),
            0.0,
            Color32::from_black_alpha(28),
        );
        p.text(
            Pos2::new(mid, st + if place == 0 { 24.0 } else { 20.0 }),
            Align2::CENTER_CENTER,
            (place + 1).to_string(),
            draw::heavy(if place == 0 { 32.0 } else { 26.0 }),
            Color32::WHITE,
        );
        if let Some(g) = &row.gear {
            let bx = 30.0;
            let left = Pos2::new(
                mid - (g.len() as f32 * (bx + 4.0) - 4.0) / 2.0,
                st + if place == 0 { 52.0 } else { 44.0 },
            );
            gear_row(
                ui,
                pics,
                files,
                pal,
                g,
                row.gear_data.as_deref(),
                left,
                bx,
                true,
            );
        }
        let cls = if row.class_type > 0 {
            class_name(files, row.class_type)
        } else {
            String::new()
        };
        let meta = format!(
            "{}{} · {:.1}%",
            if cls.is_empty() {
                String::new()
            } else {
                format!("{cls} · ")
            },
            thousands(row.damage),
            row.percent
        );
        let meta = draw::fit(&p, &meta, &draw::text(12.0), sw);
        p.text(
            Pos2::new(mid, st - 10.0),
            Align2::CENTER_BOTTOM,
            meta,
            draw::text(12.0),
            pal.muted,
        );
        let nf = draw::heavy(if place == 0 { 18.0 } else { 16.0 });
        let name = draw::fit(&p, &row.name, &nf, sw);
        let name_rect = p.text(
            Pos2::new(mid, st - 28.0),
            Align2::CENTER_BOTTOM,
            name,
            nf,
            if row.you { pal.pink_ink } else { pal.ink },
        );
        let look = if row.skin > 0 {
            row.skin
        } else {
            row.class_type
        };
        if look > 0 {
            let cs = if place == 0 { 64.0 } else { 52.0 };
            let ir = Rect::from_min_size(
                Pos2::new(mid - cs / 2.0, name_rect.top() - cs - 4.0),
                Vec2::splat(cs),
            );
            if !sprite(ui, pics, files, look, ir, 255) && row.class_type != look {
                sprite(ui, pics, files, row.class_type, ir, 255);
            }
        }
    }
}

fn table(ui: &egui::Ui, pal: &Palette, pics: &mut Pictures, files: &Files, b: &Board, r: Rect) {
    let p = ui.painter();
    let w = r.width();
    let narrow = w < 900.0;
    let guard = b.has_guard;
    let x_guard = r.left() + w - 12.0;
    let x_taken = if guard { x_guard - 90.0 } else { x_guard };
    let x_dps = if narrow { x_taken } else { x_taken - 120.0 };
    let x_share = if narrow { x_taken } else { x_dps - 76.0 };
    let x_dmg = x_share - 70.0;
    let hy = r.top() + 12.0;
    let head = |x: f32, t: &str, right: bool| {
        p.text(
            Pos2::new(x, hy),
            if right {
                Align2::RIGHT_CENTER
            } else {
                Align2::LEFT_CENTER
            },
            t,
            draw::bold(10.0),
            pal.muted,
        );
    };
    head(r.left() + 18.0, "#", false);
    head(r.left() + 50.0, "PLAYER", false);
    if w > 620.0 {
        head(r.left() + 250.0, "GEAR", false);
    }
    head(x_dmg, "DAMAGE", true);
    head(x_share, "SHARE", true);
    if !narrow {
        head(x_dps, "DPS", true);
        head(x_taken, "TAKEN", true);
    }
    if guard {
        head(x_guard, "GUARDED", true);
    }
    let top = b.rows.first().map_or(0, |r| r.damage);
    let medal = [gold(pal), silver(pal), bronze(pal)];
    for (i, row) in b.rows.iter().enumerate() {
        let ry = r.top() + HEADS + i as f32 * ROWH;
        let rr = Rect::from_min_size(Pos2::new(r.left(), ry), Vec2::new(w, ROWH - 6.0));
        if !ui.is_rect_visible(rr) {
            continue;
        }
        p.rect_filled(
            rr,
            draw::rr(16.0),
            if row.you { pal.pink_soft } else { pal.sheet },
        );
        let frac = if top == 0 {
            0.0
        } else {
            row.damage as f32 / top as f32
        };
        let bar = Rect::from_min_size(rr.min, Vec2::new(w * frac, rr.height()));
        let shade = if row.you {
            Color32::from_rgba_unmultiplied(255, 127, 178, 70)
        } else {
            Color32::from_rgba_unmultiplied(198, 120, 220, if pal.dark { 48 } else { 46 })
        };
        p.with_clip_rect(rr).rect_filled(bar, draw::rr(16.0), shade);
        p.rect_stroke(
            rr.shrink(0.5),
            draw::rr(16.0),
            Stroke::new(
                1.0,
                if row.you {
                    rgb(0xFF8CBF)
                } else {
                    pal.card_edge
                },
            ),
            StrokeKind::Middle,
        );
        let cy = rr.center().y;
        let faded = row.gone_ms > 0 && !row.died;
        let ink = |c: Color32| if faded { c.gamma_multiply(0.7) } else { c };
        if i < 3 {
            p.circle_filled(Pos2::new(r.left() + 23.0, cy), 13.0, medal[i]);
        }
        p.text(
            Pos2::new(r.left() + 23.0, cy),
            Align2::CENTER_CENTER,
            (i + 1).to_string(),
            draw::heavy(13.0),
            if i < 3 { Color32::WHITE } else { pal.muted },
        );
        let mut nx = r.left() + 48.0;
        let look = if row.skin > 0 {
            row.skin
        } else {
            row.class_type
        };
        if look > 0
            && sprite(
                ui,
                pics,
                files,
                look,
                Rect::from_min_size(Pos2::new(r.left() + 46.0, cy - 15.0), Vec2::new(30.0, 30.0)),
                if faded { 180 } else { 255 },
            )
        {
            nx = r.left() + 84.0;
        }
        let name = draw::fit(p, &row.name, &draw::bold(13.0), r.left() + 240.0 - nx - 4.0);
        let nr = p.text(
            Pos2::new(nx, cy),
            Align2::LEFT_CENTER,
            name,
            draw::bold(13.0),
            ink(if row.you { pal.pink_ink } else { pal.ink }),
        );
        if row.gone_ms > 0 && nr.right() < r.left() + 236.0 {
            p.text(
                Pos2::new(nr.right() + 6.0, cy),
                Align2::LEFT_CENTER,
                if row.died { "DIED" } else { "LEFT" },
                draw::bold(9.0),
                if row.died { pal.pink_ink } else { pal.muted },
            );
        }
        if w > 620.0 {
            if let Some(g) = &row.gear {
                gear_row(
                    ui,
                    pics,
                    files,
                    pal,
                    g,
                    row.gear_data.as_deref(),
                    Pos2::new(r.left() + 250.0, cy - 13.0),
                    26.0,
                    false,
                );
            }
        }
        let num = |x: f32, t: String, f: egui::FontId, c: Color32| {
            p.text(Pos2::new(x, cy), Align2::RIGHT_CENTER, t, f, c);
        };
        num(x_dmg, thousands(row.damage), draw::bold(13.0), ink(pal.ink));
        num(
            x_share,
            format!("{:.1}%", row.percent),
            draw::bold(13.0),
            ink(pal.ink),
        );
        if !narrow {
            num(
                x_dps,
                thousands(row.dps.round() as i64),
                draw::text(13.0),
                ink(pal.muted),
            );
            num(
                x_taken,
                if row.taken_dmg < 0 {
                    "-".into()
                } else {
                    short_num(row.taken_dmg)
                },
                draw::text(13.0),
                ink(pal.muted),
            );
        }
        if guard {
            num(
                x_guard,
                if row.guard_hits > 0 {
                    format!("{} ({})", short_num(row.guard_dmg), row.guard_hits)
                } else {
                    "-".into()
                },
                draw::text(13.0),
                ink(pal.muted),
            );
            // their guarded hits out of all their hits, and how much of the boss that was (Java 2.34.74)
            let cell = Rect::from_min_max(
                Pos2::new(x_guard - 84.0, cy - 12.0),
                Pos2::new(x_guard, cy + 12.0),
            );
            ui.interact(
                cell,
                ui.scope_id().with(("guarded", i, &row.name)),
                egui::Sense::hover(),
            )
            .on_hover_text(guard_share(b.max_hp, row));
        }
    }
}

// ------------------------------------------------------------------------------------------------ the page

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    match app.ui_state.fights_tab {
        0 => dps(app, ui),
        1 => history(app, ui),
        3 => crate::dps_calc::show(app, ui),
        4 => crate::puzzle_page::show(app, ui),
        _ => kills(app, ui),
    }
}

fn dps(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let runs = app
        .state
        .fights
        .get(&app.state.playing)
        .cloned()
        .unwrap_or_default();
    let w = ui.available_width();
    if runs.is_empty() {
        widgets::card(ui, &pal, w, true, |ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "fights", "Damage leaderboards");
            widgets::hint(
                ui,
                &pal,
                "Hit a boss (or anything with 10,000 HP or more) while the pup is watching, and each fight gets its \
                 own board here: who did the most damage, with their gear, and the whole run's total.",
            );
        });
        return;
    }
    // which run: the newest unless you picked one
    let names: Vec<String> = runs
        .iter()
        .take(8)
        .map(|r| {
            let when = chrono::DateTime::from_timestamp_millis(r.start_ms)
                .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
                .unwrap_or_default();
            if when.is_empty() {
                r.map.clone()
            } else {
                format!("{} · {when}", r.map)
            }
        })
        .collect();
    let chosen = app
        .ui_state
        .run_pick
        .and_then(|s| runs.iter().position(|r| r.start_ms == s))
        .unwrap_or(0)
        .min(names.len() - 1);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    if let Some(i) = widgets::chips(ui, &pal, &refs, chosen) {
        app.ui_state.run_pick = if i == 0 { None } else { Some(runs[i].start_ms) };
    }
    ui.add_space(12.0);
    let run = &runs[chosen];
    let files = app.files.clone();
    for b in &run.boards {
        widgets::card(ui, &pal, w, false, |ui| {
            board(ui, &pal, &mut app.pics, &files, b);
            let at = if b.end_ms > 0 { b.end_ms } else { run.start_ms };
            share_row(app, ui, b, &run.map, at, None);
        });
        ui.add_space(14.0);
    }
}

const SORT: [&str; 4] = ["Newest", "Top DPS", "Longest", "Biggest group"];

/// "Oryx's Sanctuary · 24 Dec 2026, 1:54 PM · Rust Puppy V1"
fn footer(place: &str, at: i64) -> String {
    let mut s = String::new();
    if !place.trim().is_empty() {
        s += &format!("{} · ", place.trim());
    }
    if at > 0 {
        if let Some(t) = chrono::DateTime::from_timestamp_millis(at) {
            s += &format!(
                "{} · ",
                t.with_timezone(&chrono::Local)
                    .format("%-d %b %Y, %-I:%M %p")
            );
        }
    }
    s + &wbp_core::app_name::get() + " " + &wbp_core::version::shown()
}

/// The board as a picture (Java 2.34.76/77, `ShareImage`): the whole board or its top 10.
fn picture(app: &PupApp, b: &Board, place: &str, at: i64, top10: bool) -> Option<Vec<u8>> {
    let pb = wbp_post::card::picture_board(b, top10);
    let icons: Vec<Option<wbp_items::Sprite>> = pb
        .board
        .rows
        .iter()
        .map(|r| {
            let g = app.files.get()?;
            let skin = if r.skin > 0 && r.skin != r.class_type {
                r.skin
            } else {
                0
            };
            g.look_sprite(r.class_type, skin, r.tex1, r.tex2)
                .map(|s| (*s).clone())
        })
        .collect();
    wbp_post::card::fight_png(&pb, &icons, &footer(place, at))
}

/// Under a board: Copy picture and Save picture (Whole board or Top 10 for a big fight), and in the history Star
/// and Remove (or Put back), with `mark` the fight's key.
fn share_row(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    b: &Board,
    place: &str,
    at: i64,
    mark: Option<&str>,
) {
    let pal = app.pal;
    let key = (at, b.title.clone());
    ui.add_space(8.0);
    let small = |ui: &mut egui::Ui, t: &str| ui.button(RichText::new(t).font(draw::bold(12.5)));
    ui.horizontal(|ui| {
        if let Some(mk) = mark {
            let marks = app.ui_state.marks.get_or_insert_with(Default::default);
            let (star, gone) = (marks.is_starred(mk), marks.is_removed(mk));
            let r = small(ui, if star { "Unstar" } else { "Star" }).on_hover_text(if star {
                "Unstar this fight"
            } else {
                "Star it to find it again with the Starred box"
            });
            if r.clicked() {
                marks.star(mk, !star);
                let _ = marks.save(&crate::live::data_dir(&app.settings).join("fight-marks.txt"));
            }
            let r = small(ui, if gone { "Put back" } else { "Remove" }).on_hover_text(if gone {
                "Show this fight in the history again"
            } else {
                "Hide this fight from the history (Removed brings it back)"
            });
            if r.clicked() {
                if gone {
                    let marks = app.ui_state.marks.get_or_insert_with(Default::default);
                    marks.remove(mk, false);
                    let _ =
                        marks.save(&crate::live::data_dir(&app.settings).join("fight-marks.txt"));
                } else {
                    app.ui_state.confirm_remove = Some(mk.to_string());
                }
            }
            ui.add_space(12.0);
        }
        let named = b.rows.iter().filter(|r| r.name != UNKNOWN).count();
        let mut top10 = app.ui_state.top10.contains(&key);
        if named > 10 {
            if let Some(i) = widgets::chips(ui, &pal, &["Whole board", "Top 10"], top10 as usize) {
                top10 = i == 1;
                if top10 {
                    app.ui_state.top10.insert(key.clone());
                } else {
                    app.ui_state.top10.remove(&key);
                }
            }
        }
        if small(ui, "Copy picture")
            .on_hover_text("The whole board as a picture, ready to paste into Discord")
            .clicked()
        {
            let said = match picture(app, b, place, at, top10)
                .and_then(|p| image::load_from_memory(&p).ok())
            {
                Some(img) => {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    ui.ctx()
                        .copy_image(egui::ColorImage::from_rgba_unmultiplied(
                            size,
                            rgba.as_raw(),
                        ));
                    "*wags* copied! Paste it into Discord with Ctrl+V.".to_string()
                }
                None => "*whimper* couldn't make the picture.".to_string(),
            };
            app.ui_state.picture_said = Some((said, std::time::Instant::now()));
        }
        if small(ui, "Save picture")
            .on_hover_text("Saves it in the pictures folder beside the settings")
            .clicked()
        {
            let dir = crate::live::data_dir(&app.settings).join("pictures");
            let mut name: String = b
                .title
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-'))
                .collect::<String>()
                .trim()
                .replace(' ', "-");
            if name.is_empty() {
                name = "fight".into();
            }
            let when = if at > 0 {
                at
            } else {
                chrono::Utc::now().timestamp_millis()
            };
            let stamp = chrono::DateTime::from_timestamp_millis(when)
                .map(|t| {
                    t.with_timezone(&chrono::Local)
                        .format("%Y-%m-%d_%H-%M-%S")
                        .to_string()
                })
                .unwrap_or_default();
            let file = dir.join(format!("{name}_{stamp}.png"));
            let said = match picture(app, b, place, at, top10) {
                Some(p)
                    if std::fs::create_dir_all(&dir).is_ok()
                        && std::fs::write(&file, &p).is_ok() =>
                {
                    format!(
                        "*wags* saved as pictures/{}",
                        file.file_name().unwrap_or_default().to_string_lossy()
                    )
                }
                _ => "*whimper* couldn't save the picture.".to_string(),
            };
            app.ui_state.picture_said = Some((said, std::time::Instant::now()));
        }
    });
    if let Some((line, t)) = &app.ui_state.picture_said {
        if t.elapsed().as_secs() < 8 {
            ui.label(
                RichText::new(line)
                    .font(draw::text(12.0))
                    .color(pal.mint_ink),
            );
        }
    }
}

/// The files, read again when they change (or every 10 s, as the Java pup may be writing them too).
fn reload<T>(
    cache: &mut Option<(u64, std::time::Instant, Vec<T>)>,
    version: u64,
    read: impl FnOnce() -> Vec<T>,
) {
    let stale = match cache {
        None => true,
        Some((v, at, _)) => *v != version || at.elapsed().as_secs() >= 10,
    };
    if stale {
        *cache = Some((version, std::time::Instant::now(), read()));
    }
}

const KINDS: [&str; 4] = ["All fights", "Bosses", "Minibosses", "Others"];
const WHEN: [&str; 4] = ["All time", "Today", "This week", "This month"];

fn history(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let dir = crate::live::data_dir(&app.settings);
    reload(&mut app.ui_state.history, app.state.files_version, || {
        let mut f = wbp_core::fightlog::read_fights(&dir.join("fights-log.txt"));
        f.reverse();
        f
    });
    let st = &mut app.ui_state;
    let all: &Vec<Fight> = &st.history.as_ref().unwrap().2;
    let w = ui.available_width();
    let mut picked_kind = None;
    let mut picked_when = None;
    widgets::card(ui, &pal, w, true, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "fights", "Fight history");
        widgets::hint(
            ui,
            &pal,
            "Every board the pups have saved (fights-log.txt), newest first. Click one to open it.",
        );
        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::singleline(&mut st.history_search)
                .hint_text("Search: boss, dungeon or player")
                .desired_width(320.0)
                .margin(egui::Margin::symmetric(10, 7)),
        );
        ui.add_space(6.0);
        picked_kind = widgets::chips(ui, &pal, &KINDS, st.history_kind);
        picked_when = widgets::chips(ui, &pal, &WHEN, st.history_when);
        if let Some(i) = widgets::chips(ui, &pal, &SORT, st.history_sort) {
            st.history_sort = i;
        }
        ui.horizontal_wrapped(|ui| {
            widgets::switch(ui, &pal, &mut st.history_with_me, "I was in it");
            ui.add_space(10.0);
            widgets::switch(ui, &pal, &mut st.history_died, "Someone died");
            ui.add_space(10.0);
            widgets::switch(ui, &pal, &mut st.history_kills, "Only kills");
            ui.add_space(10.0);
            widgets::switch(ui, &pal, &mut st.history_starred, "Starred");
            ui.add_space(10.0);
            widgets::switch(ui, &pal, &mut st.history_removed, "Removed");
        });
    });
    if let Some(k) = picked_kind {
        st.history_kind = k;
    }
    if let Some(k) = picked_when {
        st.history_when = k;
    }
    let q = st.history_search.trim().to_lowercase();
    let now = chrono::Local::now();
    let since = match st.history_when {
        1 => now
            .date_naive()
            .and_hms_opt(0, 0, 0)
            .and_then(|d| d.and_local_timezone(chrono::Local).single()),
        2 => Some(now - chrono::Duration::days(7)),
        3 => Some(now - chrono::Duration::days(30)),
        _ => None,
    }
    .map(|t| t.timestamp_millis())
    .unwrap_or(i64::MIN);
    let marks = st
        .marks
        .get_or_insert_with(|| wbp_core::fightlog::Marks::load(&dir.join("fight-marks.txt")))
        .clone();
    let mut shown: Vec<&Fight> = all
        .iter()
        .filter(|f| {
            let mk = wbp_core::fightlog::Marks::key(f);
            // removed fights only show under Removed
            if marks.is_removed(&mk) != st.history_removed
                || (st.history_starred && !marks.is_starred(&mk))
            {
                return false;
            }
            let b = &f.board;
            let kind_ok = match st.history_kind {
                1 => b.kind == Kind::Boss,
                2 => b.kind == Kind::Miniboss,
                3 => b.kind == Kind::Other,
                _ => true,
            };
            kind_ok
                && f.at >= since
                && (!st.history_with_me || b.rows.iter().any(|r| r.you))
                && (!st.history_died || b.rows.iter().any(|r| r.died))
                && (!st.history_kills || b.killed)
                && (q.is_empty()
                    || b.title.to_lowercase().contains(&q)
                    || f.map.to_lowercase().contains(&q)
                    || b.rows.iter().any(|r| r.name.to_lowercase().contains(&q)))
        })
        .collect();
    wbp_core::fightlog::sort_fights(&mut shown, st.history_sort);
    ui.add_space(14.0);
    // "Remove this fight?" (nothing is deleted: Removed brings it back)
    if let Some(mk) = st.confirm_remove.clone() {
        let mut answer = None;
        widgets::card(ui, &pal, w, false, |ui| {
            ui.label(
                RichText::new("Remove this fight from your history?")
                    .font(draw::heavy(14.0))
                    .color(pal.ink),
            );
            widgets::hint(ui, &pal, "You can put it back from the Removed box.");
            ui.horizontal(|ui| {
                if ui.button("Remove").clicked() {
                    answer = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(false);
                }
            });
        });
        ui.add_space(10.0);
        if let Some(yes) = answer {
            st.confirm_remove = None;
            if yes {
                let m = st.marks.get_or_insert_with(Default::default);
                m.remove(&mk, true);
                let _ = m.save(&dir.join("fight-marks.txt"));
            }
        }
    }
    if shown.is_empty() {
        if st.history_removed {
            widgets::hint(ui, &pal, "No removed fights. Remove one from under its board, and it waits here in case you want it back.");
            return;
        }
        if st.history_starred {
            widgets::hint(
                ui,
                &pal,
                "No starred fights yet. Open a fight and press Star to keep it handy here.",
            );
            return;
        }
        widgets::hint(
            ui,
            &pal,
            if all.is_empty() {
                "No fights saved yet. Boards are saved when you leave a dungeon, and realm bosses as soon as they die."
            } else {
                "Nothing matches."
            },
        );
        return;
    }
    let files = app.files.clone();
    let limit = st.history_shown.max(20);
    // 2.34.61: under a heading per day; 2.34.77: sorted another way, no headings and each card says its date
    let by_day = st.history_sort == 0;
    let mut last_day = String::new();
    let shown: Vec<Fight> = shown.into_iter().take(limit + 1).cloned().collect();
    let more = shown.len() > limit;
    for f in shown.iter().take(limit) {
        let st = &mut app.ui_state;
        if by_day {
            let day = chrono::DateTime::from_timestamp_millis(f.at)
                .map(|t| {
                    t.with_timezone(&chrono::Local)
                        .format("%A %-d %B")
                        .to_string()
                })
                .unwrap_or_default();
            if day != last_day {
                ui.add_space(4.0);
                ui.label(RichText::new(&day).font(draw::bold(12.5)).color(pal.muted));
                ui.add_space(4.0);
                last_day = day;
            }
        }
        let mk = wbp_core::fightlog::Marks::key(f);
        let starred = st.marks.as_ref().is_some_and(|m| m.is_starred(&mk));
        let key = (f.at, f.board.title.clone());
        let open = st.history_open.contains(&key);
        let when = chrono::DateTime::from_timestamp_millis(f.at)
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%-d %b %Y, %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        let you = f.board.rows.iter().position(|r| r.you);
        let resp = egui::Frame::NONE
            .fill(if open { pal.primary_soft } else { pal.sheet })
            .corner_radius(draw::rr(16.0))
            .stroke(Stroke::new(1.0, pal.card_edge))
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(w - 28.0);
                ui.horizontal(|ui| {
                    if f.board.enemy_type > 0 {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                        sprite(ui, &mut app.pics, &files, f.board.enemy_type, r, 255);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new(format!(
                                "{}{}",
                                f.board.title,
                                if f.board.killed { "" } else { "  (not killed)" }
                            ))
                            .font(draw::heavy(15.0))
                            .color(pal.ink),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}{} · {} · {} players · {}{}",
                                if starred { "Starred · " } else { "" },
                                if f.map.is_empty() { "?" } else { &f.map },
                                when,
                                f.board.rows.iter().filter(|r| r.name != UNKNOWN).count(),
                                duration(f.board.seconds),
                                you.map(|i| format!(
                                    " · you: {} ({:.1}%)",
                                    ordinal(i + 1),
                                    f.board.rows[i].percent
                                ))
                                .unwrap_or_default()
                            ))
                            .font(draw::text(12.0))
                            .color(pal.muted),
                        );
                    });
                });
                if open {
                    ui.add_space(10.0);
                    board(ui, &pal, &mut app.pics, &files, &f.board);
                    share_row(app, ui, &f.board, &f.map, f.at, Some(&mk));
                }
            })
            .response;
        let st = &mut app.ui_state;
        // only the card's head opens and closes it (the buttons under an open board are its own)
        let head = egui::Rect::from_min_size(resp.rect.min, Vec2::new(resp.rect.width(), 56.0));
        if ui
            .interact(
                head,
                ui.scope_id().with(("fight", f.at, &f.board.title)),
                Sense::click(),
            )
            .clicked()
        {
            if open {
                st.history_open.remove(&key);
            } else {
                st.history_open.insert(key);
            }
        }
        ui.add_space(6.0);
    }
    if more && widgets::chips(ui, &pal, &["Show more"], 1).is_some() {
        app.ui_state.history_shown = limit + 20;
    }
}

const SHOW: [&str; 4] = ["Bosses", "Minibosses", "Realm events", "Everything"];

/// The column names, and what each means (on hover).
const KILL_COLS: [(&str, &str); 7] = [
    ("Boss", "The boss, miniboss or event"),
    ("Kills", "How many you've helped kill"),
    ("Where", "Where you killed it (+N: and N other places)"),
    (
        "Best share",
        "The most of its damage you've done in one kill",
    ),
    (
        "Top damage",
        "How often you did the most damage of your group",
    ),
    ("Fastest", "The shortest fight, first hit to kill"),
    ("Last kill", "When you last killed it"),
];

/// Boss Kills (Java `KillsPage`, 2.34.61/62): every boss you helped kill, with four tiles (all time, this session,
/// today, the last 7 days), a striped table, and bosses you can hide (boss-filter.txt).
fn kills(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let dir = crate::live::data_dir(&app.settings);
    reload(&mut app.ui_state.kills, app.state.files_version, || {
        wbp_core::fightlog::read_dps(&dir.join("dps-log.txt"))
    });
    let filter_file = dir.join("boss-filter.txt");
    if app.ui_state.kills_hidden.is_none() {
        app.ui_state.kills_hidden = Some(wbp_core::fightlog::read_hidden(&filter_file));
    }
    let st = &mut app.ui_state;
    let all: Vec<Dps> = st.kills.as_ref().unwrap().2.clone();
    let hidden: Vec<String> = st.kills_hidden.clone().unwrap_or_default();
    let is_hidden = |b: &str| hidden.iter().any(|h| h.eq_ignore_ascii_case(b));
    let show = st.kills_show;
    let events = wbp_core::fightlog::event_names();
    let killed: Vec<&Dps> = all.iter().filter(|d| d.killed).collect();
    let kills = wbp_core::fightlog::one_each(&killed, &events);
    let shows = |d: &Dps| {
        let event = !wbp_core::fightlog::event_of(d, &events).is_empty();
        let boss = d.kind.is_empty() || d.kind == "BOSS" || event;
        let mini = d.kind == "MINIBOSS" && !event;
        show == 3 || (show == 0 && boss) || (show == 1 && mini) || (show == 2 && event)
    };
    let now = chrono::Local::now();
    let today = now
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .and_then(|d| d.and_local_timezone(chrono::Local).single())
        .map_or(0, |t| t.timestamp());
    let week = now.timestamp() - 7 * 86_400;
    let session = app.started_secs;
    struct Tally {
        boss: String,
        kills: usize,
        maps: Vec<String>,
        best: f64,
        fastest: f64,
        firsts: usize,
        last: i64,
    }
    let q = st.kills_search.trim().to_lowercase();
    let (mut total, mut ses, mut day, mut wk) = (0, 0, 0, 0);
    // every boss in this group, hidden or not, and how many kills
    let mut every: Vec<(String, usize)> = Vec::new();
    let mut by: Vec<Tally> = Vec::new();
    for d in kills.iter().filter(|d| shows(d)) {
        match every.iter_mut().find(|(b, _)| *b == d.boss) {
            Some(e) => e.1 += 1,
            None => every.push((d.boss.clone(), 1)),
        }
        if is_hidden(&d.boss) {
            continue;
        }
        total += 1;
        ses += (d.at >= session) as usize;
        day += (d.at >= today) as usize;
        wk += (d.at >= week) as usize;
        if !q.is_empty()
            && !d.boss.to_lowercase().contains(&q)
            && !d.map.to_lowercase().contains(&q)
        {
            continue;
        }
        let t = match by.iter().position(|t| t.boss == d.boss) {
            Some(i) => &mut by[i],
            None => {
                by.push(Tally {
                    boss: d.boss.clone(),
                    kills: 0,
                    maps: vec![],
                    best: 0.0,
                    fastest: f64::MAX,
                    firsts: 0,
                    last: 0,
                });
                by.last_mut().unwrap()
            }
        };
        t.kills += 1;
        if !d.map.is_empty() && !t.maps.contains(&d.map) {
            t.maps.push(d.map.clone());
        }
        t.best = t.best.max(d.share);
        if d.seconds >= 1.0 {
            t.fastest = t.fastest.min(d.seconds);
        }
        if d.rank == 1 && d.players > 1 {
            t.firsts += 1;
        }
        t.last = t.last.max(d.at);
    }
    by.sort_by(|a, b| {
        b.kills
            .cmp(&a.kills)
            .then_with(|| a.boss.to_lowercase().cmp(&b.boss.to_lowercase()))
    });
    let what = ["boss kills", "miniboss kills", "event kills", "kills"][show.min(3)];
    let busiest = every
        .iter()
        .filter(|(b, _)| !is_hidden(b))
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        .map(|(b, _)| b.clone());
    let hidden_here = every.iter().filter(|(b, _)| is_hidden(b)).count();
    let w = ui.available_width();
    let mut picked = None;
    let mut toggle: Option<(Vec<String>, bool)> = None;
    widgets::card(ui, &pal, w, true, |ui| {
        widgets::card_title(ui, &pal, &mut app.pics, "upe", "Boss kills");
        ui.add_space(4.0);
        picked = widgets::chips(ui, &pal, &SHOW, show);
        ui.add_space(8.0);
        if kills.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "Every boss you help kill is counted here (you need to have hit it), with how often, where, your best \
                 share of the damage and your fastest kill. Kills are saved when you leave the dungeon.",
            );
            return;
        }
        // the numbers at a glance
        let tile_w = (ui.available_width() - 36.0) / 4.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let most = busiest
                .as_ref()
                .map_or(what.to_string(), |b| format!("most: {b}"));
            for (tone, label, n, sub) in [
                (Tone::Pink, "All time", total, most.as_str()),
                (Tone::Lavender, "This session", ses, "since the pup opened"),
                (Tone::Peach, "Today", day, "since midnight"),
                (Tone::Mint, "Last 7 days", wk, "this week"),
            ] {
                stat_tile(ui, &pal, tone, label, &thousands(n as i64), sub, tile_w);
            }
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut st.kills_search)
                    .hint_text("Find a boss or dungeon")
                    .desired_width(260.0)
                    .margin(egui::Margin::symmetric(10, 7)),
            );
            ui.add_space(10.0);
            if ui
                .button(
                    RichText::new(if st.kills_picking {
                        "Done"
                    } else {
                        "Pick bosses"
                    })
                    .font(draw::bold(12.5)),
                )
                .clicked()
            {
                st.kills_picking = !st.kills_picking;
            }
            if hidden_here > 0 && !st.kills_picking {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!(
                        "Hiding {hidden_here} {}",
                        if hidden_here == 1 { "boss" } else { "bosses" }
                    ))
                    .font(draw::bold(12.5))
                    .color(pal.muted),
                );
            }
        });
        ui.add_space(10.0);
        if st.kills_picking && !every.is_empty() {
            let mut names = every.clone();
            names.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            });
            let all_names: Vec<String> = names.iter().map(|(b, _)| b.clone()).collect();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Tick the bosses to show.")
                        .font(draw::bold(12.5))
                        .color(pal.ink),
                );
                if ui.button("Show all").clicked() {
                    toggle = Some((all_names.clone(), false));
                }
                if ui.button("Hide all").clicked() {
                    toggle = Some((all_names.clone(), true));
                }
            });
            ui.add_space(6.0);
            egui::Grid::new("pick-bosses")
                .num_columns(3)
                .spacing(Vec2::new(12.0, 4.0))
                .show(ui, |ui| {
                    for (k, (b, n)) in names.iter().enumerate() {
                        let mut on = !is_hidden(b);
                        if ui.checkbox(&mut on, format!("{b} ({n})")).changed() {
                            toggle = Some((vec![b.clone()], !on));
                        }
                        if k % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(12.0);
        }
        if by.is_empty() {
            widgets::hint(
                ui,
                &pal,
                &if !q.is_empty() {
                    format!("Nothing matches \"{}\".", st.kills_search.trim())
                } else if hidden_here > 0 {
                    "Every boss here is hidden. Press Pick bosses to show some.".to_string()
                } else {
                    "None of these yet.".to_string()
                },
            );
            return;
        }
        let rows: Vec<[String; 7]> = by
            .iter()
            .take(60)
            .map(|t| {
                [
                    t.boss.clone(),
                    thousands(t.kills as i64),
                    match t.maps.len() {
                        0 => "-".to_string(),
                        1 => t.maps[0].clone(),
                        n => format!("{} +{}", t.maps[0], n - 1),
                    },
                    format!("{:.0}%", t.best),
                    if t.firsts == 0 {
                        "-".into()
                    } else {
                        format!("{}×", t.firsts)
                    },
                    if t.fastest == f64::MAX {
                        "-".into()
                    } else {
                        duration(t.fastest)
                    },
                    chrono::DateTime::from_timestamp(t.last, 0)
                        .map(|d| d.with_timezone(&chrono::Local).format("%-d %b").to_string())
                        .unwrap_or_default(),
                ]
            })
            .collect();
        kills_table(ui, &pal, &rows);
        if by.len() > 60 {
            ui.add_space(6.0);
            widgets::hint(
                ui,
                &pal,
                &format!("And {} more. Search to find one.", by.len() - 60),
            );
        }
        ui.add_space(12.0);
        widgets::hint(
            ui,
            &pal,
            "Bosses you hit that died, realm events included. Hover a column name to see what it means. Saved in dps-log.txt.",
        );
    });
    if let Some(i) = picked {
        app.ui_state.kills_show = i;
    }
    if let Some((names, hide)) = toggle {
        let h = app.ui_state.kills_hidden.get_or_insert_with(Vec::new);
        h.retain(|x| !names.iter().any(|n| n.eq_ignore_ascii_case(x)));
        if hide {
            h.extend(names);
        }
        wbp_core::fightlog::write_hidden(&filter_file, h);
    }
}

/// A tile: what it counts, the number, and a quieter line under it (Java `Pixel.statTile`).
#[allow(clippy::too_many_arguments)]
fn stat_tile(
    ui: &mut egui::Ui,
    pal: &Palette,
    tone: Tone,
    label: &str,
    value: &str,
    sub: &str,
    width: f32,
) {
    let (soft, ink) = match tone {
        Tone::Pink => (pal.pink_soft, pal.pink_ink),
        Tone::Lavender => (pal.lav_soft, pal.primary_deep),
        Tone::Peach => (pal.peach_soft, pal.peach_ink),
        Tone::Mint => (pal.mint_soft, pal.mint_ink),
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 92.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, draw::rr(18.0), soft);
    p.text(
        rect.min + Vec2::new(16.0, 14.0),
        Align2::LEFT_TOP,
        label,
        draw::bold(12.0),
        ink,
    );
    p.text(
        rect.min + Vec2::new(16.0, 32.0),
        Align2::LEFT_TOP,
        value,
        draw::heavy(24.0),
        ink,
    );
    let mut sub = sub.to_string();
    let room = width - 32.0;
    while sub.chars().count() > 3
        && p.layout_no_wrap(sub.clone(), draw::text(11.5), pal.muted)
            .size()
            .x
            > room
    {
        sub.pop();
        sub = sub.trim_end_matches('…').to_string() + "…";
        if sub.chars().count() <= 4 {
            break;
        }
    }
    p.text(
        rect.min + Vec2::new(16.0, 66.0),
        Align2::LEFT_TOP,
        sub,
        draw::text(11.5),
        pal.muted,
    );
}

/// The kills table, drawn as one piece (Java 2.34.61): a muted header, soft stripes, the boss in bold, numbers on
/// the right and the dungeon quieter. Columns are as wide as they need; spare room goes to Where; when it's narrow
/// the boss and dungeon names are shortened. Column names explain themselves on hover.
fn kills_table(ui: &mut egui::Ui, pal: &Palette, rows: &[[String; 7]]) {
    const HEAD: f32 = 30.0;
    const ROW: f32 = 30.0;
    const PAD: f32 = 12.0;
    const GAP: f32 = 18.0;
    const RIGHT: [bool; 7] = [false, true, false, true, true, true, true];
    let (bold, plain, head) = (draw::bold(13.0), draw::text(13.0), draw::bold(11.0));
    let painter = ui.painter().clone();
    let width = |t: &str, f: &egui::FontId| {
        painter
            .layout_no_wrap(t.to_string(), f.clone(), pal.ink)
            .size()
            .x
    };
    let room = ui.available_width();
    let mut w = [0f32; 7];
    for k in 0..7 {
        w[k] = width(&KILL_COLS[k].0.to_uppercase(), &head);
        for r in rows {
            w[k] = w[k].max(width(&r[k], if k <= 1 { &bold } else { &plain }));
        }
    }
    let used = 2.0 * PAD + GAP * 6.0 + w.iter().sum::<f32>();
    if used < room {
        w[2] += room - used;
    } else {
        let mut over = used - room;
        let cut = over.min((w[2] - 70.0).max(0.0));
        w[2] -= cut;
        over -= cut;
        w[0] -= over.min((w[0] - 90.0).max(0.0));
    }
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(room, HEAD + rows.len() as f32 * ROW + 2.0),
        Sense::hover(),
    );
    let fit = |p: &egui::Painter, t: &str, f: &egui::FontId, room: f32| -> String {
        if p.layout_no_wrap(t.to_string(), f.clone(), pal.ink).size().x <= room {
            return t.to_string();
        }
        let mut s: String = t.to_string();
        while s.chars().count() > 1
            && p.layout_no_wrap(format!("{s}…"), f.clone(), pal.ink)
                .size()
                .x
                > room
        {
            s.pop();
        }
        s + "…"
    };
    let p = ui.painter().clone();
    let mut x = rect.left() + PAD;
    for k in 0..7 {
        let t = KILL_COLS[k].0.to_uppercase();
        let tw = width(&t, &head);
        let at = if RIGHT[k] { x + w[k] - tw } else { x };
        p.text(
            egui::pos2(at, rect.top() + 8.0),
            Align2::LEFT_TOP,
            &t,
            head.clone(),
            pal.muted,
        );
        let cell = Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(w[k] + GAP, HEAD));
        ui.interact(cell, ui.scope_id().with(("kill-col", k)), Sense::hover())
            .on_hover_text(KILL_COLS[k].1);
        x += w[k] + GAP;
    }
    p.rect_filled(
        Rect::from_min_size(
            egui::pos2(rect.left(), rect.top() + HEAD - 2.0),
            Vec2::new(room, 2.0),
        ),
        0.0,
        pal.line,
    );
    for (i, r) in rows.iter().enumerate() {
        let y = rect.top() + HEAD + i as f32 * ROW;
        if i % 2 == 1 {
            p.rect_filled(
                Rect::from_min_size(egui::pos2(rect.left(), y + 1.0), Vec2::new(room, ROW - 2.0)),
                draw::rr(12.0),
                pal.lav_soft,
            );
        }
        let mut x = rect.left() + PAD;
        for k in 0..7 {
            let f = if k <= 1 { &bold } else { &plain };
            let raw = &r[k];
            let colour = if raw == "-" || k == 2 || k == 6 {
                pal.muted
            } else {
                pal.ink
            };
            let t = fit(&p, raw, f, w[k]);
            let tw = width(&t, f);
            let at = if RIGHT[k] { x + w[k] - tw } else { x };
            p.text(
                egui::pos2(at, y + ROW / 2.0),
                Align2::LEFT_CENTER,
                t,
                f.clone(),
                colour,
            );
            x += w[k] + GAP;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_the_java_shows_them() {
        assert_eq!(short_num(1_234_567), "1.23m");
        assert_eq!(short_num(34_500), "34.5k");
        assert_eq!(short_num(9_876), "9,876");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(duration(95.2), "1:35");
        assert_eq!(duration(42.0), "42s");
        assert_eq!(ordinal(1), "1st");
        assert_eq!(ordinal(12), "12th");
        assert_eq!(ordinal(23), "23rd");
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    use wbp_core::dps::Row;

    fn fake_runs(n: usize) -> Vec<wbp_app::FightRun> {
        (0..n)
            .map(|k| wbp_app::FightRun {
                map: format!("Lost Halls {k}"),
                start_ms: k as i64,
                boards: (0..40)
                    .map(|b| Board {
                        kind: if b == 39 { Kind::WholeRun } else { Kind::Boss },
                        title: format!("Marble Colossus {b}"),
                        max_hp: 5_000_000,
                        seconds: 95.0,
                        killed: true,
                        total: 10_000_000,
                        keys: "Inc: Katy".into(),
                        rows: (0..25)
                            .map(|i| Row {
                                name: format!("Player number {i}"),
                                you: i == 3,
                                damage: 1_000_000 - i * 50_000,
                                percent: 10.0,
                                dps: 10_000.0,
                                taken_dmg: 300,
                                taken_hits: 3,
                                class_type: 782,
                                gear: Some(vec![1, 2, 3, 4]),
                                gear_data: Some(vec!["".into(); 4]),
                                ..Default::default()
                            })
                            .collect(),
                        ..Default::default()
                    })
                    .collect(),
            })
            .collect()
    }

    /// Run with --ignored --nocapture: how long one frame of the DPS page takes.
    #[test]
    #[ignore]
    fn dps_frame_time() {
        let runs = fake_runs(1);
        let ctx = egui::Context::default();
        crate::draw::install_fonts(&ctx);
        let pal = crate::theme::Palette::new(false, crate::theme::Accent::Lavender);
        let files: Files = Arc::new(OnceLock::new());
        let mut pics = Pictures::default();
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0))),
            ..Default::default()
        };
        let mut frame = |clone: bool| {
            let t = std::time::Instant::now();
            let out = ctx.run_ui(input(), |ui| {
                let r = if clone { runs.clone() } else { Vec::new() };
                let run = if clone { &r[0] } else { &runs[0] };
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for b in &run.boards {
                        board(ui, &pal, &mut pics, &files, b);
                    }
                });
            });
            let _ = ctx.tessellate(out.shapes, out.pixels_per_point);
            t.elapsed()
        };
        for _ in 0..5 {
            frame(true);
        }
        let n = 30;
        let with: std::time::Duration = (0..n).map(|_| frame(true)).sum();
        let without: std::time::Duration = (0..n).map(|_| frame(false)).sum();
        eprintln!(
            "per frame: {:?} (cloning the runs), {:?} (not)",
            with / n,
            without / n
        );
    }
}
