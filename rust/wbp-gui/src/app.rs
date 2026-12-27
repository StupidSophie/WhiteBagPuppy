//! The window: the sidebar down the left, and the page (its title, then its cards) on the soft lilac page. Watching
//! starts with "Start watching" (or straight away with "Start watching when the app opens", as the Java pup).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use eframe::egui::{self, Rect, Vec2};
use wbp_app::Settings;

use crate::draw::{self, Pictures};
use crate::live::{self, Msg, Source};
use crate::pages;
use crate::sidebar::{self, Page};
use crate::state::{State, Watch};
use crate::theme::{Accent, Palette};

/// How the window was started.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub replay: Option<PathBuf>,
    /// save a picture of the window here once it has settled, then close (for checking the look)
    pub screenshot: Option<PathBuf>,
    /// open on this page
    pub page: Option<Page>,
    /// the settings file
    pub settings: PathBuf,
    /// show the proc overlay with made-up rows (for checking its look without the game)
    pub proc_demo: bool,
}

/// The engine thread while watching.
struct Feed {
    rx: Receiver<Msg>,
    cmds: std::sync::mpsc::Sender<live::Cmd>,
    stop: Arc<AtomicBool>,
}

pub struct PupApp {
    pub settings: Settings,
    pub pal: Palette,
    pub page: Page,
    pub state: State,
    feed: Option<Feed>,
    pub replay: Option<PathBuf>,
    ctx: egui::Context,
    /// the game's items and sprites, once the engine has read them
    pub files: Arc<OnceLock<wbp_items::GameFiles>>,
    pub pics: Pictures,
    /// puppy pats this session, and the guild's total
    pub pats: crate::pats::Pats,
    /// the private Bag Diary sync, once this pup posts
    diary: Option<wbp_post::diary::Diary>,
    /// the proc overlay's mouse handling
    pub proc_ui: crate::proc_overlay::Handling,
    /// the /pup link lock (Java 2.34.80)
    pub gate: crate::gate::Gate,
    /// made-up proc rows (`--proc-demo`)
    pub proc_demo: bool,
    /// the background's textures
    pub backgrounds: crate::backgrounds::Backgrounds,
    /// your own background picture, if there is one
    pub picture: crate::picture::Picture,
    /// bags already seen on the Loot page
    loot_seen: usize,
    started: Instant,
    frames: u64,
    screenshot: Option<PathBuf>,
    asked_for_shot: bool,
    /// why the settings couldn't all be read
    pub settings_problem: Option<String>,
    pub ui_state: pages::UiState,
    /// when the window opened (Unix seconds): "this session"
    pub started_secs: i64,
}

impl PupApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: Options) -> PupApp {
        let (settings, problem) = Settings::load(&opts.settings);
        let pal = Palette::new(
            settings.flag("theme.dark", false),
            Accent::of(settings.get("theme.accent")),
        );
        draw::install_fonts(&cc.egui_ctx);
        style(&cc.egui_ctx, &pal);
        let page = opts
            .page
            .unwrap_or_else(|| Page::of(settings.get_or("ui.tab", "home")));
        let ui_state = pages::UiState::from(&settings);
        let mut app = PupApp {
            settings,
            pal,
            page,
            state: State::default(),
            feed: None,
            replay: opts.replay,
            ctx: cc.egui_ctx.clone(),
            files: Arc::new(OnceLock::new()),
            pics: Pictures::default(),
            pats: Default::default(),
            diary: None,
            proc_ui: Default::default(),
            gate: Default::default(),
            proc_demo: opts.proc_demo,
            backgrounds: Default::default(),
            picture: Default::default(),
            loot_seen: 0,
            started: Instant::now(),
            frames: 0,
            screenshot: opts.screenshot,
            asked_for_shot: false,
            settings_problem: problem,
            ui_state,
            started_secs: chrono::Local::now().timestamp(),
        };
        let dir = live::data_dir(&app.settings);
        app.picture.find(&cc.egui_ctx, &dir, false);
        app.sync_diary(); // a queue left last time drains even before a new line
        app.restyle(&cc.egui_ctx);
        // 2.34.80: the pup only works with a /pup link Biscuit knows
        let locked = crate::gate::at_start(&mut app);
        if !locked && (app.replay.is_some() || app.settings.flag("autostart", false)) {
            app.start_watching();
        } else {
            app.state.watch = Some(Watch::Asleep("Press Start watching".into()));
        }
        app
    }

    pub fn is_watching(&self) -> bool {
        self.feed.is_some()
    }

    pub fn start_watching(&mut self) {
        if self.feed.is_some() || self.gate.locked() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let source = match &self.replay {
            Some(p) => Source::Replay(p.clone()),
            None => Source::Live,
        };
        if self.replay.is_some() {
            // a recording starts over from its beginning
            self.state = State::default();
        }
        self.state.watch = Some(Watch::Starting);
        let (rx, cmds) = live::start(
            source,
            &self.settings,
            self.files.clone(),
            self.ctx.clone(),
            stop.clone(),
        );
        self.feed = Some(Feed { rx, cmds, stop });
    }

    pub fn stop_watching(&mut self) {
        if let Some(f) = self.feed.take() {
            f.stop.store(true, Ordering::Relaxed);
            // what it said before stopping
            while let Ok(m) = f.rx.try_recv() {
                self.take(m);
            }
        }
        self.state.apply(Msg::Asleep("Press Start watching".into()));
    }

    /// One message from the engine: the UPE's settings go into the shared settings (and are saved), the rest into
    /// what the window shows.
    fn take(&mut self, m: Msg) {
        if let Msg::Event(wbp_app::Event::UpeNotFresh(why)) = &m {
            let mut s = "*tilts head* The UPE has to start on a brand-new character.\n".to_string();
            for w in why {
                s += &format!("\n\u{2717} {w}");
            }
            s += "\n\nMake a new character, load in on it, then press this again.";
            self.ui_state.upe_said = Some((s, std::time::Instant::now()));
        }
        if let Msg::Event(wbp_app::Event::UpeSettings(changed)) = &m {
            live::merge_upe(&mut self.settings, changed);
            self.save_settings();
            return;
        }
        // a proc, or ready again (Java 2.34.50): its sound, when that's on
        if let Msg::Event(wbp_app::Event::Proc { ready, family, .. }) = &m {
            let key = if *ready {
                "proc.readySound"
            } else {
                "proc.sound"
            };
            // each item's own switch (Java 2.34.70), else the shared one
            if crate::sound::proc_setting(&self.settings, key, *family) && self.replay.is_none() {
                let level = crate::sound::Level::of(&self.settings);
                let dir = crate::sound::folder(&live::data_dir(&self.settings));
                if *ready {
                    crate::sound::play_proc_ready(level, &dir, *family);
                } else {
                    crate::sound::play_proc(level, &dir, *family);
                }
            }
        }
        // a Divine item, in any bag colour (even one that isn't posted): the chime (Java 2.34.43)
        if let Msg::Event(
            wbp_app::Event::Bag { items, .. } | wbp_app::Event::QuietBag { items, .. },
        ) = &m
        {
            if items
                .iter()
                .any(|i| i.rarity == wbp_core::enchant::Rarity::Divine)
                && self.settings.flag("divine.sound", true)
            {
                crate::sound::play_divine(
                    crate::sound::Level::of(&self.settings),
                    &crate::sound::folder(&live::data_dir(&self.settings)),
                );
            }
        }
        self.state.apply(m);
    }

    /// Asks the engine to do something (if it's watching). False if it isn't.
    pub fn ask(&mut self, c: live::Cmd) -> bool {
        match &self.feed {
            Some(f) => f.cmds.send(c).is_ok(),
            None => false,
        }
    }

    /// Posting settings changed: a pup that's watching takes them as it goes. It doesn't start over, which would
    /// forget the area and character it has seen (bags would then say "somewhere~" and "you!").
    /// The private Bag Diary sync (Java 2.34.38), only while this pup posts ("Post from this pup"), never for a
    /// recording: started with the `/pup` link, given a new one, or told to hold its queue.
    pub fn sync_diary(&mut self) {
        let on = self.settings.flag("rust.posting", false) && self.replay.is_none();
        let link = on
            .then(|| wbp_post::links::biscuit_link_in(&live::link_boxes(&self.settings)))
            .flatten();
        match &self.diary {
            Some(d) => d.set_link(link),
            None if on => {
                self.diary = Some(wbp_post::diary::Diary::start(
                    &live::data_dir(&self.settings),
                    link,
                    "WhiteBagPuppy-Diary",
                ))
            }
            None => {}
        }
    }

    /// A line in the pup's diary (Home).
    pub fn note(&mut self, line: String) {
        self.state.note(line);
    }

    /// New diary lines to the Bag Diary, while it's on.
    fn diary_lines(&mut self) {
        let fresh = self.state.take_fresh();
        let on = self.settings.flag("rust.posting", false) && self.replay.is_none();
        let Some(d) = self.diary.as_ref().filter(|_| on) else {
            return;
        };
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let home = wbp_post::diary::home_dir();
        for (line, who) in fresh {
            d.add(wbp_post::diary::entry_line(&stamp, &line, &home), &who);
        }
    }

    pub fn posting_changed(&mut self) {
        self.sync_diary();
        let c = live::Cmd::Settings(Box::new((
            live::post_config(&self.settings),
            live::upe_config(&self.settings),
        )));
        if self.feed.is_some() && !self.ask(c) {
            self.stop_watching();
            self.start_watching();
        }
    }

    /// Saves the links typed on Settings (with https:// added where it was left off, as the Java pup does).
    pub fn save_links(&mut self) {
        let ping = self.ui_state.ping.trim().to_string();
        for (key, value) in [
            ("webhook.url", self.ui_state.webhook.trim().to_string()),
            ("deaths.url", self.ui_state.deaths_url.trim().to_string()),
        ] {
            let v = if value.is_empty() {
                value
            } else {
                wbp_post::message::with_scheme(&value)
            };
            self.settings.set(key, v);
        }
        self.settings.set("ping.userId", ping.clone());
        self.ui_state.webhook = self.settings.get_or("webhook.url", "").to_string();
        self.ui_state.deaths_url = self.settings.get_or("deaths.url", "").to_string();
        let url = self.ui_state.webhook.clone();
        let line = if !url.is_empty() && !wbp_post::message::is_valid_url(&url) {
            "*tilts head* that isn't a Discord webhook or a Biscuit link (type /pup link in Discord for one)."
        } else if !ping.is_empty() && !ping.chars().all(|c| c.is_ascii_digit()) {
            "*tilts head* the ping user ID should be a number like 123456789012345678."
        } else {
            "*boop* saved!"
        };
        self.ui_state.saved = Some((line.to_string(), Instant::now()));
        self.save_settings();
        self.posting_changed();
    }

    /// Shows a page (and remembers it, as the Java's "ui.tab").
    pub fn go(&mut self, p: Page) {
        self.page = p;
        self.settings.set("ui.tab", p.key());
        self.save_settings();
    }

    /// Picks the app icon: the window's and the taskbar's change straight away.
    pub fn set_icon(&mut self, i: crate::app_icon::Icon) {
        self.settings.set("app.icon", i.key());
        self.save_settings();
        let data = Arc::new(icon_data(i));
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::Icon(Some(data)));
    }

    /// The colours changed (dark mode or the main colour, on Settings): no restart needed.
    pub fn restyle(&mut self, ctx: &egui::Context) {
        let mut pal = Palette::new(
            self.settings.flag("theme.dark", false),
            Accent::of(self.settings.get("theme.accent")),
        );
        if self.background() == crate::backgrounds::Preset::Picture {
            let pct = self
                .settings
                .get("card.opacity")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(45);
            pal = pal.with_card_opacity(pct);
        }
        self.pal = pal;
        style(ctx, &self.pal);
    }

    /// The background on show ("background.preset"; your picture only if there is one).
    pub fn background(&self) -> crate::backgrounds::Preset {
        use crate::backgrounds::Preset;
        match Preset::of(self.settings.get("background.preset"), self.picture.have()) {
            Preset::Picture if !self.picture.have() => Preset::Plain,
            p => p,
        }
    }

    pub fn save_settings(&mut self) {
        if let Err(e) = self.settings.save() {
            self.state.apply(Msg::Event(wbp_app::Event::Note(format!(
                "couldn't save the settings: {e}"
            ))));
        }
    }

    fn screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else {
            return;
        };
        // settled: watching (or asleep) and a moment gone, and a few frames drawn
        let settled = !matches!(self.state.watch(), Watch::Starting)
            && self.started.elapsed().as_millis() > 1500;
        if !self.asked_for_shot && settled && self.frames > 10 {
            self.asked_for_shot = true;
            let c = ctx.clone();
            ctx.request_screenshot(move |img| {
                let [w, h] = img.resolution();
                let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                if let Err(e) = write_png(&path, w as u32, h as u32, &rgba) {
                    eprintln!("couldn't save the screenshot: {e}");
                }
                c.send_viewport_cmd(egui::ViewportCommand::Close);
                c.request_repaint();
            });
        }
        ctx.request_repaint();
    }
}

/// An app icon for the window and taskbar, 64 pixels square.
pub fn icon_data(i: crate::app_icon::Icon) -> egui::IconData {
    let month = chrono::Datelike::month(&chrono::Local::now());
    egui::IconData {
        rgba: crate::app_icon::rgba(i, month, 64),
        width: 64,
        height: 64,
    }
}

fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut e = png::Encoder::new(f, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().map_err(std::io::Error::other)?;
    w.write_image_data(rgba).map_err(std::io::Error::other)
}

/// egui's own widgets in the pup's colours.
pub fn style(ctx: &egui::Context, pal: &Palette) {
    let mut v = if pal.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = pal.page;
    v.window_fill = pal.sheet;
    v.extreme_bg_color = pal.lav_soft;
    v.faint_bg_color = pal.lav_soft;
    v.override_text_color = Some(pal.ink);
    v.hyperlink_color = pal.primary_deep;
    v.selection.bg_fill = pal.primary_soft;
    v.selection.stroke = egui::Stroke::new(1.0, pal.primary_deep);
    v.text_cursor.stroke = egui::Stroke::new(2.0, pal.pink_ink);
    v.window_stroke = egui::Stroke::new(1.0, pal.card_edge);
    v.window_corner_radius = draw::rr(18.0);
    v.menu_corner_radius = draw::rr(12.0);
    let w = &mut v.widgets;
    for (s, fill) in [
        (&mut w.noninteractive, pal.sheet),
        (&mut w.inactive, pal.lav_soft),
        (&mut w.hovered, pal.primary_soft),
        (&mut w.active, pal.primary_soft),
        (&mut w.open, pal.primary_soft),
    ] {
        s.bg_fill = fill;
        s.weak_bg_fill = fill;
        s.corner_radius = draw::rr(10.0);
        s.fg_stroke.color = pal.ink;
    }
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0, pal.line);
    w.inactive.bg_stroke = egui::Stroke::new(1.2, pal.line);
    w.hovered.bg_stroke = egui::Stroke::new(1.2, pal.primary);
    // a box you're typing in has a pink edge, as the Java's
    w.active.bg_stroke = egui::Stroke::new(2.0, pal.pink);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.spacing.interact_size.y = 26.0;
        s.text_styles
            .insert(egui::TextStyle::Body, draw::text(13.0));
        s.text_styles
            .insert(egui::TextStyle::Button, draw::bold(13.0));
        s.text_styles
            .insert(egui::TextStyle::Small, draw::text(11.0));
        s.text_styles
            .insert(egui::TextStyle::Heading, draw::heavy(22.0));
        s.text_styles
            .insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.0));
    });
}

impl eframe::App for PupApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let msgs: Vec<Msg> = self
            .feed
            .as_ref()
            .map(|f| f.rx.try_iter().collect())
            .unwrap_or_default();
        for m in msgs {
            self.take(m);
        }
        self.diary_lines();
        self.frames += 1;
        let ctx = ui.ctx().clone();
        // the /pup link lock: the whole window until Biscuit knows the link
        crate::gate::tick(self, &ctx);
        if self.gate.locked() {
            crate::gate::show(self, ui);
            self.screenshot(&ctx);
            return;
        }
        if self.page == Page::Loot {
            self.loot_seen = self.state.bags.len();
        }
        let whole = ui.max_rect();
        let compact = whole.width() < 940.0;
        let side_w = if compact {
            sidebar::W_COMPACT
        } else {
            sidebar::W
        };
        let side = Rect::from_min_size(whole.min, Vec2::new(side_w, whole.height()));
        let now = chrono::Local::now();
        let t = self.started.elapsed().as_millis();
        let look = sidebar::Look {
            pal: &self.pal,
            compact,
            unread: [
                0,
                self.state.bags.len().saturating_sub(self.loot_seen),
                0,
                0,
                0,
                0,
            ],
            month: chrono::Datelike::month(&now),
            // a blink every 4 s
            blink: t % 4000 < 160,
            backdrop: self.background() == crate::backgrounds::Preset::Picture,
            pets: crate::pats::mine(&self.settings),
        };
        // your picture goes behind the whole window (the sidebar's strip too); patterns behind the pages
        let preset = self.background();
        if preset == crate::backgrounds::Preset::Picture {
            let fit = self
                .settings
                .get_or("background.fit", "fill")
                .trim()
                .to_lowercase();
            let pos = self
                .settings
                .get_or("background.position", "center")
                .trim()
                .to_lowercase();
            self.picture
                .paint(ui, whole, &fit, &pos, self.pal.page, self.pal.dark);
        }
        match sidebar::show(ui, side, self.page, &self.state, &mut self.pics, &look) {
            Some(sidebar::Click::Page(p)) => self.go(p),
            Some(sidebar::Click::Pet) => {
                self.pats.pet(&mut self.settings);
                self.save_settings();
            }
            None => {}
        }

        // the page: its title, then its cards, scrolling when the window is smaller than they are
        let area = Rect::from_min_max(whole.min + Vec2::new(side_w, 0.0), whole.max);
        if preset != crate::backgrounds::Preset::Picture {
            self.backgrounds.paint(ui, preset, &self.pal, area);
        }
        let mut page_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut page_ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 26,
                        top: 18,
                        bottom: 20,
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        pages::show(self, ui);
                    });
            });

        // the proc cooldown overlay, a small window of its own (drawn inside this one for a screenshot)
        if self.screenshot.is_some() {
            ctx.set_embed_viewports(true);
        }
        crate::proc_overlay::show(self, &ctx);
        self.screenshot(&ctx);
        // the pup blinks, and the status keeps up
        ctx.request_repaint_after(std::time::Duration::from_millis(350));
    }

    fn on_exit(&mut self) {
        if let Some(f) = &self.feed {
            f.stop.store(true, Ordering::Relaxed);
        }
    }
}
