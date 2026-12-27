//! Me > Titles (Java `TitlesPage`): every title in the game, prefixes then suffixes, by tier, with the ones you've
//! worn ticked off (titles-worn.txt) and a heart on the ones you're wearing now.

use eframe::egui::{self, Align2, Pos2, RichText, Sense, Stroke, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::theme::rgb;
use crate::widgets;
use wbp_app::titles::{self, Info};

/// The page's data, as last read.
pub struct TitlesData {
    all: Vec<Info>,
    first: std::collections::HashMap<i32, i64>,
    wearing: String,
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let files = app.files.clone();
    let w = ui.available_width();
    let dir = crate::live::data_dir(&app.settings);
    let key = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    let v = app.state.files_version;
    let have_files = files.get().is_some();
    // the titles, when each was first worn and what's worn now: read again when a file changes, or every few seconds
    let data = app.ui_state.titles_cache.get(
        v,
        &format!("{key}|{have_files}"),
        std::time::Duration::from_secs(5),
        || {
            let all: Vec<Info> = files
                .get()
                .map(|g| titles::all(&g.items))
                .unwrap_or_default();
            // first time each title was worn by this account (titles-worn.txt: account|title hex|seconds)
            let mut first: std::collections::HashMap<i32, i64> = std::collections::HashMap::new();
            for l in std::fs::read_to_string(dir.join("titles-worn.txt"))
                .unwrap_or_default()
                .lines()
            {
                let f: Vec<&str> = l.trim().split('|').collect();
                if f.len() < 3 || !(key.is_empty() || f[0] == key) {
                    continue;
                }
                let Ok(id) = i32::from_str_radix(&f[1].to_lowercase(), 16) else {
                    continue;
                };
                let at = f.get(2).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
                let e = first.entry(id).or_insert(at);
                if at > 0 && (*e == 0 || at < *e) {
                    *e = at;
                }
            }
            // what you're wearing now: names.txt's codes for this account
            let wearing = wbp_core::history::read_names(&dir.join("names.txt"))
                .into_iter()
                .find(|(a, _, _)| *a == key)
                .and_then(|(_, n, c)| {
                    files
                        .get()
                        .map(|g| titles::titled(&wbp_core::history::clean_name(&n), &c, &g.items))
                })
                .unwrap_or_default();
            TitlesData {
                all,
                first,
                wearing,
            }
        },
    );
    let (all, first, wearing) = (&data.all, &data.first, data.wearing.clone());
    let mine: std::collections::HashSet<i32> = first.keys().copied().collect();
    let got = all.iter().filter(|t| mine.contains(&t.id)).count();
    widgets::card(ui, &pal, w, true, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "heart", "Titles");
            if !all.is_empty() {
                widgets::hint(ui, &pal, &format!("{got} of {} worn", all.len()));
            }
        });
        ui.add_space(8.0);
        if all.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "Every title in the game shows up here once the pup has read the game files.",
            );
            return;
        }
        if !wearing.is_empty() {
            ui.label(
                RichText::new(format!("Wearing now:  {wearing}"))
                    .font(draw::bold(14.0))
                    .color(pal.ink),
            );
            ui.add_space(8.0);
        }
        let bw = ui.available_width();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Titles worn")
                    .font(draw::bold(13.0))
                    .color(pal.ink),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{got} / {}", all.len()))
                        .font(draw::bold(12.5))
                        .color(pal.muted),
                );
            });
        });
        let (r, _) = ui.allocate_exact_size(Vec2::new(bw, 8.0), Sense::hover());
        ui.painter().rect_filled(r, draw::rr(4.0), pal.line);
        let f = got as f32 / all.len() as f32;
        if f > 0.0 {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(r.min, Vec2::new((bw * f).max(8.0), 8.0)),
                draw::rr(4.0),
                pal.pink,
            );
        }
        ui.add_space(10.0);
        if let Some(i) = widgets::chips(
            ui,
            &pal,
            &["All", "Worn", "Not worn yet"],
            app.ui_state.titles_show,
        ) {
            app.ui_state.titles_show = i;
        }
        ui.add_space(6.0);
        widgets::hint(ui, &pal, "A title counts once the pup has seen you wearing it in game. Change titles in game to tick them off.");
        ui.add_space(12.0);
        let show = app.ui_state.titles_show;
        let padded = format!(" {wearing} ");
        for (kind, heading) in [
            ("prefix", "Prefixes"),
            ("suffix", "Suffixes"),
            ("", "Other titles"),
        ] {
            let of_kind: Vec<&Info> = all.iter().filter(|t| t.kind == kind).collect();
            let shown: Vec<&Info> = of_kind
                .iter()
                .copied()
                .filter(|t| {
                    let w = mine.contains(&t.id);
                    !((show == 1 && !w) || (show == 2 && w))
                })
                .collect();
            if shown.is_empty() {
                continue;
            }
            let have = of_kind.iter().filter(|t| mine.contains(&t.id)).count();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(heading.to_uppercase())
                        .font(draw::heavy(13.0))
                        .color(pal.ink),
                );
                widgets::hint(ui, &pal, &format!("{have} of {}", of_kind.len()));
            });
            ui.add_space(6.0);
            let mut tiers: Vec<i32> = shown.iter().map(|t| t.tier).collect();
            tiers.dedup();
            for tier in tiers {
                ui.label(
                    RichText::new(if tier > 0 {
                        format!("Tier {tier}")
                    } else {
                        "No tier".into()
                    })
                    .font(draw::bold(12.0))
                    .color(pal.muted),
                );
                ui.add_space(4.0);
                let these: Vec<&Info> = shown.iter().copied().filter(|t| t.tier == tier).collect();
                let per = (((ui.available_width() + 8.0) / 138.0).floor() as usize).clamp(1, 6);
                let cw = (ui.available_width() - (per - 1) as f32 * 8.0) / per as f32;
                for row in these.chunks(per) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for t in row {
                            let on = mine.contains(&t.id);
                            let now = on && padded.contains(&format!(" {} ", t.words));
                            let accent = match t.kind.as_str() {
                                "prefix" => rgb(0x6EC6FF),
                                "suffix" => rgb(0xB388FF),
                                _ => pal.pink,
                            };
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(cw, 34.0), Sense::hover());
                            let p = ui.painter();
                            let fill = if now {
                                pal.pink_soft
                            } else if on {
                                draw::lerp(pal.sheet, accent, 0.18)
                            } else {
                                pal.lav_soft
                            };
                            p.rect_filled(r, draw::rr(12.0), fill);
                            let edge = if now {
                                pal.pink
                            } else if on {
                                accent
                            } else {
                                pal.line
                            };
                            p.rect_stroke(
                                r.shrink(1.0),
                                draw::rr(11.0),
                                Stroke::new(if on { 2.0 } else { 1.2 }, edge),
                                egui::StrokeKind::Middle,
                            );
                            let fnt = if on {
                                draw::bold(12.0)
                            } else {
                                draw::text(12.0)
                            };
                            let s = draw::fit(p, &t.words, &fnt, cw - if on { 34.0 } else { 16.0 });
                            p.text(
                                Pos2::new(r.left() + 10.0, r.center().y),
                                Align2::LEFT_CENTER,
                                s,
                                fnt,
                                if on { pal.ink } else { pal.muted },
                            );
                            if now {
                                crate::collection::heart_at(
                                    p,
                                    Pos2::new(r.right() - 20.0, r.center().y - 5.0),
                                    &pal,
                                );
                            } else if on {
                                let (x, y) = (r.right() - 20.0, r.center().y);
                                let c = draw::lerp(accent, egui::Color32::BLACK, 0.3);
                                p.line(
                                    vec![
                                        Pos2::new(x, y),
                                        Pos2::new(x + 3.0, y + 3.0),
                                        Pos2::new(x + 9.0, y - 4.0),
                                    ],
                                    Stroke::new(2.2, c),
                                );
                            }
                            let kind = if t.kind.is_empty() {
                                "Title".to_string()
                            } else {
                                format!("{}{}", t.kind[..1].to_uppercase(), &t.kind[1..])
                            };
                            let tip = match first.get(&t.id).copied().filter(|&a| a > 0) {
                                Some(at) => chrono::DateTime::from_timestamp(at, 0)
                                    .map(|d| {
                                        format!(
                                            ". First worn {}",
                                            d.with_timezone(&chrono::Local).format("%-d %b %Y")
                                        )
                                    })
                                    .unwrap_or_default(),
                                None => ". Not worn yet".into(),
                            };
                            resp.on_hover_text(format!(
                                "{kind}{}{tip}",
                                if t.tier > 0 {
                                    format!(", tier {}", t.tier)
                                } else {
                                    String::new()
                                }
                            ));
                        }
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(4.0);
            }
            ui.add_space(6.0);
        }
    });
}
