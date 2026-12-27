//! The sleek looks (Java 2.34.71, `SleekNav` and `SleekHome`): their navigation in place of the pup's sidebar, and
//! their own Home page. Midnight has a slim sidebar with the name and version, a search box, each page with its
//! new-things count, and the watching status at the bottom; its Home has a strip of today's numbers, the Activity
//! list with filters, and a column with the bags you watch, the UPE and your cooldowns. Mono has a bar across the
//! top with the pages as pills; its Home has big thin numbers, a quiet Latest list with times down the side, and the
//! same column as pills and rules. The diary stays underneath.

use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::pup_art::{Ears, Face, Tail};
use crate::sidebar::{Page, TABS};
use crate::state::{ActivityKind, State};
use crate::theme::{Look, Palette};
use wbp_core::bags::BagKind;

const GREEN: Color32 = Color32::from_rgb(0x3D, 0xD6, 0x8C);
const WHITE: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF4);

/// The sleek colours by their light-mode names (`Theme.c`): ink, muted, line, soft line, raised, strong.
struct Ink {
    ink: Color32,
    muted: Color32,
    muted_up: Color32,
    line: Color32,
    soft: Color32,
    raised: Color32,
    strong: Color32,
    page: Color32,
}

fn ink(pal: &Palette) -> Ink {
    let c = |x: u32| crate::theme::sleek(x, pal.look);
    let muted = c(0x7C7196);
    Ink {
        ink: c(0x33294A),
        muted,
        muted_up: brighter(muted),
        line: c(0xEEE8FB),
        soft: c(0xF1EBF8),
        raised: c(0xF7F4FF),
        strong: c(0xE7E0FB),
        page: pal.page,
    }
}

/// Java's `Color.brighter`.
fn brighter(c: Color32) -> Color32 {
    let up = |v: u8| ((v as f32 / 0.7).min(255.0)) as u8;
    let (r, g, b) = (c.r().max(3), c.g().max(3), c.b().max(3));
    Color32::from_rgb(up(r), up(g), up(b))
}

/// A bag or tag colour a little lighter, so it reads on the near-black.
fn brighten(rgb: u32) -> Color32 {
    let m = |v: u32| (((v & 255) * 3 + 255) / 4).min(255) as u8;
    Color32::from_rgb(m(rgb >> 16), m(rgb >> 8), m(rgb))
}

fn rgb(c: u32) -> Color32 {
    crate::theme::rgb(c)
}

fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

fn fit(p: &egui::Painter, s: &str, font: &FontId, w: f32) -> String {
    draw::fit(p, s, font, w.max(0.0))
}

fn width(p: &egui::Painter, s: &str, font: &FontId) -> f32 {
    p.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x
}

/// A clickable place: hovered, clicked.
fn hit(ui: &egui::Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug) -> egui::Response {
    let resp = ui.interact(r, ui.scope_id().with(("sleek", id)), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

// ------------------------------------------------------------------------------------------------ navigation

/// What was clicked in the navigation.
pub enum Click {
    Page(Page),
    Search,
    Watch,
}

/// The Midnight sidebar's width, or the Mono bar's height.
pub fn size(look: Look, compact: bool) -> f32 {
    match (look, compact) {
        (Look::Mono, false) => 76.0,
        (Look::Mono, true) => 60.0,
        (_, false) => 232.0,
        (_, true) => 68.0,
    }
}

/// "Sniffing" or "Asleep", and the server · map · time watching.
fn status_line(state: &State) -> String {
    let Some(since) = state.watch_since.filter(|_| state.watching()) else {
        return String::new();
    };
    let here = state.here();
    let server = here.map(|w| w.server.clone()).unwrap_or_default();
    let map = here
        .map(|w| w.map.clone())
        .filter(|m| !m.is_empty())
        .map(|m| wbp_core::runlog::label(&m))
        .unwrap_or_default();
    let s = since.elapsed().as_secs();
    let t = format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
    [server, map, t]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn awake(state: &State) -> bool {
    state.watching() || matches!(state.watch(), crate::state::Watch::Replayed { .. })
}

pub fn nav(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    area: Rect,
    compact: bool,
    unread: &[usize],
) -> Option<Click> {
    let pal = app.pal;
    ui.painter().rect_filled(area, 0.0, pal.page);
    match (pal.look, compact) {
        (Look::Mono, _) => top(app, ui, area, compact, unread),
        (_, true) => side_compact(app, ui, area, unread),
        _ => side(app, ui, area, unread),
    }
}

fn selected(app: &PupApp, page: Page) -> bool {
    app.page == page
}

fn pup_tile(app: &mut PupApp, ui: &egui::Ui, r: Rect) {
    ui.painter().rect_filled(r, draw::rr(7.0), WHITE);
    let month = chrono::Datelike::month(&chrono::Local::now());
    let mood = if awake(&app.state) {
        (Face::Open, Ears::Up, Tail::Side)
    } else {
        (Face::Closed, Ears::Down, Tail::Down)
    };
    app.pics.pup(ui, mood, month, r.shrink(3.0));
}

fn side(app: &mut PupApp, ui: &mut egui::Ui, area: Rect, unread: &[usize]) -> Option<Click> {
    let pal = app.pal;
    let k = ink(&pal);
    let (x0, y0, w, h) = (area.left(), area.top(), area.width(), area.height());
    let p = ui.painter().clone();
    p.rect_filled(
        Rect::from_min_size(Pos2::new(area.right() - 1.0, y0), Vec2::new(1.0, h)),
        0.0,
        k.line,
    );
    // the name, with the pup in a small white tile, and the version
    pup_tile(
        app,
        ui,
        Rect::from_min_size(Pos2::new(x0 + 22.0, y0 + 22.0), Vec2::splat(26.0)),
    );
    let v = wbp_core::version::shown();
    let vf = draw::text(11.0);
    let nf = draw::bold(14.0);
    let name = wbp_core::app_name::get();
    let vw = width(&p, &v, &vf);
    if 58.0 + width(&p, &name, &nf) + 10.0 + vw <= w - 14.0 {
        p.text(
            Pos2::new(x0 + 58.0, y0 + 35.0),
            Align2::LEFT_CENTER,
            &name,
            nf,
            k.ink,
        );
        p.text(
            Pos2::new(x0 + w - 14.0, y0 + 35.0),
            Align2::RIGHT_CENTER,
            &v,
            vf,
            k.muted,
        );
    } else {
        p.text(
            Pos2::new(x0 + 58.0, y0 + 28.0),
            Align2::LEFT_CENTER,
            fit(&p, &name, &nf, w - 72.0),
            nf,
            k.ink,
        );
        p.text(
            Pos2::new(x0 + 58.0, y0 + 44.0),
            Align2::LEFT_CENTER,
            &v,
            vf,
            k.muted,
        );
    }
    let mut click = None;
    // a search box that jumps to the pup's search
    let sr = Rect::from_min_size(Pos2::new(x0 + 12.0, y0 + 64.0), Vec2::new(w - 24.0, 36.0));
    let resp = hit(ui, sr, "search");
    p.rect_filled(sr, draw::rr(8.0), k.raised);
    p.rect_stroke(
        sr.shrink(0.5),
        draw::rr(8.0),
        Stroke::new(1.0, if resp.hovered() { k.strong } else { k.line }),
        egui::StrokeKind::Middle,
    );
    let f = draw::text(13.0);
    p.text(
        Pos2::new(sr.left() + 12.0, sr.center().y),
        Align2::LEFT_CENTER,
        "Search or jump to…",
        f.clone(),
        k.muted,
    );
    p.text(
        Pos2::new(sr.right() - 12.0, sr.center().y),
        Align2::RIGHT_CENTER,
        "Ctrl K",
        f,
        k.muted,
    );
    if resp.clicked() {
        click = Some(Click::Search);
    }
    // the pages, then Settings
    let mut y = y0 + 116.0;
    let items: Vec<(Page, &str, &str)> = TABS
        .iter()
        .copied()
        .chain([(Page::Settings, "Settings", "settings")])
        .collect();
    for (i, (page, label, icon)) in items.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x0 + 12.0, y), Vec2::new(w - 24.0, 36.0));
        let resp = hit(ui, r, ("page", i));
        let on = selected(app, *page);
        if on || resp.hovered() {
            p.rect_filled(
                r,
                draw::rr(8.0),
                Color32::from_white_alpha(if on { 20 } else { 9 }),
            );
        }
        let c = if on { WHITE } else { k.muted };
        app.pics.icon(
            ui,
            icon,
            Rect::from_min_size(Pos2::new(r.left() + 10.0, r.top() + 9.0), Vec2::splat(18.0)),
            c,
        );
        let lf = if on {
            draw::bold(13.5)
        } else {
            draw::text(13.5)
        };
        p.text(
            Pos2::new(r.left() + 38.0, r.center().y),
            Align2::LEFT_CENTER,
            *label,
            lf,
            if on { WHITE } else { k.muted_up },
        );
        let n = unread.get(i).copied().unwrap_or(0);
        if n > 0 {
            let t = if n > 99 {
                "99+".to_string()
            } else {
                n.to_string()
            };
            p.text(
                Pos2::new(r.right() - 10.0, r.center().y),
                Align2::RIGHT_CENTER,
                t,
                draw::text(12.0),
                k.muted,
            );
        }
        if resp.clicked() {
            click = Some(Click::Page(*page));
        }
        y += 38.0;
    }
    // the status card at the bottom
    let card = Rect::from_min_size(
        Pos2::new(x0 + 12.0, y0 + h - 62.0 - 16.0),
        Vec2::new(w - 24.0, 62.0),
    );
    let resp = hit(ui, card, "status");
    p.rect_stroke(
        card.shrink(0.5),
        draw::rr(10.0),
        Stroke::new(1.0, k.line),
        egui::StrokeKind::Middle,
    );
    let on = awake(&app.state);
    p.circle_filled(
        Pos2::new(x0 + 30.0, card.top() + 21.0),
        4.0,
        if on { GREEN } else { k.muted },
    );
    p.text(
        Pos2::new(x0 + 42.0, card.top() + 21.0),
        Align2::LEFT_CENTER,
        if on { "Sniffing" } else { "Asleep" },
        draw::bold(13.5),
        k.ink,
    );
    let line = if on {
        status_line(&app.state)
    } else {
        "Click to start watching".to_string()
    };
    let lf = draw::text(12.0);
    p.text(
        Pos2::new(x0 + 26.0, card.top() + 42.0),
        Align2::LEFT_CENTER,
        fit(&p, &line, &lf, w - 50.0),
        lf,
        k.muted,
    );
    if resp.clicked() {
        click = Some(Click::Watch);
    }
    click
}

/// The narrow sidebar: the pup, a search button, the page icons (with a dot for new things) and a status light.
fn side_compact(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    area: Rect,
    unread: &[usize],
) -> Option<Click> {
    let pal = app.pal;
    let k = ink(&pal);
    let (x0, y0, w, h) = (area.left(), area.top(), area.width(), area.height());
    let p = ui.painter().clone();
    p.rect_filled(
        Rect::from_min_size(Pos2::new(area.right() - 1.0, y0), Vec2::new(1.0, h)),
        0.0,
        k.line,
    );
    pup_tile(
        app,
        ui,
        Rect::from_min_size(
            Pos2::new(x0 + (w - 30.0) / 2.0, y0 + 20.0),
            Vec2::splat(30.0),
        ),
    );
    let mut click = None;
    let sr = Rect::from_min_size(Pos2::new(x0 + 10.0, y0 + 62.0), Vec2::new(w - 20.0, 36.0));
    let resp = hit(ui, sr, "search").on_hover_text("Search");
    p.rect_filled(
        sr,
        draw::rr(8.0),
        if resp.hovered() { k.strong } else { k.raised },
    );
    app.pics.icon(
        ui,
        "search",
        Rect::from_center_size(sr.center(), Vec2::splat(16.0)),
        k.muted,
    );
    if resp.clicked() {
        click = Some(Click::Search);
    }
    let mut y = y0 + 112.0;
    let items: Vec<(Page, &str, &str)> = TABS
        .iter()
        .copied()
        .chain([(Page::Settings, "Settings", "settings")])
        .collect();
    for (i, (page, label, icon)) in items.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x0 + 10.0, y), Vec2::new(w - 20.0, 38.0));
        let resp = hit(ui, r, ("page", i)).on_hover_text(*label);
        let on = selected(app, *page);
        if on || resp.hovered() {
            p.rect_filled(
                r,
                draw::rr(8.0),
                Color32::from_white_alpha(if on { 20 } else { 9 }),
            );
        }
        app.pics.icon(
            ui,
            icon,
            Rect::from_center_size(r.center(), Vec2::splat(18.0)),
            if on { WHITE } else { k.muted },
        );
        if unread.get(i).copied().unwrap_or(0) > 0 {
            p.circle_filled(Pos2::new(r.right() - 9.5, r.top() + 10.5), 3.5, pal.primary);
        }
        if resp.clicked() {
            click = Some(Click::Page(*page));
        }
        y += 40.0;
    }
    let on = awake(&app.state);
    let pr = Rect::from_min_size(
        Pos2::new(x0 + 10.0, y0 + h - 54.0),
        Vec2::new(w - 20.0, 38.0),
    );
    let tip = if on {
        "Sniffing (click to pause)"
    } else {
        "Asleep (click to start watching)"
    };
    let resp = hit(ui, pr, "status").on_hover_text(tip);
    p.rect_stroke(
        pr.shrink(0.5),
        draw::rr(8.0),
        Stroke::new(1.0, k.line),
        egui::StrokeKind::Middle,
    );
    p.circle_filled(pr.center(), 5.0, if on { GREEN } else { k.muted });
    if resp.clicked() {
        click = Some(Click::Watch);
    }
    click
}

fn top(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    area: Rect,
    compact: bool,
    unread: &[usize],
) -> Option<Click> {
    let pal = app.pal;
    let k = ink(&pal);
    let p = ui.painter().clone();
    let mid = area.center().y;
    let mut x = area.left() + 48.0;
    let nf = draw::bold(16.0);
    let name = if compact {
        "wbp".to_string()
    } else {
        wbp_core::app_name::get().to_lowercase()
    };
    p.text(
        Pos2::new(x, mid),
        Align2::LEFT_CENTER,
        &name,
        nf.clone(),
        k.ink,
    );
    x += width(&p, &name, &nf);
    p.text(Pos2::new(x, mid), Align2::LEFT_CENTER, ".", nf, pal.primary);
    x += 28.0;
    let f = draw::text(14.0);
    let mut click = None;
    let items: Vec<(Page, &str, &str)> = TABS
        .iter()
        .copied()
        .chain([(Page::Settings, "Settings", "settings")])
        .collect();
    for (i, (page, label, icon)) in items.iter().enumerate() {
        let n = unread.get(i).copied().unwrap_or(0);
        let on = selected(app, *page);
        if compact {
            // icon pills
            let r = Rect::from_min_size(Pos2::new(x, mid - 18.0), Vec2::new(40.0, 36.0));
            let resp = hit(ui, r, ("page", i)).on_hover_text(*label);
            if on || resp.hovered() {
                p.rect_filled(
                    r,
                    draw::rr(18.0),
                    if on {
                        rgb(0xEDEDED)
                    } else {
                        Color32::from_white_alpha(14)
                    },
                );
            }
            let c = if on { rgb(0x0A0A0A) } else { k.muted_up };
            app.pics.icon(
                ui,
                icon,
                Rect::from_center_size(r.center(), Vec2::splat(18.0)),
                c,
            );
            if n > 0 {
                p.circle_filled(Pos2::new(r.right() - 7.5, r.top() + 7.5), 3.5, pal.primary);
            }
            if resp.clicked() {
                click = Some(Click::Page(*page));
            }
            x += 44.0;
            continue;
        }
        let text = if n > 0 {
            format!(
                "{label}  {}",
                if n > 99 { "99+".into() } else { n.to_string() }
            )
        } else {
            label.to_string()
        };
        let pw = width(&p, &text, &f) + 24.0;
        let r = Rect::from_min_size(Pos2::new(x, mid - 18.0), Vec2::new(pw, 36.0));
        let resp = hit(ui, r, ("page", i));
        if on || resp.hovered() {
            p.rect_filled(
                r,
                draw::rr(18.0),
                if on {
                    rgb(0xEDEDED)
                } else {
                    Color32::from_white_alpha(14)
                },
            );
        }
        p.text(
            Pos2::new(r.left() + 12.0, mid),
            Align2::LEFT_CENTER,
            &text,
            f.clone(),
            if on { rgb(0x0A0A0A) } else { k.muted_up },
        );
        if resp.clicked() {
            click = Some(Click::Page(*page));
        }
        x += pw + 4.0;
    }
    // the Pause / Start button, then the status in small type to its left
    let on = awake(&app.state);
    let b = if on {
        "Pause"
    } else if compact {
        "Start"
    } else {
        "Start watching"
    };
    let bw = width(&p, b, &f) + 32.0;
    let br = Rect::from_min_size(
        Pos2::new(area.right() - 48.0 - bw, mid - 18.0),
        Vec2::new(bw, 36.0),
    );
    let resp = hit(ui, br, "watch");
    p.rect_filled(
        br,
        draw::rr(18.0),
        if resp.hovered() {
            Color32::from_white_alpha(14)
        } else {
            k.page
        },
    );
    p.rect_stroke(
        br.shrink(0.5),
        draw::rr(18.0),
        Stroke::new(1.0, k.strong),
        egui::StrokeKind::Middle,
    );
    p.text(
        Pos2::new(br.left() + 16.0, mid),
        Align2::LEFT_CENTER,
        b,
        f,
        k.ink,
    );
    if resp.clicked() {
        click = Some(Click::Watch);
    }
    let line = status_line(&app.state);
    let st = format!(
        "{}{}",
        if on { "sniffing" } else { "asleep" },
        if line.is_empty() {
            String::new()
        } else {
            format!(" · {}", line.to_lowercase())
        }
    );
    let room = br.left() - 16.0 - x;
    if room > 60.0 && !compact {
        let sf = mono(13.0);
        let st = fit(&p, &st, &sf, room - 16.0);
        let sx = br.left() - 16.0 - width(&p, &st, &sf);
        p.circle_filled(
            Pos2::new(sx - 10.5, mid),
            3.5,
            if on { GREEN } else { k.muted },
        );
        p.text(Pos2::new(sx, mid), Align2::LEFT_CENTER, st, sf, k.muted_up);
    }
    p.rect_filled(
        Rect::from_min_size(
            Pos2::new(area.left(), area.bottom() - 1.0),
            Vec2::new(area.width(), 1.0),
        ),
        0.0,
        k.line,
    );
    click
}

// ------------------------------------------------------------------------------------------------ Home

/// A bag on Home's Watching list: its name, colour, on, boosted on.
struct Bag {
    kind: BagKind,
    name: &'static str,
    colour: u32,
    on: bool,
    boosted: bool,
}

fn bags(app: &PupApp) -> Vec<Bag> {
    BagKind::ALL
        .iter()
        .copied()
        .filter(|k| k.colour() == *k)
        .map(|k| {
            let boosted = BagKind::ALL[k as usize | 1];
            Bag {
                kind: k,
                name: if k == BagKind::Egg { "Pink" } else { k.name() },
                colour: k.color(),
                on: app.settings.flag(&crate::live::bag_key(k), k.default_on()),
                boosted: app
                    .settings
                    .flag(&crate::live::bag_key(boosted), boosted.default_on()),
            }
        })
        .collect()
}

fn posts_line(app: &PupApp) -> String {
    let m = app
        .settings
        .get("discord.minRarity")
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    match m {
        0 => "Posts every watched bag to Discord".into(),
        5 => "Posts bags with a shiny item".into(),
        m => format!(
            "Posts at {} and up",
            wbp_core::enchant::Rarity::ALL
                .get(m)
                .map_or("?", |r| r.label())
        ),
    }
}

/// Points, who, "fresh ✓": None when no UPE character is picked.
fn upe(app: &PupApp) -> Option<[String; 3]> {
    let s = &app.settings;
    let id: i32 = s
        .get("contest.charId")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(-1);
    if id < 0 || !s.flag("contest.on", false) {
        return None;
    }
    let total = app
        .state
        .upe_total
        .map(|t| t.to_string())
        .unwrap_or_else(|| s.get_or("contest.total", "0").trim().to_string());
    let (cls, name) = (
        s.get_or("contest.class", "").trim().to_string(),
        s.get_or("contest.name", "").trim().to_string(),
    );
    let who = format!(
        "{}{} #{id}",
        if cls.is_empty() { "character" } else { &cls },
        if name.is_empty() {
            String::new()
        } else {
            format!(" {name}")
        }
    );
    let fresh = if s.get_or("contest.fresh", "").trim().is_empty() {
        ""
    } else {
        "fresh ✓"
    };
    Some([total, who, fresh.into()])
}

fn grouped(n: i64) -> String {
    let d = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (k, ch) in d.chars().enumerate() {
        if k > 0 && (d.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// The four numbers at the top: label, value, note.
fn stats(app: &mut PupApp) -> [[String; 3]; 4] {
    let st = &app.state;
    let whites = st
        .bags
        .iter()
        .filter(|b| b.drop.kind.colour() == BagKind::White)
        .count();
    // runs today, from runs-log.txt (read again when it changes)
    let v = st.files_version;
    if !matches!(&app.ui_state.runs, Some((ver, at, _)) if *ver == v && at.elapsed().as_secs() < 30)
    {
        let runs =
            wbp_core::runlog::read(&crate::live::data_dir(&app.settings).join("runs-log.txt"));
        app.ui_state.runs = Some((v, std::time::Instant::now(), runs));
    }
    let day = chrono::Local::now()
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .and_then(|d| d.and_local_timezone(chrono::Local).single())
        .map_or(0, |d| d.timestamp());
    let runs = app
        .ui_state
        .runs
        .as_ref()
        .map_or(0, |(_, _, r)| r.iter().filter(|r| r.at >= day).count());
    let st = &app.state;
    let me = st.me.get(&st.playing);
    let (mut fame, mut note) = ("-".to_string(), String::new());
    if let Some((id, t)) = me {
        if let (Some(now), Some((start, at))) = (t.int(57), st.fame_start.get(id)) {
            let ms = at.elapsed().as_millis() as f64;
            if ms > 60_000.0 {
                let gained = now as i64 - start;
                fame = grouped((gained as f64 / (ms / 3_600_000.0)).round() as i64);
                note = format!(
                    "{}{} this session",
                    if gained >= 0 { "+" } else { "" },
                    grouped(gained)
                );
            }
        }
    }
    // guildmates in view
    let guild = me
        .map(|(_, t)| t.text(62).trim().to_string())
        .unwrap_or_default();
    let my_name = me.map(|(_, t)| t.name()).unwrap_or_default();
    let mates = if guild.is_empty() || !st.watching() {
        0
    } else {
        st.players.get(&st.playing).map_or(0, |p| {
            p.players
                .iter()
                .filter(|q| q.thing.text(62).trim() == guild && q.thing.name() != my_name)
                .count()
        })
    };
    let server = st.here().map(|w| w.server.clone()).unwrap_or_default();
    [
        [
            "White bags".into(),
            whites.to_string(),
            "this session".into(),
        ],
        ["Runs today".into(), runs.to_string(), String::new()],
        ["Fame / hour".into(), fame, note],
        ["Guildmates here".into(), mates.to_string(), server],
    ]
}

const FILTERS: [&str; 4] = ["All", "White", "Divine", "UPE"];

fn passes(filter: usize, k: ActivityKind) -> bool {
    match filter {
        1 => k == ActivityKind::White,
        2 => k == ActivityKind::Divine,
        3 => k == ActivityKind::Upe,
        _ => true,
    }
}

/// What Home does when clicked.
enum Act {
    Watch,
    PostTotal,
    Filter(usize),
    Bag(BagKind),
}

pub fn home(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let top = ui.cursor().min;
    let st = stats(app);
    let watched = bags(app);
    let on: Vec<BagKind> = watched.iter().filter(|b| b.on).map(|b| b.kind).collect();
    let list: Vec<crate::state::Activity> = app
        .state
        .activity
        .iter()
        .filter(|a| a.bag.is_none_or(|k| on.contains(&k.colour())))
        .filter(|a| passes(app.ui_state.sleek_filter, a.kind))
        .take(8)
        .cloned()
        .collect();
    let procs = {
        let (rows, now) = crate::proc_overlay::current(&app.state.procs);
        rows.into_iter()
            .map(|r| (r.name.clone(), r.ready(now), r.left_ms(now)))
            .collect::<Vec<_>>()
    };
    let ctx = Ctx {
        stats: st,
        bags: watched,
        posts: posts_line(app),
        upe: upe(app),
        procs,
        watching: awake(&app.state),
        list,
        filter: app.ui_state.sleek_filter,
    };
    let mut acts = Vec::new();
    let height = app.ui_state.sleek_height.max(200.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let bottom = if pal.look == Look::Mono {
        paint_mono(ui, &pal, rect, &ctx, &mut acts)
    } else {
        paint_midnight(ui, &pal, rect, &ctx, &mut acts)
    };
    if (bottom - top.y - app.ui_state.sleek_height).abs() > 2.0 {
        app.ui_state.sleek_height = bottom - top.y;
        ui.ctx().request_repaint();
    }
    for a in acts {
        crate::sound::Sounds::of(&app.settings).boop();
        match a {
            Act::Watch => {
                if app.state.watching() {
                    app.stop_watching();
                } else {
                    app.start_watching();
                }
            }
            Act::PostTotal => {
                if !app.ask(crate::live::Cmd::UpePostTotal) {
                    app.note("*tilts head* turn contest mode on and start watching first.".into());
                }
            }
            Act::Filter(i) => app.ui_state.sleek_filter = i,
            Act::Bag(k) => {
                let key = crate::live::bag_key(k);
                let now = app.settings.flag(&key, k.default_on());
                app.settings.set(&key, (!now).to_string());
                app.save_settings();
                app.posting_changed();
            }
        }
    }
    diary(app, ui);
}

struct Ctx {
    stats: [[String; 3]; 4],
    bags: Vec<Bag>,
    posts: String,
    upe: Option<[String; 3]>,
    procs: Vec<(String, bool, i64)>,
    watching: bool,
    list: Vec<crate::state::Activity>,
    filter: usize,
}

fn diary(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let k = ink(&pal);
    let mono_look = pal.look == Look::Mono;
    ui.add_space(22.0);
    ui.label(
        egui::RichText::new("Diary")
            .font(draw::bold(if mono_look { 14.0 } else { 13.0 }))
            .color(if mono_look { k.ink } else { k.muted_up }),
    );
    ui.add_space(8.0);
    let w = ui.available_width();
    let frame = egui::Frame::new()
        .fill(pal.page)
        .stroke(Stroke::new(1.0, k.line))
        .corner_radius(draw::rr(if mono_look { 0.0 } else { 8.0 }))
        .inner_margin(egui::Margin::symmetric(14, 10));
    frame.show(ui, |ui| {
        ui.set_width(w - 30.0);
        egui::ScrollArea::vertical()
            .max_height(130.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let font = if mono_look {
                    mono(12.0)
                } else {
                    draw::text(12.5)
                };
                for (at, line) in app.state.diary.iter().take(200) {
                    ui.label(
                        egui::RichText::new(format!("[{at}] {line}"))
                            .font(font.clone())
                            .color(k.muted_up),
                    );
                }
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn button(
    ui: &egui::Ui,
    pal: &Palette,
    k: &Ink,
    right: f32,
    y: f32,
    text: &str,
    primary: bool,
    id: &str,
) -> (f32, bool) {
    let p = ui.painter();
    let f = draw::bold(13.0);
    let bw = width(p, text, &f) + 26.0;
    let r = Rect::from_min_size(Pos2::new(right - bw, y), Vec2::new(bw, 32.0));
    let resp = hit(ui, r, id);
    let fill = match (primary, resp.hovered()) {
        (true, true) => Color32::WHITE,
        (true, false) => WHITE,
        (false, true) => k.strong,
        (false, false) => k.raised,
    };
    p.rect_filled(r, draw::rr(7.0), fill);
    if !primary {
        p.rect_stroke(
            r.shrink(0.5),
            draw::rr(7.0),
            Stroke::new(1.0, k.strong),
            egui::StrokeKind::Middle,
        );
    }
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        f,
        if primary { pal.page } else { k.ink },
    );
    (r.left(), resp.clicked())
}

fn paint_midnight(ui: &egui::Ui, pal: &Palette, area: Rect, c: &Ctx, acts: &mut Vec<Act>) -> f32 {
    let k = ink(pal);
    let p = ui.painter().clone();
    let (x0, y0, w) = (area.left(), area.top(), area.width());
    // the buttons on the right, above the numbers
    let mut bx = x0 + w;
    if c.upe.is_some() {
        let (l, clicked) = button(ui, pal, &k, bx, y0, "Post total", true, "post");
        if clicked {
            acts.push(Act::PostTotal);
        }
        bx = l - 8.0;
    }
    let (_, clicked) = button(
        ui,
        pal,
        &k,
        bx,
        y0,
        if c.watching {
            "Pause"
        } else {
            "Start watching"
        },
        !c.watching,
        "watch-home",
    );
    if clicked {
        acts.push(Act::Watch);
    }
    p.text(
        Pos2::new(x0, y0 + 16.0),
        Align2::LEFT_CENTER,
        "Today",
        draw::text(13.0),
        k.muted,
    );
    // the numbers, in one bordered strip
    let per_row = if w < 640.0 { 2 } else { 4 };
    let rows = 4usize.div_ceil(per_row);
    let cell_h = 78.0;
    let y = y0 + 44.0;
    let sh = cell_h * rows as f32;
    let strip = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, sh));
    p.rect_stroke(
        strip.shrink(0.5),
        draw::rr(12.0),
        Stroke::new(1.0, k.line),
        egui::StrokeKind::Middle,
    );
    let cw = w / per_row as f32;
    for r in 1..rows {
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(x0 + 1.0, y + r as f32 * cell_h),
                Vec2::new(w - 2.0, 1.0),
            ),
            0.0,
            k.line,
        );
    }
    for (i, s) in c.stats.iter().enumerate() {
        let x = x0 + (i % per_row) as f32 * cw;
        let cy = y + (i / per_row) as f32 * cell_h;
        if i % per_row > 0 {
            p.rect_filled(
                Rect::from_min_size(Pos2::new(x, cy), Vec2::new(1.0, cell_h)),
                0.0,
                k.line,
            );
        }
        let lf = draw::text(12.5);
        p.text(
            Pos2::new(x + 18.0, cy + 21.0),
            Align2::LEFT_CENTER,
            fit(&p, &s[0], &lf, cw - 30.0),
            lf,
            k.muted,
        );
        let vf = draw::heavy(24.0);
        p.text(
            Pos2::new(x + 18.0, cy + 50.0),
            Align2::LEFT_CENTER,
            &s[1],
            vf.clone(),
            k.ink,
        );
        let vw = width(&p, &s[1], &vf);
        if cw - vw - 40.0 > 40.0 {
            let nf = draw::text(12.0);
            let col = if s[2].starts_with('+') {
                GREEN
            } else {
                k.muted
            };
            p.text(
                Pos2::new(x + 26.0 + vw, cy + 52.0),
                Align2::LEFT_CENTER,
                fit(&p, &s[2], &nf, cw - vw - 40.0),
                nf,
                col,
            );
        }
    }
    // Activity on the left, the column on the right
    let y = y + sh + 22.0;
    if w < 820.0 {
        let below = activity_midnight(ui, pal, &k, x0, y, w, c, acts);
        return column_midnight(ui, pal, &k, x0, below + 24.0, w, c, acts) + 4.0;
    }
    let (col_w, gap) = (300.0, 22.0);
    let left_w = w - col_w - gap;
    let l = activity_midnight(ui, pal, &k, x0, y, left_w, c, acts);
    let r = column_midnight(ui, pal, &k, x0 + left_w + gap, y, col_w, c, acts);
    l.max(r) + 4.0
}

fn empty_line(c: &Ctx) -> &'static str {
    if c.watching {
        "Nothing yet. Drops, runs and events show up here."
    } else {
        "Start watching and drops, runs and events show up here."
    }
}

#[allow(clippy::too_many_arguments)]
fn activity_midnight(
    ui: &egui::Ui,
    _pal: &Palette,
    k: &Ink,
    x: f32,
    y: f32,
    w: f32,
    c: &Ctx,
    acts: &mut Vec<Act>,
) -> f32 {
    let p = ui.painter().clone();
    p.text(
        Pos2::new(x, y + 14.0),
        Align2::LEFT_CENTER,
        "Activity",
        draw::bold(13.0),
        k.muted_up,
    );
    // the filters, on the right of the heading
    let ff = draw::text(12.5);
    let mut fx = x + w;
    for i in (0..FILTERS.len()).rev() {
        let fw = width(&p, FILTERS[i], &ff) + 20.0;
        fx -= fw;
        let r = Rect::from_min_size(Pos2::new(fx, y), Vec2::new(fw, 28.0));
        let resp = hit(ui, r, ("filter", i));
        let sel = c.filter == i;
        if sel || resp.hovered() {
            p.rect_filled(
                r,
                draw::rr(6.0),
                if sel {
                    k.raised
                } else {
                    Color32::from_white_alpha(8)
                },
            );
            if sel {
                p.rect_stroke(
                    r.shrink(0.5),
                    draw::rr(6.0),
                    Stroke::new(1.0, k.strong),
                    egui::StrokeKind::Middle,
                );
            }
        }
        p.text(
            Pos2::new(fx + 10.0, r.center().y),
            Align2::LEFT_CENTER,
            FILTERS[i],
            ff.clone(),
            if sel { WHITE } else { k.muted },
        );
        if resp.clicked() {
            acts.push(Act::Filter(i));
        }
        fx -= 4.0;
    }
    let y = y + 38.0;
    let rh = 52.0;
    let rows = c.list.len().max(1) as f32;
    p.rect_stroke(
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, rows * rh)).shrink(0.5),
        draw::rr(12.0),
        Stroke::new(1.0, k.line),
        egui::StrokeKind::Middle,
    );
    if c.list.is_empty() {
        let f = draw::text(13.5);
        p.text(
            Pos2::new(x + 18.0, y + rh / 2.0),
            Align2::LEFT_CENTER,
            fit(&p, empty_line(c), &f, w - 36.0),
            f,
            k.muted,
        );
        return y + rh;
    }
    for (i, e) in c.list.iter().enumerate() {
        let ry = y + i as f32 * rh;
        let mid = ry + rh / 2.0;
        if i > 0 {
            p.rect_filled(
                Rect::from_min_size(Pos2::new(x + 1.0, ry), Vec2::new(w - 2.0, 1.0)),
                0.0,
                k.soft,
            );
        }
        p.rect_filled(
            Rect::from_center_size(Pos2::new(x + 20.0, mid), Vec2::splat(8.0)),
            draw::rr(2.0),
            rgb(e.dot),
        );
        let tf = mono(12.0);
        let tw = width(&p, &e.at, &tf);
        p.text(
            Pos2::new(x + w - 16.0, mid),
            Align2::RIGHT_CENTER,
            &e.at,
            tf,
            k.muted,
        );
        let gf = draw::text(11.5);
        let pw = width(&p, &e.tag, &gf) + 16.0;
        let px = x + w - 16.0 - tw - 14.0 - pw;
        let tag = Rect::from_min_size(Pos2::new(px, mid - 11.0), Vec2::new(pw, 22.0));
        p.rect_stroke(
            tag.shrink(0.5),
            draw::rr(5.0),
            Stroke::new(1.0, k.strong),
            egui::StrokeKind::Middle,
        );
        p.text(
            tag.center(),
            Align2::CENTER_CENTER,
            &e.tag,
            gf,
            brighten(e.dot),
        );
        let room = px - x - 36.0 - 12.0;
        let meta = room > 300.0;
        let hf = draw::bold(14.0);
        let title = fit(
            &p,
            &e.title,
            &hf,
            if meta { room * 2.0 / 3.0 } else { room },
        );
        let ttw = width(&p, &title, &hf);
        p.text(
            Pos2::new(x + 36.0, mid),
            Align2::LEFT_CENTER,
            &title,
            hf,
            k.ink,
        );
        let mf = draw::text(13.5);
        if meta && room - ttw - 10.0 > 40.0 {
            p.text(
                Pos2::new(x + 46.0 + ttw, mid),
                Align2::LEFT_CENTER,
                fit(&p, &e.meta, &mf, room - ttw - 10.0),
                mf,
                k.muted,
            );
        }
    }
    y + c.list.len() as f32 * rh
}

fn toggle(p: &egui::Painter, k: &Ink, x: f32, y: f32, on: bool) {
    p.rect_filled(
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(28.0, 16.0)),
        draw::rr(8.0),
        if on { GREEN } else { k.strong },
    );
    p.circle_filled(
        Pos2::new(if on { x + 20.0 } else { x + 8.0 }, y + 8.0),
        6.0,
        WHITE,
    );
}

#[allow(clippy::too_many_arguments)]
fn column_midnight(
    ui: &egui::Ui,
    _pal: &Palette,
    k: &Ink,
    x: f32,
    y: f32,
    w: f32,
    c: &Ctx,
    acts: &mut Vec<Act>,
) -> f32 {
    let p = ui.painter().clone();
    let heading = |y: f32, t: &str| {
        p.text(
            Pos2::new(x, y + 12.0),
            Align2::LEFT_CENTER,
            t,
            draw::bold(13.0),
            k.muted_up,
        );
    };
    let box_at = |y: f32, h: f32| {
        p.rect_stroke(
            Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h)).shrink(0.5),
            draw::rr(12.0),
            Stroke::new(1.0, k.line),
            egui::StrokeKind::Middle,
        );
    };
    heading(y, "Watching");
    let mut y = y + 28.0;
    let rh = 40.0;
    box_at(y, c.bags.len() as f32 * rh);
    for (i, b) in c.bags.iter().enumerate() {
        let ry = y + i as f32 * rh;
        let mid = ry + rh / 2.0;
        if i > 0 {
            p.rect_filled(
                Rect::from_min_size(Pos2::new(x + 1.0, ry), Vec2::new(w - 2.0, 1.0)),
                0.0,
                k.soft,
            );
        }
        let r = Rect::from_min_size(Pos2::new(x, ry), Vec2::new(w, rh));
        let resp = hit(ui, r, ("bag", i));
        if resp.hovered() {
            p.rect_filled(r.shrink(1.0), 0.0, Color32::from_white_alpha(6));
        }
        p.rect_filled(
            Rect::from_center_size(Pos2::new(x + 19.0, mid), Vec2::splat(10.0)),
            draw::rr(3.0),
            rgb(b.colour),
        );
        p.text(
            Pos2::new(x + 34.0, mid),
            Align2::LEFT_CENTER,
            format!("{} bag", b.name),
            draw::text(13.5),
            k.ink,
        );
        if b.boosted {
            p.text(
                Pos2::new(x + w - 58.0, mid),
                Align2::RIGHT_CENTER,
                "+ boosted",
                draw::text(12.0),
                k.muted,
            );
        }
        toggle(&p, k, x + w - 42.0, ry + 12.0, b.on);
        if resp.clicked() {
            acts.push(Act::Bag(b.kind));
        }
    }
    y += c.bags.len() as f32 * rh + 10.0;
    let f = draw::text(12.0);
    p.text(
        Pos2::new(x, y + 8.0),
        Align2::LEFT_CENTER,
        fit(&p, &c.posts, &f, w),
        f,
        k.muted,
    );
    y += 30.0;
    if let Some(u) = &c.upe {
        heading(y, "UPE");
        y += 28.0;
        let ch = 96.0;
        box_at(y, ch);
        let vf = draw::heavy(24.0);
        p.text(
            Pos2::new(x + 16.0, y + 30.0),
            Align2::LEFT_CENTER,
            &u[0],
            vf.clone(),
            k.ink,
        );
        let pw = width(&p, &u[0], &vf);
        p.text(
            Pos2::new(x + 22.0 + pw, y + 32.0),
            Align2::LEFT_CENTER,
            "points",
            draw::text(13.0),
            k.muted,
        );
        if !u[2].is_empty() {
            p.text(
                Pos2::new(x + w - 16.0, y + 30.0),
                Align2::RIGHT_CENTER,
                &u[2],
                draw::text(12.0),
                GREEN,
            );
        }
        p.rect_filled(
            Rect::from_min_size(Pos2::new(x + 16.0, y + 52.0), Vec2::new(w - 32.0, 4.0)),
            draw::rr(2.0),
            k.line,
        );
        let f = draw::text(12.0);
        p.text(
            Pos2::new(x + 16.0, y + 74.0),
            Align2::LEFT_CENTER,
            fit(&p, &u[1], &f, w - 32.0),
            f,
            k.muted,
        );
        y += ch + 22.0;
    }
    if !c.procs.is_empty() {
        heading(y, "Cooldowns");
        y += 28.0;
        box_at(y, c.procs.len() as f32 * 40.0);
        for (i, (name, ready, left)) in c.procs.iter().enumerate() {
            let ry = y + i as f32 * 40.0;
            if i > 0 {
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(x + 1.0, ry), Vec2::new(w - 2.0, 1.0)),
                    0.0,
                    k.soft,
                );
            }
            let f = draw::text(13.5);
            p.text(
                Pos2::new(x + 14.0, ry + 20.0),
                Align2::LEFT_CENTER,
                fit(&p, name, &f, w - 110.0),
                f,
                k.ink,
            );
            let t = if *ready {
                "ready".to_string()
            } else {
                wbp_core::procs::clock(*left)
            };
            p.text(
                Pos2::new(x + w - 14.0, ry + 20.0),
                Align2::RIGHT_CENTER,
                t,
                mono(13.0),
                if *ready { GREEN } else { _pal.primary },
            );
        }
        y += c.procs.len() as f32 * 40.0;
    }
    y
}

/// A heading with a rule under it (Mono): its bottom.
fn rule(
    p: &egui::Painter,
    k: &Ink,
    title: &str,
    note: Option<&str>,
    x: f32,
    y: f32,
    w: f32,
) -> f32 {
    let tf = draw::bold(14.0);
    p.text(
        Pos2::new(x, y + 12.0),
        Align2::LEFT_CENTER,
        title,
        tf.clone(),
        k.ink,
    );
    if let Some(n) = note.filter(|n| !n.is_empty()) {
        p.text(
            Pos2::new(x + width(p, title, &tf) + 12.0, y + 12.0),
            Align2::LEFT_CENTER,
            n,
            draw::text(13.0),
            k.muted,
        );
    }
    p.rect_filled(
        Rect::from_min_size(Pos2::new(x, y + 28.0), Vec2::new(w, 1.0)),
        0.0,
        k.line,
    );
    y + 29.0
}

fn paint_mono(ui: &egui::Ui, pal: &Palette, area: Rect, c: &Ctx, acts: &mut Vec<Act>) -> f32 {
    let k = ink(pal);
    let p = ui.painter().clone();
    let (x0, y0, w) = (area.left(), area.top(), area.width());
    let per_row = if w < 640.0 { 2 } else { 4 };
    let cw = w / per_row as f32;
    let big = if w < 640.0 { 44.0 } else { 60.0 };
    let y = y0 + 8.0;
    for (i, s) in c.stats.iter().enumerate() {
        let x = x0 + (i % per_row) as f32 * cw;
        let yy = y + (i / per_row) as f32 * (big + 50.0);
        // big thin numbers (Outfit medium)
        p.text(
            Pos2::new(x, yy + big - 2.0),
            Align2::LEFT_BOTTOM,
            &s[1],
            FontId::proportional(big),
            if i == 0 { Color32::WHITE } else { k.ink },
        );
        let label = format!(
            "{}{}",
            s[0].to_lowercase(),
            if s[2].is_empty() {
                String::new()
            } else {
                format!(" · {}", s[2])
            }
        );
        let lf = draw::text(14.0);
        p.text(
            Pos2::new(x, yy + big + 20.0),
            Align2::LEFT_CENTER,
            fit(&p, &label, &lf, cw - 16.0),
            lf,
            k.muted_up,
        );
    }
    let y = y + 4usize.div_ceil(per_row) as f32 * (big + 50.0) + 12.0;
    if w < 820.0 {
        let below = latest_mono(ui, pal, &k, x0, y, w, c, acts);
        return column_mono(ui, pal, &k, x0, below + 28.0, w, c, acts) + 4.0;
    }
    let (col_w, gap) = (340.0, 56.0);
    let left_w = w - col_w - gap;
    let l = latest_mono(ui, pal, &k, x0, y, left_w, c, acts);
    let r = column_mono(ui, pal, &k, x0 + left_w + gap, y, col_w, c, acts);
    l.max(r) + 4.0
}

#[allow(clippy::too_many_arguments)]
fn latest_mono(
    ui: &egui::Ui,
    pal: &Palette,
    k: &Ink,
    x: f32,
    y: f32,
    w: f32,
    c: &Ctx,
    acts: &mut Vec<Act>,
) -> f32 {
    let p = ui.painter().clone();
    let y = rule(
        &p,
        k,
        "Latest",
        (w >= 620.0).then_some("drops, runs and events"),
        x,
        y,
        w,
    );
    // the filter words on the right of the heading, in pink when picked
    let ff = draw::text(13.0);
    let mut fx = x + w;
    for i in (0..FILTERS.len()).rev() {
        let fw = width(&p, FILTERS[i], &ff);
        fx -= fw;
        let r = Rect::from_min_size(Pos2::new(fx - 6.0, y - 29.0), Vec2::new(fw + 12.0, 26.0));
        let resp = hit(ui, r, ("filter", i));
        let col = if c.filter == i {
            pal.primary
        } else if resp.hovered() {
            k.ink
        } else {
            k.muted
        };
        p.text(
            Pos2::new(fx, y - 17.0),
            Align2::LEFT_CENTER,
            FILTERS[i],
            ff.clone(),
            col,
        );
        if resp.clicked() {
            acts.push(Act::Filter(i));
        }
        fx -= 16.0;
    }
    if c.list.is_empty() {
        let f = draw::text(14.0);
        p.text(
            Pos2::new(x, y + 30.0),
            Align2::LEFT_CENTER,
            fit(&p, empty_line(c), &f, w),
            f,
            k.muted,
        );
        return y + 56.0;
    }
    let rh = 62.0;
    for (i, e) in c.list.iter().enumerate() {
        let ry = y + i as f32 * rh;
        p.text(
            Pos2::new(x, ry + 22.0),
            Align2::LEFT_CENTER,
            &e.at,
            mono(12.0),
            k.muted,
        );
        let tag = e.tag.to_uppercase();
        let tf = mono(12.0);
        let tw = width(&p, &tag, &tf);
        let white = e.kind == ActivityKind::White;
        p.text(
            Pos2::new(x + w - tw, ry + 22.0),
            Align2::LEFT_CENTER,
            &tag,
            tf,
            if white { pal.primary } else { brighten(e.dot) },
        );
        let hf = if white {
            draw::bold(15.0)
        } else {
            draw::text(15.0)
        };
        p.text(
            Pos2::new(x + 72.0, ry + 22.0),
            Align2::LEFT_CENTER,
            fit(&p, &e.title, &hf, w - 72.0 - tw - 16.0),
            hf,
            if white { Color32::WHITE } else { k.ink },
        );
        let mf = draw::text(13.0);
        p.text(
            Pos2::new(x + 72.0, ry + 42.0),
            Align2::LEFT_CENTER,
            fit(&p, &e.meta, &mf, w - 72.0 - tw - 16.0),
            mf,
            k.muted,
        );
        p.rect_filled(
            Rect::from_min_size(Pos2::new(x, ry + rh - 1.0), Vec2::new(w, 1.0)),
            0.0,
            k.soft,
        );
    }
    y + c.list.len() as f32 * rh
}

#[allow(clippy::too_many_arguments)]
fn column_mono(
    ui: &egui::Ui,
    pal: &Palette,
    k: &Ink,
    x: f32,
    y: f32,
    w: f32,
    c: &Ctx,
    acts: &mut Vec<Act>,
) -> f32 {
    let p = ui.painter().clone();
    let mut y = rule(&p, k, "Watching", None, x, y, w) + 14.0;
    let f = draw::text(13.0);
    let mut px = x;
    for (i, b) in c.bags.iter().enumerate() {
        let pw = width(&p, b.name, &f) + 40.0;
        if px + pw > x + w {
            px = x;
            y += 44.0;
        }
        let r = Rect::from_min_size(Pos2::new(px, y), Vec2::new(pw, 36.0));
        let resp = hit(ui, r, ("bag", i));
        let fill = if b.on {
            k.raised
        } else if resp.hovered() {
            Color32::from_white_alpha(10)
        } else {
            k.page
        };
        p.rect_filled(r, draw::rr(18.0), fill);
        p.rect_stroke(
            r.shrink(0.5),
            draw::rr(18.0),
            Stroke::new(1.0, if b.on { k.strong } else { k.line }),
            egui::StrokeKind::Middle,
        );
        p.circle_filled(Pos2::new(px + 18.0, y + 18.0), 4.0, rgb(b.colour));
        p.text(
            Pos2::new(px + 28.0, y + 18.0),
            Align2::LEFT_CENTER,
            b.name,
            f.clone(),
            if b.on { Color32::WHITE } else { k.muted },
        );
        if resp.clicked() {
            acts.push(Act::Bag(b.kind));
        }
        px += pw + 8.0;
    }
    y += 50.0;
    p.text(
        Pos2::new(x, y),
        Align2::LEFT_CENTER,
        fit(&p, &c.posts, &f, w),
        f.clone(),
        k.muted,
    );
    y += 30.0;
    if let Some(u) = &c.upe {
        y = rule(&p, k, "UPE", None, x, y, w);
        if !u[2].is_empty() {
            p.text(
                Pos2::new(x + w, y - 17.0),
                Align2::RIGHT_CENTER,
                &u[2],
                f.clone(),
                GREEN,
            );
        }
        let vf = FontId::proportional(40.0);
        p.text(
            Pos2::new(x, y + 52.0),
            Align2::LEFT_BOTTOM,
            &u[0],
            vf.clone(),
            k.ink,
        );
        let pw = width(&p, &u[0], &vf);
        p.text(
            Pos2::new(x + pw + 10.0, y + 50.0),
            Align2::LEFT_BOTTOM,
            "points",
            draw::text(14.0),
            k.muted_up,
        );
        p.rect_filled(
            Rect::from_min_size(Pos2::new(x, y + 68.0), Vec2::new(w, 2.0)),
            0.0,
            k.line,
        );
        p.text(
            Pos2::new(x, y + 88.0),
            Align2::LEFT_CENTER,
            fit(&p, &u[1], &f, w),
            f.clone(),
            k.muted,
        );
        y += 116.0;
    }
    if !c.procs.is_empty() {
        y = rule(&p, k, "Cooldowns", None, x, y, w);
        for (name, ready, left) in &c.procs {
            y += 30.0;
            let nf = draw::text(14.0);
            p.text(
                Pos2::new(x, y - 5.0),
                Align2::LEFT_CENTER,
                fit(&p, name, &nf, w - 80.0),
                nf,
                k.ink,
            );
            let t = if *ready {
                "ready".to_string()
            } else {
                wbp_core::procs::clock(*left)
            };
            p.text(
                Pos2::new(x + w, y - 5.0),
                Align2::RIGHT_CENTER,
                t,
                mono(13.0),
                if *ready { GREEN } else { pal.primary },
            );
        }
        y += 12.0;
    }
    y
}
