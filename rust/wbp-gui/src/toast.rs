//! The little card in the bottom-right corner of the screen for a few seconds (Java `DungeonCallout.showToast`): a
//! bold line and a quieter one under it. It never takes focus, so your game keeps the keyboard.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Vec2};

use crate::app::PupApp;
use crate::draw;

const W: f32 = 480.0;
const H: f32 = 68.0;
const SHOWN: Duration = Duration::from_millis(4500);

/// A card to show.
#[derive(Debug, Clone)]
pub struct Toast {
    pub title: String,
    pub text: String,
    /// the text in a typewriter font (a callout)
    pub mono: bool,
    pub at: Instant,
}

impl Toast {
    pub fn new(title: &str, text: &str, mono: bool) -> Toast {
        Toast {
            title: title.to_string(),
            text: text.to_string(),
            mono,
            at: Instant::now(),
        }
    }
}

/// Shows the newest card while it's up (call every frame).
pub fn show(app: &mut PupApp, ctx: &egui::Context) {
    let Some(t) = app.toast.clone() else { return };
    let left = SHOWN.saturating_sub(t.at.elapsed());
    if left.is_zero() {
        app.toast = None;
        return;
    }
    ctx.request_repaint_after(left.min(Duration::from_millis(500)));
    let pal = app.pal;
    let draw_card = |ui: &mut egui::Ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(W, H), Sense::hover());
        let p = ui.painter();
        p.rect_filled(
            Rect::from_min_size(rect.min + Vec2::new(0.0, 3.0), Vec2::new(W, H - 3.0)),
            draw::rr(20.0),
            pal.lav,
        );
        p.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(W, H - 6.0)),
            draw::rr(20.0),
            pal.sheet,
        );
        let tile = Rect::from_min_size(rect.min + Vec2::new(10.0, 9.0), Vec2::splat(44.0));
        p.rect_filled(tile, draw::rr(14.0), pal.pink_soft);
        p.text(
            tile.center(),
            Align2::CENTER_CENTER,
            "🐾",
            draw::text(20.0),
            pal.pink,
        );
        p.text(
            rect.min + Vec2::new(66.0, 14.0),
            Align2::LEFT_TOP,
            &t.title,
            draw::heavy(14.0),
            pal.ink,
        );
        let font = if t.mono {
            egui::FontId::monospace(12.0)
        } else {
            draw::text(12.0)
        };
        let mut text = t.text.clone();
        let room = W - 80.0;
        while text.chars().count() > 4
            && p.layout_no_wrap(format!("{text}…"), font.clone(), pal.muted)
                .size()
                .x
                > room
        {
            text.pop();
        }
        if text != t.text {
            text.push('…');
        }
        p.text(
            rect.min + Vec2::new(66.0, 36.0),
            Align2::LEFT_TOP,
            text,
            font,
            pal.muted,
        );
    };
    if ctx.embed_viewports() {
        // a screenshot: drawn on the window
        egui::Area::new(egui::Id::NULL.with("toast preview"))
            .fixed_pos(ctx.content_rect().right_bottom() - Vec2::new(W + 24.0, H + 24.0))
            .order(egui::Order::Foreground)
            .show(ctx, draw_card);
        return;
    }
    let screen = ctx
        .input(|i| i.viewport().monitor_size)
        .unwrap_or(Vec2::new(1920.0, 1080.0));
    let b = egui::ViewportBuilder::default()
        .with_title(wbp_core::app_name::get())
        .with_decorations(false)
        .with_always_on_top()
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_active(false)
        .with_inner_size(Vec2::new(W, H))
        .with_position(Pos2::new(screen.x - W - 24.0, screen.y - H - 64.0));
    ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("toast"), b, |ui, _| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, draw_card);
    });
}
