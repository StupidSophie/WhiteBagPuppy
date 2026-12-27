//! The column down the left (`Sidebar.java`): a slim white pillow floating on the page with the pup in a lilac tile
//! at the top, a button for each page (its icon above its name, with how many new things wait on it), Settings at the
//! bottom, and the collar: mint and "Awake" while watching.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Vec2};

use crate::draw::{self, Pictures};
use crate::pup_art::{Ears, Face, Tail};
use crate::state::State;
use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Loot,
    Fights,
    Me,
    Chat,
    Alerts,
    Upe,
    Settings,
}

impl Page {
    /// As saved in "ui.tab" (the Java's names, lower case).
    pub fn key(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Loot => "loot",
            Page::Fights => "fights",
            Page::Me => "me",
            Page::Chat => "chat",
            Page::Alerts => "alerts",
            Page::Upe => "UPE",
            Page::Settings => "settings",
        }
    }

    pub fn of(key: &str) -> Page {
        match key.trim().to_ascii_lowercase().as_str() {
            "loot" => Page::Loot,
            "fights" => Page::Fights,
            "me" => Page::Me,
            "chat" => Page::Chat,
            "alerts" => Page::Alerts,
            "upe" => Page::Upe,
            "settings" => Page::Settings,
            _ => Page::Home,
        }
    }
}

/// The pages in the sidebar, with their names and icons, in the Java's order (Settings is at the bottom).
pub const TABS: [(Page, &str, &str); 7] = [
    (Page::Home, "Home", "home"),
    (Page::Loot, "Loot", "loot"),
    (Page::Fights, "Fights", "fights"),
    (Page::Me, "Me", "me"),
    (Page::Chat, "Chat", "chat"),
    (Page::Alerts, "Alerts", "alerts"),
    (Page::Upe, "UPE", "upe"),
];

pub const W: f32 = 112.0;
pub const W_COMPACT: f32 = 78.0;
const M: f32 = 12.0;
const ITEM_GAP: f32 = 6.0;

struct Plan {
    panel: Rect,
    top: f32,
    item_h: f32,
    collar_h: f32,
    tile: f32,
}

fn plan(area: Rect, compact: bool) -> Plan {
    let width = if compact { W_COMPACT } else { W };
    let panel = Rect::from_min_size(
        area.min + Vec2::splat(M),
        Vec2::new(width - M - 4.0, area.height() - 2.0 * M),
    );
    let n = TABS.len() as f32 + 1.0;
    let small = area.height() < 520.0;
    let tile = if small {
        44.0
    } else if compact {
        50.0
    } else {
        64.0
    };
    let top = panel.top() + 12.0 + tile + if small { 12.0 } else { 22.0 };
    let collar_h = if compact || small { 40.0 } else { 58.0 };
    let room = panel.bottom() - 10.0 - collar_h - 10.0 - top;
    let item_h = (room / n - ITEM_GAP)
        .min(if compact { 52.0 } else { 68.0 })
        .max(30.0);
    Plan {
        panel,
        top,
        item_h,
        collar_h,
        tile,
    }
}

/// What the sidebar needs to know.
pub struct Look<'a> {
    pub pal: &'a Palette,
    pub compact: bool,
    /// new things waiting on each of [`TABS`]
    pub unread: [usize; TABS.len()],
    /// the month (for the pup's hat)
    pub month: u32,
    /// blinking now
    pub blink: bool,
    /// your picture is behind the window: the strip around the sidebar shows it
    pub backdrop: bool,
    /// puppy pats so far (for the pup's tooltip)
    pub pets: u64,
}

/// What was clicked: a page, or the pup herself (a pat, Java 2.34.43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Page(Page),
    Pet,
}

/// Draws the sidebar in `area` and returns what was clicked, if anything.
pub fn show(
    ui: &mut egui::Ui,
    area: Rect,
    page: Page,
    state: &State,
    pics: &mut Pictures,
    look: &Look,
) -> Option<Click> {
    let pal = look.pal;
    let p = plan(area, look.compact);
    let pn = p.panel;
    let painter = ui.painter().clone();
    if !look.backdrop {
        painter.rect_filled(area, 0.0, pal.page);
    }
    draw::shadow(&painter, pn, 30.0, pal);
    painter.rect_filled(pn, draw::rr(30.0), pal.side);

    // the pup in a lilac pillow
    let tile = Rect::from_min_size(
        Pos2::new(pn.left() + (pn.width() - p.tile) / 2.0, pn.top() + 12.0),
        Vec2::splat(p.tile),
    );
    painter.rect_filled(tile, draw::rr(p.tile * 0.36), pal.primary_soft);
    let awake = state.watching() || matches!(state.watch(), crate::state::Watch::Replayed { .. });
    let mood = if !awake {
        (Face::Closed, Ears::Down, Tail::Down)
    } else if look.blink {
        (Face::Closed, Ears::Up, Tail::Side)
    } else {
        (Face::Open, Ears::Up, Tail::Side)
    };
    pics.pup(ui, mood, look.month, tile.shrink(5.0));
    // pet Biscuit!
    let pat = ui
        .interact(tile, ui.scope_id().with("pet the pup"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "Pet Biscuit! You have given {} puppy pats. Click for another!",
            crate::pats::grouped(look.pets)
        ));
    let mut picked = pat.clicked().then_some(Click::Pet);
    let item = |i: usize| {
        Rect::from_min_size(
            Pos2::new(pn.left() + 10.0, p.top + i as f32 * (p.item_h + ITEM_GAP)),
            Vec2::new(pn.width() - 20.0, p.item_h),
        )
    };
    let collar = Rect::from_min_size(
        Pos2::new(pn.left() + 10.0, pn.bottom() - 10.0 - p.collar_h),
        Vec2::new(pn.width() - 20.0, p.collar_h),
    );
    let mut rows: Vec<(Rect, Page, &str, &'static str, usize)> = TABS
        .iter()
        .enumerate()
        .map(|(i, (pg, label, icon))| (item(i), *pg, *label, *icon, look.unread[i]))
        .collect();
    let last = item(TABS.len() - 1);
    let settings_y = (last.bottom() + ITEM_GAP).max(collar.top() - 10.0 - p.item_h);
    rows.push((
        Rect::from_min_size(Pos2::new(last.left(), settings_y), last.size()),
        Page::Settings,
        "Settings",
        "settings",
        0,
    ));
    let words = !look.compact && p.item_h >= 48.0;
    for (r, pg, label, icon, unread) in rows {
        let resp = ui.interact(r, ui.scope_id().with(("side", label)), Sense::click());
        let resp = if words {
            resp
        } else {
            resp.on_hover_text(label)
        };
        if resp.clicked() && pg != page {
            picked = Some(Click::Page(pg));
        }
        let hovered = resp.hovered();
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        item_look(
            ui,
            pics,
            pal,
            r,
            (label, icon),
            pg == page,
            hovered,
            unread,
            words,
        );
    }

    // the collar: mint and "Awake" while watching; amber when the pup is reading the game late, red when the PC's
    // memory is nearly full (Java 2.34.29)
    let health = crate::health::now(state);
    let lv = if awake {
        health.level
    } else {
        crate::health::Level::Ok
    };
    use crate::health::Level;
    let soft = match (awake, lv) {
        (false, _) => pal.lav_soft,
        (_, Level::Memory) => crate::theme::rgb(if pal.dark { 0x4A2530 } else { 0xFCE1E7 }),
        (_, Level::Behind) => crate::theme::rgb(if pal.dark { 0x4A3A1E } else { 0xFCF0D6 }),
        _ => pal.mint_soft,
    };
    let ink = match lv {
        Level::Memory => crate::theme::rgb(if pal.dark { 0xFF8FA3 } else { 0xC2364F }),
        Level::Behind => crate::theme::rgb(if pal.dark { 0xF2C46B } else { 0xA66F0C }),
        Level::Ok => pal.mint_ink,
    };
    painter.rect_filled(collar, draw::rr(18.0), soft);
    if lv != Level::Ok {
        painter.rect_stroke(
            collar.shrink(1.0),
            draw::rr(17.0),
            egui::Stroke::new(2.0, ink),
            egui::StrokeKind::Inside,
        );
    }
    let dot = match (awake, lv) {
        (false, _) => pal.light_off,
        (_, Level::Memory) => crate::theme::rgb(0xD6455F),
        (_, Level::Behind) => crate::theme::rgb(0xC98A14),
        _ => pal.green,
    };
    let with_words = collar.height() >= 50.0;
    let c = Pos2::new(
        collar.center().x,
        if with_words {
            collar.top() + 20.0
        } else {
            collar.center().y
        },
    );
    painter.circle_filled(c, 10.0, pal.sheet);
    if awake {
        painter.circle_filled(
            c,
            8.0,
            Color32::from_rgba_unmultiplied(dot.r(), dot.g(), dot.b(), 90),
        );
    }
    painter.circle_filled(c, 5.0, dot);
    let (title, detail) = status(state);
    if with_words {
        let font = draw::heavy(12.0);
        let shown = if awake && lv != Level::Ok {
            health.short_text()
        } else {
            title.to_string()
        };
        let t = draw::fit(&painter, &shown, &font, collar.width() - 8.0);
        painter.text(
            Pos2::new(c.x, collar.bottom() - 7.0),
            Align2::CENTER_BOTTOM,
            t,
            font,
            if awake { ink } else { pal.muted },
        );
    }
    let tip = if awake {
        format!(
            "{}\n\nGame: {}\nPC memory: {}\n{title}: {detail}{}",
            health.title(),
            health.game_line(),
            health.memory_line(),
            if health.tip().is_empty() {
                String::new()
            } else {
                format!("\n\n{}", health.tip())
            }
        )
    } else {
        format!("{title}: {detail}")
    };
    ui.interact(collar, ui.scope_id().with("collar"), Sense::hover())
        .on_hover_text(tip);
    picked
}

/// "Awake" or "Asleep", and the line under it.
pub fn status(state: &State) -> (&'static str, String) {
    use crate::state::Watch;
    let here = state.here().filter(|w| !w.map.is_empty());
    match state.watch() {
        Watch::Starting => ("Waking", "starting to watch for the game".into()),
        Watch::Watching { interfaces } => (
            "Awake",
            match (here, &state.traffic) {
                (Some(w), _) => match &w.label {
                    Some(l) if !l.is_empty() => format!("{l} · {}", w.map),
                    _ => w.map.clone(),
                },
                (None, Some(d)) => format!("game traffic on {d}"),
                (None, None) => {
                    format!("watching {interfaces} network interfaces; play, and bags show up")
                }
            },
        ),
        Watch::Asleep(why) => ("Asleep", why),
        Watch::Replayed { packets } => {
            ("Awake", format!("read a recording: {packets} game packets"))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn item_look(
    ui: &egui::Ui,
    pics: &mut Pictures,
    pal: &Palette,
    r: Rect,
    (label, icon): (&str, &'static str),
    on: bool,
    over: bool,
    unread: usize,
    words: bool,
) {
    let painter = ui.painter();
    let rad = (r.height() / 2.0).min(22.0);
    let body = Rect::from_min_size(r.min, Vec2::new(r.width(), r.height() - 4.0));
    if on && pal.look == crate::theme::Look::Glass {
        // the Glass look: a white tile that lifts off, with the icon in the main colour
        draw::shadow(painter, body, rad, pal);
        painter.rect_filled(
            body,
            draw::rr(rad),
            if pal.dark {
                Color32::from_white_alpha(34)
            } else {
                Color32::WHITE
            },
        );
    } else if on {
        // a lavender pillow on a darker ledge
        painter.rect_filled(
            body.translate(Vec2::new(0.0, 4.0)),
            draw::rr(rad),
            pal.primary_deep,
        );
        draw::gradient(painter, body, rad, pal.primary_light, pal.primary);
    } else if over {
        painter.rect_filled(body, draw::rr(rad), pal.primary_soft);
    }
    let ink = if on && pal.look == crate::theme::Look::Glass {
        pal.primary
    } else if on {
        Color32::WHITE
    } else {
        pal.muted
    };
    let is = 20.0;
    if words {
        let font = draw::heavy(12.5);
        let text_h = 12.5;
        let total = is + 5.0 + text_h;
        let top = body.top() + (body.height() - total) / 2.0;
        pics.icon(
            ui,
            icon,
            Rect::from_min_size(Pos2::new(body.center().x - is / 2.0, top), Vec2::splat(is)),
            ink,
        );
        let t = draw::fit(painter, label, &font, r.width() - 6.0);
        painter.text(
            Pos2::new(body.center().x, top + is + 3.0),
            Align2::CENTER_TOP,
            t,
            font,
            ink,
        );
    } else {
        pics.icon(
            ui,
            icon,
            Rect::from_center_size(body.center(), Vec2::splat(is)),
            ink,
        );
    }
    if unread > 0 {
        // a pink count on the corner
        let n = if unread >= 99 {
            "99".to_string()
        } else {
            unread.to_string()
        };
        let font = draw::bold(10.5);
        let w = painter
            .layout_no_wrap(n.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        let (bw, bh) = ((w + 9.0).max(18.0), 18.0);
        let b = Rect::from_min_size(
            Pos2::new(r.center().x + 4.0, r.top() + if words { 2.0 } else { -2.0 }),
            Vec2::new(bw, bh),
        );
        painter.rect_filled(b.expand(2.0), draw::rr((bh + 4.0) / 2.0), pal.sheet);
        painter.rect_filled(b, draw::rr(bh / 2.0), pal.pink);
        painter.text(b.center(), Align2::CENTER_CENTER, n, font, Color32::WHITE);
    }
}
