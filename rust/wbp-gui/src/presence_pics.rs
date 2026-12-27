//! The Discord status picture changer: the pup's own picture, or one of yours from a link (Discord shows an https
//! picture link as the big picture), picked from a row of previews; with your own hover text, and optionally a new
//! picture every so often. Settings: "presence.pictures" (links split by spaces), "presence.picture" (the one picked,
//! or "pup"), "presence.rotate" (minutes, 0 for off) and "presence.imageText".

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, Vec2};
use wbp_app::presence as p;

use crate::app::PupApp;
use crate::draw;
use crate::widgets;

/// A picture from a link, for its preview.
#[derive(Debug)]
pub enum WebPic {
    Loading,
    Ready(egui::ColorImage),
    Failed(String),
}

/// The previews: each link's picture as it loads, and its texture once drawn.
#[derive(Default)]
pub struct Previews {
    pics: HashMap<String, Arc<Mutex<WebPic>>>,
    tex: HashMap<String, egui::TextureHandle>,
}

impl std::fmt::Debug for Previews {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Previews({})", self.pics.len())
    }
}

/// Fetches a picture for its preview (in the background, at most 8 MB, made small).
fn fetch(url: &str, ctx: egui::Context) -> Arc<Mutex<WebPic>> {
    let slot = Arc::new(Mutex::new(WebPic::Loading));
    let (s, url) = (slot.clone(), url.to_string());
    std::thread::spawn(move || {
        let got = (|| -> Result<egui::ColorImage, String> {
            let r = ureq::get(&url)
                .timeout(std::time::Duration::from_secs(12))
                .set(
                    "User-Agent",
                    &format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION")),
                )
                .call()
                .map_err(|e| match e {
                    ureq::Error::Status(c, _) => format!("the link answered {c}"),
                    _ => "couldn't reach the link".to_string(),
                })?;
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(
                &mut std::io::Read::take(r.into_reader(), 8 << 20),
                &mut bytes,
            )
            .map_err(|_| "couldn't read it".to_string())?;
            let img = image::load_from_memory(&bytes)
                .map_err(|_| "that link isn't a picture (PNG, JPG, GIF or WebP)".to_string())?;
            let small = img.thumbnail(128, 128).to_rgba8();
            Ok(egui::ColorImage::from_rgba_unmultiplied(
                [small.width() as usize, small.height() as usize],
                small.as_raw(),
            ))
        })();
        if let Ok(mut v) = s.lock() {
            *v = match got {
                Ok(i) => WebPic::Ready(i),
                Err(e) => WebPic::Failed(e),
            };
        }
        ctx.request_repaint();
    });
    slot
}

/// The preview's texture, or why there isn't one (none while loading).
fn preview(
    app: &mut PupApp,
    ctx: &egui::Context,
    url: &str,
) -> Result<Option<egui::TextureHandle>, String> {
    if let Some(t) = app.ui_state.presence_previews.tex.get(url) {
        return Ok(Some(t.clone()));
    }
    let slot = app
        .ui_state
        .presence_previews
        .pics
        .entry(url.to_string())
        .or_insert_with(|| fetch(url, ctx.clone()))
        .clone();
    let v = slot.lock().map_err(|_| "?".to_string())?;
    match &*v {
        WebPic::Loading => Ok(None),
        WebPic::Failed(e) => Err(e.clone()),
        WebPic::Ready(img) => {
            let t = ctx.load_texture(
                format!("presence {url}"),
                img.clone(),
                egui::TextureOptions::LINEAR,
            );
            app.ui_state
                .presence_previews
                .tex
                .insert(url.to_string(), t.clone());
            Ok(Some(t))
        }
    }
}

fn save_list(app: &mut PupApp, list: &[String]) {
    app.settings.set("presence.pictures", list.join(" "));
}

/// The picture row, adding and removing pictures, the hover text and the changing.
pub fn picker(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let list = p::pictures(app.settings.get_or("presence.pictures", ""));
    let chosen = app
        .settings
        .get_or("presence.picture", p::PUP_PICTURE)
        .to_string();
    let rotate = app
        .settings
        .get("presence.rotate")
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(0);
    let showing = crate::presence::picture(&app.settings);
    let mut changed = false;
    ui.label(
        RichText::new("Picture")
            .font(draw::bold(13.0))
            .color(pal.ink),
    );
    let mut pick: Option<String> = None;
    let mut problem: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        let mut tiles: Vec<String> = vec![p::PUP_PICTURE.to_string()];
        tiles.extend(list.iter().cloned());
        for t in tiles {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(68.0), Sense::click());
            let on = t == showing;
            ui.painter()
                .rect_filled(r, draw::rr(14.0), pal.primary_soft);
            let inner = r.shrink(6.0);
            if t == p::PUP_PICTURE {
                let month = chrono::Datelike::month(&chrono::Local::now());
                app.pics.pup(
                    ui,
                    (
                        crate::pup_art::Face::Open,
                        crate::pup_art::Ears::Up,
                        crate::pup_art::Tail::Up,
                    ),
                    month,
                    inner,
                );
            } else {
                match preview(app, ui.ctx(), &t) {
                    Ok(Some(tex)) => {
                        // fitted into the tile, as Discord crops it square
                        let s = tex.resolution_vec2();
                        let k = (inner.width() / s.x).min(inner.height() / s.y);
                        let at = Rect::from_center_size(inner.center(), s * k);
                        ui.painter().image(
                            tex.id(),
                            at,
                            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    Ok(None) => {
                        ui.painter().text(
                            inner.center(),
                            egui::Align2::CENTER_CENTER,
                            "…",
                            draw::bold(16.0),
                            pal.muted,
                        );
                    }
                    Err(e) => {
                        ui.painter().text(
                            inner.center(),
                            egui::Align2::CENTER_CENTER,
                            "!",
                            draw::heavy(20.0),
                            pal.pink_ink,
                        );
                        if on {
                            problem = Some(e);
                        }
                    }
                }
            }
            if on {
                ui.painter().rect_stroke(
                    r,
                    draw::rr(14.0),
                    Stroke::new(2.5, pal.primary),
                    egui::StrokeKind::Inside,
                );
            }
            let tip = if t == p::PUP_PICTURE {
                "The pup (the app's own picture)".to_string()
            } else {
                t.clone()
            };
            if resp.on_hover_text(tip).clicked() {
                pick = Some(t);
            }
        }
    });
    if let Some(e) = &problem {
        widgets::hint(ui, &pal, &format!("Couldn't load the picture you picked: {e}. Discord won't be able to show it either."));
    }
    if let Some(t) = pick {
        app.settings.set("presence.picture", t);
        if rotate > 0 {
            app.settings.set("presence.rotate", "0"); // picking one stops the changing
        }
        changed = true;
    }
    // add one by its link
    ui.horizontal(|ui| {
        let r = ui.add(
            egui::TextEdit::singleline(&mut app.ui_state.presence_link)
                .hint_text("https://... a link to a PNG, JPG or GIF")
                .desired_width(320.0)
                .margin(egui::Margin::symmetric(10, 7)),
        );
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if widgets::chips(ui, &pal, &["Add picture"], 1).is_some() || enter {
            match p::picture_link(&app.ui_state.presence_link) {
                Err(e) => app.ui_state.discord_pic_said = Some(e.to_string()),
                Ok(_) if list.len() >= p::MAX_PICTURES => {
                    app.ui_state.discord_pic_said = Some(format!(
                        "That's {} pictures already: remove one first",
                        p::MAX_PICTURES
                    ));
                }
                Ok(l) => {
                    let mut l2 = list.clone();
                    if !l2.contains(&l) {
                        l2.push(l.clone());
                    }
                    save_list(app, &l2);
                    app.settings.set("presence.picture", l);
                    app.ui_state.presence_link.clear();
                    app.ui_state.discord_pic_said = None;
                    changed = true;
                }
            }
        }
        if chosen != p::PUP_PICTURE
            && list.contains(&chosen)
            && widgets::chips(ui, &pal, &["Remove this picture"], 1).is_some()
        {
            let l2: Vec<String> = list.iter().filter(|l| **l != chosen).cloned().collect();
            save_list(app, &l2);
            app.settings.set("presence.picture", p::PUP_PICTURE);
            changed = true;
        }
    });
    if let Some(e) = &app.ui_state.discord_pic_said {
        ui.label(RichText::new(e).font(draw::text(12.5)).color(pal.pink_ink));
    }
    widgets::hint(ui, &pal, "Use a link that stays up (an image host like Imgur): Discord's own attachment links stop working after a while. Square pictures look best.");
    // a new picture every so often
    if list.len() >= 2 {
        ui.horizontal(|ui| {
            let mut on = rotate > 0;
            if widgets::switch(ui, &pal, &mut on, "Change the picture every") {
                app.settings
                    .set("presence.rotate", if on { "30" } else { "0" });
                changed = true;
            }
            if on {
                const EVERY: [(i64, &str); 4] = [
                    (10, "10 min"),
                    (30, "30 min"),
                    (60, "1 hour"),
                    (180, "3 hours"),
                ];
                let at = EVERY.iter().position(|(m, _)| *m == rotate).unwrap_or(1);
                let labels: Vec<&str> = EVERY.iter().map(|e| e.1).collect();
                if let Some(i) = widgets::chips(ui, &pal, &labels, at) {
                    app.settings.set("presence.rotate", EVERY[i].0.to_string());
                    changed = true;
                }
            }
        });
    }
    // what shows when you hover the picture
    ui.horizontal(|ui| {
        ui.label(RichText::new("Hover text").color(pal.ink));
        let t = app
            .ui_state
            .presence_text
            .get_or_insert_with(|| app.settings.get_or("presence.imageText", "").to_string());
        let r = ui.add(
            egui::TextEdit::singleline(t)
                .hint_text(crate::presence::title(&wbp_app::Settings {
                    path: Default::default(),
                    map: Default::default(),
                }))
                .desired_width(240.0)
                .margin(egui::Margin::symmetric(10, 7)),
        );
        if r.lost_focus() {
            let v: String = t.trim().chars().take(128).collect();
            if v != app.settings.get_or("presence.imageText", "") {
                app.settings.set("presence.imageText", v);
                changed = true;
            }
        }
    });
    if changed {
        app.save_settings();
        crate::presence::poke(app);
    }
}
