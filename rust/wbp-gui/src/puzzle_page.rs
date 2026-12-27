//! Fights > Puzzle (Java `PuzzlePage`): the Shatters' Puzzle Room (nine towers, make them all green) with the towers
//! to shoot marked. The pup reads the board in game; you can set it by hand, follow along shot by shot, or practise.

use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use wbp_core::puzzle::{self, PLACES, SOLVED};

use crate::app::PupApp;
use crate::draw;
use crate::theme::rgb;
use crate::widgets;

/// The page's board and counters.
#[derive(Debug, Default, Clone)]
pub struct Puzzle {
    /// bit i set: tower i is green
    pub board: u16,
    /// 0: a click sets a tower's colour; 1: a click shoots it
    pub mode: usize,
    pub from_game: bool,
    pub seen_at: i64,
    /// in game: the fewest shots needed when the board was first seen, and shots since
    game_min: Option<u32>,
    game_shots: u32,
    /// practice
    practice_min: Option<u32>,
    practice_shots: u32,
    /// the towers' object types (green, red) for their pictures, from the game or puzzle-towers.txt
    pub types: (Option<i32>, Option<i32>),
    loaded: bool,
}

fn events_file(app: &PupApp) -> std::path::PathBuf {
    crate::live::data_dir(&app.settings).join("badge-events.txt")
}

fn key(app: &PupApp) -> String {
    app.state.here().map(|w| w.key.clone()).unwrap_or_default()
}

/// The pup read the board in game (Java `boardSeen`): it follows along shot by shot and counts solves.
pub fn seen(app: &mut PupApp, green: u16, types: (Option<i32>, Option<i32>)) {
    let k = key(app);
    let events = events_file(app);
    // the solves count for badges only in the pup keeping the logs, so running both doesn't count one twice
    let counts = crate::live::keeps_logs(&app.settings);
    let dir = crate::live::data_dir(&app.settings);
    let p = &mut app.ui_state.puzzle;
    if green != SOLVED {
        if !p.from_game || p.game_min.is_none() || p.board == SOLVED {
            p.game_min = Some(puzzle::solve(green).count_ones());
            p.game_shots = 0;
        } else {
            p.game_shots += 1;
        }
    } else if let (true, true, Some(min)) = (p.from_game, p.board != SOLVED, p.game_min) {
        p.game_shots += 1;
        if counts {
            let now = chrono::Utc::now().timestamp();
            wbp_app::badges::note(&events, &k, "puzzle", now);
            if p.game_shots <= min {
                wbp_app::badges::note(&events, &k, "puzzle-perfect", now);
            }
        }
        p.game_min = None;
    }
    p.board = green;
    p.from_game = true;
    p.seen_at = chrono::Utc::now().timestamp_millis();
    // remember the towers' pictures (puzzle-towers.txt, shared with the Java pup)
    let before = p.types;
    p.types = (types.0.or(p.types.0), types.1.or(p.types.1));
    if p.types != before {
        if let (Some(g), Some(r)) = p.types {
            let _ = std::fs::write(
                dir.join("puzzle-towers.txt"),
                format!("green={g}\nred={r}\n"),
            );
        }
    }
    app.ui_state.badges = None;
}

fn load_types(app: &mut PupApp) {
    if app.ui_state.puzzle.loaded {
        return;
    }
    app.ui_state.puzzle.loaded = true;
    let f = crate::live::data_dir(&app.settings).join("puzzle-towers.txt");
    for l in std::fs::read_to_string(f).unwrap_or_default().lines() {
        let Some((k, v)) = l.split_once('=') else {
            continue;
        };
        let v = v.trim().parse::<i32>().ok();
        match k.trim() {
            "green" if app.ui_state.puzzle.types.0.is_none() => app.ui_state.puzzle.types.0 = v,
            "red" if app.ui_state.puzzle.types.1.is_none() => app.ui_state.puzzle.types.1 = v,
            _ => {}
        }
    }
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    load_types(app);
    let pal = app.pal;
    let w = ui.available_width();
    let files = app.files.clone();
    let k = key(app);
    let ev = events_file(app);
    let events = app.ui_state.puzzle_events.get(
        app.state.files_version,
        "",
        std::time::Duration::from_secs(5),
        || wbp_app::badges::read_events(&ev),
    );
    let mut practice_done: Option<bool> = None;
    widgets::card(ui, &pal, w, true, |ui| {
        let p = &mut app.ui_state.puzzle;
        ui.horizontal(|ui| {
            let r = ui.label(
                RichText::new("SHATTERS PUZZLE")
                    .font(draw::heavy(15.0))
                    .color(pal.ink),
            );
            crate::search::note(ui, r.rect, "shatters puzzle", false);
            if p.from_game {
                widgets::hint(ui, &pal, "Read from the game");
            }
        });
        ui.add_space(6.0);
        widgets::hint(ui, &pal, "In The Shatters' Puzzle Room, shooting a tower flips it and the towers next to it (above, below, left and right). Make all nine green to open the way. Set the towers below to match the game, and the list beside them says which to shoot.");
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if let Some(i) = widgets::segments(
                ui,
                &pal,
                &["Click to set colours", "Click to shoot"],
                p.mode,
            ) {
                p.mode = i;
            }
            ui.add_space(12.0);
            if widgets::chips(ui, &pal, &["All red"], 1).is_some() {
                p.board = 0;
                p.from_game = false;
            }
            if widgets::chips(ui, &pal, &["Random practice"], 1).is_some() {
                // a random board that can be solved: shoot a few random towers from all green
                let mut b = SOLVED;
                while b == SOLVED {
                    let bits: u16 = rand_bits();
                    b = (0..9)
                        .filter(|i| bits >> i & 1 != 0)
                        .fold(SOLVED, puzzle::shoot);
                }
                p.board = b;
                p.from_game = false;
                p.mode = 1;
                p.practice_min = Some(puzzle::solve(b).count_ones());
                p.practice_shots = 0;
            }
        });
        ui.add_space(14.0);
        let shots = puzzle::solve(p.board);
        ui.horizontal_top(|ui| {
            // the nine towers
            let (cell, gap) = (84.0, 12.0);
            let (r, resp) =
                ui.allocate_exact_size(Vec2::splat(cell * 3.0 + gap * 2.0), Sense::click());
            for i in 0..9 {
                let at =
                    r.min + Vec2::new((i % 3) as f32 * (cell + gap), (i / 3) as f32 * (cell + gap));
                let c = Rect::from_min_size(at, Vec2::splat(cell));
                let green = p.board >> i & 1 != 0;
                let (fill, edge) = if green {
                    (rgb(0x5FD08A), rgb(0x2F9E5E))
                } else {
                    (rgb(0xF0707A), rgb(0xC2434F))
                };
                let painter = ui.painter();
                painter.rect_filled(
                    c.translate(Vec2::new(0.0, 4.0)),
                    draw::rr(9.0),
                    egui::Color32::from_black_alpha(30),
                );
                painter.rect_filled(
                    c,
                    draw::rr(9.0),
                    draw::lerp(egui::Color32::WHITE, fill, 0.25),
                );
                painter.rect_stroke(
                    c.shrink(1.5),
                    draw::rr(8.0),
                    Stroke::new(3.0, edge),
                    StrokeKind::Middle,
                );
                let t = if green { p.types.0 } else { p.types.1 };
                let drawn = t.is_some_and(|t| {
                    crate::fights::sprite(
                        ui,
                        &mut app.pics,
                        &files,
                        t,
                        Rect::from_center_size(c.center(), Vec2::splat(56.0)),
                        255,
                    )
                });
                if !drawn {
                    // a little drawn tower
                    let cx = c.center().x;
                    let painter = ui.painter();
                    painter.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(cx - 18.0, c.bottom() - 22.0),
                            Vec2::new(36.0, 10.0),
                        ),
                        draw::rr(2.0),
                        edge,
                    );
                    let body = Rect::from_min_size(
                        Pos2::new(cx - 11.0, c.top() + 24.0),
                        Vec2::new(22.0, cell - 44.0),
                    );
                    painter.rect_filled(body, draw::rr(3.0), fill);
                    painter.rect_stroke(
                        body,
                        draw::rr(3.0),
                        Stroke::new(2.0, edge),
                        StrokeKind::Middle,
                    );
                    let eye = Pos2::new(cx, c.top() + 20.0);
                    painter.circle_filled(eye, 8.0, egui::Color32::WHITE);
                    painter.circle_stroke(eye, 8.0, Stroke::new(2.0, edge));
                    painter.circle_filled(eye, 4.0, fill);
                }
                // the towers to shoot: a ring
                if shots >> i & 1 != 0 && p.board != SOLVED {
                    ui.painter().text(
                        c.right_top() + Vec2::new(-10.0, 10.0),
                        Align2::CENTER_CENTER,
                        "●",
                        draw::bold(14.0),
                        pal.ink,
                    );
                }
            }
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let d = pos - r.min;
                    let (col, row) = ((d.x / (cell + gap)) as usize, (d.y / (cell + gap)) as usize);
                    let inside = d.x % (cell + gap) < cell && d.y % (cell + gap) < cell;
                    if col < 3 && row < 3 && inside {
                        let i = row * 3 + col;
                        if p.mode == 0 {
                            p.board ^= 1 << i;
                            p.from_game = false;
                            p.practice_min = None; // changed by hand: not a practice run any more
                        } else {
                            p.board = puzzle::shoot(p.board, i);
                            if let Some(min) = p.practice_min {
                                p.practice_shots += 1;
                                if p.board == SOLVED {
                                    practice_done = Some(p.practice_shots <= min);
                                    p.practice_min = None;
                                }
                            }
                        }
                    }
                }
            }
            ui.add_space(24.0);
            ui.vertical(|ui| {
                if p.board == SOLVED {
                    ui.label(
                        RichText::new("All green! The way is open.")
                            .font(draw::bold(18.0))
                            .color(pal.ink),
                    );
                    return;
                }
                let n = shots.count_ones();
                ui.label(
                    RichText::new(format!(
                        "Shoot {n} {}:",
                        if n == 1 { "tower" } else { "towers" }
                    ))
                    .font(draw::bold(18.0))
                    .color(pal.ink),
                );
                ui.add_space(6.0);
                for i in (0..9).filter(|i| shots >> i & 1 != 0) {
                    ui.label(
                        RichText::new(format!("•  {}", PLACES[i]))
                            .font(draw::text(14.0))
                            .color(pal.ink),
                    );
                }
                ui.add_space(8.0);
                widgets::hint(ui, &pal, "Any order works. Each tower once.");
            });
        });
        ui.add_space(14.0);
        // the puzzle log
        let count = |e: &str| wbp_app::badges::count(&events, &k, e);
        let (practice, practice_perfect) = (count("practice"), count("practice-perfect"));
        let (game, game_perfect) = (count("puzzle"), count("puzzle-perfect"));
        ui.label(
            RichText::new("PUZZLE LOG")
                .font(draw::heavy(15.0))
                .color(pal.ink),
        );
        ui.add_space(8.0);
        let bw = ui.available_width();
        for (what, n, perfect) in [
            ("Practice puzzles solved", practice, practice_perfect),
            ("Solved in game", game, game_perfect),
        ] {
            ui.horizontal(|ui| {
                ui.label(RichText::new(what).font(draw::bold(12.5)).color(pal.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{n} solved, {perfect} perfect"))
                            .font(draw::bold(12.0))
                            .color(pal.muted),
                    );
                });
            });
            let (r, _) = ui.allocate_exact_size(Vec2::new(bw, 8.0), Sense::hover());
            ui.painter().rect_filled(r, draw::rr(4.0), pal.line);
            if n > 0 && perfect > 0 {
                let f = perfect as f32 / n as f32;
                ui.painter().rect_filled(
                    Rect::from_min_size(r.min, Vec2::new((bw * f).max(8.0), 8.0)),
                    draw::rr(4.0),
                    pal.pink,
                );
            }
            ui.add_space(8.0);
        }
        widgets::hint(ui, &pal, "A perfect solve uses the fewest shots possible. The bars show how many of your solves were perfect.");
        ui.add_space(14.0);
        if p.from_game {
            let at = chrono::DateTime::from_timestamp_millis(p.seen_at)
                .map(|t| {
                    t.with_timezone(&chrono::Local)
                        .format("%-I:%M:%S %p")
                        .to_string()
                })
                .unwrap_or_default();
            widgets::hint(ui, &pal, &format!("The pup read this board from the game at {at}. It follows along as you shoot. Click a tower to correct it if it's wrong."));
        } else {
            widgets::hint(ui, &pal, "When you're in the Puzzle Room, the pup tries to read the towers from the game by itself. If the board doesn't fill in, set it by hand.");
        }
    });
    if let Some(perfect) = practice_done {
        let f = events_file(app);
        let now = chrono::Utc::now().timestamp();
        wbp_app::badges::note(&f, &k, "practice", now);
        if perfect {
            wbp_app::badges::note(&f, &k, "practice-perfect", now);
        }
        app.ui_state.badges = None;
        app.state.files_version += 1; // the puzzle log counts it straight away
    }
}

/// Nine random bits (no dependency needed: the clock's nanoseconds, mixed).
fn rand_bits() -> u16 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let mut x = t ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x & 0x1FF) as u16
}
