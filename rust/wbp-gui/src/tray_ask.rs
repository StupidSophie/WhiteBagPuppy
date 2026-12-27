//! "Keep sniffing in the tray?" (Java `closeWindow`'s question): when the window's × is pressed and "close.action"
//! is "ask". Keep it in the tray, quit, or cancel; "Remember this" saves the answer.

use eframe::egui::{self, RichText};

use crate::app::PupApp;
use crate::draw;
use crate::widgets;

pub fn show(app: &mut PupApp, ctx: &egui::Context) {
    let Some(mut remember) = app.close_ask else {
        return;
    };
    let pal = app.pal;
    let mut pick: Option<&str> = None;
    egui::Modal::new(egui::Id::NULL.with("keep sniffing in the tray")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(RichText::new("Keep sniffing in the tray?").font(draw::heavy(18.0)).color(pal.ink));
        ui.add_space(8.0);
        ui.label(
            RichText::new("I can keep watching for bags from the system tray, by the clock, and come back when you double-click my icon. Or I can close all the way.")
                .font(draw::text(13.5))
                .color(pal.muted),
        );
        ui.add_space(10.0);
        widgets::switch(ui, &pal, &mut remember, "Remember this (change it any time in Settings)");
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if widgets::big_button(ui, &pal, "Keep it in the tray").clicked() {
                pick = Some("tray");
            }
            if widgets::chips(ui, &pal, &["Quit the pup"], 1).is_some() {
                pick = Some("quit");
            }
            if widgets::chips(ui, &pal, &["Cancel"], 1).is_some() {
                pick = Some("cancel");
            }
        });
    });
    app.close_ask = Some(remember);
    let Some(p) = pick else { return };
    app.close_ask = None;
    if p == "cancel" {
        return;
    }
    if remember {
        app.settings.set("close.action", p);
        app.save_settings();
    }
    if p == "tray" {
        app.tuck_in_tray(ctx);
    } else {
        app.quit(ctx);
    }
}
