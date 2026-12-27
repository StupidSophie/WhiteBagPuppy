//! Me > Fame (Java `MoreTabs.FamePage`): fame this session, an hour, and by area; and Me > Fame > Fame Bonuses (Java
//! `FameBonusPage`): the game's dungeon fame bonuses for the character you're on, ticked from fame-dungeons.txt.

use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2};
use wbp_app::fame_dungeons::{self as fd, pct, thousands, Char, TIER_NAMES};

use crate::app::PupApp;
use crate::draw;
use crate::loot_pages::table;
use crate::theme::Palette;
use crate::widgets;

fn heading(ui: &mut egui::Ui, pal: &Palette, t: &str, right: Option<&str>) {
    ui.horizontal(|ui| {
        let r = ui.label(
            RichText::new(t.to_uppercase())
                .font(draw::heavy(15.0))
                .color(pal.ink),
        );
        crate::search::note(ui, r.rect, t, false);
        if let Some(x) = right {
            widgets::hint(ui, pal, x);
        }
    });
    ui.add_space(6.0);
}

/// "1h 5m", "12m", "40s" (Java `AboutMe.duration`).
fn duration(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 {
        format!("{}h {}m", s / 3600, s % 3600 / 60)
    } else if s >= 60 {
        format!("{}m", s / 60)
    } else {
        format!("{s}s")
    }
}

fn per_hour(fame: i64, ms: i64) -> String {
    if ms >= 60_000 {
        thousands((fame as f64 / (ms as f64 / 3_600_000.0)).round() as i64)
    } else {
        "-".into()
    }
}

pub fn fame(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let a = app.state.playing;
    let s = app.state.fame.get(&a);
    let now = s.map_or(-1, |s| s.now);
    widgets::card(ui, &pal, w, true, |ui| {
        heading(
            ui,
            &pal,
            "fame",
            (now >= 0)
                .then(|| format!("{} fame now", thousands(now)))
                .as_deref(),
        );
        let Some(s) = s.filter(|s| !s.samples.is_empty()) else {
            widgets::hint(ui, &pal, "Fame you gain shows up here once your character has loaded: the total this session, fame per hour, and how much each dungeon or area gave you.");
            return;
        };
        let (t0, f0) = s.samples[0];
        let f1 = s.now;
        let (gain, ms) = (f1 - f0, chrono::Utc::now().timestamp_millis() - t0);
        let sign = if gain >= 0 { "+" } else { "-" };
        table(
            ui,
            &pal,
            "fame-session",
            &[
                vec!["This session".into(), "Per hour".into(), "Playing".into()],
                vec![
                    format!("{sign}{}", thousands(gain.abs())),
                    per_hour(gain, ms),
                    duration(ms),
                ],
            ],
        );
        if s.samples.len() >= 2 {
            ui.add_space(14.0);
            ui.label(
                RichText::new("Fame over this session")
                    .font(draw::bold(12.5))
                    .color(pal.ink),
            );
            ui.add_space(4.0);
            chart(ui, &pal, &s.samples);
        }
        ui.add_space(16.0);
        heading(ui, &pal, "by area", None);
        let mut rows = vec![vec![
            "Area".to_string(),
            "Fame".into(),
            "Time".into(),
            "Per hour".into(),
        ]];
        let (mut best, mut best_area) = (0i64, None);
        let mut by_area: Vec<(String, [i64; 3])> = Vec::new();
        for v in s.visits_now() {
            let g = v.gained();
            if g <= 0 {
                continue;
            }
            let ms = (v.end_ms - v.start_ms).max(1);
            let ph = if ms >= 60_000 {
                (g as f64 / (ms as f64 / 3_600_000.0)).round() as i64
            } else {
                0
            };
            if ph > best {
                best = ph;
                best_area = Some(v.area.clone());
            }
            match by_area.iter_mut().find(|(n, _)| *n == v.area) {
                Some((_, t)) => {
                    t[0] += g;
                    t[1] += ms;
                    t[2] += 1;
                }
                None => by_area.push((v.area.clone(), [g, ms, 1])),
            }
            if rows.len() <= 15 {
                rows.push(vec![
                    v.area.clone(),
                    format!("+{}", thousands(g)),
                    duration(ms),
                    if ph > 0 { thousands(ph) } else { "-".into() },
                ]);
            }
        }
        if rows.len() == 1 {
            widgets::hint(ui, &pal, "No fame gained yet this session. Each dungeon run or trip to the realm gets a line here, newest first.");
            return;
        }
        if let Some(b) = best_area {
            ui.label(
                RichText::new(format!("Best run: {b}, {} fame per hour", thousands(best)))
                    .font(draw::bold(12.5))
                    .color(pal.ink),
            );
            ui.add_space(6.0);
        }
        table(ui, &pal, "fame-areas", &rows);
        if by_area.len() > 1 {
            ui.add_space(16.0);
            heading(ui, &pal, "totals by area", None);
            by_area.sort_by_key(|(_, t)| std::cmp::Reverse(t[0]));
            let mut tr = vec![vec![
                "Area".to_string(),
                "Visits".into(),
                "Fame".into(),
                "Per hour".into(),
            ]];
            for (n, t) in &by_area {
                tr.push(vec![
                    n.clone(),
                    t[2].to_string(),
                    format!("+{}", thousands(t[0])),
                    per_hour(t[0], t[1]),
                ]);
            }
            table(ui, &pal, "fame-totals", &tr);
        }
    });
}

/// A small step chart of fame over the session.
fn chart(ui: &mut egui::Ui, pal: &Palette, s: &[(i64, i64)]) {
    let w = ui.available_width().min(640.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 120.0), Sense::hover());
    let p = ui.painter();
    let (left, right, top, bottom) = (
        r.left() + 6.0,
        r.right() - 70.0,
        r.top() + 8.0,
        r.bottom() - 22.0,
    );
    let (t0, f0) = s[0];
    let t1 = s.last().unwrap().0.max(t0 + 1);
    let f1 = s.last().unwrap().1.max(f0 + 1);
    let frame = Rect::from_min_max(r.min, Pos2::new(right + 8.0, r.bottom() - 14.0));
    p.rect_filled(frame, draw::rr(10.0), pal.sheet);
    p.rect_stroke(
        frame,
        draw::rr(10.0),
        Stroke::new(1.5, pal.line),
        StrokeKind::Inside,
    );
    let at = |t: i64, f: i64| {
        Pos2::new(
            left + (right - left) * (t - t0) as f32 / (t1 - t0) as f32,
            bottom - (bottom - top) * (f - f0) as f32 / (f1 - f0) as f32,
        )
    };
    let mut line = Vec::new();
    for (i, &(t, f)) in s.iter().enumerate() {
        let q = at(t, f);
        if i > 0 {
            line.push(Pos2::new(q.x, line.last().map_or(q.y, |l: &Pos2| l.y)));
        }
        line.push(q);
    }
    let fill = egui::Color32::from_rgba_unmultiplied(pal.pink.r(), pal.pink.g(), pal.pink.b(), 60);
    for k in 1..line.len() {
        let (a, b) = (line[k - 1], line[k]);
        if b.x > a.x {
            p.add(Shape::convex_polygon(
                vec![a, b, Pos2::new(b.x, bottom), Pos2::new(a.x, bottom)],
                fill,
                Stroke::NONE,
            ));
        }
    }
    p.add(Shape::line(line, Stroke::new(2.0, pal.pink_ink)));
    let f = draw::bold(11.0);
    p.text(
        Pos2::new(right + 12.0, top),
        Align2::LEFT_TOP,
        thousands(f1),
        f.clone(),
        pal.ink,
    );
    p.text(
        Pos2::new(right + 12.0, bottom),
        Align2::LEFT_BOTTOM,
        thousands(f0),
        f.clone(),
        pal.ink,
    );
    let clock = |ms: i64| {
        chrono::DateTime::from_timestamp_millis(ms)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format("%-I:%M %p")
                    .to_string()
            })
            .unwrap_or_default()
    };
    p.text(
        Pos2::new(left, r.bottom()),
        Align2::LEFT_BOTTOM,
        clock(t0),
        f.clone(),
        pal.ink,
    );
    p.text(
        Pos2::new(right, r.bottom()),
        Align2::RIGHT_BOTTOM,
        clock(t1),
        f,
        pal.ink,
    );
}

// ------------------------------------------------------------------------------------------------ fame bonuses

pub fn bonuses(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let dir = crate::live::data_dir(&app.settings);
    let file = dir.join("fame-dungeons.txt");
    let here = app.state.here().cloned();
    let key = here.as_ref().map(|h| h.key.clone()).unwrap_or_default();
    let playing = app.state.me.get(&app.state.playing).map_or(-1, |m| m.0);
    // read again when the file changes (or every few seconds), as the Java redraws on each change
    let v = app.state.files_version;
    if !matches!(&app.ui_state.fame_chars, Some((ver, at, _)) if *ver == v && at.elapsed().as_secs() < 5)
    {
        app.ui_state.fame_chars = Some((v, std::time::Instant::now(), fd::read(&file)));
    }
    let all = app.ui_state.fame_chars.as_ref().unwrap().2.clone();
    let c = all
        .into_iter()
        .find(|c| c.account == key && c.id == playing);
    let sets = &fd::bonuses().sets;
    let mut toggle: Option<(String, bool)> = None;
    widgets::card(ui, &pal, w, true, |ui| {
        let done = c.as_ref().map(|c| {
            sets.iter()
                .filter(|s| s.dungeons.iter().all(|d| c.has(d)))
                .count()
        });
        heading(
            ui,
            &pal,
            "fame bonuses",
            done.map(|d| format!("{d} of {} dungeon sets done", sets.len()))
                .as_deref(),
        );
        widgets::hint(ui, &pal, "The game's dungeon fame bonuses for the character you're on, from the RealmEye wiki. Each time you load in, the game tells the pup every dungeon that character has ever completed, so this fills in by itself (and counts new completions as you go). Click a dungeon to tick or untick it by hand. Sets show what's left first; the bonus is paid when the character dies.");
        ui.add_space(10.0);
        if key.is_empty() || playing < 0 {
            widgets::hint(
                ui,
                &pal,
                "Load into the game on a character and its list shows up here.",
            );
            return;
        }
        let who = c.clone().unwrap_or(Char {
            account: key.clone(),
            id: playing,
            ..Default::default()
        });
        ui.label(
            RichText::new(format!(
                "Now playing: {} #{}",
                if who.label.is_empty() {
                    "Character"
                } else {
                    &who.label
                },
                who.id
            ))
            .font(draw::bold(12.5))
            .color(pal.ink),
        );
        if !who.from_game() {
            ui.add_space(4.0);
            widgets::hint(
                ui,
                &pal,
                "Change map once on this character and its past completions show up.",
            );
        }
        ui.add_space(10.0);
        suggestions(ui, &pal, &who);
        let bw = ui.available_width();
        for s in sets {
            let got = s.dungeons.iter().filter(|d| who.has(d)).count();
            let all = got == s.dungeons.len();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&s.name).font(draw::bold(15.0)).color(pal.ink));
                ui.label(
                    RichText::new(format!(
                        "{}  ·  +{}% and +{} fame{}",
                        s.what,
                        pct(s.percent),
                        thousands(s.fame as i64),
                        if all { "  ·  done!" } else { "" }
                    ))
                    .font(if all {
                        draw::bold(12.0)
                    } else {
                        draw::text(12.0)
                    })
                    .color(if all { pal.pink_ink } else { pal.muted }),
                );
            });
            ui.add_space(4.0);
            bar(
                ui,
                &pal,
                bw,
                if all {
                    "All done!".into()
                } else {
                    format!("{} left", s.dungeons.len() - got)
                },
                &format!("{got} / {}", s.dungeons.len()),
                got as f32 / s.dungeons.len().max(1) as f32,
            );
            ui.add_space(6.0);
            let mut ds: Vec<&String> = s.dungeons.iter().collect();
            ds.sort_by_key(|d| who.has(d)); // what's left first
            let per = 3;
            let cw = (bw - (per - 1) as f32 * 8.0) / per as f32;
            for row in ds.chunks(per) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for d in row {
                        if tick_box(ui, &pal, &who, d, cw) {
                            toggle = Some(((*d).clone(), !who.has(d)));
                        }
                    }
                });
                ui.add_space(8.0);
            }
            ui.add_space(8.0);
        }
        // completing each dungeon 1, 10, 20, 40 and 100 times
        let tiers = &fd::bonuses().tiers;
        if !tiers.is_empty() {
            heading(ui, &pal, "dungeon completions", None);
            widgets::hint(ui, &pal, "Each dungeon also gives fame for finishing it 1, 10, 20, 40 and 100 times on a character (Scout, Explorer, Adventurer, Conqueror, Master). The ones you've started come first.");
            ui.add_space(6.0);
            let to_next = |t: &fd::Tiers| {
                let n = who.times(&t.dungeon);
                t.times.iter().find(|&&x| n < x).map_or(i32::MAX, |x| x - n)
            };
            let mut ts: Vec<&fd::Tiers> = tiers.iter().collect();
            ts.sort_by(|x, y| {
                let (sx, sy) = (who.times(&x.dungeon) > 0, who.times(&y.dungeon) > 0);
                sy.cmp(&sx).then_with(|| {
                    if sx {
                        to_next(x)
                            .cmp(&to_next(y))
                            .then_with(|| x.dungeon.cmp(&y.dungeon))
                    } else {
                        y.fame[0]
                            .cmp(&x.fame[0])
                            .then_with(|| x.dungeon.cmp(&y.dungeon))
                    }
                })
            });
            let mut rows = vec![vec![
                "Dungeon".to_string(),
                "Done".into(),
                "Next bonus".into(),
                "Fame".into(),
            ]];
            for t in ts {
                let n = who.times(&t.dungeon);
                let k = t.times.iter().take_while(|&&x| n >= x).count();
                let next = if k >= t.times.len() {
                    "All 5 done!".to_string()
                } else {
                    format!(
                        "{} at {} ({} to go)",
                        TIER_NAMES[k.min(4)],
                        t.times[k],
                        t.times[k] - n
                    )
                };
                rows.push(vec![
                    t.dungeon.clone(),
                    n.to_string(),
                    next,
                    if k >= t.times.len() {
                        "-".into()
                    } else {
                        format!("+{}", t.fame[k])
                    },
                ]);
            }
            table(ui, &pal, "fame-tiers", &rows);
        }
    });
    if let Some((d, on)) = toggle {
        fd::set(&file, &key, playing, &d, on, chrono::Utc::now().timestamp());
        app.state.files_version += 1;
    }
}

/// "Next best" dungeons: what one more run of each would add, best first; and sets that are nearly done.
fn suggestions(ui: &mut egui::Ui, pal: &Palette, who: &Char) {
    let b = fd::bonuses();
    struct Pick {
        dungeon: String,
        fame: i32,
        percent: f64,
        why: Vec<String>,
    }
    let mut picks: Vec<Pick> = Vec::new();
    for d in b.dungeons() {
        let mut p = Pick {
            dungeon: d.clone(),
            fame: 0,
            percent: 0.0,
            why: Vec::new(),
        };
        let n = who.times(&d);
        if let Some(t) = b.tier(&d) {
            for (k, &x) in t.times.iter().enumerate() {
                if x == n + 1 {
                    p.fame += t.fame[k];
                    p.why.push(format!("{} +{}", TIER_NAMES[k], t.fame[k]));
                }
            }
        }
        if !who.has(&d) {
            for s in b.sets.iter().filter(|s| s.dungeons.contains(&d)) {
                if s.dungeons.iter().filter(|x| !who.has(x)).count() == 1 {
                    p.fame += s.fame;
                    p.percent += s.percent;
                    p.why.push(format!(
                        "finishes {} (+{}% and +{})",
                        s.name,
                        pct(s.percent),
                        thousands(s.fame as i64)
                    ));
                }
            }
        }
        if p.fame > 0 {
            picks.push(p);
        }
    }
    picks.sort_by(|x, y| y.fame.cmp(&x.fame).then(y.percent.total_cmp(&x.percent)));
    let close: Vec<String> = b
        .sets
        .iter()
        .filter_map(|s| {
            let left: Vec<&str> = s
                .dungeons
                .iter()
                .filter(|x| !who.has(x))
                .map(String::as_str)
                .collect();
            (!left.is_empty() && left.len() <= 3).then(|| {
                format!(
                    "{}: {} left (+{}% and +{} fame)",
                    s.name,
                    left.join(", "),
                    pct(s.percent),
                    thousands(s.fame as i64)
                )
            })
        })
        .collect();
    if picks.is_empty() && close.is_empty() {
        return;
    }
    heading(ui, pal, "next best dungeons", None);
    if !picks.is_empty() {
        let mut rows = vec![vec!["Run next".to_string(), "Fame".into(), "Why".into()]];
        for p in picks.iter().take(6) {
            let f = format!(
                "+{}{}",
                thousands(p.fame as i64),
                if p.percent > 0.0 {
                    format!(" +{}%", pct(p.percent))
                } else {
                    String::new()
                }
            );
            rows.push(vec![p.dungeon.clone(), f, p.why.join(", ")]);
        }
        table(ui, pal, "fame-next", &rows);
        ui.add_space(4.0);
        widgets::hint(ui, pal, "What one more completion of each would add to this character's fame bonuses (a % adds that much of its base fame on top).");
    }
    if !close.is_empty() {
        ui.add_space(8.0);
        widgets::hint(ui, pal, &format!("Nearly there: {}", close.join("   ·   ")));
    }
    ui.add_space(16.0);
}

fn bar(ui: &mut egui::Ui, pal: &Palette, w: f32, left: String, right: &str, f: f32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(left).font(draw::bold(12.5)).color(pal.ink));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(right).font(draw::bold(12.0)).color(pal.muted));
        });
    });
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 8.0), Sense::hover());
    ui.painter().rect_filled(r, draw::rr(4.0), pal.line);
    if f > 0.0 {
        ui.painter().rect_filled(
            Rect::from_min_size(r.min, Vec2::new((w * f).max(8.0), 8.0)),
            draw::rr(4.0),
            pal.pink,
        );
    }
}

/// One dungeon: a tick box and its name, ticked in colour, with how many times it's been done; true when clicked.
fn tick_box(ui: &mut egui::Ui, pal: &Palette, c: &Char, d: &str, w: f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
    let on = c.has(d);
    let over = resp.hovered();
    let p = ui.painter();
    p.rect_filled(
        r,
        draw::rr(10.0),
        if on {
            pal.pink_soft
        } else if over {
            pal.lav_soft
        } else {
            pal.sheet
        },
    );
    p.rect_stroke(
        r,
        draw::rr(10.0),
        Stroke::new(
            2.0,
            if on {
                pal.pink
            } else if over {
                pal.ink
            } else {
                pal.line
            },
        ),
        StrokeKind::Inside,
    );
    let bx = Rect::from_min_size(
        Pos2::new(r.left() + 8.0, r.center().y - 7.0),
        Vec2::splat(14.0),
    );
    p.rect_filled(bx, draw::rr(3.0), if on { pal.pink } else { pal.sheet });
    p.rect_stroke(
        bx,
        draw::rr(3.0),
        Stroke::new(2.0, if on { pal.ink } else { pal.line }),
        StrokeKind::Inside,
    );
    if on {
        p.line(
            vec![
                bx.min + Vec2::new(3.0, 7.0),
                bx.min + Vec2::new(6.0, 10.0),
                bx.min + Vec2::new(11.0, 4.0),
            ],
            Stroke::new(2.0, egui::Color32::WHITE),
        );
    }
    let n = c.times(d);
    let count = if n > 1 {
        format!("x{n}")
    } else {
        String::new()
    };
    let font = if on {
        draw::bold(12.0)
    } else {
        draw::text(12.0)
    };
    let room = w - 30.0 - if count.is_empty() { 6.0 } else { 40.0 };
    let s = draw::fit(p, d, &font, room);
    p.text(
        Pos2::new(r.left() + 28.0, r.center().y),
        Align2::LEFT_CENTER,
        s,
        font.clone(),
        if on { pal.ink } else { pal.muted },
    );
    if !count.is_empty() {
        p.text(
            Pos2::new(r.right() - 8.0, r.center().y),
            Align2::RIGHT_CENTER,
            count,
            font,
            pal.pink_ink,
        );
    }
    let m = c
        .manual
        .get(d)
        .map(|m| {
            if *m {
                " (ticked by hand)"
            } else {
                " (unticked by hand)"
            }
        })
        .unwrap_or("");
    let tip = format!(
        "{d}: {}{m}. Click to {}.",
        if n > 0 {
            format!(
                "completed {} on this character",
                if n == 1 {
                    "once".to_string()
                } else {
                    format!("{n} times")
                }
            )
        } else {
            "not completed yet".into()
        },
        if on { "untick" } else { "tick" }
    );
    resp.on_hover_text(tip).clicked()
}
