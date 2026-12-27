//! Me > Quests (Java `AboutMe.Panel` with quests only): the Tinkerer's daily and weekly quests as last sent, what to
//! bring (ticked when you carry it, or crossed off by hand), where to farm what's missing, and the rewards.

use eframe::egui::{self, Align2, RichText, Sense, Stroke, StrokeKind, Vec2};
use wbp_app::quests::{self, Quest, Ticks, SECTIONS};

use crate::app::PupApp;
use crate::draw;
use crate::me::item_name;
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

fn local(ms: i64, fmt: &str) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| t.with_timezone(&chrono::Local).format(fmt).to_string())
        .unwrap_or_default()
}

/// What a click asked for.
enum Do {
    Toggle(String, usize),
    Flag(String, bool),
    /// hidden (and unpinned)
    Hide(String),
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let dir = crate::live::data_dir(&app.settings);
    let key = app.state.here().map(|h| h.key.clone()).unwrap_or_default();
    let v = app.state.files_version;
    if !matches!(&app.ui_state.quests, Some((ver, k, _, _)) if *ver == v && *k == key) {
        let saved = quests::read_saved(&dir.join("tinker-quests.txt"), &key);
        let ticks = Ticks::read(&dir.join("tinker-ticks.txt"));
        app.ui_state.quests = Some((v, key.clone(), saved, ticks));
    }
    let (_, _, saved, ticks) = app.ui_state.quests.clone().unwrap();
    // what you carry (inventory and backpack, not what you wear)
    let carried: Vec<i32> = app
        .state
        .me
        .get(&app.state.playing)
        .map(|(_, t)| {
            (12u8..=19)
                .chain(131..=146)
                .filter_map(|s| t.int(s))
                .filter(|v| *v > 0)
                .collect()
        })
        .unwrap_or_default();
    let files = app.files.clone();
    let name_of = |id: i32| item_name(&files, id);
    let now = chrono::Utc::now().timestamp_millis();
    let mut todo: Option<Do> = None;
    let book = crate::collection::have_now(app).map(|h| h.book.clone());
    let log = crate::loot_pages::log(app);
    let pics = &mut app.pics;
    widgets::card(ui, &pal, w, true, |ui| {
        let at = saved.as_ref().map_or(0, |s| s.0);
        let today = at > 0 && local(at, "%Y%m%d") == local(now, "%Y%m%d");
        let updated = (at > 0).then(|| {
            format!(
                "Updated {}",
                local(
                    at,
                    if today {
                        "%-I:%M %p"
                    } else {
                        "%-d %b, %-I:%M %p"
                    }
                )
            )
        });
        heading(ui, &pal, "tinker quests", updated.as_deref());
        ui.add_space(4.0);
        if at > 0 {
            let reset = quests::daily_reset(at);
            let (text, colour) = if now < reset {
                (
                    format!(
                        "Daily quests reset in {}  ({} your time)",
                        quests::countdown(reset - now),
                        local(reset, "%a %-I:%M %p")
                    ),
                    pal.ink,
                )
            } else {
                ("The daily reset has passed: open the Tinkerer's quest window for the new dailies.".to_string(), crate::theme::rgb(0xC0392B))
            };
            ui.label(RichText::new(text).font(draw::bold(13.0)).color(colour));
            ui.add_space(10.0);
        }
        let Some((_, list)) = &saved else {
            widgets::hint(ui, &pal, "Talk to the Tinkerer in the Daily Quest Room and open his quest window: your daily and weekly quests show up here, with what to bring and the rewards. The game only sends them when you open that window, and the puppy remembers them after that.");
            return;
        };
        if list.is_empty() {
            widgets::hint(ui, &pal, "The Tinkerer has no quests for you right now.");
            return;
        }
        let hidden_key = |q: &Quest| format!("{key}/{}#hide", q.key());
        let ready_n = list
            .iter()
            .filter(|q| {
                !q.completed
                    && !ticks.flag(&hidden_key(q))
                    && quests::ready(q, &carried, &key, &ticks)
            })
            .count();
        if ready_n > 0 {
            let t = if ready_n == 1 {
                "1 quest is ready to hand in to the Tinkerer!".to_string()
            } else {
                format!("{ready_n} quests are ready to hand in to the Tinkerer!")
            };
            ui.label(RichText::new(t).font(draw::bold(13.0)).color(pal.mint_ink));
            ui.add_space(10.0);
        }
        // grouped by section, dailies first; hidden ones at the end
        let mut sorted: Vec<&Quest> = list.iter().collect();
        sorted.sort_by_key(|q| quests::rank(q, name_of));
        let mut groups: Vec<(usize, Vec<&Quest>)> = Vec::new();
        let mut hidden: Vec<&Quest> = Vec::new();
        for q in sorted {
            if ticks.flag(&hidden_key(q)) {
                hidden.push(q);
                continue;
            }
            let r = quests::rank(q, name_of);
            match groups.iter_mut().find(|(g, _)| *g == r) {
                Some((_, v)) => v.push(q),
                None => groups.push((r, vec![q])),
            }
        }
        for (g, qs) in &groups {
            ui.add_space(6.0);
            heading(
                ui,
                &pal,
                &SECTIONS[*g].to_lowercase(),
                Some(&qs.len().to_string()),
            );
            for (k, q) in qs.iter().enumerate() {
                if k > 0 {
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);
                }
                if let Some(d) = quest(
                    ui,
                    pics,
                    &pal,
                    &files,
                    q,
                    &carried,
                    &key,
                    &ticks,
                    now,
                    book.as_deref(),
                    &log,
                ) {
                    todo = Some(d);
                }
            }
            ui.add_space(10.0);
        }
        if !hidden.is_empty() {
            ui.add_space(10.0);
            heading(ui, &pal, "hidden", Some(&hidden.len().to_string()));
            for q in hidden {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(q.name())
                            .font(draw::text(13.0))
                            .color(pal.ink),
                    );
                    if widgets::chips(ui, &pal, &["Show"], 1).is_some() {
                        todo = Some(Do::Flag(hidden_key(q), false));
                    }
                });
                ui.add_space(4.0);
            }
        }
    });
    let ticks_file = dir.join("tinker-ticks.txt");
    if let Some((_, _, _, t)) = app.ui_state.quests.as_mut() {
        match todo {
            Some(Do::Toggle(q, i)) => t.toggle(&ticks_file, &q, i),
            Some(Do::Flag(k, on)) => t.set_flag(&ticks_file, &k, on),
            Some(Do::Hide(qk)) => {
                t.set_flag(&ticks_file, &format!("{qk}#hide"), true);
                t.set_flag(&ticks_file, &format!("{qk}#pin"), false);
            }
            None => {}
        }
    }
}

/// Where an item drops: the dungeons from the Collection, and where it's dropped for you (most often first).
fn farm_where(
    id: i32,
    name: &str,
    book: Option<&wbp_app::collection::Book>,
    log: &[wbp_core::lootlog::Entry],
) -> String {
    let mut out = String::new();
    if let Some(it) = book.and_then(|b| b.by_name(name)) {
        let mut places: Vec<&String> = Vec::new();
        for p in &it.places {
            if !places.contains(&p) {
                places.push(p);
            }
        }
        if !places.is_empty() {
            let show = places.len().min(5);
            out = places[..show]
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            if places.len() > show {
                out += &format!(" and {} more", places.len() - show);
            }
        }
    }
    let mut mine: Vec<(String, usize)> = Vec::new();
    for e in log
        .iter()
        .filter(|e| e.items.contains(&id) && !e.map.is_empty())
    {
        let l = wbp_core::runlog::label(&e.map);
        match mine.iter_mut().find(|(m, _)| *m == l) {
            Some((_, n)) => *n += 1,
            None => mine.push((l, 1)),
        }
    }
    if !mine.is_empty() {
        mine.sort_by_key(|m| std::cmp::Reverse(m.1));
        let y: Vec<String> = mine
            .iter()
            .take(3)
            .map(|(m, n)| {
                if *n > 1 {
                    format!("{m} ×{n}")
                } else {
                    m.clone()
                }
            })
            .collect();
        if !out.is_empty() {
            out += "  ·  ";
        }
        out += &format!("you've had it drop in {}", y.join(", "));
    }
    if out.is_empty() {
        out = "not a dungeon drop the puppy knows of (it may come from enemies anywhere, a shop or a chest)".into();
    }
    out
}

/// Items in boxes: green-edged when you carry it, struck through when crossed off; gives the box clicked.
fn strip(
    ui: &mut egui::Ui,
    pics: &mut draw::Pictures,
    pal: &Palette,
    files: &crate::me::Files,
    ids: &[i32],
    marks: Option<(&[bool], &[bool])>,
) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (k, &id) in ids.iter().enumerate() {
            let sense = if marks.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(44.0), sense);
            let (have, crossed) = marks.map_or((false, false), |(h, c)| (h[k], c[k]));
            let p = ui.painter();
            p.rect_filled(
                r,
                draw::rr(12.0),
                if have || crossed {
                    pal.mint_soft
                } else {
                    pal.lav_soft
                },
            );
            let edge = if have {
                Stroke::new(2.5, pal.mint_ink)
            } else {
                Stroke::new(1.0, pal.line)
            };
            p.rect_stroke(r.shrink(1.0), draw::rr(11.0), edge, StrokeKind::Middle);
            if !crate::fights::sprite(
                ui,
                pics,
                files,
                id,
                r.shrink(7.0),
                if crossed { 110 } else { 255 },
            ) {
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "?",
                    draw::bold(12.0),
                    pal.muted,
                );
            }
            if crossed {
                ui.painter().line_segment(
                    [
                        r.left_bottom() + Vec2::new(8.0, -8.0),
                        r.right_top() + Vec2::new(-8.0, 8.0),
                    ],
                    Stroke::new(2.5, pal.pink_ink),
                );
            }
            let tip = item_name(files, id);
            let resp = resp.on_hover_text(if marks.is_some() {
                format!("{tip} (click to cross it off)")
            } else {
                tip
            });
            if resp.clicked() {
                clicked = Some(k);
            }
        }
    });
    clicked
}

#[allow(clippy::too_many_arguments)]
fn quest(
    ui: &mut egui::Ui,
    pics: &mut draw::Pictures,
    pal: &Palette,
    files: &crate::me::Files,
    q: &Quest,
    carried: &[i32],
    account: &str,
    ticks: &Ticks,
    now: i64,
    book: Option<&wbp_app::collection::Book>,
    log: &[wbp_core::lootlog::Entry],
) -> Option<Do> {
    let mut todo = None;
    let qk = format!("{account}/{}", q.key());
    let ready = !q.completed && quests::ready(q, carried, account, ticks);
    ui.horizontal_wrapped(|ui| {
        let tail = if q.completed {
            "   (done)"
        } else if ready {
            "   (ready to hand in!)"
        } else {
            ""
        };
        ui.label(
            RichText::new(format!("{}{tail}", q.name()))
                .font(draw::bold(14.0))
                .color(if q.completed || ready {
                    pal.mint_ink
                } else {
                    pal.ink
                }),
        );
        let pinned = ticks.flag(&format!("{qk}#pin"));
        if widgets::chips(
            ui,
            pal,
            &[if pinned {
                "Unpin from overlay"
            } else {
                "Pin to overlay"
            }],
            1,
        )
        .is_some()
        {
            todo = Some(Do::Flag(format!("{qk}#pin"), !pinned));
        }
        if widgets::chips(ui, pal, &["Hide"], 1).is_some() {
            todo = Some(Do::Hide(qk.clone()));
        }
    });
    let ends = quests::ends(q, now);
    if ends > 0 && quests::rank(q, |id| item_name(files, id)) > 1 {
        ui.label(
            RichText::new(format!("Ends in {}", quests::countdown(ends - now)))
                .font(draw::bold(12.0))
                .color(pal.muted),
        );
    }
    if let Some(d) = q
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        ui.add_space(2.0);
        ui.label(RichText::new(d).font(draw::text(12.5)).color(pal.ink));
    }
    let req = q.requirements.clone().unwrap_or_default();
    let req: Vec<(usize, i32)> = req
        .into_iter()
        .enumerate()
        .filter(|(_, id)| *id > 0)
        .collect();
    if !req.is_empty() {
        let mut pool = carried.to_vec();
        let mut have = Vec::new();
        let mut crossed = Vec::new();
        for &(i, id) in &req {
            let h = match pool.iter().position(|&c| c == id) {
                Some(k) => {
                    pool.remove(k);
                    true
                }
                None => false,
            };
            have.push(h);
            crossed.push(ticks.has(&qk, i));
        }
        let done = have
            .iter()
            .zip(&crossed)
            .filter(|(h, c)| **h || **c)
            .count();
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!(
                "Bring  ({done} of {} done, click a box to cross it off)",
                req.len()
            ))
            .font(draw::bold(12.5))
            .color(pal.ink),
        );
        ui.add_space(4.0);
        let ids: Vec<i32> = req.iter().map(|r| r.1).collect();
        if let Some(k) = strip(ui, pics, pal, files, &ids, Some((&have, &crossed))) {
            todo = Some(Do::Toggle(qk.clone(), req[k].0));
        }
        ui.add_space(4.0);
        widgets::hint(
            ui,
            pal,
            &ids.iter()
                .map(|&id| item_name(files, id))
                .collect::<Vec<_>>()
                .join(", "),
        );
        let mut missing: Vec<i32> = Vec::new();
        for (k, &(_, id)) in req.iter().enumerate() {
            if !have[k] && !crossed[k] && !missing.contains(&id) {
                missing.push(id);
            }
        }
        if !missing.is_empty() && !q.completed {
            ui.add_space(8.0);
            ui.label(
                RichText::new("Where to farm it")
                    .font(draw::bold(12.5))
                    .color(pal.ink),
            );
            ui.add_space(3.0);
            for id in missing {
                let n = item_name(files, id);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(
                        RichText::new(format!("{n}:"))
                            .font(draw::bold(12.0))
                            .color(pal.ink),
                    );
                    ui.label(
                        RichText::new(farm_where(id, &n, book, log))
                            .font(draw::text(12.0))
                            .color(pal.ink),
                    );
                });
            }
        }
    }
    let rew = q.rewards();
    if !rew.is_empty() {
        ui.add_space(8.0);
        ui.label(
            RichText::new(if q.item_of_choice {
                "Reward  (pick one)"
            } else {
                "Reward"
            })
            .font(draw::bold(12.5))
            .color(pal.ink),
        );
        ui.add_space(4.0);
        strip(ui, pics, pal, files, &rew, None);
        ui.add_space(4.0);
        widgets::hint(
            ui,
            pal,
            &rew.iter()
                .map(|&id| item_name(files, id))
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    todo
}
