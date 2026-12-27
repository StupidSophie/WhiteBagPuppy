//! The UPE contest's guild rank from Biscuit (Java `UpeRank` and `askUpeRankLater`), and the mini UPE window
//! (Java `UpeMini`): a small always-on-top box with your contest total and the last item that scored. Drag it
//! anywhere (it remembers where); the × hides it. Turned on and off on the UPE tab ("upe.mini"); it can always show,
//! show for a few seconds when points go up ("timed"), or tuck into a thin tab at the side until you hover it
//! ("hover").

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use wbp_app::upe_rank::{Info, Season};

use crate::app::PupApp;
use crate::draw;

/// What Biscuit last said about the contest character, and when the pup asked.
#[derive(Debug, Default)]
pub struct Rank {
    pub for_name: String,
    pub info: Option<Info>,
    pub season: Option<Season>,
    asked: Option<Instant>,
    due: Option<Instant>,
    busy: bool,
    /// Biscuit's total for the run, for the engine to take (total, character)
    take: Option<(i32, i32)>,
    /// what the window last saw: the pup's own total and the contest character
    seen: Option<(i32, i32)>,
}

pub type RankHandle = Arc<Mutex<Rank>>;

/// The contest as the shared settings have it.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub on: bool,
    pub char_id: i32,
    pub name: String,
    pub cls: String,
    pub total: i32,
    pub died_to: Option<String>,
}

impl Run {
    pub fn of(s: &wbp_app::Settings) -> Run {
        Run {
            on: s.flag("contest.on", false),
            char_id: s
                .get("contest.charId")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(-1),
            name: s.get_or("contest.name", "").to_string(),
            cls: s.get_or("contest.class", "").to_string(),
            total: s
                .get("contest.total")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0),
            died_to: s.get("contest.diedTo").map(String::from),
        }
    }

    /// "Wizard Sophie #7" (Java `Contest.who`).
    pub fn who(&self) -> String {
        format!(
            "{}{} #{}",
            if self.cls.is_empty() {
                "character"
            } else {
                &self.cls
            },
            if self.name.is_empty() {
                String::new()
            } else {
                format!(" {}", self.name)
            },
            self.char_id
        )
    }

    pub fn playing(&self) -> bool {
        self.on && self.char_id >= 0
    }
}

/// Biscuit's answer for this run, if it has scored it (Java `Contest.biscuit`).
pub fn biscuit(app: &PupApp, run: &Run) -> Option<Info> {
    if !run.playing() {
        return None;
    }
    let r = app.ui_state.upe_rank.lock().ok()?;
    r.info
        .clone()
        .filter(|i| r.for_name.eq_ignore_ascii_case(&run.name) && i.scored(run.char_id))
}

/// The latest answer for the contest character, scored or not.
pub fn latest(app: &PupApp, run: &Run) -> Option<Info> {
    let r = app.ui_state.upe_rank.lock().ok()?;
    r.info
        .clone()
        .filter(|_| r.for_name.eq_ignore_ascii_case(&run.name))
}

/// The score to show: Biscuit's when it has one for this run, else the pup's own.
pub fn shown_total(app: &PupApp, run: &Run) -> i32 {
    biscuit(app, run).map_or(run.total, |i| i.total)
}

pub fn biscuit_link(s: &wbp_app::Settings) -> Option<String> {
    let h: std::collections::HashMap<String, String> =
        s.map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    wbp_post::links::biscuit_link_in(&h)
}

/// Every frame: asks Biscuit about every two minutes (and soon after a pick or a post), and hands its total to the
/// engine when the pup's own has drifted (only the pup doing the posting keeps the count).
pub fn tick(app: &mut PupApp) {
    let run = Run::of(&app.settings);
    let handle = app.ui_state.upe_rank.clone();
    let Ok(mut r) = handle.lock() else { return };
    // a new pick: ask soon (after it's saved); a total that went up: ask once Biscuit has read the post
    let now = (run.total, run.char_id);
    match r.seen {
        Some((_, c)) if c != run.char_id => {
            r.due = Some(Instant::now() + Duration::from_millis(1500))
        }
        Some((t, _)) if run.total > t => r.due = Some(Instant::now() + Duration::from_secs(10)),
        _ => {}
    }
    r.seen = Some(now);
    if let Some((t, c)) = r.take.take() {
        if crate::live::keeps_logs(&app.settings) && c == run.char_id {
            drop(r);
            app.ask(crate::live::Cmd::UpeBiscuitTotal(t, c));
            return;
        }
    }
    if !run.playing() || run.name.is_empty() || r.busy || app.replay.is_some() {
        return;
    }
    let Some(link) = biscuit_link(&app.settings) else {
        return;
    };
    let due = match (r.asked, r.due) {
        (None, _) => true,
        (_, Some(d)) if Instant::now() >= d => true,
        (Some(a), _) => a.elapsed() >= Duration::from_secs(120),
    };
    if !due {
        return;
    }
    let Some(url) = wbp_app::upe_rank::url(&link, &run.name) else {
        return;
    };
    r.busy = true;
    r.asked = Some(Instant::now());
    r.due = None;
    drop(r);
    let ctx = app.ctx();
    let (name, char_id) = (run.name.clone(), run.char_id);
    std::thread::spawn(move || {
        let got = ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set(
                "User-Agent",
                &format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION")),
            )
            .call()
            .ok()
            .filter(|res| res.status() == 200)
            .and_then(|res| res.into_string().ok())
            .and_then(|b| wbp_app::upe_rank::parse(&b));
        if let Ok(mut r) = handle.lock() {
            r.busy = false;
            // an older Biscuit, or it's down: the tile just says so
            if let Some((info, season)) = got {
                if let Some(s) = season {
                    r.season = Some(s);
                }
                let open = r.season.as_ref().is_none_or(|s| s.open);
                if info.rank > 0 && info.char_id >= 0 && info.char_id == char_id && open {
                    r.take = Some((info.total, char_id));
                }
                r.info = Some(info);
                r.for_name = name;
            }
        }
        ctx.request_repaint();
    });
}

// ------------------------------------------------------------------------------------------------ the window

const W: f32 = 260.0;
const H: f32 = 92.0;
const TAB: f32 = 18.0;
const FADE_MS: u128 = 450;

/// The mini window's own state.
#[derive(Debug, Default)]
pub struct Mini {
    last_total: Option<i32>,
    visible_until: Option<Instant>,
    fade_from: Option<Instant>,
    expanded: bool,
    placed: bool,
    started: bool,
}

fn mode(app: &PupApp) -> &'static str {
    match app.settings.get_or("upe.mini.display", "always") {
        "timed" => "timed",
        "hover" => "hover",
        _ => "always",
    }
}

pub fn seconds(app: &PupApp) -> u64 {
    app.settings
        .get("upe.mini.seconds")
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(5)
        .clamp(1, 60)
}

/// The text colour of all three lines ("upe.mini.fontColor", "#F4EEFB").
pub fn font_colour(app: &PupApp) -> Color32 {
    let v = app.settings.get_or("upe.mini.fontColor", "#F4EEFB");
    u32::from_str_radix(v.trim().trim_start_matches('#'), 16)
        .ok()
        .filter(|_| v.trim().len() == 7)
        .map_or(Color32::from_rgb(0xF4, 0xEE, 0xFB), crate::theme::rgb)
}

/// What the box shows (Java `UpeMini.text`).
fn text(app: &mut PupApp, run: &Run) -> [String; 3] {
    if !run.on {
        return [
            "UPE contest".into(),
            "off".into(),
            "tick Contest mode on the UPE tab".into(),
        ];
    }
    if run.char_id < 0 {
        return match &run.died_to {
            Some(d) => [
                format!(
                    "UPE  ·  RIP{}",
                    if d.is_empty() {
                        String::new()
                    } else {
                        format!(" to {d}")
                    }
                ),
                format!("{} points", run.total),
                "pick your next character on the UPE tab".into(),
            ],
            None => [
                "UPE contest".into(),
                "no character yet".into(),
                "pick one on the UPE tab".into(),
            ],
        };
    }
    let file = crate::live::data_dir(&app.settings).join("upe-contest.txt");
    let mut c = std::mem::take(&mut app.ui_state.upe_last);
    let last = c
        .get(app.state.files_version, "", Duration::from_secs(3), || {
            let lines: Vec<String> = std::fs::read(&file)
                .map(|b| {
                    String::from_utf8_lossy(&b)
                        .lines()
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            wbp_upe::contest::last_of(&lines, &|_| false)
        })
        .to_string();
    app.ui_state.upe_last = c;
    [
        format!("UPE  ·  {}", run.who()),
        format!(
            "{} {}",
            run.total,
            if run.total == 1 { "point" } else { "points" }
        ),
        if last.is_empty() {
            "nothing scored yet".into()
        } else {
            format!("last: {last}")
        },
    ]
}

fn turn_off(app: &mut PupApp) {
    app.settings.set("upe.mini", "false");
    app.save_settings();
}

pub fn show(app: &mut PupApp, ctx: &egui::Context) {
    if app.settings.get_or("upe.mini", "false") != "true" {
        app.ui_state.upe_mini = Mini::default();
        return;
    }
    let run = Run::of(&app.settings);
    let lines = text(app, &run);
    let mode = mode(app);
    let secs = seconds(app);
    let now_total = run.total.max(shown_total(app, &run));
    let m = &mut app.ui_state.upe_mini;
    // points went up: out for a few seconds (timed, and auto-hide too, which then tucks back)
    if !m.started {
        m.started = true;
        if mode == "timed" {
            m.visible_until = Some(Instant::now() + Duration::from_secs(secs));
        }
    }
    if m.last_total.is_some_and(|t| now_total > t) && mode != "always" {
        m.visible_until = Some(Instant::now() + Duration::from_secs(secs));
        m.fade_from = None;
    }
    m.last_total = Some(now_total);
    let out = m.visible_until.is_some_and(|t| Instant::now() < t);
    let mut alpha = 1.0f32;
    if mode == "timed" && !out {
        let f = *m.fade_from.get_or_insert_with(Instant::now);
        let gone = f.elapsed().as_millis();
        if gone >= FADE_MS || m.visible_until.is_none() {
            return; // hidden until points go up
        }
        alpha = 1.0 - gone as f32 / FADE_MS as f32;
    }
    if mode == "timed" && out {
        m.fade_from = None;
    }
    let full = mode != "hover" || m.expanded || out;
    ctx.request_repaint_after(Duration::from_millis(if alpha < 1.0 { 30 } else { 500 }));
    if alpha < 1.0 || (mode == "hover") {
        ctx.request_repaint_after(Duration::from_millis(60));
    }
    let see = app.settings.get_or("upe.mini.transparent", "false") == "true";
    let alpha = alpha * if see { 0.72 } else { 1.0 };
    let saved = (
        app.settings
            .get("upe.mini.x")
            .and_then(|v| v.trim().parse::<i32>().ok()),
        app.settings
            .get("upe.mini.y")
            .and_then(|v| v.trim().parse::<i32>().ok()),
    );
    let base = match saved {
        (Some(x), Some(y)) => Pos2::new(x as f32, y as f32),
        _ => {
            let screen = ctx
                .input(|i| i.viewport().monitor_size)
                .unwrap_or(Vec2::new(1280.0, 800.0));
            Pos2::new(screen.x - 290.0, 40.0)
        }
    };
    let size = if full {
        Vec2::new(W, H)
    } else {
        Vec2::new(TAB, H)
    };
    let pos = if full {
        base
    } else {
        base + Vec2::new(W - TAB, 0.0)
    };
    if ctx.embed_viewports() {
        // a screenshot: drawn on the window
        egui::Area::new(egui::Id::NULL.with("mini upe preview"))
            .fixed_pos(Pos2::new(ctx.content_rect().right() - W - 30.0, 120.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(W, H), Sense::hover());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                draw(app, &mut child, &lines, true, alpha);
            });
        return;
    }
    let b = egui::ViewportBuilder::default()
        .with_title("Mini UPE")
        .with_decorations(false)
        .with_always_on_top()
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size(size)
        .with_min_inner_size(size)
        .with_max_inner_size(size)
        .with_position(pos);
    let id = egui::ViewportId::from_hash_of("mini upe");
    ctx.show_viewport_immediate(id, b, |ui, _class| {
        let vctx = ui.ctx().clone();
        if vctx.input(|i| i.viewport().close_requested()) {
            turn_off(app);
            return;
        }
        // tucked into the tab: out while the pointer is over it, back when it leaves
        let hovered = vctx.input(|i| i.pointer.hover_pos().is_some());
        if mode == "hover" {
            app.ui_state.upe_mini.expanded = hovered;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| draw(app, ui, &lines, full, alpha));
        if !full {
            return;
        }
        let at = vctx.input(|i| i.viewport().outer_rect.map(|r| r.min));
        let down = vctx.input(|i| i.pointer.any_down());
        if let (Some(at), false) = (at, down) {
            let here = (Some(at.x.round() as i32), Some(at.y.round() as i32));
            if here != saved && app.ui_state.upe_mini.placed {
                app.settings
                    .set("upe.mini.x", (at.x.round() as i32).to_string());
                app.settings
                    .set("upe.mini.y", (at.y.round() as i32).to_string());
                app.save_settings();
            }
            app.ui_state.upe_mini.placed = true;
        }
    });
}

fn draw(app: &mut PupApp, ui: &mut egui::Ui, lines: &[String; 3], full: bool, alpha: f32) {
    let o = ui.max_rect().min;
    let whole = Rect::from_min_size(o, ui.max_rect().size());
    let a = |c: Color32| c.gamma_multiply(alpha);
    let p = ui.painter().clone();
    // the mini overlay's dark plum glass card
    p.rect(
        whole.shrink(0.5),
        egui::CornerRadius::same(6),
        a(Color32::from_rgba_unmultiplied(0x24, 0x1D, 0x2E, 242)),
        Stroke::new(
            1.0,
            a(Color32::from_rgba_unmultiplied(
                255,
                255,
                255,
                if full { 34 } else { 55 },
            )),
        ),
        egui::StrokeKind::Inside,
    );
    if !full {
        p.text(
            whole.center(),
            Align2::CENTER_CENTER,
            "‹",
            draw::bold(11.0),
            a(Color32::from_rgb(0xFF, 0x8F, 0xC0)),
        );
        return;
    }
    let resp = ui.interact(
        whole,
        ui.scope_id().with("mini upe drag"),
        Sense::click_and_drag(),
    );
    if resp.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    let colour = a(font_colour(app));
    p.text(
        o + Vec2::new(10.0, 15.0),
        Align2::LEFT_CENTER,
        &lines[0],
        draw::bold(12.0),
        colour,
    );
    p.text(
        o + Vec2::new(10.0, 45.0),
        Align2::LEFT_CENTER,
        &lines[1],
        draw::bold(20.0),
        colour,
    );
    p.text(
        o + Vec2::new(10.0, 76.0),
        Align2::LEFT_CENTER,
        &lines[2],
        draw::text(12.0),
        colour,
    );
    let close =
        Rect::from_center_size(o + Vec2::new(whole.width() - 14.0, 14.0), Vec2::splat(18.0));
    let c = ui
        .interact(close, ui.scope_id().with("mini upe close"), Sense::click())
        .on_hover_text("Hide (turn it back on in the UPE tab)");
    p.text(
        close.center(),
        Align2::CENTER_CENTER,
        "×",
        draw::bold(13.0),
        a(Color32::from_rgb(0xF4, 0xEE, 0xFB)),
    );
    if c.clicked() {
        turn_off(app);
    }
}
