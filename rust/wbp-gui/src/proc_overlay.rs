//! The proc cooldown overlay (Java 2.34.50, `ProcOverlay`): a small always-on-top box, in the mini UPE's look, with
//! each proc item you wear (Protective Matrix armour, Amulet of Restoration), its sprite, a dark wedge that drains as
//! the cooldown runs and the time left; a pink outline means ready. Only there while you wear one and the game is still
//! talking about you. Full or compact, ready items can be hidden; drag it anywhere, drag its corner to make it bigger
//! or smaller (double-click the corner for normal size); the × turns it off. Settings shared with the Java pup:
//! `proc.overlay`, `proc.overlay.compact`, `proc.overlay.hideReady`, `proc.overlay.scale`, `proc.overlay.x/y`.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use wbp_core::procs::{ago, clock, short_clock, Family, Row, QUIET_MS};

use crate::app::PupApp;
use crate::draw;

const BG: Color32 = Color32::from_rgba_unmultiplied_const(0x24, 0x1D, 0x2E, 242);
const SLOT: Color32 = Color32::from_rgb(0x3A, 0x30, 0x48);
const TEXT: Color32 = Color32::from_rgb(0xF4, 0xEE, 0xFB);
const MUTED: Color32 = Color32::from_rgb(0xB4, 0xA9, 0xC6);
const PINK: Color32 = Color32::from_rgb(0xFF, 0x8F, 0xC0);
const SHADE: Color32 = Color32::from_rgba_unmultiplied_const(10, 6, 16, 158);
const EDGE: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 34);
const ICON: f32 = 40.0;
const FULL_W: f32 = 310.0;
pub const MIN_SCALE: f64 = 0.6;
pub const MAX_SCALE: f64 = 2.5;

/// An account's proc rows as the engine last sent them.
#[derive(Debug, Clone)]
pub struct Snap {
    pub rows: Vec<Row>,
    /// the engine's clock when sent, and when it last heard about you
    pub now: i64,
    pub last_seen: i64,
    /// when the window got it
    pub got: Instant,
}

impl Snap {
    /// The engine's clock now, worked out from when this came.
    fn engine_now(&self) -> i64 {
        self.now + self.got.elapsed().as_millis() as i64
    }
}

/// The rows for the account you're playing now (the one the game spoke to last), and the engine's clock now; none
/// after 8 s of quiet (the game's closed, or you logged out). The Java's `procRows`.
pub fn current(snaps: &std::collections::HashMap<usize, Snap>) -> (Vec<Row>, i64) {
    let best = snaps.values().max_by_key(|s| {
        s.got
            .checked_sub(Duration::from_millis((s.now - s.last_seen).max(0) as u64))
    });
    match best {
        Some(s) if s.last_seen > 0 && s.engine_now() - s.last_seen <= QUIET_MS => {
            (s.rows.clone(), s.engine_now())
        }
        _ => (Vec::new(), 0),
    }
}

/// The rows to draw: ready ones left out when asked (the Java's `ProcOverlay.visible`).
pub fn visible(all: Vec<Row>, hide_ready: bool, now: i64) -> Vec<Row> {
    all.into_iter()
        .filter(|r| !(hide_ready && r.ready(now)))
        .collect()
}

pub fn scale(app: &PupApp) -> f64 {
    clamp_scale(
        app.settings
            .get("proc.overlay.scale")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or(1.0),
    )
}

pub fn clamp_scale(v: f64) -> f64 {
    if v.is_nan() {
        1.0
    } else {
        v.clamp(MIN_SCALE, MAX_SCALE)
    }
}

/// The box's size at normal scale.
pub fn base_size(n: usize, compact: bool) -> Vec2 {
    let n = n.max(1) as f32;
    if compact {
        Vec2::new(8.0 + n * (ICON + 6.0) + 18.0, ICON + 12.0)
    } else {
        Vec2::new(FULL_W, 30.0 + n * (ICON + 10.0))
    }
}

/// What the mouse is doing to the box.
#[derive(Default)]
pub struct Handling {
    /// resizing from the corner: the scale when it started, and how far the mouse has gone since
    resizing: Option<(f64, Vec2)>,
    /// where the box was last saved
    saved_at: Option<Pos2>,
}

/// Made-up rows for `--proc-demo` (checking the look without the game).
pub fn demo(now: i64) -> Vec<Row> {
    vec![
        Row {
            item_id: 0,
            family: Family::Matrix,
            name: "Neo Heavy Protective Matrix (Shiny)".into(),
            proc_at: now - 46_000,
            until: now + 134_000,
            total_ms: 180_000,
        },
        Row {
            item_id: 0,
            family: Family::Amulet,
            name: "Amulet of Restoration".into(),
            proc_at: 0,
            until: 0,
            total_ms: 0,
        },
    ]
}

/// Shows the overlay when it's on and there's something to show (call every frame).
pub fn show(app: &mut PupApp, ctx: &egui::Context) {
    if !app.settings.flag("proc.overlay", false) {
        return;
    }
    let (rows, now) = if app.proc_demo {
        let now = chrono::Utc::now().timestamp_millis();
        (demo(now), now)
    } else {
        current(&app.state.procs)
    };
    let compact = app.settings.flag("proc.overlay.compact", false);
    // only the items switched on to show ("proc.show.MATRIX" and so on, all on unless turned off: Java 2.34.70)
    let rows: Vec<Row> = rows
        .into_iter()
        .filter(|r| app.settings.get(&format!("proc.show.{}", r.family.key())) != Some("false"))
        .collect();
    let rows = visible(
        rows,
        app.settings.flag("proc.overlay.hideReady", false),
        now,
    );
    if rows.is_empty() {
        return;
    }
    if rows.iter().any(|r| !r.ready(now)) || !app.state.procs.is_empty() {
        ctx.request_repaint_after(Duration::from_millis(250)); // the clock, and hiding after 8 s of quiet
    }
    let k = scale(app);
    let size = base_size(rows.len(), compact) * k as f32;
    let size = Vec2::new(size.x.ceil(), size.y.ceil());
    let mut b = egui::ViewportBuilder::default()
        .with_title("Proc cooldowns")
        .with_decorations(false)
        .with_always_on_top()
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size(size)
        .with_min_inner_size(size)
        .with_max_inner_size(size);
    let saved = (
        app.settings
            .get("proc.overlay.x")
            .and_then(|v| v.trim().parse::<i32>().ok()),
        app.settings
            .get("proc.overlay.y")
            .and_then(|v| v.trim().parse::<i32>().ok()),
    );
    b = match saved {
        (Some(x), Some(y)) => b.with_position(Pos2::new(x as f32, y as f32)),
        _ => {
            // the right of the screen, a little down (the Java's first place)
            let screen = ctx
                .input(|i| i.viewport().monitor_size)
                .unwrap_or(Vec2::new(1920.0, 1080.0));
            b.with_position(Pos2::new((screen.x - FULL_W - 30.0).max(0.0), 150.0))
        }
    };
    // a screenshot: the box as it looks, drawn on the window (an embedded viewport would get a frame of its own)
    if ctx.embed_viewports() {
        egui::Area::new(egui::Id::NULL.with("proc cooldowns preview"))
            .fixed_pos(Pos2::new(ctx.content_rect().right() - size.x - 30.0, 120.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                draw_box(app, &mut child, &rows, now, compact, k);
            });
        return;
    }
    let id = egui::ViewportId::from_hash_of("proc cooldowns");
    ctx.show_viewport_immediate(id, b, |ui, _class| {
        let ctx = ui.ctx().clone();
        // the system's own close (Alt+F4): turned off, as the ×
        if ctx.input(|i| i.viewport().close_requested()) {
            turn_off(app);
            return;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                draw_box(app, ui, &rows, now, compact, k);
            });
        // keep where it's been dragged to, once the mouse is let go
        let at = ctx.input(|i| i.viewport().outer_rect.map(|r| r.min));
        let down = ctx.input(|i| i.pointer.any_down());
        if let (Some(at), false) = (at, down) {
            let moved = app.proc_ui.saved_at.is_none_or(|s| s.distance(at) > 1.0);
            let differs = saved != (Some(at.x.round() as i32), Some(at.y.round() as i32));
            if moved && differs && app.proc_ui.saved_at.is_some() {
                app.settings
                    .set("proc.overlay.x", (at.x.round() as i32).to_string());
                app.settings
                    .set("proc.overlay.y", (at.y.round() as i32).to_string());
                app.save_settings();
            }
            app.proc_ui.saved_at = Some(at);
        }
    });
}

fn turn_off(app: &mut PupApp) {
    app.settings.set("proc.overlay", "false");
    app.save_settings();
}

/// Draws the box in `ui`, at this scale, and handles the mouse.
fn draw_box(app: &mut PupApp, ui: &mut egui::Ui, rows: &[Row], now: i64, compact: bool, k: f64) {
    let kf = k as f32;
    let base = base_size(rows.len(), compact);
    let origin = ui.max_rect().min;
    let at = |x: f32, y: f32| origin + Vec2::new(x, y) * kf;
    let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(at(x, y), Vec2::new(w, h) * kf);
    let (w, h) = (base.x, base.y);
    let whole = r(0.0, 0.0, w, h);
    let p = ui.painter().clone();
    p.rect(
        whole.shrink(0.5),
        CornerRadius::same((7.0 * kf) as u8),
        BG,
        Stroke::new(1.0, EDGE),
        egui::StrokeKind::Inside,
    );
    let close;
    if compact {
        let mut x = 6.0;
        for row in rows {
            slot(app, ui, &p, row, r(x, 6.0, ICON, ICON), now, true, kf);
            x += ICON + 6.0;
        }
        close = r(w - 16.0, 2.0, 14.0, 16.0);
        p.text(
            close.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            draw::bold(12.0 * kf),
            MUTED,
        );
    } else {
        p.text(
            at(12.0, 14.5),
            egui::Align2::LEFT_CENTER,
            "Proc cooldowns",
            draw::bold(12.0 * kf),
            PINK,
        );
        close = r(w - 24.0, 4.0, 20.0, 20.0);
        p.text(
            close.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            draw::bold(13.0 * kf),
            TEXT,
        );
        let mut y = 28.0;
        for row in rows {
            slot(app, ui, &p, row, r(10.0, y, ICON, ICON), now, false, kf);
            let tx = 10.0 + ICON + 10.0;
            let ready = row.ready(now);
            let right = if ready {
                "Ready".to_string()
            } else {
                clock(row.left_ms(now))
            };
            let right_font = draw::bold(if ready { 12.0 } else { 16.0 } * kf);
            let rw = p
                .layout_no_wrap(right.clone(), right_font.clone(), TEXT)
                .size()
                .x
                / kf;
            p.text(
                at(w - 12.0, y + ICON / 2.0),
                egui::Align2::RIGHT_CENTER,
                &right,
                right_font,
                if ready { PINK } else { TEXT },
            );
            let max_text = (w - 12.0 - rw - 8.0 - tx) * kf;
            let shiny = row.name.ends_with("(Shiny)");
            let name = if shiny {
                row.name[..row.name.len() - 7].trim()
            } else {
                row.name.as_str()
            };
            let mut sub = match row.family {
                Family::Amulet => "Soul Concentration".to_string(),
                Family::Refinery => "Heals HP and MP".to_string(),
                Family::Matrix => "Invulnerable when low".to_string(),
            };
            if !ready {
                sub = ago(now - row.proc_at);
            }
            if shiny {
                sub = format!("Shiny · {sub}");
            }
            fit_text(
                &p,
                at(tx, y + 12.5),
                name,
                draw::bold(13.0 * kf),
                TEXT,
                max_text,
            );
            fit_text(
                &p,
                at(tx, y + 29.5),
                &sub,
                draw::text(11.0 * kf),
                MUTED,
                max_text,
            );
            y += ICON + 10.0;
        }
    }
    // the resize grip: three short diagonal lines in the corner
    let grip_col = Color32::from_white_alpha(70);
    for d in [4.0, 7.0, 10.0] {
        p.line_segment(
            [at(w - 3.0, h - 3.0 - d), at(w - 3.0 - d, h - 3.0)],
            Stroke::new(1.0, grip_col),
        );
    }
    let grip = r(w - 14.0, h - 14.0, 14.0, 14.0);

    // the mouse: drag to move, drag the corner to resize, double-click it for normal size, × to turn off
    let resp = ui
        .interact(whole, ui.scope_id().with("proc box"), Sense::click_and_drag())
        .on_hover_text("Proc cooldowns: drag to move, drag the corner to resize (double-click it for normal size), × to turn off");
    let hover = resp.hover_pos();
    if hover.is_some_and(|h| grip.contains(h)) || app.proc_ui.resizing.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
    }
    if resp.drag_started() {
        let from = resp.interact_pointer_pos();
        if from.is_some_and(|f| grip.contains(f)) {
            app.proc_ui.resizing = Some((k, Vec2::ZERO));
        } else {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }
    if let Some((start, moved)) = app.proc_ui.resizing.as_mut() {
        *moved += resp.drag_delta();
        let start_w = w * *start as f32;
        let start_h = h * *start as f32;
        let by_w = (start_w + moved.x) / start_w;
        let by_h = (start_h + moved.y) / start_h;
        let by = by_w.max(if moved.y.abs() > moved.x.abs() {
            by_h
        } else {
            by_w
        });
        let s = clamp_scale(*start * by as f64);
        app.settings.set("proc.overlay.scale", format!("{s:.2}"));
        if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
            app.proc_ui.resizing = None;
            app.save_settings();
        }
    }
    if resp.double_clicked() && hover.is_some_and(|h| grip.contains(h)) {
        app.settings.set("proc.overlay.scale", "1.00");
        app.save_settings();
    }
    if resp.clicked()
        && resp
            .interact_pointer_pos()
            .is_some_and(|c| close.contains(c))
    {
        turn_off(app);
    }
}

/// Text cut short with "…" to fit (the Java's `fit`).
fn fit_text(
    p: &egui::Painter,
    left_center: Pos2,
    s: &str,
    font: egui::FontId,
    col: Color32,
    max: f32,
) {
    let width = |t: &str| p.layout_no_wrap(t.to_string(), font.clone(), col).size().x;
    let mut t = s.to_string();
    if width(&t) > max {
        while t.chars().count() > 1 && width(&format!("{t}…")) > max {
            t.pop();
        }
        t.push('…');
    }
    p.text(left_center, egui::Align2::LEFT_CENTER, t, font, col);
}

/// One item: its sprite, the draining wedge and the outline (pink when ready); the time on it when compact.
#[allow(clippy::too_many_arguments)]
fn slot(
    app: &mut PupApp,
    ui: &egui::Ui,
    p: &egui::Painter,
    row: &Row,
    rect: Rect,
    now: i64,
    time_on_icon: bool,
    k: f32,
) {
    let round = CornerRadius::same((5.0 * k) as u8);
    p.rect_filled(rect, round, SLOT);
    let inner = Rect::from_center_size(rect.center(), Vec2::splat((ICON - 8.0) * k));
    crate::fights::sprite(ui, &mut app.pics, &app.files, row.item_id, inner, 255);
    let ready = row.ready(now);
    if !ready {
        wedge(p, rect, 5.0 * k, row.left_fraction(now) as f32);
        if time_on_icon {
            let t = short_clock(row.left_ms(now));
            let font = draw::bold(12.0 * k);
            p.text(
                rect.center() + Vec2::splat(k),
                egui::Align2::CENTER_CENTER,
                &t,
                font.clone(),
                Color32::from_black_alpha(170),
            );
            p.text(rect.center(), egui::Align2::CENTER_CENTER, &t, font, TEXT);
        }
    }
    if ready {
        p.rect_stroke(
            rect.shrink(k),
            round,
            Stroke::new(2.0 * k, PINK),
            egui::StrokeKind::Inside,
        );
    } else {
        p.rect_stroke(
            rect,
            round,
            Stroke::new(k, Color32::from_white_alpha(38)),
            egui::StrokeKind::Inside,
        );
    }
}

/// The dark wedge: from the top, counter-clockwise, `f` of the way round, inside the rounded square.
fn wedge(p: &egui::Painter, rect: Rect, radius: f32, f: f32) {
    if f <= 0.0 {
        return;
    }
    let c = rect.center();
    let h = rect.width() / 2.0;
    let steps = ((f * 180.0).ceil() as usize).max(2);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, SHADE);
    for i in 0..=steps {
        let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * f * i as f32 / steps as f32;
        let dir = Vec2::new(a.cos(), -a.sin());
        mesh.colored_vertex(c + dir * edge_distance(dir, h, radius), SHADE);
        if i > 0 {
            mesh.add_triangle(0, i as u32, i as u32 + 1);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// How far from the centre a rounded square of half-size `h` and corner radius `r` is, in direction `d`.
fn edge_distance(d: Vec2, h: f32, r: f32) -> f32 {
    let t = h / d.x.abs().max(d.y.abs());
    let q = d * t;
    let core = h - r;
    if q.x.abs() <= core || q.y.abs() <= core {
        return t;
    }
    // in a corner: where the ray meets the corner's circle
    let cc = Vec2::new(core * q.x.signum(), core * q.y.signum());
    let b = d.dot(cc);
    let disc = b * b - (cc.length_sq() - r * r);
    if disc < 0.0 {
        t
    } else {
        b + disc.sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_like_the_java() {
        assert_eq!(base_size(2, false), Vec2::new(310.0, 130.0));
        assert_eq!(base_size(1, true), Vec2::new(72.0, 52.0));
        assert_eq!(base_size(0, true), base_size(1, true));
        assert_eq!(clamp_scale(9.0), MAX_SCALE);
        assert_eq!(clamp_scale(0.1), MIN_SCALE);
        assert_eq!(clamp_scale(f64::NAN), 1.0);
    }

    #[test]
    fn the_wedge_stays_in_the_rounded_square() {
        let (h, r) = (20.0, 5.0);
        assert!((edge_distance(Vec2::new(0.0, -1.0), h, r) - 20.0).abs() < 1e-4);
        let diag = Vec2::new(1.0, 1.0).normalized();
        let d = edge_distance(diag, h, r);
        // the corner circle's far point along the diagonal: (h - r)·√2 + r
        assert!((d - (15.0 * 2f32.sqrt() + 5.0)).abs() < 1e-3, "{d}");
    }

    #[test]
    fn only_the_account_still_playing() {
        let mut m = std::collections::HashMap::new();
        let row = demo(1_000_000).remove(0);
        m.insert(
            0,
            Snap {
                rows: vec![row.clone()],
                now: 1_000_000,
                last_seen: 1_000_000,
                got: Instant::now(),
            },
        );
        assert_eq!(current(&m).0.len(), 1);
        // the game went quiet 9 s ago
        m.insert(
            0,
            Snap {
                rows: vec![row],
                now: 1_000_000,
                last_seen: 991_000,
                got: Instant::now(),
            },
        );
        assert!(current(&m).0.is_empty());
        assert_eq!(visible(demo(5).into_iter().collect(), true, 5).len(), 1);
    }
}
