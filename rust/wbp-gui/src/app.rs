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
    /// open on this tab of the page (its switch along the top), for checking the look
    pub tab: Option<usize>,
    /// and this tab of its second switch (`--tab 0.1`: Loot > Bags > History)
    pub subtab: Option<usize>,
    /// a third level for screenshots (Me > Characters > All characters: Characters, Graveyard, Close calls)
    pub mode: Option<usize>,
    /// start with this in the search box, for checking the look
    pub search: Option<String>,
    /// opened by Windows at sign-in (`--startup`): straight to the tray, watching
    pub startup: bool,
}

/// The engine thread while watching.
struct Feed {
    rx: Receiver<Msg>,
    cmds: std::sync::mpsc::Sender<live::Cmd>,
    stop: Arc<AtomicBool>,
}

pub struct PupApp {
    /// diary lines from threads of the window's own (a shared picture being posted)
    pub inbox: Arc<std::sync::Mutex<Vec<String>>>,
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
    /// the realm events watched, and which ones alert you (events.properties)
    pub events: wbp_core::realm_events::EventList,
    /// the little card in the corner of the screen (a callout copied, a realm event)
    pub toast: Option<crate::toast::Toast>,
    /// text to put on the clipboard on the next frame (a callout)
    copy_next: Option<String>,
    /// when the minute's chores (the weekly backup) last ran
    chores: Option<Instant>,
    /// the pup in the system tray (Windows), and when its menu was last brought up to date
    pub tray: crate::tray::Tray,
    tray_at: Option<Instant>,
    /// Quit was picked: the window closes for real
    quitting: bool,
    /// opened at sign-in: into the tray on the first frame
    tray_first: bool,
    /// "Keep sniffing in the tray?" is up, and whether to remember the answer
    pub close_ask: Option<bool>,
}

impl PupApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: Options) -> PupApp {
        let (settings, problem) = Settings::load(&opts.settings);
        let pal = Palette::with_look(
            settings.flag("theme.dark", false),
            Accent::of(settings.get("theme.accent")),
            crate::theme::Look::of(settings.get("theme.look")),
        );
        draw::set_look(pal.look);
        draw::install_fonts(&cc.egui_ctx);
        style(&cc.egui_ctx, &pal);
        let opts_page_none = opts.page.is_none();
        let page = opts
            .page
            .unwrap_or_else(|| Page::of(settings.get_or("ui.tab", "home")));
        let mut ui_state = pages::UiState::from(&settings);
        if let Some(q) = &opts.search {
            ui_state.search = q.clone();
        }
        if let Some(t) = opts.tab {
            match page {
                Page::Fights => ui_state.fights_tab = t,
                Page::Me => ui_state.me_tab = t,
                Page::Chat => ui_state.chat_tab = t,
                Page::Alerts => ui_state.alerts_tab = t,
                Page::Loot => ui_state.loot_tab = t,
                _ => {}
            }
        }
        if let Some(t) = opts.subtab {
            ui_state.bags_tab = t;
            ui_state.collection_tab = t;
            ui_state.badges_show = t;
            ui_state.chars_sub = t;
            ui_state.fame_sub = t;
            ui_state.badges_sub = t;
        }
        if let Some(m) = opts.mode {
            ui_state.chars_mode = m;
        }
        let mut app = PupApp {
            inbox: Default::default(),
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
            events: Default::default(),
            toast: None,
            copy_next: None,
            chores: None,
            tray: Default::default(),
            tray_at: None,
            quitting: false,
            tray_first: opts.startup && crate::tray::supported(),
            close_ask: None,
        };
        crate::startup::refresh(); // if it's on, point it at where the pup is now
        if let Ok(exe) = std::env::current_exe() {
            wbp_app::update::tidy(&exe); // the pup the last update replaced
        }
        app.events = wbp_core::realm_events::EventList::load(&crate::realm_events::file(&app));
        let dir = live::data_dir(&app.settings);
        app.picture.find(&cc.egui_ctx, &dir, false);
        app.sync_diary(); // a queue left last time drains even before a new line
        app.restyle(&cc.egui_ctx);
        // 2.34.80: the pup only works with a /pup link Biscuit knows
        let locked = crate::gate::at_start(&mut app);
        if !locked
            && (app.replay.is_some() || app.settings.flag("autostart", false) || opts.startup)
        {
            app.start_watching();
        } else {
            app.state.watch = Some(Watch::Asleep("Press Start watching".into()));
        }
        // a fresh install: the first-time setup (not for recordings, pictures or a page asked for)
        let fresh = !locked
            && app.replay.is_none()
            && app.screenshot.is_none()
            && opts_page_none
            && crate::setup::wanted(&app);
        // WBP_SETUP=1 shows it anyway (for pictures of it)
        if fresh || std::env::var_os("WBP_SETUP").is_some() {
            app.ui_state.setup = Some(crate::setup::first_step());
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
        // can't see the game after a while? work out why (Java's net check)
        if self.replay.is_none() {
            self.ui_state.net_check = Some(Instant::now());
        }
    }

    /// What the tray's menu says now.
    fn tray_look(&self) -> (String, bool, bool, bool) {
        let watching = self.is_watching();
        let bags = self.state.bags.len();
        let status = format!(
            "{}{}",
            if watching { "Watching" } else { "Asleep" },
            if bags > 0 {
                format!(
                    " · {bags} {} this session",
                    if bags == 1 { "bag" } else { "bags" }
                )
            } else {
                String::new()
            }
        );
        (
            status,
            watching,
            !self.settings.flag("sounds", true),
            self.settings.flag("overlay.on", false),
        )
    }

    pub fn ctx(&self) -> egui::Context {
        self.ctx.clone()
    }

    /// Hides the window; the pup carries on from the tray (Java `toTray`).
    pub fn tuck_in_tray(&mut self, ctx: &egui::Context) {
        let (status, watching, muted, overlay) = self.tray_look();
        let name = wbp_core::app_name::get();
        let look = crate::tray::Look {
            name: &name,
            status: &status,
            watching,
            muted,
            overlay,
        };
        let icon = crate::app_icon::Icon::of(self.settings.get("app.icon"));
        let month = chrono::Datelike::month(&chrono::Local::now());
        if self
            .tray
            .show(ctx, &look, crate::app_icon::rgba(icon, month, 32), 32)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.note(
                "*curls up by the clock* still watching from the tray: double-click me to open."
                    .into(),
            );
        } else {
            self.note("*tilts head* there's no system tray here, so I closed instead.".into());
            self.quit(ctx);
        }
    }

    /// Back from the tray.
    pub fn open_window(&mut self, ctx: &egui::Context) {
        self.tray.hide();
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    pub fn quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        self.tray.hide();
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        ctx.request_repaint();
    }

    /// The window's close button: to the tray, quit, or ask ("close.action", shared with the Java pup).
    fn close_button(&mut self, ctx: &egui::Context) {
        if self.quitting || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        let action = if crate::tray::supported() {
            self.settings.get_or("close.action", "ask").to_string()
        } else {
            "quit".into()
        };
        match action.as_str() {
            "quit" => {}
            "tray" => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.tuck_in_tray(ctx);
            }
            _ => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.close_ask = Some(true);
            }
        }
    }

    /// The tray's clicks, and its menu kept up to date (and the pup kept awake while it's there).
    fn tray_logic(&mut self, ctx: &egui::Context) {
        for a in self.tray.poll() {
            match a {
                crate::tray::Action::Open => self.open_window(ctx),
                crate::tray::Action::ToggleWatch => {
                    if self.is_watching() {
                        self.stop_watching();
                    } else {
                        self.start_watching();
                    }
                }
                crate::tray::Action::Mute => {
                    let on = self.settings.flag("sounds", true);
                    self.settings.set("sounds", (!on).to_string());
                    self.save_settings();
                }
                crate::tray::Action::Overlay => {
                    let on = self.settings.flag("overlay.on", false);
                    self.settings.set("overlay.on", (!on).to_string());
                    self.save_settings();
                }
                crate::tray::Action::Quit => self.quit(ctx),
            }
            self.tray_at = None;
        }
        if self.tray.showing() {
            if self.tray_at.is_none_or(|t| t.elapsed().as_secs() >= 2) {
                self.tray_at = Some(Instant::now());
                let (status, watching, muted, overlay) = self.tray_look();
                let name = wbp_core::app_name::get();
                self.tray.refresh(&crate::tray::Look {
                    name: &name,
                    status: &status,
                    watching,
                    muted,
                    overlay,
                });
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(1)); // the chores and the menu, while hidden
        }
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
        if let Msg::Event(wbp_app::Event::Puzzle { green, types, .. }) = &m {
            crate::puzzle_page::seen(self, *green, *types);
        }
        if let Msg::Event(wbp_app::Event::LegacyOwner(key)) = &m {
            // the first account: its vault is vault.txt (unless the Java pup already picked one)
            if self.settings.get_or("accounts.legacyOwner", "").is_empty() {
                self.settings.set("accounts.legacyOwner", key.clone());
                self.save_settings();
            }
            return;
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
                let s = crate::sound::Sounds::of(&self.settings);
                if *ready {
                    s.proc_ready(*family);
                } else {
                    s.proc(*family);
                }
            }
        }
        // a bag: its own sound (only the bags you watch), then a Divine item's chime and a shiny's sparkle, in any
        // bag colour, even one that isn't posted (Java 2.34.43, 2.34.66). Not while replaying a recording.
        if let Msg::Event(
            wbp_app::Event::Bag { items, drop, .. } | wbp_app::Event::QuietBag { items, drop, .. },
        ) = &m
        {
            if self.replay.is_none() {
                let s = crate::sound::Sounds::of(&self.settings);
                let watched = self
                    .settings
                    .flag(&live::bag_key(drop.kind), drop.kind.default_on());
                if drop.quiet.is_none() && watched {
                    s.bag(drop.kind);
                }
                if items
                    .iter()
                    .any(|i| i.rarity == wbp_core::enchant::Rarity::Divine)
                    && self.settings.flag("divine.sound", true)
                {
                    s.later(1000, |s| s.divine());
                }
                if items.iter().any(|i| i.shiny) && self.settings.flag("shiny.sound", true) {
                    s.later(900, |s| s.shiny());
                }
            }
        }
        // a dungeon (Java 2.34.63): its call, copied, when the callout is on
        if let Msg::Event(wbp_app::Event::Dungeon {
            map, server, here, ..
        }) = &m
        {
            if self.settings.flag("callout.on", false) {
                crate::callout::copy_call(self, map, server, here);
            }
        }
        // loaded into a dungeon (2.34.80): its sound, a moment after the loading screen
        if let Msg::Event(wbp_app::Event::LoadedIn { map, .. }) = &m {
            if self.replay.is_none()
                && wbp_app::callout::is_dungeon(map)
                && self.settings.flag("dungeon.sound", false)
            {
                crate::sound::Sounds::of(&self.settings).later(600, |s| s.dungeon());
            }
        }
        // someone said your name, whispered you, or said one of your words (Java's `onChat` and `ChatPings`)
        if let Msg::Event(wbp_app::Event::Chat { account, line }) = &m {
            let my_name = self
                .state
                .me
                .get(&account.index)
                .map(|(_, t)| t.name())
                .unwrap_or_default();
            if let Some(why) = crate::chat_page::pings(&self.settings).reason(line, &my_name) {
                // at most once every couple of seconds, so a busy chat doesn't turn into a song
                let quiet = self
                    .ui_state
                    .last_ping
                    .is_some_and(|t| t.elapsed().as_millis() < 2500);
                if self.replay.is_none() && !quiet {
                    self.ui_state.last_ping = Some(std::time::Instant::now());
                    crate::sound::Sounds::of(&self.settings).ping();
                }
                use wbp_core::chat::Kind;
                let place = match line.kind {
                    Kind::Guild => " in guild chat",
                    Kind::Party => " in party chat",
                    _ => "",
                };
                let who = if line.kind == Kind::Whisper {
                    &line.other
                } else {
                    &line.name
                };
                let note = format!(
                    "{account}*ears perk* {}{}",
                    if who.is_empty() { "Someone" } else { who },
                    if why == "a whisper" {
                        " whispered you".to_string()
                    } else {
                        format!(" said {why}{place}")
                    }
                );
                self.state.apply(Msg::Event(wbp_app::Event::Note(note)));
            }
        }
        // the game files were read: anything new since last time (Java `NewItems`), into the diary and new-items.txt
        if let Msg::Event(wbp_app::Event::GameFiles { .. }) = &m {
            if let (None, Some(g)) = (&self.replay, self.files.get()) {
                let dir = crate::live::data_dir(&self.settings);
                let ids_file = dir.join(wbp_app::new_items::IDS_FILE);
                let before = wbp_app::new_items::read_ids(&ids_file);
                let fresh = wbp_app::new_items::since(&before, &g.items);
                // only the pup keeping the logs adds to new-items.txt (the Java pup writes its own otherwise)
                let file =
                    crate::live::keeps_logs(&self.settings).then(|| dir.join("new-items.txt"));
                let line = wbp_app::new_items::report(&fresh, file.as_deref());
                wbp_app::new_items::write_ids(&ids_file, &g.items.item_ids());
                if let Some(l) = line {
                    self.state.apply(Msg::Event(wbp_app::Event::Note(l)));
                }
            }
        }
        // reading the game late (Java's `onBehind`)
        if let Msg::Event(wbp_app::Event::BehindNote(ms)) = &m {
            let high = self
                .state
                .memory
                .as_ref()
                .filter(|m| m.0 >= wbp_app::doctor::MEMORY_HIGH);
            let line = format!(
                "*pants* I'm running about {} s behind the game, so bags and sounds may come late.{}",
                ms / 1000,
                match high {
                    Some((m, _)) => format!(" Your PC is using {m}% of its memory: closing Chrome and other apps you're not using will help."),
                    None => " Your PC is busy: closing apps you're not using will help.".to_string(),
                }
            );
            self.state.apply(Msg::Event(wbp_app::Event::Note(line)));
        }
        // you nearly died (Java's `closeCall`)
        if let Msg::Event(wbp_app::Event::CloseCall { account, call: c }) = &m {
            let line =
                format!(
                "{account}*phew* close call! Down to {}% HP{}{}{}. (Me > Characters > All characters > Close calls)",
                c.percent(),
                if c.by.is_empty() { String::new() } else { format!(" from {}", c.by) },
                if c.where_.is_empty() { String::new() } else { format!(" in {}", c.where_) },
                if c.escaped { ", and you got out of there" } else { ", but you made it" }
            );
            self.state.apply(Msg::Event(wbp_app::Event::Note(line)));
        }
        // something that killed or nearly killed you is here (Java's `danger`): the diary, the sound if ticked, and
        // the overlay flashes red
        if let Msg::Event(wbp_app::Event::Danger {
            account,
            enemy,
            deaths,
            nearly,
        }) = &m
        {
            if self.settings.get_or("danger.on", "true") != "false" {
                let (why, short) = wbp_core::close_calls::danger_why(*deaths, *nearly);
                let line = format!("{account}*growls* careful! {enemy} is here ({why}).");
                self.state.apply(Msg::Event(wbp_app::Event::Note(line)));
                if self.replay.is_none() && self.settings.flag("danger.sound", false) {
                    crate::sound::Sounds::of(&self.settings).danger();
                }
                let now = std::time::Instant::now();
                self.state.danger = Some((now, format!("Careful: {enemy} ({short})")));
                self.state.flash = Some((now, crate::state::DANGER));
            }
        }
        // a realm event that alerts you (Java's `onEvent`): its sound, a pop-up and a line in the diary
        if let Msg::Event(wbp_app::Event::RealmEvent { entry: e, .. }) = &m {
            if self.settings.flag("realm.events.on", true) {
                if self.replay.is_none() {
                    let sound = self
                        .settings
                        .get_or("realm.events.sound", "Howl")
                        .to_string();
                    crate::realm_events::play(
                        &crate::sound::Sounds::of(&self.settings),
                        &sound,
                        &e.name,
                    );
                }
                if self.settings.flag("realm.events.toast", true) {
                    let how = e.how.first().map(String::as_str).unwrap_or("");
                    let why = match how {
                        "your quest arrow" => "Your quest arrow points to it",
                        "came into view" => "It's on your screen",
                        "Oryx announced it" => "Oryx announced it",
                        "game notification" => "The game announced it",
                        _ => "Spotted",
                    };
                    let line = if e.map.is_empty() {
                        why.to_string()
                    } else {
                        format!("{why} · {}", e.map)
                    };
                    self.toast = Some(crate::toast::Toast::new(
                        &format!("{} is up!", e.name),
                        &line,
                        false,
                    ));
                }
                let line = format!(
                    "*ears up* {}!{} ({})",
                    e.name,
                    if e.map.is_empty() {
                        String::new()
                    } else {
                        format!(" in {}", e.map)
                    },
                    e.how.join(", ")
                );
                self.state.apply(Msg::Event(wbp_app::Event::Note(line)));
            }
        }
        // an enchant you wanted (Java 2.34.63): its rule's sound, after the bag's own
        if let Msg::Event(wbp_app::Event::EnchantWanted { sound, quiet, .. }) = &m {
            if self.replay.is_none() {
                let sound = sound.clone();
                crate::sound::Sounds::of(&self.settings)
                    .later(if *quiet { 300 } else { 700 }, move |s| s.enchant(&sound));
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

    /// Something another thread can write diary lines with.
    pub fn say_handle(&self) -> Arc<dyn Fn(String) + Send + Sync> {
        let (inbox, ctx) = (self.inbox.clone(), self.ctx.clone());
        Arc::new(move |l: String| {
            if let Ok(mut v) = inbox.lock() {
                v.push(l);
            }
            ctx.request_repaint();
        })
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

    /// The enchant alerts or realm events changed: to the engine.
    pub fn alerts_changed(&mut self) {
        let a = live::alerts(&self.settings, &self.events);
        let _ = self.ask(live::Cmd::Alerts(a));
    }

    /// Puts this on the clipboard (on the next frame).
    pub fn copy(&mut self, text: String) {
        self.copy_next = Some(text);
    }

    pub fn posting_changed(&mut self) {
        self.sync_diary();
        let _ = self.ask(live::Cmd::KeepLogs(live::keeps_logs(&self.settings)));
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
        self.ui_state.setup = None; // picking a page puts the setup away (it's back next time until it's done)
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

    /// Reading a recording (nothing is saved or posted).
    pub fn replaying(&self) -> bool {
        self.replay.is_some()
    }

    /// When the window opened (this session).
    pub fn started(&self) -> std::time::Instant {
        self.started
    }

    /// The colours changed (dark mode or the main colour, on Settings): no restart needed.
    pub fn restyle(&mut self, ctx: &egui::Context) {
        let mut pal = Palette::with_look(
            self.settings.flag("theme.dark", false),
            Accent::of(self.settings.get("theme.accent")),
            crate::theme::Look::of(self.settings.get("theme.look")),
        );
        if pal.look != draw::look() {
            // a new look: its fonts (no restart needed, unlike the Java)
            draw::set_look(pal.look);
            draw::install_fonts(ctx);
        }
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
        self.dress();
    }

    /// What the pup wears, from the settings (the Wardrobe saves it there, as the Java pup does).
    pub fn dress(&mut self) {
        let s = &self.settings;
        let mut w = crate::pup_art::Wear::of(|k| s.get(k).map(str::to_string));
        w.dark = self.pal.dark;
        self.pics.wear = w;
    }

    /// The background on show ("background.preset"; your picture only if there is one).
    pub fn background(&self) -> crate::backgrounds::Preset {
        use crate::backgrounds::Preset;
        let saved = self.settings.get("background.preset");
        match Preset::of(saved, self.picture.have()) {
            Preset::Picture if !self.picture.have() => Preset::Plain,
            // the Glass look sits on the glow unless you picked a background
            Preset::Plain if saved.is_none() && self.pal.look == crate::theme::Look::Glass => {
                Preset::Glow
            }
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
    /// What happens whether the window shows or not (it keeps going from the tray): the engine's news, the diary,
    /// badges, the minute's chores, and the tray's clicks.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::single::ready(ctx);
        crate::crash::started();
        if crate::single::asked() {
            self.open_window(ctx); // the pup was opened again: this one comes to the front
        }
        let msgs: Vec<Msg> = self
            .feed
            .as_ref()
            .map(|f| f.rx.try_iter().collect())
            .unwrap_or_default();
        for m in msgs {
            self.take(m);
        }
        let said: Vec<String> = self
            .inbox
            .lock()
            .map(|mut v| std::mem::take(&mut *v))
            .unwrap_or_default();
        for l in said {
            self.note(l);
        }
        self.diary_lines();
        crate::badges_page::check(self); // new badges, when a file changed
                                         // once a minute: the weekly backup and the recaps (not while replaying a recording)
        if !self.replaying() && self.chores.is_none_or(|t| t.elapsed().as_secs() >= 60) {
            self.chores = Some(Instant::now());
            crate::app_card::weekly(self);
            crate::recap_card::tick(self);
        }
        self.tray_logic(ctx);
        crate::updater::tick(self);
        crate::upe_mini::tick(self);
        crate::presence::tick(self);
        if let Some(at) = self
            .ui_state
            .net_check
            .filter(|t| t.elapsed().as_secs() >= 45)
        {
            self.ui_state.net_check = None;
            let seen = self.state.heard.is_some_and(|h| h >= at);
            if self.is_watching() && !seen {
                self.note("*tilts head* I've been watching for 45 seconds and haven't seen the game yet. Checking why...".into());
                let say = self.say_handle();
                std::thread::spawn(move || {
                    for l in wbp_app::netcheck::run() {
                        say(format!("*sniff* {l}"));
                    }
                });
            }
        }
        // the PC's memory for the health chip, every couple of seconds
        if self
            .ui_state
            .memory_at
            .is_none_or(|t| t.elapsed().as_secs() >= 2)
        {
            self.ui_state.memory_at = Some(Instant::now());
            self.state.memory =
                crate::doctor_card::memory().map(|(t, f)| wbp_app::doctor::memory_use(t, f));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.close_button(ui.ctx());
        if self.tray_first {
            self.tray_first = false;
            self.tuck_in_tray(&ui.ctx().clone());
        }
        crate::tray_ask::show(self, ui.ctx());
        crate::accounts_card::modal(self, ui.ctx());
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
        let sleek = self.pal.look.sleek();
        let mono = self.pal.look == crate::theme::Look::Mono;
        let compact = whole.width() < if mono { 860.0 } else { 940.0 };
        let side_w = if sleek {
            if mono {
                0.0
            } else {
                crate::sleek::size(self.pal.look, compact)
            }
        } else if compact {
            sidebar::W_COMPACT
        } else {
            sidebar::W
        };
        let top_h = if mono {
            crate::sleek::size(self.pal.look, compact)
        } else {
            0.0
        };
        // Ctrl K: the search
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::K)) {
            self.ui_state.focus_search = true;
        }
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
        if sleek {
            let unread = look.unread;
            let nav_area = if mono {
                Rect::from_min_size(whole.min, Vec2::new(whole.width(), top_h))
            } else {
                side
            };
            if let Some(c) = crate::sleek::nav(self, ui, nav_area, compact, &unread) {
                crate::sound::Sounds::of(&self.settings).boop();
                match c {
                    crate::sleek::Click::Page(p) => self.go(p),
                    crate::sleek::Click::Search => self.ui_state.focus_search = true,
                    crate::sleek::Click::Watch => {
                        if self.state.watching() {
                            self.stop_watching();
                        } else {
                            self.start_watching();
                        }
                    }
                }
            }
        } else {
            match sidebar::show(ui, side, self.page, &self.state, &mut self.pics, &look) {
                Some(sidebar::Click::Page(p)) => self.go(p),
                Some(sidebar::Click::Pet) => {
                    self.pats.pet(&mut self.settings);
                    crate::sound::Sounds::of(&self.settings).boop(); // a soft boop, as the Java's petting
                    self.save_settings();
                    // pets count towards the puppy badges (badge-events.txt, shared with the Java pup)
                    let key = self.state.here().map(|w| w.key.clone()).unwrap_or_default();
                    let events = live::data_dir(&self.settings).join("badge-events.txt");
                    wbp_app::badges::note(&events, &key, "pet", chrono::Utc::now().timestamp());
                    self.ui_state.badges = None;
                    self.ui_state.badges_checked = None;
                }
                None => {}
            }
        }

        // the page: its title, then its cards, scrolling when the window is smaller than they are
        let area = Rect::from_min_max(whole.min + Vec2::new(side_w, top_h), whole.max);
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
        crate::mini_overlay::show(self, &ctx);
        crate::upe_mini::show(self, &ctx);
        crate::toast::show(self, &ctx);
        if let Some(t) = self.copy_next.take() {
            ctx.copy_text(t);
        }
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
