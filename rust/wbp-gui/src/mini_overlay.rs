//! The mini overlay (Java `MiniOverlay`): a small always-on-top window with this run's timer, live DPS, your last
//! white bag, the dry streak, fame per hour, bags this session, the dungeon's mods, pinned Tinker quests and your
//! next badge. On and off from Home ("overlay.on"), the × hides it, the – folds it to its title, right-click picks
//! the rows ("overlay.rows"), drag to move ("overlay.x/y"). "Only in dungeons" hides it in the Nexus, vault and realm.

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};

use crate::app::PupApp;
use crate::draw;

/// The rows you can show, in the order they're drawn (the Java's ids).
pub const ROWS: [(&str, &str); 15] = [
    ("run", "This run"),
    ("dps", "Live DPS (top 3)"),
    ("rundps", "Run DPS"),
    ("white", "Last white"),
    ("shiny", "Shinies"),
    ("dry", "Dry streak"),
    ("fame", "Fame per hour"),
    ("bags", "Bags this session"),
    ("boost", "Loot boosts"),
    ("mods", "Dungeon mods"),
    ("dust", "Dust"),
    ("quests", "Tinker quests"),
    ("badge", "Next badge"),
    ("pats", "Your puppy pats"),
    ("guildpats", "Total guild puppy pats"),
];
const DEFAULT_ROWS: &str = "run,dps,rundps,white,shiny,dry,fame,bags,boost,dust,quests,badge";
const W: f32 = 410.0;
const HEAD: f32 = 34.0;
const LINE: f32 = 21.0;

fn shown(app: &PupApp) -> Vec<String> {
    app.settings
        .get_or("overlay.rows", DEFAULT_ROWS)
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn two(v: u64) -> String {
    format!("{v:02}")
}

fn thousands(n: f64) -> String {
    wbp_app::fame_dungeons::thousands(n.round() as i64)
}

/// The next badge to unlock and how far off it is.
fn next_badge(app: &mut PupApp) -> String {
    let Some((logs, s, key)) = crate::badges_page::counted(app) else {
        return "-".into();
    };
    let got = wbp_app::badges::unlocked(&logs.unlocks, &key);
    let best = wbp_app::badges::all()
        .iter()
        .filter(|b| !got.iter().any(|u| u.id == b.id))
        .max_by(|a, b| {
            let p = |x: &wbp_app::badges::Badge| (s.of(&x.count) as f64 / x.need as f64).min(1.0);
            p(a).total_cmp(&p(b))
        });
    match best {
        None => "Every badge unlocked!".into(),
        Some(b) => {
            let left = (b.need - s.of(&b.count)).max(0);
            format!(
                "{}  ·  {}",
                b.name,
                if left == 0 {
                    "ready!".to_string()
                } else {
                    format!("{} to go", thousands(left as f64))
                }
            )
        }
    }
}

fn dry(app: &mut PupApp, map: &str) -> String {
    let key = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    let legacy = app.settings.get_or("accounts.legacyOwner", "").to_string();
    let mine = |a: &str| a == key || (a.is_empty() && (legacy.is_empty() || legacy == key));
    let runs: Vec<wbp_core::runlog::Run> = crate::loot_pages::runs(app)
        .into_iter()
        .filter(|r| mine(&r.account))
        .collect();
    let bags: Vec<wbp_core::lootlog::Entry> = crate::loot_pages::log(app)
        .iter()
        .filter(|e| mine(&e.account))
        .cloned()
        .collect();
    let skip = wbp_core::drystreak::skip_list(app.settings.get_or("dryStreak.skip", ""));
    let all = wbp_core::drystreak::compute(&runs, &bags, &skip);
    let dungeon = !map.is_empty() && wbp_core::runlog::is_dungeon(map);
    let here = all.iter().find(|s| dungeon && s.map == map);
    if dungeon && here.is_none() {
        return "First run here!".into();
    }
    let (s, where_) = match here {
        Some(s) => (Some(s), format!(" in {map}")),
        None => (
            all.iter().find(|s| s.map.is_empty()),
            " (all dungeons)".to_string(),
        ),
    };
    match s {
        Some(s) if s.runs > 0 => format!(
            "{} {} dry{where_}  ·  longest {}",
            s.current,
            if s.current == 1 { "run" } else { "runs" },
            s.longest
        ),
        _ => "-".into(),
    }
}

/// Pinned Tinker quests: each with what's left to bring.
fn quests(app: &PupApp) -> Vec<(String, String)> {
    let dir = crate::live::data_dir(&app.settings);
    let key = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    let Some((at, list)) = wbp_app::quests::read_saved(&dir.join("tinker-quests.txt"), &key) else {
        return vec![(
            "Tinker quests".into(),
            "Open the Tinkerer's quest window once".into(),
        )];
    };
    let ticks = wbp_app::quests::Ticks::read(&dir.join("tinker-ticks.txt"));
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
    let name = |id: i32| {
        files
            .get()
            .map_or(format!("item {id}"), |g| g.items.info(id).name)
    };
    let mut out = Vec::new();
    for q in list.iter().filter(|q| {
        let k = format!("{key}/{}", q.key());
        !q.completed && ticks.flag(&format!("{k}#pin")) && !ticks.flag(&format!("{k}#hide"))
    }) {
        let left = if wbp_app::quests::ready(q, &carried, &key, &ticks) {
            "Ready to hand in!".to_string()
        } else {
            let k = format!("{key}/{}", q.key());
            let mut pool = carried.clone();
            let mut need: Vec<(String, usize)> = Vec::new();
            for (i, &id) in q
                .requirements
                .clone()
                .unwrap_or_default()
                .iter()
                .enumerate()
            {
                if id <= 0 || ticks.has(&k, i) {
                    continue;
                }
                if let Some(p) = pool.iter().position(|&c| c == id) {
                    pool.remove(p);
                    continue;
                }
                let n = name(id);
                match need.iter_mut().find(|x| x.0 == n) {
                    Some(x) => x.1 += 1,
                    None => need.push((n, 1)),
                }
            }
            need.iter()
                .map(|(n, c)| {
                    if *c > 1 {
                        format!("{n} ×{c}")
                    } else {
                        n.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        out.push((q.name().to_string(), left));
        if out.len() >= 4 {
            break;
        }
    }
    if out.is_empty() {
        out.push((
            "Tinker quests".into(),
            "Pin quests on Me > Quests to see them here".into(),
        ));
    }
    let reset = wbp_app::quests::daily_reset(at);
    let now = chrono::Utc::now().timestamp_millis();
    out.push((
        "Daily reset".into(),
        if now < reset {
            format!("in {}", wbp_app::quests::countdown(reset - now))
        } else {
            "passed: see the Tinkerer".into()
        },
    ));
    out
}

/// "1h 5m" or "12m 30s" left.
fn left(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 {
        format!("{}h {}m", s / 3600, s % 3600 / 60)
    } else {
        format!("{}m {}s", s / 60, s % 60)
    }
}

/// The loot boosts' time left, counting down (not in the Nexus or the vault).
fn boost(app: &PupApp, map: &str) -> String {
    let Some(&(d, t, at)) = app.state.loot.get(&app.state.playing) else {
        return "None active".into();
    };
    let paused = crate::state::loot_paused(map);
    let gone = if paused {
        0
    } else {
        at.elapsed().as_millis() as i64
    };
    let (d, t) = ((d - gone).max(0), (t - gone).max(0));
    if d == 0 && t == 0 {
        return "None active".into();
    }
    let mut parts = Vec::new();
    if d > 0 {
        parts.push(format!("Drop {}", left(d)));
    }
    if t > 0 {
        parts.push(format!("Tier {}", left(t)));
    }
    format!(
        "{}{}",
        parts.join("  ·  "),
        if paused { "  (paused here)" } else { "" }
    )
}

/// Your character's dust (DUST_STAT: "1:5,5:2,4:3", green, red and purple).
fn dust(app: &PupApp) -> String {
    let Some((_, t)) = app.state.me.get(&app.state.playing) else {
        return "-".into();
    };
    let s = t.text(127);
    if s.is_empty() {
        return "-".into();
    }
    let mut d = [0i64; 3];
    for part in s.split(',') {
        let Some((i, n)) = part.split_once(':') else {
            continue;
        };
        let (Ok(i), Ok(n)) = (i.trim().parse::<i32>(), n.trim().parse::<i64>()) else {
            continue;
        };
        match i {
            1 => d[0] = n,
            5 => d[1] = n,
            4 => d[2] = n,
            _ => {}
        }
    }
    format!(
        "{} green  ·  {} red  ·  {} purple",
        thousands(d[0] as f64),
        thousands(d[1] as f64),
        thousands(d[2] as f64)
    )
}

/// Shinies you've looted: how many, and the last one.
fn shinies(app: &mut PupApp) -> String {
    let Some(book) = crate::collection::have_now(app).map(|h| h.book.clone()) else {
        return "-".into();
    };
    let ids: std::collections::HashSet<i32> = book
        .shinies
        .iter()
        .map(|i| i.id)
        .filter(|i| *i >= 0)
        .collect();
    let key = app.state.here().map(|w| w.key.clone()).unwrap_or_default();
    let legacy = app.settings.get_or("accounts.legacyOwner", "").to_string();
    let mine = |a: &str| {
        key.is_empty() || a == key || (a.is_empty() && (legacy.is_empty() || legacy == key))
    };
    let files = app.files.clone();
    let (mut n, mut last, mut name) = (0, 0i64, String::new());
    for e in crate::loot_pages::log(app)
        .iter()
        .filter(|e| mine(&e.account))
    {
        for &id in e.items.iter().filter(|i| ids.contains(i)) {
            n += 1;
            if e.at >= last {
                last = e.at;
                name = files
                    .get()
                    .map_or(format!("item {id}"), |g| g.items.info(id).name);
            }
        }
    }
    if n == 0 {
        return "None yet".into();
    }
    let days = (chrono::Utc::now().timestamp() - last).max(0) / 86400;
    let ago = match days {
        0 => "today".to_string(),
        1 => "yesterday".to_string(),
        d => format!("{d} days ago"),
    };
    format!("{} found  ·  last: {name}, {ago}", thousands(n as f64))
}

/// The guild's puppy pats (femcore.gay), fetched once a minute in the background.
fn guild_pats(app: &mut PupApp) -> String {
    let g = app
        .ui_state
        .guild_pats
        .get_or_insert_with(|| std::sync::Arc::new(std::sync::Mutex::new((-1, None))))
        .clone();
    let (total, at) = g.lock().map(|v| *v).unwrap_or((-1, None));
    if at.is_none_or(|t: std::time::Instant| t.elapsed().as_secs() >= 60) {
        if let Ok(mut v) = g.lock() {
            v.1 = Some(std::time::Instant::now());
        }
        let ctx = app.ctx();
        std::thread::spawn(move || {
            let got = ureq::get("https://femcore.gay/pup/pets")
                .timeout(std::time::Duration::from_secs(4))
                .call()
                .ok()
                .and_then(|r| r.into_string().ok())
                .and_then(|b| {
                    // {"total": 12345, ...}
                    let rest = &b[b.find("\"total\"")? + 7..];
                    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
                    rest.chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .parse::<i64>()
                        .ok()
                });
            if let (Some(t), Ok(mut v)) = (got, g.lock()) {
                v.0 = t.max(0); // a failed fetch keeps the last total; the next minute tries again
            }
            ctx.request_repaint();
        });
    }
    if total < 0 {
        "Loading…".into()
    } else {
        thousands(total as f64)
    }
}

/// The lines to draw (label, value, yours: drawn in the main colour).
fn rows(app: &mut PupApp) -> Vec<(String, String, bool)> {
    let on = shown(app);
    let here = app.state.here().cloned();
    let map = here.as_ref().map(|h| h.map.clone()).unwrap_or_default();
    let mut out: Vec<(String, String, bool)> = Vec::new();
    let runs = app
        .state
        .fights
        .get(&app.state.playing)
        .and_then(|r| r.first().cloned()); // newest first
    let fight = runs.as_ref().and_then(|r| {
        r.boards
            .iter()
            .rev()
            .find(|b| b.kind != wbp_core::dps::Kind::WholeRun)
            .cloned()
    });
    let whole = runs.as_ref().and_then(|r| {
        r.boards
            .iter()
            .find(|b| b.kind == wbp_core::dps::Kind::WholeRun)
            .cloned()
    });
    for (id, label) in ROWS {
        if !on.iter().any(|r| r == id) {
            continue;
        }
        let v = match id {
            "run" => match (&here, here.as_ref().and_then(|h| h.entered)) {
                (Some(h), Some(t)) if !h.map.is_empty() => {
                    let s = t.elapsed().as_secs();
                    let clock = if s >= 3600 {
                        format!("{}:{}:{}", s / 3600, two(s / 60 % 60), two(s % 60))
                    } else {
                        format!("{}:{}", s / 60, two(s % 60))
                    };
                    format!("{}  ·  {clock}", wbp_core::runlog::label(&h.map))
                }
                _ => "Not in game yet".into(),
            },
            "dps" => {
                out.push((
                    "Live DPS".into(),
                    match &fight {
                        None => "No damage seen yet this run".into(),
                        Some(b) => format!("{}{}", b.title, if b.killed { "  (dead)" } else { "" }),
                    },
                    false,
                ));
                for (i, place) in ["1st", "2nd", "3rd"].iter().enumerate() {
                    match fight.as_ref().and_then(|b| b.rows.get(i)) {
                        Some(r) => {
                            let mut t =
                                format!("{}   {}/s   {:.0}%", r.name, thousands(r.dps), r.percent);
                            if i == 2 {
                                if let Some((k, me)) = fight.as_ref().and_then(|b| {
                                    b.rows.iter().enumerate().skip(3).find(|(_, r)| r.you)
                                }) {
                                    t += &format!(
                                        "      (you: #{}, {}/s)",
                                        k + 1,
                                        thousands(me.dps)
                                    );
                                }
                            }
                            out.push((format!("   {place}"), t, r.you));
                        }
                        None => out.push((format!("   {place}"), "-".into(), false)),
                    }
                }
                continue;
            }
            "rundps" => match &whole {
                None => "No damage yet this run".into(),
                Some(b) => match b.rows.iter().enumerate().find(|(_, r)| r.you) {
                    None => "You haven't hit anything yet".into(),
                    Some((k, r)) => format!(
                        "{}/s   #{}/{}   {:.0}%",
                        thousands(r.dps),
                        k + 1,
                        b.rows.len(),
                        r.percent
                    ),
                },
            },
            "white" => {
                let last = app
                    .state
                    .bags
                    .iter()
                    .find(|b| b.drop.kind.colour() == wbp_core::bags::BagKind::White);
                match last {
                    None => "None yet this session".into(),
                    Some(b) => format!(
                        "{}  ·  {}",
                        b.items
                            .first()
                            .and_then(|i| i.name.clone())
                            .unwrap_or_else(|| "White bag".into()),
                        b.at
                    ),
                }
            }
            "dry" => {
                let mut c = std::mem::take(&mut app.ui_state.overlay_dry);
                let s = c.get(
                    app.state.files_version,
                    &map,
                    std::time::Duration::from_secs(10),
                    || dry(app, &map),
                );
                app.ui_state.overlay_dry = c;
                (*s).clone()
            }
            "fame" => match app
                .state
                .fame
                .get(&app.state.playing)
                .filter(|s| !s.samples.is_empty())
            {
                Some(s) => {
                    let (t0, f0) = s.samples[0];
                    let ms = chrono::Utc::now().timestamp_millis() - t0;
                    let gain = s.now - f0;
                    if ms > 60_000 {
                        format!(
                            "{}   ({}{} this session)",
                            thousands(gain as f64 / (ms as f64 / 3_600_000.0)),
                            if gain >= 0 { "+" } else { "-" },
                            thousands(gain.abs() as f64)
                        )
                    } else {
                        "-".into()
                    }
                }
                None => "-".into(),
            },
            "bags" => {
                let n = app.state.bags.len();
                let kinds: Vec<String> = [
                    wbp_core::bags::BagKind::White,
                    wbp_core::bags::BagKind::Red,
                    wbp_core::bags::BagKind::Orange,
                    wbp_core::bags::BagKind::Gold,
                ]
                .iter()
                .filter_map(|k| {
                    let c = app
                        .state
                        .bags
                        .iter()
                        .filter(|b| b.drop.kind.colour() == *k)
                        .count();
                    (c > 0).then(|| format!("{c} {}", k.name().to_lowercase()))
                })
                .collect();
                if kinds.is_empty() {
                    n.to_string()
                } else {
                    format!("{n}   ({})", kinds.join(", "))
                }
            }
            "shiny" => {
                let mut c = std::mem::take(&mut app.ui_state.overlay_shiny);
                let v = c.get(
                    app.state.files_version,
                    "",
                    std::time::Duration::from_secs(15),
                    || shinies(app),
                );
                app.ui_state.overlay_shiny = c;
                (*v).clone()
            }
            "boost" => boost(app, &map),
            "dust" => dust(app),
            "guildpats" => guild_pats(app),
            "mods" => match &here {
                Some(h) if !h.modifiers.is_empty() => h.modifiers.join(", "),
                _ => "None here".into(),
            },
            "quests" => {
                // what you carry is part of the key: picking an item up ticks it off straight away
                let carried: Vec<i32> = app
                    .state
                    .me
                    .get(&app.state.playing)
                    .map(|(_, t)| {
                        (12u8..=19)
                            .chain(131..=146)
                            .filter_map(|s| t.int(s))
                            .collect()
                    })
                    .unwrap_or_default();
                let key = format!(
                    "{}|{carried:?}",
                    app.state.here().map(|w| w.key.clone()).unwrap_or_default()
                );
                let mut c = std::mem::take(&mut app.ui_state.overlay_quests);
                let q = c.get(
                    app.state.files_version,
                    &key,
                    std::time::Duration::from_secs(5),
                    || quests(app),
                );
                app.ui_state.overlay_quests = c;
                for (l, v) in q.iter().cloned() {
                    out.push((l, v, false));
                }
                continue;
            }
            "badge" => next_badge(app),
            "pats" => thousands(
                app.settings
                    .get_or("pup.pets", "0")
                    .trim()
                    .parse::<f64>()
                    .unwrap_or(0.0),
            ),
            _ => continue,
        };
        out.push((label.to_string(), v, false));
    }
    out
}

fn turn_off(app: &mut PupApp) {
    app.settings.set("overlay.on", "false");
    app.save_settings();
}

pub fn show(app: &mut PupApp, ctx: &egui::Context) {
    if !app.settings.flag("overlay.on", false) {
        return;
    }
    let map = app.state.here().map(|h| h.map.clone()).unwrap_or_default();
    if app.settings.flag("overlay.dungeonsOnly", false) && !wbp_core::runlog::is_dungeon(&map) {
        return;
    }
    let small = app.settings.flag("overlay.small", false);
    let k = app
        .settings
        .get_or("overlay.scale", "1")
        .trim()
        .parse::<f32>()
        .unwrap_or(1.0)
        .clamp(0.7, 2.5);
    let width = app
        .settings
        .get_or("overlay.width", "410")
        .trim()
        .parse::<f32>()
        .unwrap_or(W)
        .clamp(300.0, 1000.0);
    let lines = if small { Vec::new() } else { rows(app) };
    let h = HEAD
        + if small {
            0.0
        } else {
            lines.len() as f32 * LINE + 10.0
        };
    let size = Vec2::new((width * k).ceil(), (h * k).ceil());
    ctx.request_repaint_after(std::time::Duration::from_secs(1)); // the run's clock
    let mut b = egui::ViewportBuilder::default()
        .with_title("Mini overlay")
        .with_decorations(false)
        .with_always_on_top()
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size(size)
        .with_min_inner_size(size)
        .with_max_inner_size(size);
    let saved = (
        app.settings
            .get("overlay.x")
            .and_then(|v| v.trim().parse::<i32>().ok()),
        app.settings
            .get("overlay.y")
            .and_then(|v| v.trim().parse::<i32>().ok()),
    );
    b = match saved {
        (Some(x), Some(y)) => b.with_position(Pos2::new(x as f32, y as f32)),
        _ => b.with_position(Pos2::new(30.0, 120.0)),
    };
    if ctx.embed_viewports() {
        // a screenshot: drawn on the window
        egui::Area::new(egui::Id::NULL.with("mini overlay preview"))
            .fixed_pos(Pos2::new(ctx.content_rect().right() - size.x - 30.0, 300.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                draw(app, &mut child, &lines, small, k, width);
            });
        return;
    }
    let id = egui::ViewportId::from_hash_of("mini overlay");
    ctx.show_viewport_immediate(id, b, |ui, _class| {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            turn_off(app);
            return;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| draw(app, ui, &lines, small, k, width));
        let at = ctx.input(|i| i.viewport().outer_rect.map(|r| r.min));
        let down = ctx.input(|i| i.pointer.any_down());
        if let (Some(at), false) = (at, down) {
            let differs = saved != (Some(at.x.round() as i32), Some(at.y.round() as i32));
            if differs && app.ui_state.overlay_placed {
                app.settings
                    .set("overlay.x", (at.x.round() as i32).to_string());
                app.settings
                    .set("overlay.y", (at.y.round() as i32).to_string());
                app.save_settings();
            }
            app.ui_state.overlay_placed = true;
        }
    });
}

fn draw(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    lines: &[(String, String, bool)],
    small: bool,
    k: f32,
    width: f32,
) {
    let pal = app.pal;
    let o = ui.max_rect().min;
    let whole = Rect::from_min_size(o, ui.max_rect().size());
    let see = app.settings.flag("overlay.seeThrough", false);
    let bg = if pal.dark {
        Color32::from_rgba_unmultiplied(30, 26, 40, if see { 190 } else { 245 })
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, if see { 200 } else { 248 })
    };
    let p = ui.painter().clone();
    // a white bag or a shiny: a few seconds of glow and a hopping pup (Java `flashLevel`)
    let (glow, colour) = match app.state.flash.filter(|f| {
        f.1 == crate::state::DANGER || app.settings.get_or("overlay.flash", "true") != "false"
    }) {
        Some((at, c)) if at.elapsed().as_millis() < 3500 => {
            let t = at.elapsed().as_secs_f64();
            let left = 3500.0 - t * 1000.0;
            (
                (left / 800.0).min(1.0) * (0.55 + 0.45 * (t * std::f64::consts::PI * 3.0).sin()),
                crate::theme::rgb(c),
            )
        }
        _ => (0.0, pal.line),
    };
    if glow > 0.0 {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(40));
    }
    let edge = if glow > 0.0 {
        draw::lerp(pal.line, colour, glow as f32)
    } else {
        pal.line
    };
    p.rect(
        whole.shrink(0.5),
        CornerRadius::same((14.0 * k) as u8),
        bg,
        Stroke::new(1.2 + glow as f32 * 2.0, edge),
        egui::StrokeKind::Inside,
    );
    for i in 1..7 {
        if glow <= 0.0 {
            break;
        }
        let a = (glow * 48.0 * (7 - i) as f64 / 6.0) as u8;
        let c = Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), a);
        p.rect_stroke(
            whole.shrink(1.5 + i as f32 * 1.5 * k),
            CornerRadius::same((13.0 * k) as u8),
            Stroke::new(1.5 * k, c),
            egui::StrokeKind::Inside,
        );
    }
    let hop = if glow > 0.0 {
        let t = app.state.flash.map_or(0.0, |f| f.0.elapsed().as_secs_f64());
        -((t * std::f64::consts::PI * 4.0).sin().abs() * 5.0) as f32
    } else {
        0.0
    };
    // the title bar: drag to move, right-click for the rows, – to fold, × to hide
    let bar = Rect::from_min_size(o, Vec2::new(whole.width(), HEAD * k));
    let resp = ui.interact(
        bar,
        ui.scope_id().with("overlay bar"),
        Sense::click_and_drag(),
    );
    if resp.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    let month = chrono::Datelike::month(&chrono::Local::now());
    let pup = Rect::from_min_size(o + Vec2::new(8.0, 4.0 + hop) * k, Vec2::splat(26.0 * k));
    app.pics.pup(
        ui,
        (
            crate::pup_art::Face::Open,
            crate::pup_art::Ears::Up,
            crate::pup_art::Tail::Up,
        ),
        month,
        pup,
    );
    // a danger warning takes the title's place for 12 seconds, in red (Java's `dangerText`)
    match app
        .state
        .danger
        .as_ref()
        .filter(|d| d.0.elapsed().as_secs() < 12)
    {
        Some((_, text)) => {
            let room = (width - 40.0 - 56.0) * k;
            let font = draw::bold(12.0 * k);
            let mut cut = text.clone();
            let fits = |s: &str| {
                ui.fonts_mut(|f| {
                    f.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
                        .size()
                        .x
                }) <= room
            };
            while !fits(&cut) && cut.chars().count() > 6 {
                cut.pop();
                cut.pop();
                cut.push('…');
                if fits(&cut) {
                    break;
                }
                cut.pop();
            }
            p.text(
                o + Vec2::new(40.0, HEAD / 2.0) * k,
                Align2::LEFT_CENTER,
                cut,
                font,
                crate::theme::rgb(0xFF7A85),
            );
        }
        None => {
            p.text(
                o + Vec2::new(40.0, HEAD / 2.0) * k,
                Align2::LEFT_CENTER,
                wbp_core::app_name::get(),
                draw::bold(13.0 * k),
                pal.ink,
            );
        }
    }
    let close = Rect::from_center_size(
        o + Vec2::new(width - 16.0, HEAD / 2.0) * k,
        Vec2::splat(20.0 * k),
    );
    let fold = Rect::from_center_size(
        o + Vec2::new(width - 40.0, HEAD / 2.0) * k,
        Vec2::splat(20.0 * k),
    );
    for (r, t) in [(close, "×"), (fold, if small { "+" } else { "–" })] {
        let hit = ui.interact(r, ui.scope_id().with(t), Sense::click());
        if hit.hovered() {
            p.rect_filled(r, CornerRadius::same((6.0 * k) as u8), pal.primary_soft);
        }
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            t,
            draw::bold(15.0 * k),
            pal.muted,
        );
        if hit.clicked() {
            if t == "×" {
                turn_off(app);
            } else {
                app.settings.set("overlay.small", (!small).to_string());
                app.save_settings();
            }
        }
    }
    resp.context_menu(|ui| menu(app, ui));
    if small {
        return;
    }
    let mut y = o.y + HEAD * k + 4.0 * k;
    let label_w = 132.0 * k;
    for (l, v, mine) in lines {
        let lf = draw::bold(11.5 * k);
        let vf = draw::text(12.5 * k);
        p.text(
            Pos2::new(o.x + 14.0 * k, y + LINE * k / 2.0),
            Align2::LEFT_CENTER,
            l,
            lf,
            pal.muted,
        );
        let room = whole.right() - (o.x + 14.0 * k + label_w) - 12.0 * k;
        let t = draw::fit(&p, v, &vf, room);
        p.text(
            Pos2::new(o.x + 14.0 * k + label_w, y + LINE * k / 2.0),
            Align2::LEFT_CENTER,
            t,
            vf,
            if *mine { pal.pink_ink } else { pal.ink },
        );
        y += LINE * k;
    }
    let body = Rect::from_min_max(Pos2::new(o.x, o.y + HEAD * k), whole.max);
    ui.interact(body, ui.scope_id().with("overlay body"), Sense::click())
        .context_menu(|ui| menu(app, ui));
}

/// Right-click: which rows, and how it looks.
fn menu(app: &mut PupApp, ui: &mut egui::Ui) {
    ui.label(egui::RichText::new("Rows").strong());
    let mut on = shown(app);
    let mut changed = false;
    for (id, label) in ROWS {
        let mut b = on.iter().any(|r| r == id);
        if ui.checkbox(&mut b, label).changed() {
            if b {
                on.push(id.to_string());
            } else {
                on.retain(|r| r != id);
            }
            changed = true;
        }
    }
    if changed {
        // in the Java's order, keeping rows this pup doesn't draw (the Java pup's) as they were
        let mut keep: Vec<String> = on.clone();
        keep.dedup();
        app.settings.set("overlay.rows", keep.join(","));
        app.save_settings();
    }
    ui.separator();
    for (key, label, dflt) in [
        ("overlay.dungeonsOnly", "Only in dungeons", false),
        ("overlay.seeThrough", "See-through", false),
        ("overlay.flash", "Flash when a white bag drops", true),
    ] {
        let mut b = app.settings.flag(key, dflt);
        if ui.checkbox(&mut b, label).changed() {
            app.settings.set(key, b.to_string());
            app.save_settings();
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        let k = app
            .settings
            .get_or("overlay.scale", "1")
            .trim()
            .parse::<f32>()
            .unwrap_or(1.0);
        if ui.button("Smaller").clicked() {
            app.settings
                .set("overlay.scale", format!("{:.2}", (k - 0.1).clamp(0.7, 2.5)));
            app.save_settings();
        }
        if ui.button("Bigger").clicked() {
            app.settings
                .set("overlay.scale", format!("{:.2}", (k + 0.1).clamp(0.7, 2.5)));
            app.save_settings();
        }
        let w = app
            .settings
            .get_or("overlay.width", "410")
            .trim()
            .parse::<f32>()
            .unwrap_or(W);
        if ui.button("Narrower").clicked() {
            app.settings.set(
                "overlay.width",
                format!("{}", (w - 40.0).clamp(300.0, 1000.0) as i32),
            );
            app.save_settings();
        }
        if ui.button("Wider").clicked() {
            app.settings.set(
                "overlay.width",
                format!("{}", (w + 40.0).clamp(300.0, 1000.0) as i32),
            );
            app.save_settings();
        }
    });
    if ui.button("Hide the overlay").clicked() {
        turn_off(app);
        ui.close();
    }
}
