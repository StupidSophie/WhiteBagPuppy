//! Me > Badges (Java `BadgesPage`, and the main window's `checkBadges`, `postBadge`, `postBadges`): the pup's
//! achievements, unlocked ones in colour with the date, the rest with how close you are; and the check that
//! unlocks new ones (a diary line, a Discord post, and the wardrobe and app icons they open). Only the pup that does
//! the posting checks, so the two pups never both announce a badge.

use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::theme::{rgb, Palette};
use crate::widgets;
use wbp_app::badges::{self, Badge, Logs, Stats, Tier, Unlock};

const SHOW: [&str; 4] = ["Up next", "Unlocked", "All", "Dungeons"];

/// The logs and this account's counts, worked out again when a file changes (or every 30 s).
pub(crate) fn counted(app: &mut PupApp) -> Option<(Arc<Logs>, Arc<Stats>, String)> {
    let key = app
        .state
        .here()
        .map(|w| w.key.clone())
        .filter(|k| !k.is_empty())?;
    let have = crate::collection::have_now(app)?;
    let v = app.state.files_version;
    let fresh = matches!(&app.ui_state.badges, Some((ver, at, k, _, _)) if *ver == v && *k == key && at.elapsed().as_secs() < 30);
    if !fresh {
        let files = app.files.clone();
        let g = files.get()?;
        let dir = crate::live::data_dir(&app.settings);
        let logs = Logs::read(&dir);
        let legacy = app.settings.get_or("accounts.legacyOwner", "").to_string();
        let k2 = key.clone();
        // this account's lines, and the ones saved before accounts were tracked when it's their owner
        let mine = move |a: &str| a == k2 || (a.is_empty() && (legacy.is_empty() || legacy == k2));
        let unlocked = crate::app_icon::unlocked(&dir);
        let (open, all) = crate::wardrobe::owned(&unlocked);
        let w = badges::Window {
            wardrobe: open as i64,
            wardrobe_all: open >= all,
            dark: app.pal.dark,
        };
        let s = badges::stats(&logs, &key, &mine, &g.items, &have.book, w);
        app.ui_state.badges = Some((
            v,
            std::time::Instant::now(),
            key.clone(),
            Arc::new(logs),
            Arc::new(s),
        ));
    }
    app.ui_state
        .badges
        .as_ref()
        .map(|(_, _, k, l, s)| (l.clone(), s.clone(), k.clone()))
}

/// Unlocks anything newly earned (Java `checkBadges`): when a file changed, the page opens, or a pat lands on 25
/// or 500. Only the pup that posts does this.
pub fn check(app: &mut PupApp) {
    if !crate::live::keeps_logs(&app.settings) || app.replaying() {
        return;
    }
    let v = app.state.files_version;
    let here = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    if here.is_empty() || app.ui_state.badges_checked == Some((v, here)) {
        return;
    }
    let Some((logs, s, key)) = counted(app) else {
        return;
    };
    app.ui_state.badges_checked = Some((v, key.clone()));
    let file = crate::live::data_dir(&app.settings).join("badges.txt");
    let mut logs = (*logs).clone();
    let now = chrono::Utc::now().timestamp();
    let fresh = badges::check(&file, &mut logs, &key, &s, now);
    if fresh.is_empty() {
        return;
    }
    app.ui_state.badges = None; // the count of badges changed
    let more = app.state.accounts.len() > 1;
    let prefix = if more {
        format!("[account {}] ", app.state.playing + 1)
    } else {
        String::new()
    };
    for b in &fresh {
        app.note(format!(
            "{prefix}*happy howl* badge unlocked: {}! ({})",
            b.name, b.desc
        ));
        if let Some(gift) = crate::wardrobe::unlocked_by(&b.id) {
            app.note(format!(
                "*spins around* new in the Wardrobe (Me tab): the {gift}!"
            ));
        }
        if let Some(i) = icon_of(&b.id) {
            app.note(format!(
                "*sparkly eyes* unlocked the {} app icon (Settings, under App icon)!",
                i.label()
            ));
        }
    }
    if app.settings.flag("badges.post", true) {
        post(app, &fresh, false);
    }
}

fn icon_of(id: &str) -> Option<crate::app_icon::Icon> {
    crate::app_icon::Icon::ALL
        .into_iter()
        .find(|i| i.badge().is_some_and(|(b, _)| b == id))
}

/// "\nUnlocks the pup's Crown!" and the app icon, for a post.
fn gifts(b: &Badge, line: bool) -> String {
    let mut s = String::new();
    if let Some(g) = crate::wardrobe::unlocked_by(&b.id) {
        s.push_str(&if line {
            format!("\nUnlocks the pup's {g}!")
        } else {
            format!(" (unlocks the pup's {g}!)")
        });
    }
    if let Some(i) = icon_of(&b.id) {
        let t = format!("the {} app icon", i.label());
        s.push_str(&if line {
            format!("\nUnlocks {t}!")
        } else {
            format!(" (unlocks {t}!)")
        });
    }
    s
}

/// Posts badges to the badge webhook (or the bag one): one post each, or one for the lot when there are more than
/// three (Java `postBadge` / `postBadges`). `test`: the Settings test post.
pub fn post(app: &mut PupApp, list: &[&Badge], test: bool) {
    let map: std::collections::HashMap<String, String> =
        app.settings.map.clone().into_iter().collect();
    let url =
        wbp_post::links::post_url(&map, app.settings.get_or("badges.url", ""), Some("badges"));
    if !wbp_post::message::is_valid_url(&url) || list.is_empty() {
        return;
    }
    let key = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    let who = wbp_core::history::name_of(
        &crate::live::data_dir(&app.settings).join("names.txt"),
        &key,
    );
    let j = wbp_post::message::json_str;
    let user = j(&wbp_core::app_name::get());
    let mut posts: Vec<(String, Vec<u8>)> = Vec::new();
    let medal =
        |b: &Badge| wbp_post::card::medal_png(b.tier.rgb(), &b.glyph, b.tier == Tier::Prismatic);
    let thumb = |has: bool| {
        if has {
            ",\"thumbnail\":{\"url\":\"attachment://medal.png\"}"
        } else {
            ""
        }
    };
    if list.len() > 3 && !test {
        let best = list
            .iter()
            .max_by_key(|b| b.tier)
            .copied()
            .unwrap_or(list[0]);
        let mut d = String::new();
        for (n, b) in list.iter().enumerate() {
            if n == 15 {
                d.push_str(&format!("...and {} more\n", list.len() - 15));
                break;
            }
            d.push_str(&format!(
                "\u{1F3C5} **{}**: {}{}\n",
                b.name,
                b.desc,
                gifts(b, false)
            ));
        }
        if !who.is_empty() {
            d.push_str(&format!("*good pup, {who}!* \u{1F43E}"));
        }
        let m = medal(best);
        let json = format!(
            "{{\"username\":{user},\"allowed_mentions\":{{\"parse\":[]}},\"embeds\":[{{\"title\":{},\"description\":{},\"color\":{}{}}}]}}",
            j(&format!("\u{1F3C5} {} badges unlocked!", list.len())),
            j(&d),
            best.tier.rgb(),
            thumb(m.is_some())
        );
        posts.push((json, m.unwrap_or_default()));
    } else {
        for b in list {
            let desc = format!(
                "{}{}{}{}",
                if test {
                    "A test post: new badges will look like this.\n"
                } else {
                    ""
                },
                b.desc,
                gifts(b, true),
                if who.is_empty() {
                    String::new()
                } else {
                    format!("\n*good pup, {who}!* \u{1F43E}")
                }
            );
            let m = medal(b);
            let json = format!(
                "{{\"username\":{user},\"allowed_mentions\":{{\"parse\":[]}},\"embeds\":[{{\"title\":{},\"description\":{},\"color\":{}{}}}]}}",
                j(&format!("\u{1F3C5} Badge unlocked: {}{}", b.name, if test { " (test)" } else { "" })),
                j(&desc),
                b.tier.rgb(),
                thumb(m.is_some())
            );
            posts.push((json, m.unwrap_or_default()));
        }
    }
    let dir = crate::live::data_dir(&app.settings).join("outbox");
    let say = app.say_handle();
    std::thread::spawn(move || {
        let send =
            wbp_post::send::http(&format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION")));
        let log: wbp_post::send::Log = Arc::new(move |l: String| say(l));
        let poster = wbp_post::send::Poster::new(send, log, &dir);
        for (json, png) in posts {
            let files = if png.is_empty() {
                Vec::new()
            } else {
                vec![("medal.png".to_string(), png)]
            };
            poster.post(&url, &json, &files, "badge");
        }
    });
}

// ------------------------------------------------------------------------------------------------ the page

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    check(app); // opening Badges unlocks anything newly earned
    let w = ui.available_width();
    let counted = counted(app);
    widgets::card(ui, &pal, w, true, |ui| {
        let Some((logs, s, key)) = counted else {
            widgets::card_title(ui, &pal, &mut app.pics, "heart", "Badges");
            widgets::hint(
                ui,
                &pal,
                if app.files.get().is_none() {
                    "Badges need the game files: they're read when the pup starts watching."
                } else {
                    "Start watching and load into the game once, and your badges show up here."
                },
            );
            return;
        };
        let got = badges::unlocked(&logs.unlocks, &key);
        let all = badges::all();
        let n = all
            .iter()
            .filter(|b| got.iter().any(|u| u.id == b.id))
            .count();
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "heart", "Badges");
            widgets::hint(ui, &pal, &format!("{n} of {}", all.len()));
        });
        ui.add_space(8.0);
        crate::accounts_card::badges_prompt(app, ui, &key, n);
        bar(
            ui,
            &pal,
            "Badges unlocked",
            &format!("{n} / {}", all.len()),
            n as f64 / all.len() as f64,
        );
        ui.add_space(8.0);
        let mut on = app.settings.flag("badges.post", true);
        if widgets::switch(ui, &pal, &mut on, "Post new badges to Discord") {
            app.settings.set("badges.post", on.to_string());
            app.save_settings();
        }
        if !crate::live::keeps_logs(&app.settings) {
            widgets::hint(ui, &pal, "The Java pup is the one unlocking and posting badges (turn on \"Post from this pup\" on Settings to hand it over).");
        }
        ui.add_space(10.0);
        if let Some(i) = widgets::chips(ui, &pal, &SHOW, app.ui_state.badges_show) {
            app.ui_state.badges_show = i;
        }
        ui.add_space(10.0);
        // unlocked first (newest first), then the closest to unlocking
        let unlock = |b: &Badge| got.iter().find(|u| u.id == b.id).copied();
        let mut order: Vec<&Badge> = all.iter().collect();
        order.sort_by(|a, b| {
            let (ua, ub) = (unlock(a), unlock(b));
            match (ua, ub) {
                (Some(x), Some(y)) => y.at.cmp(&x.at),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => {
                    let p = |b: &Badge| (s.of(&b.count) as f64 / b.need as f64).min(1.0);
                    p(b).total_cmp(&p(a))
                }
            }
        });
        let show = app.ui_state.badges_show;
        let shown: Vec<&Badge> = order
            .into_iter()
            .filter(|b| {
                let on = unlock(b).is_some();
                let dungeon = b.id.starts_with("e-visit-")
                    || b.id.starts_with("e-bag-")
                    || b.id.starts_with("e-run5-");
                !(show == 0 && on || show == 1 && !on || show == 3 && !dungeon)
            })
            .take(if show == 0 { 60 } else { usize::MAX })
            .collect();
        if shown.is_empty() {
            widgets::hint(
                ui,
                &pal,
                if show == 1 {
                    "No badges unlocked yet: play a bit and they'll pop up here."
                } else {
                    "You've unlocked every badge here!"
                },
            );
        }
        let cw = ((ui.available_width() - 12.0) / 2.0).max(260.0);
        let per = if ui.available_width() >= 2.0 * 260.0 + 12.0 {
            2
        } else {
            1
        };
        for row in shown.chunks(per) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for b in row {
                    card(ui, &pal, b, unlock(b), s.of(&b.count).min(b.need), cw);
                }
            });
            ui.add_space(12.0);
        }
        widgets::hint(
            ui,
            &pal,
            "Badges are worked out from what the pup has logged (bags, runs, kills, fame, play time, your collection, trades, puzzles and pets). Ones you'd already earned before badges existed are unlocked quietly.",
        );
    });
}

pub(crate) fn bar(ui: &mut egui::Ui, pal: &Palette, label: &str, right: &str, f: f64) {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(draw::bold(13.0)).color(pal.ink));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(right).font(draw::bold(12.5)).color(pal.muted));
        });
    });
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 8.0), Sense::hover());
    ui.painter().rect_filled(r, draw::rr(4.0), pal.line);
    let fw = (r.width() * f.clamp(0.0, 1.0) as f32).max(if f > 0.0 { 8.0 } else { 0.0 });
    ui.painter().rect_filled(
        Rect::from_min_size(r.min, Vec2::new(fw, 8.0)),
        draw::rr(4.0),
        pal.pink,
    );
}

/// One badge: a medal, its name and what it's for, and the date or how close you are (Java `BadgesPage.Card`).
fn card(ui: &mut egui::Ui, pal: &Palette, b: &Badge, u: Option<&Unlock>, have: i64, w: f32) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 74.0), Sense::hover());
    let p = ui.painter();
    let on = u.is_some();
    let tc = rgb(b.tier.rgb());
    p.rect_filled(
        r,
        draw::rr(16.0),
        if on {
            draw::lerp(pal.sheet, tc, 0.10)
        } else {
            pal.lav_soft
        },
    );
    p.rect_stroke(
        r.shrink(1.0),
        draw::rr(15.0),
        Stroke::new(if on { 2.2 } else { 1.4 }, if on { tc } else { pal.line }),
        egui::StrokeKind::Middle,
    );
    medal(p, pal, r.left() + 12.0, r.top() + 10.0, 50.0, b, on);
    let tx = r.left() + 74.0;
    let room = r.right() - tx - 10.0;
    let nf = draw::bold(14.0);
    p.text(
        Pos2::new(tx, r.top() + 18.0),
        Align2::LEFT_CENTER,
        draw::fit(p, &b.name, &nf, room),
        nf,
        if on { pal.ink } else { pal.muted },
    );
    let df = draw::text(12.0);
    p.text(
        Pos2::new(tx, r.top() + 37.0),
        Align2::LEFT_CENTER,
        draw::fit(p, &b.desc, &df, room),
        df,
        pal.muted,
    );
    if let Some(u) = u {
        let t = if u.quiet {
            "Unlocked (earned before badges)".to_string()
        } else {
            chrono::DateTime::from_timestamp(u.at, 0)
                .map(|d| {
                    format!(
                        "Unlocked {}",
                        d.with_timezone(&chrono::Local).format("%-d %b %Y")
                    )
                })
                .unwrap_or_default()
        };
        p.text(
            Pos2::new(tx, r.top() + 56.0),
            Align2::LEFT_CENTER,
            t,
            draw::bold(11.0),
            draw::lerp(tc, Color32::BLACK, 0.25),
        );
    } else if have >= b.need {
        // earned, but not checked yet (the pup checks while it's watching the game)
        p.text(
            Pos2::new(tx, r.top() + 56.0),
            Align2::LEFT_CENTER,
            "Ready! Unlocks when you next play",
            draw::bold(11.0),
            pal.pink_ink,
        );
    } else {
        let bw = (r.right() - tx - 70.0).max(40.0);
        let track = Rect::from_min_size(Pos2::new(tx, r.top() + 52.0), Vec2::new(bw, 7.0));
        p.rect_filled(track, draw::rr(3.5), pal.line);
        let fw = (bw as f64 * (have as f64 / b.need as f64).min(1.0)).round() as f32;
        if fw > 0.0 {
            p.rect_filled(
                Rect::from_min_size(track.min, Vec2::new(fw.max(7.0), 7.0)),
                draw::rr(3.5),
                pal.pink,
            );
        }
        let n = format!(
            "{} / {}",
            wbp_core::lootlog::count(have.max(0) as usize).trim_start_matches('×'),
            wbp_core::lootlog::count(b.need as usize).trim_start_matches('×')
        );
        p.text(
            Pos2::new(tx + bw + 8.0, r.top() + 56.0),
            Align2::LEFT_CENTER,
            n,
            draw::bold(11.0),
            pal.muted,
        );
    }
    resp.on_hover_text(format!("{} ({})", b.desc, b.tier.label()));
}

/// The medal (Java `BadgesPage.Card.medal`): ribbon, coin, ring and glyph.
fn medal(p: &egui::Painter, pal: &Palette, x: f32, y: f32, s: f32, b: &Badge, on: bool) {
    let c = if on { rgb(b.tier.rgb()) } else { pal.line };
    let pts = [
        (0.30, 0.55),
        (0.18, 1.02),
        (0.34, 0.92),
        (0.44, 1.05),
        (0.50, 0.62),
        (0.56, 1.05),
        (0.66, 0.92),
        (0.82, 1.02),
        (0.70, 0.55),
    ];
    let ribbon: Vec<Pos2> = pts
        .iter()
        .map(|(a, b)| Pos2::new(x + s * a, y + s * b))
        .collect();
    let rib = if on {
        draw::lerp(c, pal.pink, 0.5)
    } else {
        pal.lav_soft
    };
    // a ribbon of two tails (convex pieces)
    p.add(Shape::convex_polygon(
        vec![ribbon[0], ribbon[1], ribbon[2], ribbon[3], ribbon[4]],
        rib,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![ribbon[4], ribbon[5], ribbon[6], ribbon[7], ribbon[8]],
        rib,
        Stroke::NONE,
    ));
    let r = s * 0.40;
    let cc = Pos2::new(x + s / 2.0, y + s * 0.42);
    p.circle_filled(
        cc + Vec2::new(0.0, 2.0),
        r,
        draw::lerp(c, Color32::BLACK, 0.22),
    );
    if on && b.tier == Tier::Prismatic {
        let rainbow = [0xFF6FA8, 0xFFB347, 0xFFE066, 0x7BDCB5, 0x6EC6FF, 0xB388FF];
        for (k, col) in rainbow.iter().enumerate() {
            let a0 = k as f32 / 6.0 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / 6.0 * std::f32::consts::TAU;
            let mut pts = vec![cc];
            for t in 0..=8 {
                let a = a0 + (a1 - a0) * t as f32 / 8.0;
                pts.push(cc + Vec2::new(a.cos(), a.sin()) * r);
            }
            p.add(Shape::convex_polygon(pts, rgb(*col), Stroke::NONE));
        }
    } else {
        p.circle_filled(cc, r, c);
    }
    p.circle_stroke(
        cc,
        r - 4.0,
        Stroke::new(2.0, draw::lerp(c, Color32::WHITE, 0.45)),
    );
    let g = if on { Color32::WHITE } else { pal.sheet };
    match b.glyph.as_str() {
        "paw" => {
            let rr = s * 0.30;
            p.circle_filled(cc + Vec2::new(0.0, rr * 0.38), rr * 0.5, g);
            for (tx, ty) in [(-0.72, -0.35), (-0.27, -0.72), (0.27, -0.72), (0.72, -0.35)] {
                p.circle_filled(cc + Vec2::new(tx * rr, ty * rr), rr * 0.22, g);
            }
        }
        "bone" => {
            let rr = s * 0.34;
            let d = Vec2::new(1.0, -1.0).normalized();
            p.line_segment(
                [cc - d * rr * 0.75, cc + d * rr * 0.75],
                Stroke::new(rr * 0.34, g),
            );
            let n = Vec2::new(d.y, -d.x);
            for sx in [-1.0, 1.0] {
                for sy in [-1.0, 1.0] {
                    p.circle_filled(cc + d * sx * rr * 0.78 + n * sy * rr * 0.15, rr * 0.24, g);
                }
            }
        }
        glyph => {
            p.text(
                cc,
                Align2::CENTER_CENTER,
                glyph,
                egui::FontId::proportional(s * 0.36),
                g,
            );
        }
    }
}
