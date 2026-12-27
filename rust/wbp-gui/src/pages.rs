//! The pages, as the Java pup lays them out: Home (the bags to sniff for and the pup's own card, three number tiles
//! and the pup diary), with Settings as Home's second page; Loot (every bag this session, with its items); and UPE
//! (the contest's run, read from the shared settings and run file).

use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Vec2};
use wbp_app::Settings;
use wbp_core::bags::BagKind;
use wbp_core::enchant::Rarity;

use crate::app::PupApp;
use crate::draw;
use crate::icons::bag_colour;
use crate::live::bag_key;
use crate::sidebar::Page;
use crate::state::{BagRow, Watch};
use crate::theme::{rgb, Accent, Palette};
use crate::widgets::{self, Tone};

/// Me > Quests as last read: files version, account, the saved quests (when, which) and the ticks.
pub type QuestsRead = (
    u64,
    String,
    Option<(i64, Vec<wbp_app::quests::Quest>)>,
    wbp_app::quests::Ticks,
);

/// What the leaderboard's sending thread reports back: what got through, and when.
pub type BoardResult = std::sync::Arc<std::sync::Mutex<Option<(String, i64)>>>;

/// The guild's puppy pats (-1 until loaded) and when they were last asked for.
pub type GuildPats = std::sync::Arc<std::sync::Mutex<(i64, Option<std::time::Instant>)>>;

/// What the pages remember between frames.
#[derive(Debug, Default)]
pub struct UiState {
    /// the boxes on Settings, as typed
    pub webhook: String,
    pub ping: String,
    pub deaths_url: String,
    /// the UPE link, as typed
    pub upe_webhook: String,
    /// asking whether to start a new UPE run over one with points
    pub confirm_pick: bool,
    /// a line under the UPE buttons, and when it was said
    pub upe_said: Option<(String, std::time::Instant)>,
    /// each page's switch: Fights (DPS, History, Boss Kills), Me (This character, All characters), Chat (Chat, Players)
    pub fights_tab: usize,
    pub me_tab: usize,
    pub chat_tab: usize,
    /// Alerts: Enchant alerts, Dungeon callout, Realm events, Sounds
    pub alerts_tab: usize,
    /// the enchant family picker's search, by rule
    pub family_search: String,
    /// Alerts > Realm events: the search box
    pub event_search: String,
    /// Alerts > Dungeon callout: the preview's puppy line (kept while the switches change)
    pub callout_puppy: String,
    /// the run picked on DPS (by when it started); none: the newest
    pub run_pick: Option<i64>,
    pub history: Option<(u64, std::time::Instant, Vec<wbp_core::fightlog::Fight>)>,
    pub history_search: String,
    pub history_kind: usize,
    pub history_when: usize,
    pub history_with_me: bool,
    pub history_died: bool,
    pub history_kills: bool,
    pub history_shown: usize,
    pub history_open: std::collections::HashSet<(i64, String)>,
    /// Fights > History (Java 2.34.77): the sort, Starred and Removed, and the starred and removed fights
    pub history_sort: usize,
    pub history_starred: bool,
    pub history_removed: bool,
    pub marks: Option<wbp_core::fightlog::Marks>,
    /// boards whose picture is the Top 10, and a fight waiting for "Remove it?"
    pub top10: std::collections::HashSet<(i64, String)>,
    pub confirm_remove: Option<String>,
    /// what Copy picture or Save picture said, and when
    pub picture_said: Option<(String, std::time::Instant)>,
    pub kills: Option<(u64, std::time::Instant, Vec<wbp_core::fightlog::Dps>)>,
    pub kills_show: usize,
    pub kills_search: String,
    /// the search at the top, and the pages' titles and switches as last read
    pub search: String,
    pub search_index: Option<(std::time::Instant, Vec<crate::search::Hit>)>,
    /// Loot: This session or Total loot, and Total loot's filters and the log as last read
    pub loot_tab: usize,
    /// Loot > Bags: This session or History
    pub bags_tab: usize,
    /// Loot > Bags > History's filters
    pub bags_search: String,
    pub bags_colour: usize,
    pub bags_when: usize,
    pub bags_class: Option<String>,
    pub bags_enemy: Option<String>,
    /// Loot > Collection: its switch, the book and what you have, and each page's choices
    pub collection_tab: usize,
    pub collection: Option<(
        u64,
        std::time::Instant,
        std::sync::Arc<crate::collection::Have>,
    )>,
    pub book_shiny: bool,
    pub book_show: usize,
    pub book_all_places: bool,
    pub book_search: String,
    pub dungeon_search: String,
    pub dungeon_easiest: bool,
    /// Loot > Item finder: the category ("" everything, or a group and a slot), tier, class, search and pick
    pub finder_cat: String,
    pub finder_slot: i32,
    pub finder_tier: usize,
    pub finder_class: i32,
    pub finder_search: String,
    pub finder_pick: Option<String>,
    /// Me > Badges: the logs and this account's counts (files version, when, account), what's been checked, the view
    #[allow(clippy::type_complexity)]
    pub badges: Option<(
        u64,
        std::time::Instant,
        String,
        std::sync::Arc<wbp_app::badges::Logs>,
        std::sync::Arc<wbp_app::badges::Stats>,
    )>,
    pub badges_checked: Option<(u64, String)>,
    pub badges_show: usize,
    /// Me > Titles: all, worn, not worn yet
    pub titles_show: usize,
    /// Me's second row: Characters (this one, all), Fame (fame, fame bonuses), Badges (badges, titles, wardrobe)
    pub chars_sub: usize,
    pub fame_sub: usize,
    pub badges_sub: usize,
    /// pages' data read from the files, kept until a file changes
    pub titles_cache: crate::cache::Cached<crate::titles_page::TitlesData>,
    pub vault_cache: crate::cache::Cached<(wbp_app::vault::Store, Vec<wbp_core::characters::Char>)>,
    pub overlay_quests: crate::cache::Cached<Vec<(String, String)>>,
    pub overlay_dry: crate::cache::Cached<String>,
    pub overlay_shiny: crate::cache::Cached<String>,
    /// pet-cache.txt, and the feed power being typed
    pub pet_cache: crate::cache::Cached<wbp_app::pets::Cache>,
    pub feed_text: Option<String>,
    /// when watching started, for the net check 45 seconds later
    pub net_check: Option<std::time::Instant>,
    /// when the PC's memory was last read
    pub memory_at: Option<std::time::Instant>,
    /// Discord status: shared with its thread, the status last noted, and the application id being typed
    pub presence: crate::presence::Handle,
    pub presence_said: Option<String>,
    pub presence_id: Option<String>,
    /// the Discord picture changer: previews, the link being typed, what's wrong with it, and the hover text
    pub presence_previews: crate::presence_pics::Previews,
    pub presence_link: String,
    pub discord_pic_said: Option<String>,
    pub presence_text: Option<String>,
    /// the widget bar's play time from play-log.txt (today, in total; ms)
    pub widget_play: crate::cache::Cached<(u64, u64)>,
    /// the UPE guild rank from Biscuit, the mini UPE window, and the run's last scored item
    pub upe_rank: crate::upe_mini::RankHandle,
    pub upe_mini: crate::upe_mini::Mini,
    pub upe_last: crate::cache::Cached<String>,
    /// the last chat ping's chime, and the words being typed on Chat ("chat.pings")
    pub last_ping: Option<std::time::Instant>,
    pub ping_words: Option<String>,
    /// Settings > Accounts: every account ID with data, the accounts seen, and the question being asked
    pub accounts_found: crate::cache::Cached<Vec<wbp_app::accounts::Found>>,
    pub accounts_seen: crate::cache::Cached<Vec<(String, String, usize)>>,
    pub accounts_ask: Option<crate::accounts_card::Ask>,
    /// Me > Characters > Close calls (close-calls.txt), newest first
    pub close_calls: crate::cache::Cached<Vec<wbp_core::close_calls::Call>>,
    /// the guild's puppy pats from femcore.gay, and when last asked
    pub guild_pats: Option<GuildPats>,
    pub backups_cache: crate::cache::Cached<Vec<std::path::PathBuf>>,
    pub puzzle_events: crate::cache::Cached<Vec<(String, String)>>,
    pub unlocked_cache: crate::cache::Cached<Vec<String>>,
    /// a newer Rust Puppy, and the checks for one
    pub updates: crate::updater::Updates,
    /// the mini overlay has been put on screen (its place is saved after it's moved)
    pub overlay_placed: bool,
    /// the first-time setup's step, while it's showing
    pub setup: Option<usize>,
    /// Settings > This app: the backup asked to be restored (its name), waiting for "Yes"
    pub restore_asked: Option<String>,
    /// the friends leaderboard: what was last sent and when, what the sending thread reports back, and the minutes
    pub board_sent: Option<(String, i64)>,
    pub board_result: Option<BoardResult>,
    pub board_ticks: u64,
    /// Settings > Something not working?: the check running, and its answer once back (with when)
    pub doctor: Option<crate::doctor_card::Doctor>,
    /// Fights > Puzzle
    pub puzzle: crate::puzzle_page::Puzzle,
    /// Me > Quests: the quests as last read (files version, account, saved, ticks)
    pub quests: Option<QuestsRead>,
    /// Me > Fame > Fame Bonuses: fame-dungeons.txt as last read (files version, when)
    pub fame_chars: Option<(u64, std::time::Instant, Vec<wbp_app::fame_dungeons::Char>)>,
    /// Me > Vault: the seasonal side, the searches and the kind of item
    pub vault_seasonal: bool,
    pub vault_search: String,
    pub vault_dungeon: String,
    pub vault_kind: usize,
    /// Loot > Stats: every place in the tables
    pub stats_all_places: bool,
    pub stats_all_rates: bool,
    pub total_when: usize,
    pub total_bag: usize,
    pub total_rarity: usize,
    pub total_sort: usize,
    pub total_search: String,
    pub loot_log: Option<(
        u64,
        std::time::Instant,
        std::sync::Arc<Vec<wbp_core::lootlog::Entry>>,
    )>,
    /// DPS Calc: the boxes (empty means "not typed yet"), and whether they follow your character
    pub calc_att: String,
    pub calc_dex: String,
    pub calc_def: String,
    pub calc_compare: String,
    pub calc_typed: bool,
    /// the sleek Home: runs-log.txt as read, the Activity filter, and how tall its board drew last time
    pub runs: Option<(u64, std::time::Instant, Vec<wbp_core::runlog::Run>)>,
    pub sleek_filter: usize,
    pub sleek_height: f32,
    /// the search box should take the keyboard (the sleek looks' search, Ctrl K)
    pub focus_search: bool,
    /// Boss Kills: picking which bosses show, and the hidden ones (boss-filter.txt)
    pub kills_picking: bool,
    pub kills_hidden: Option<Vec<String>>,
    pub chars: Option<(u64, std::time::Instant, Vec<wbp_core::characters::Char>)>,
    pub deaths: Option<(u64, std::time::Instant, Vec<wbp_core::characters::Death>)>,
    pub chars_mode: usize,
    pub chat_filter: usize,
    pub chat_search: String,
    /// a line under Settings' Save button, and when it was said
    pub saved: Option<(String, std::time::Instant)>,
    /// each row of cards' height last frame, so the cards in a row come out the same height
    pub row_heights: std::collections::HashMap<&'static str, f32>,
}

impl UiState {
    pub fn from(s: &Settings) -> UiState {
        UiState {
            webhook: s.get_or("webhook.url", "").to_string(),
            ping: s.get_or("ping.userId", "").to_string(),
            deaths_url: s.get_or("deaths.url", "").to_string(),
            upe_webhook: s.get_or("contest.webhook", "").to_string(),
            ..Default::default()
        }
    }
}

/// "Good morning, Sophie" (the hour's greeting, with the character's name once known).
pub fn greeting(hour: u32, name: Option<&str>) -> String {
    let hi = match hour {
        0..=4 => "Hi, night owl",
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    };
    match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => format!("{hi}, {n}"),
        None => format!("{hi}!"),
    }
}

/// "White, Boosted White and Red" (`applyWatched`'s list).
pub fn and_list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The bags in the order the Java's grid shows them: the plain ones, then the boosted ones.
const BAG_ORDER: [BagKind; 14] = [
    BagKind::White,
    BagKind::Red,
    BagKind::Orange,
    BagKind::Gold,
    BagKind::Egg,
    BagKind::Cyan,
    BagKind::Blue,
    BagKind::BoostedWhite,
    BagKind::BoostedRed,
    BagKind::BoostedOrange,
    BagKind::BoostedGold,
    BagKind::BoostedEgg,
    BagKind::BoostedCyan,
    BagKind::BoostedBlue,
];

/// Loot's switch (Java: Bags, Stats, Collection, Item finder, Total loot).
pub const LOOT_TABS: [&str; 5] = ["Bags", "Stats", "Collection", "Item finder", "Total loot"];

const RARITIES: [&str; 6] = [
    "Any",
    "Uncommon",
    "Rare",
    "Legendary",
    "Divine",
    "Shiny only",
];

/// A rarity's colour (`Enchant`'s).
pub fn rarity_colour(r: Rarity) -> Color32 {
    rgb(match r {
        Rarity::None => 0xC9BBC3,
        Rarity::Uncommon => 0x4FC46A,
        Rarity::Rare => 0x4D9BFF,
        Rarity::Legendary => 0xB063FF,
        Rarity::Divine => 0xF0B10A,
    })
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let hour = chrono::Timelike::hour(&chrono::Local::now());
    let switch: &[&str] = &["Watch", "Settings"];
    let picked = match app.page {
        Page::Home if pal.look.sleek() => {
            widgets::header(ui, &pal, None, &[("Home", false)], Some((switch, 0)))
        }
        Page::Home => widgets::header(
            ui,
            &pal,
            Some(&greeting(hour, None)),
            &[("Who's a good ", false), ("pup", true), ("?", false)],
            Some((switch, 0)),
        ),
        Page::Settings => {
            widgets::header(ui, &pal, None, &[("Settings", false)], Some((switch, 1)))
        }
        Page::Loot => widgets::header(
            ui,
            &pal,
            None,
            &[("Loot", false)],
            Some((&LOOT_TABS, app.ui_state.loot_tab)),
        ),
        Page::Upe => widgets::header(ui, &pal, None, &[("UPE", false)], None),
        Page::Fights => widgets::header(
            ui,
            &pal,
            None,
            &[("Fights", false)],
            Some((
                &["DPS", "History", "Boss Kills", "DPS Calc", "Puzzle"],
                app.ui_state.fights_tab,
            )),
        ),
        Page::Me => widgets::header(
            ui,
            &pal,
            None,
            &[("Me", false)],
            Some((&crate::me::TABS, app.ui_state.me_tab)),
        ),
        Page::Chat => widgets::header(
            ui,
            &pal,
            None,
            &[("Chat", false)],
            Some((&["Chat", "Trades", "Players"], app.ui_state.chat_tab)),
        ),
        Page::Alerts => widgets::header(
            ui,
            &pal,
            None,
            &[("Alerts", false)],
            Some((&crate::alerts::TABS, app.ui_state.alerts_tab)),
        ),
    };
    if let Some(i) = picked {
        match app.page {
            Page::Home | Page::Settings => app.go(if i == 0 { Page::Home } else { Page::Settings }),
            Page::Fights => app.ui_state.fights_tab = i,
            Page::Me => app.ui_state.me_tab = i,
            Page::Chat => app.ui_state.chat_tab = i,
            Page::Alerts => app.ui_state.alerts_tab = i,
            Page::Loot => app.ui_state.loot_tab = i,
            _ => {}
        }
    }
    search_box(app, ui);
    ui.add_space(6.0);
    crate::widget_bar::show(app, ui);
    body(app, ui);
}

/// The search at the top right (Java 2.34.64): settings by their words, with where each is; a click goes there.
fn search_box(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let top = ui.max_rect();
    let field = egui::Rect::from_min_size(
        egui::pos2(top.right() - 250.0, top.top() + 4.0),
        Vec2::new(246.0, 32.0),
    );
    let r = ui.put(
        field,
        egui::TextEdit::singleline(&mut app.ui_state.search)
            .hint_text("Search settings")
            .margin(egui::Margin::symmetric(10, 7)),
    );
    if std::mem::take(&mut app.ui_state.focus_search) {
        r.request_focus();
    }
    let q = app.ui_state.search.clone();
    if q.trim().chars().count() < 2 {
        return;
    }
    // the pages, read when you start a search (and again every half minute while you type)
    let stale = app
        .ui_state
        .search_index
        .as_ref()
        .is_none_or(|(at, _)| at.elapsed().as_secs() >= 30);
    if stale {
        let all = crate::search::index(app, ui);
        app.ui_state.search_index = Some((std::time::Instant::now(), all));
    }
    let hits = crate::search::find(&q, &app.ui_state.search_index.as_ref().unwrap().1, 8);
    let mut go = None;
    egui::Area::new(ui.scope_id().with("search results"))
        .fixed_pos(field.left_bottom() + Vec2::new(-92.0, 4.0))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(pal.sheet)
                .stroke(egui::Stroke::new(1.5, pal.line))
                .corner_radius(draw::rr(12.0))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(field.width() + 80.0);
                    if hits.is_empty() {
                        ui.label(
                            RichText::new("No settings match.")
                                .font(draw::text(12.5))
                                .color(pal.muted),
                        );
                    }
                    for h in &hits {
                        let resp = ui
                            .vertical(|ui| {
                                ui.label(
                                    RichText::new(&h.text).font(draw::bold(13.0)).color(pal.ink),
                                );
                                ui.label(
                                    RichText::new(&h.place)
                                        .font(draw::text(11.5))
                                        .color(pal.muted),
                                );
                            })
                            .response
                            .interact(Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(
                                resp.rect.expand(2.0),
                                draw::rr(8.0),
                                pal.primary_soft.gamma_multiply(0.5),
                            );
                        }
                        if resp.clicked() {
                            go = Some(h.clone());
                        }
                        ui.add_space(4.0);
                    }
                });
        });
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if go.is_none() && enter {
        go = hits.first().cloned();
    }
    if let Some(h) = go {
        app.ui_state.search.clear();
        crate::search::go(app, &h);
    }
}

/// The page itself, under its header.
pub fn body(app: &mut PupApp, ui: &mut egui::Ui) {
    if app.ui_state.setup.is_some() {
        return crate::setup::show(app, ui);
    }
    match app.page {
        Page::Home if app.pal.look.sleek() => crate::sleek::home(app, ui),
        Page::Home => home(app, ui),
        Page::Loot => match LOOT_TABS.get(app.ui_state.loot_tab).copied() {
            Some("Stats") => crate::loot_pages::stats(app, ui),
            Some("Collection") => crate::collection::show(app, ui),
            Some("Item finder") => crate::finder::show(app, ui),
            Some("Total loot") => crate::total_loot::show(app, ui),
            _ => {
                // Bags: this session, or every bag logged (Java's second switch for close relatives)
                let pal = app.pal;
                if let Some(i) = widgets::chips(
                    ui,
                    &pal,
                    &["This session", "History"],
                    app.ui_state.bags_tab,
                ) {
                    app.ui_state.bags_tab = i;
                }
                ui.add_space(8.0);
                if app.ui_state.bags_tab == 1 {
                    crate::loot_pages::history(app, ui)
                } else {
                    loot(app, ui)
                }
            }
        },
        Page::Upe => upe(app, ui),
        Page::Settings => settings(app, ui),
        Page::Fights => crate::fights::show(app, ui),
        Page::Me => crate::me::show(app, ui),
        Page::Chat => crate::chat_page::show(app, ui),
        Page::Alerts => crate::alerts::show(app, ui),
    }
}

/// Cards side by side (each its share of the width), or one under another on a narrow page; the cards in a row come
/// out the same height.
fn row(
    app: &mut PupApp,
    ui: &mut egui::Ui,
    key: &'static str,
    shares: &[f32],
    mut each: impl FnMut(&mut PupApp, &mut egui::Ui, usize),
) {
    let gap = 18.0;
    let w = ui.available_width();
    let pal = app.pal;
    if w < 760.0 {
        for i in 0..shares.len() {
            widgets::card(ui, &pal, w, true, |ui| each(app, ui, i));
            ui.add_space(8.0);
        }
        return;
    }
    let total: f32 = shares.iter().sum();
    let room = w - gap * (shares.len() as f32 - 1.0);
    let min_h = app.ui_state.row_heights.get(key).copied().unwrap_or(0.0);
    let mut tallest: f32 = 0.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, share) in shares.iter().enumerate() {
            ui.vertical(|ui| {
                let h = widgets::card(ui, &pal, room * share / total, true, |ui| {
                    each(app, ui, i);
                    let used = ui.min_rect().height();
                    let gap = min_h - used - ui.spacing().item_spacing.y;
                    if gap > 0.0 {
                        ui.add_space(gap);
                    }
                    used
                });
                tallest = tallest.max(h);
            });
        }
    });
    app.ui_state.row_heights.insert(key, tallest);
}

fn home(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    row(app, ui, "home", &[1.55, 1.0], |app, ui, i| {
        if i == 0 {
            bags_card(app, ui)
        } else {
            pup_card(app, ui)
        }
    });
    ui.add_space(18.0);

    // three number tiles on a card
    let w = ui.available_width();
    let bags = app.state.bags.len();
    let white = app
        .state
        .bags
        .iter()
        .filter(|b| b.drop.kind.colour() == BagKind::White)
        .count();
    let upgrades = app.state.upgrades;
    let pics = &mut app.pics;
    widgets::card(ui, &pal, w, false, |ui| {
        let tile_w = (ui.available_width() - 2.0 * 12.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            widgets::number_tile(
                ui,
                &pal,
                pics,
                Tone::Pink,
                "bone",
                (&white.to_string(), "white bags found"),
                tile_w,
            );
            widgets::number_tile(
                ui,
                &pal,
                pics,
                Tone::Peach,
                "loot",
                (&bags.to_string(), "bags this session"),
                tile_w,
            );
            widgets::number_tile(
                ui,
                &pal,
                pics,
                Tone::Mint,
                "heart",
                (&upgrades.to_string(), "upgrades seen"),
                tile_w,
            );
        });
    });
    ui.add_space(14.0);

    // the pup diary
    ui.label(
        RichText::new("pup diary")
            .font(draw::heavy(18.0))
            .color(pal.ink),
    );
    ui.add_space(4.0);
    let w = ui.available_width();
    let diary = &app.state.diary;
    widgets::card(ui, &pal, w, false, |ui| {
        if diary.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "Nothing yet. The pup writes down what it sees here.",
            );
        }
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (at, line) in diary.iter().take(200) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(at).font(draw::text(12.0)).color(pal.muted));
                        ui.label(RichText::new(line).font(draw::text(12.5)).color(pal.ink));
                    });
                }
            });
    });
}

fn bags_card(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    widgets::card_title(ui, &pal, &mut app.pics, "loot", "Bags to sniff for");
    let on: Vec<BagKind> = BagKind::ALL
        .into_iter()
        .filter(|k| app.settings.flag(&bag_key(*k), k.default_on()))
        .collect();
    let names: Vec<&str> = on.iter().map(|k| k.name()).collect();
    widgets::hint(
        ui,
        &pal,
        &if names.is_empty() {
            "Not watching any bags. Pick at least one.".to_string()
        } else {
            format!("Watching for {} bags.", and_list(&names))
        },
    );
    ui.add_space(10.0);
    // 7 across, fewer on a narrow card
    let per_row = (((ui.available_width() + 10.0) / 66.0).floor() as usize).clamp(3, 7);
    let mut changed = false;
    let files = app.files.clone();
    for chunk in BAG_ORDER.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for &k in chunk {
                let key = bag_key(k);
                let is_on = app.settings.flag(&key, k.default_on());
                let boosted = k != k.colour();
                let sprite = files.get().and_then(|g| g.sprite(k.object_type()));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if widgets::bag_slot(
                        ui,
                        &pal,
                        &mut app.pics,
                        (bag_colour(k), boosted),
                        sprite.as_deref(),
                        is_on,
                        &format!("{} bag", k.name()),
                    ) {
                        app.settings.set(&key, (!is_on).to_string());
                        changed = true;
                        if !is_on {
                            crate::sound::Sounds::of(&app.settings).bag(k); // preview this bag's sound
                        }
                    }
                    // its built-in sound on or off (your own sound file still plays if it's off)
                    let skey = crate::sound::sound_key(k);
                    let mut snd = app.settings.flag(&skey, true);
                    if ui
                        .checkbox(&mut snd, RichText::new("Sound").font(draw::text(11.0)).color(pal.muted))
                        .on_hover_text(format!(
                            "Play the pup's {} bag sound (your own sound file still plays if it's off)",
                            k.name()
                        ))
                        .changed()
                    {
                        app.settings.set(&skey, snd.to_string());
                        app.save_settings();
                        if snd {
                            crate::sound::Sounds::of(&app.settings).bag_default(k);
                        }
                    }
                });
            }
        });
        ui.add_space(6.0);
    }
    // say so when bags aren't going anywhere, and why
    let why_not = if !app.settings.flag("rust.posting", false) {
        Some("Bags aren't posted from this pup yet: turn on \"Post from this pup\" on Settings.")
    } else if crate::live::post_config(&app.settings).is_none() {
        Some("Bags aren't posted: add your /pup link (or a Discord webhook) on Settings.")
    } else {
        None
    };
    if let Some(line) = why_not {
        ui.add_space(4.0);
        ui.label(
            RichText::new(line)
                .font(draw::bold(12.5))
                .color(pal.pink_ink),
        );
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new("Post to Discord only when an item is at least")
            .font(draw::bold(13.0))
            .color(pal.ink),
    );
    ui.add_space(2.0);
    let min = app
        .settings
        .get("discord.minRarity")
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|v| *v <= 5)
        .unwrap_or(0);
    if let Some(i) = widgets::chips(ui, &pal, &RARITIES, min) {
        app.settings.set("discord.minRarity", i.to_string());
        changed = true;
    }
    sounds(app, ui);
    if changed {
        app.save_settings();
        app.posting_changed();
    }
}

/// Sounds (shared with the Java pup): all of them on or off, how loud, and the Divine chime (Java 2.34.43).
fn sounds(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    ui.add_space(10.0);
    let level = crate::sound::Level::of(&app.settings);
    let mut on = level.on;
    if widgets::switch(ui, &pal, &mut on, "Sounds") {
        app.settings.set("sounds", on.to_string());
        app.save_settings();
    }
    if on {
        let mut vol = level.volume as i32;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Volume")
                    .font(draw::bold(12.5))
                    .color(pal.muted),
            );
            let r = ui.add(egui::Slider::new(&mut vol, 0..=100).suffix("%"));
            if r.changed() {
                app.settings.set("sound.volume", vol.to_string());
            }
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                app.save_settings();
                crate::sound::Sounds::of(&app.settings).bag_default(wbp_core::bags::BagKind::White);
                // how loud that is
            }
        });
    }
    if on {
        // the built-in bag sounds to pick from (your own sound files still win)
        ui.add_space(6.0);
        ui.label(
            RichText::new("Bag sounds")
                .font(draw::bold(12.5))
                .color(pal.muted),
        );
        let pack = crate::squeak::Pack::of(app.settings.get("sound.pack"));
        let names: Vec<&str> = crate::squeak::Pack::ALL.iter().map(|p| p.label()).collect();
        let at = crate::squeak::Pack::ALL
            .iter()
            .position(|p| *p == pack)
            .unwrap_or(0);
        if let Some(i) = widgets::chips(ui, &pal, &names, at) {
            app.settings
                .set("sound.pack", crate::squeak::Pack::ALL[i].key());
            app.save_settings();
            crate::sound::Sounds::of(&app.settings).bag_default(BagKind::White);
        }
        ui.horizontal(|ui| {
            widgets::hint(
                ui,
                &pal,
                "Your own sounds (white.wav, divine.wav...) go in the",
            );
            crate::alerts::folder_link(app, ui);
        });
    }
    let mut divine = app.settings.flag("divine.sound", true);
    if widgets::switch(
        ui,
        &pal,
        &mut divine,
        "Play a sound when a Divine item drops",
    ) {
        app.settings.set("divine.sound", divine.to_string());
        app.save_settings();
        if divine {
            crate::sound::Sounds::of(&app.settings).divine();
            // a little preview
        }
    }
    widgets::hint(
        ui,
        &pal,
        "For Divine items in any bag colour, even bags you don't post. Put divine.wav in the sounds folder next to \
         the settings to use your own.",
    );
}

fn pup_card(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let watch = app.state.watch();
    let awake = matches!(watch, Watch::Watching { .. } | Watch::Replayed { .. });
    ui.vertical_centered(|ui| {
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(120.0, 120.0), Sense::hover());
        let month = chrono::Datelike::month(&chrono::Local::now());
        let mood = if awake {
            (
                crate::pup_art::Face::Happy,
                crate::pup_art::Ears::Up,
                crate::pup_art::Tail::Up,
            )
        } else {
            (
                crate::pup_art::Face::Closed,
                crate::pup_art::Ears::Down,
                crate::pup_art::Tail::Down,
            )
        };
        app.pics.pup(ui, mood, month, rect);
        if !awake {
            // z z z
            let p = ui.painter();
            for (k, s) in [(0.0, 11.0), (1.0, 14.0), (2.0, 17.0)] {
                p.text(
                    Pos2::new(rect.right() + 2.0 + k * 9.0, rect.top() + 34.0 - k * 12.0),
                    Align2::CENTER_CENTER,
                    "z",
                    draw::heavy(s),
                    pal.lav,
                );
            }
        }
        ui.add_space(8.0);
        let (title, line) = match &watch {
            Watch::Watching { .. } => ("The pup is awake", crate::sidebar::status(&app.state).1),
            Watch::Replayed { packets } => (
                "The pup read a recording",
                format!("{packets} game packets"),
            ),
            Watch::Starting => (
                "The pup is waking up",
                "Finding the game's traffic…".to_string(),
            ),
            Watch::Asleep(why) => ("The pup is asleep", why.clone()),
        };
        ui.label(RichText::new(title).font(draw::heavy(18.0)).color(pal.ink));
        ui.label(RichText::new(line).font(draw::text(12.5)).color(pal.muted));
        // puppy pats, above the watching button (Java 2.34.43)
        if let Some(pats) = app.pats.line(&app.settings) {
            if !app.settings.flag("home.patsSessionOnly", false) {
                app.pats.refresh(ui.ctx());
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(pats)
                    .font(draw::bold(12.0))
                    .color(pal.pink_ink),
            );
            ui.add_space(6.0);
        } else {
            ui.add_space(12.0);
        }
        let watching = app.is_watching();
        if widgets::big_button(
            ui,
            &pal,
            if watching {
                "Stop watching"
            } else {
                "Start watching"
            },
        )
        .clicked()
        {
            if watching {
                app.stop_watching();
            } else {
                app.start_watching();
            }
        }
        ui.add_space(12.0);
    });
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        let mut auto = app.settings.flag("autostart", false);
        if widgets::switch(ui, &pal, &mut auto, "Start watching when the app opens") {
            app.settings.set("autostart", auto.to_string());
            app.save_settings();
        }
        let mut mini = app.settings.flag("overlay.on", false);
        if widgets::switch(
            ui,
            &pal,
            &mut mini,
            "Mini overlay (right-click it for its rows)",
        ) {
            app.settings.set("overlay.on", mini.to_string());
            app.save_settings();
        }
        let mut bar = app.settings.get_or("widgets.on", "true") == "true";
        if widgets::switch(
            ui,
            &pal,
            &mut bar,
            "Widget bar under the header (gold, fame, rank, dust, forge; right-click it to choose)",
        ) {
            app.settings.set("widgets.on", bar.to_string());
            app.save_settings();
        }
        // something that killed or nearly killed you before shows up (Java 2.30.59)
        let mut danger = app.settings.get_or("danger.on", "true") != "false";
        if widgets::switch(
            ui,
            &pal,
            &mut danger,
            "Danger warnings (when something that killed or nearly killed you shows up)",
        ) {
            app.settings.set("danger.on", danger.to_string());
            app.save_settings();
        }
        if danger {
            let mut sound = app.settings.flag("danger.sound", false);
            if widgets::switch(ui, &pal, &mut sound, "Play a warning sound with them") {
                app.settings.set("danger.sound", sound.to_string());
                app.save_settings();
                if sound {
                    crate::sound::Sounds::of(&app.settings).danger();
                }
            }
        }
        let mut dark = app.settings.flag("theme.dark", false);
        if widgets::switch(ui, &pal, &mut dark, "Dark mode") {
            app.settings.set("theme.dark", dark.to_string());
            app.save_settings();
            app.restyle(ui.ctx());
        }
        let mut pats = app.settings.flag("home.showPats", false);
        if widgets::switch(ui, &pal, &mut pats, "Show puppy pats") {
            app.settings.set("home.showPats", pats.to_string());
            app.save_settings();
        }
        if pats {
            let mut session = app.settings.flag("home.patsSessionOnly", false);
            if widgets::switch(ui, &pal, &mut session, "Per-session pats only") {
                app.settings
                    .set("home.patsSessionOnly", session.to_string());
                app.save_settings();
            }
        }
    });
}

fn loot(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let files = app.files.clone();
    let bags: Vec<BagRow> = app.state.bags.iter().take(200).cloned().collect();
    let accounts = app.state.accounts.len();
    let pics = &mut app.pics;
    widgets::card(ui, &pal, w, true, |ui| {
        widgets::card_title(ui, &pal, pics, "loot", "Bags this session");
        if bags.is_empty() {
            widgets::hint(
                ui,
                &pal,
                "No bags yet. Play, and every bag that drops shows up here, newest first.",
            );
            return;
        }
        widgets::hint(
            ui,
            &pal,
            &format!(
                "{} bag{}, newest first.",
                bags.len(),
                if bags.len() == 1 { "" } else { "s" }
            ),
        );
        ui.add_space(8.0);
        for b in &bags {
            bag_row(ui, &pal, pics, &files, b, accounts > 1);
            ui.add_space(6.0);
        }
    });
}

fn bag_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    pics: &mut draw::Pictures,
    files: &std::sync::Arc<std::sync::OnceLock<wbp_items::GameFiles>>,
    b: &BagRow,
    name_account: bool,
) {
    let w = ui.available_width();
    egui::Frame::NONE
        .fill(pal.lav_soft)
        .corner_radius(draw::rr(16.0))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(w - 24.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                let k = b.drop.kind;
                match files.get().and_then(|g| g.sprite(k.object_type())) {
                    Some(sp) => pics.sprite(ui, k.object_type(), &sp, r, 255),
                    None => pics.bag(ui, bag_colour(k), r, 255),
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} bag", k.name()))
                                .font(draw::heavy(15.0))
                                .color(pal.ink),
                        );
                        let place = if b.drop.map_name.is_empty() {
                            "Somewhere".to_string()
                        } else if b.drop.map_guessed {
                            format!("{} (guessed)", b.drop.map_name)
                        } else {
                            b.drop.map_name.clone()
                        };
                        let mut where_ = format!("{place} · {}", b.at);
                        if name_account {
                            where_ = format!("account {} · {where_}", b.account + 1);
                        }
                        ui.label(
                            RichText::new(where_)
                                .font(draw::text(12.0))
                                .color(pal.muted),
                        );
                    });
                    // 2.34.63: an enchant from your enchant alerts, in gold with a tag
                    if let Some(line) = &b.drop.enchant_alert {
                        ui.horizontal(|ui| {
                            egui::Frame::new()
                                .fill(Color32::from_rgb(0xFF, 0xF1, 0xC9))
                                .corner_radius(draw::rr(8.0))
                                .inner_margin(egui::Margin::symmetric(7, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("ENCHANT YOU WANTED")
                                            .font(draw::bold(9.5))
                                            .color(Color32::from_rgb(0x9A, 0x6A, 0x05)),
                                    );
                                });
                            ui.label(
                                RichText::new(line)
                                    .font(draw::bold(12.0))
                                    .color(Color32::from_rgb(0x9A, 0x6A, 0x05)),
                            );
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        if b.items.is_empty() {
                            ui.label(RichText::new("empty").color(pal.muted));
                        }
                        for it in &b.items {
                            item_chip(ui, pal, pics, files, it);
                        }
                    });
                });
            });
        });
}

/// An item: its sprite (when the game files are read), its name, its badge, and its rarity's colour.
fn item_chip(
    ui: &mut egui::Ui,
    pal: &Palette,
    pics: &mut draw::Pictures,
    files: &std::sync::Arc<std::sync::OnceLock<wbp_items::GameFiles>>,
    it: &wbp_app::ItemLine,
) {
    let name = it.name.clone().unwrap_or_else(|| format!("item {}", it.id));
    let mut text = name;
    if !it.badge.is_empty() {
        text = format!("{text} [{}]", it.badge);
    }
    if it.shiny {
        text.push_str(" ✨");
    }
    if it.rarity != Rarity::None {
        text = format!("{text} · {}", it.rarity.label());
    }
    let font = draw::bold(12.0);
    let tw = ui
        .painter()
        .layout_no_wrap(text.clone(), font.clone(), pal.ink)
        .size()
        .x;
    let sprite = files.get().and_then(|g| g.sprite(it.id));
    let icon_w = if sprite.is_some() { 22.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw + 20.0 + icon_w, 26.0), Sense::hover());
    if !it.key.is_empty() {
        // 2.34.67: a key's grade and modifiers
        resp.on_hover_text(&it.key);
    }
    let p = ui.painter();
    p.rect_filled(rect, draw::rr(13.0), pal.sheet);
    let edge = if it.rarity == Rarity::None {
        pal.line
    } else {
        rarity_colour(it.rarity)
    };
    p.rect_stroke(
        rect.shrink(0.75),
        draw::rr(13.0),
        egui::Stroke::new(1.5, edge),
        egui::StrokeKind::Middle,
    );
    let mut x = rect.left() + 10.0;
    if let Some(sp) = sprite {
        pics.sprite(
            ui,
            it.id,
            &sp,
            Rect::from_center_size(Pos2::new(x + 9.0, rect.center().y), Vec2::splat(18.0)),
            255,
        );
        x += icon_w;
    }
    ui.painter().text(
        Pos2::new(x, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        if it.rarity == Rarity::None {
            pal.ink
        } else {
            rarity_colour(it.rarity)
        },
    );
}

fn upe(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    widgets::card(ui, &pal, w, true, |ui| upe_controls(app, ui));
    ui.add_space(18.0);
    upe_run(app, ui);
}

/// The contest's switches, its link and its buttons (the Java's `ContestPage`).
fn upe_controls(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    widgets::card_title(ui, &pal, &mut app.pics, "upe", "UPE contest");
    widgets::hint(
        ui,
        &pal,
        "UT and ST items score on your UPE character; its posts go to Biscuit's UPE channel.",
    );
    ui.add_space(8.0);
    let mut changed = false;
    for (key, label, default) in [
        (
            "contest.on",
            "Contest mode (UPE: UT and ST items only)",
            false,
        ),
        (
            "contest.only",
            "Contest only (pause my normal bag posts)",
            false,
        ),
        ("contest.ripShot", "Add a game picture to my RIP post", true),
        ("upe.mini", "Mini UPE window (on top of the game)", false),
        ("upe.mini.transparent", "Transparent mini UPE box", false),
    ] {
        let mut on = app.settings.flag(key, default);
        if widgets::switch(ui, &pal, &mut on, label) {
            app.settings.set(key, on.to_string());
            changed = true;
        }
    }
    upe_mini_controls(app, ui, &mut changed);
    ui.add_space(6.0);
    ui.label(
        RichText::new("UPE posts go to")
            .font(draw::bold(13.0))
            .color(pal.ink),
    );
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.ui_state.upe_webhook)
                .hint_text("Your /pup link, or empty to use the one in Bag posts")
                .desired_width((ui.available_width() - 110.0).max(120.0))
                .margin(egui::Margin::symmetric(10, 7)),
        );
        if widgets::big_button(ui, &pal, "Save").clicked() {
            let u = app.ui_state.upe_webhook.trim().to_string();
            let u = if u.is_empty() {
                u
            } else {
                wbp_post::message::with_scheme(&u)
            };
            app.ui_state.upe_webhook = u.clone();
            app.settings.set("contest.webhook", u);
            changed = true;
            app.ui_state.upe_said = Some(("*boop* saved!".into(), std::time::Instant::now()));
        }
    });
    if changed {
        app.save_settings();
        app.posting_changed();
    }
    let on = app.settings.flag("contest.on", false);
    if on && !app.settings.flag("rust.posting", false) {
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "This pup isn't counting the run: turn on \"Post from this pup\" on Settings (and the contest off in the \
                 Java pup), so only one pup counts it.",
            )
            .color(pal.pink_ink),
        );
    }
    ui.add_space(10.0);
    let counting = on && app.is_watching() && crate::live::upe_config(&app.settings).is_some();
    let s = &app.settings;
    let run_id: i32 = s
        .get("contest.charId")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(-1);
    let total: i32 = s
        .get("contest.total")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    let who = format!(
        "{} {}",
        s.get_or("contest.class", ""),
        s.get_or("contest.name", "")
    )
    .trim()
    .to_string();
    let here = app.state.here().and_then(|w| w.char_id);
    if app.ui_state.confirm_pick {
        ui.label(
            RichText::new(format!(
                "Start a new contest run on this character? Your current {} has {total} points, which will be reset to 0.",
                if who.is_empty() { "character".to_string() } else { who.clone() }
            ))
            .color(pal.ink),
        );
        ui.horizontal(|ui| {
            if widgets::big_button(ui, &pal, "Start a new run").clicked() {
                app.ui_state.confirm_pick = false;
                pick(app);
            }
            if widgets::chips(ui, &pal, &["Keep my run"], 1).is_some() {
                app.ui_state.confirm_pick = false;
            }
        });
    } else {
        ui.horizontal(|ui| {
            if widgets::big_button(ui, &pal, "Use the character I'm on now").clicked() {
                if !counting {
                    app.ui_state.upe_said = Some((
                        "Turn contest mode on and start watching first.".into(),
                        std::time::Instant::now(),
                    ));
                } else if run_id >= 0 && total > 0 && here != Some(run_id) {
                    app.ui_state.confirm_pick = true;
                } else {
                    pick(app);
                }
            }
            if widgets::big_button(ui, &pal, "Post my contest total").clicked() {
                let said = if counting && app.ask(crate::live::Cmd::UpePostTotal) {
                    "*runs off to Discord with your total*"
                } else {
                    "Turn contest mode on and start watching first."
                };
                app.ui_state.upe_said = Some((said.into(), std::time::Instant::now()));
            }
        });
    }
    if let Some((line, at)) = &app.ui_state.upe_said {
        // a refusal stays up longer: it says what to do
        let keep = if line.starts_with("*tilts head*") {
            60
        } else {
            10
        };
        if at.elapsed().as_secs() < keep {
            ui.label(RichText::new(line).color(pal.mint_ink));
        }
    }
}

fn pick(app: &mut PupApp) {
    let said = if app.ask(crate::live::Cmd::UpePick) {
        "*sniffs* the character you're on is the UPE character (or will be once it loads)."
    } else {
        "Start watching first."
    };
    app.ui_state.upe_said = Some((said.into(), std::time::Instant::now()));
}

/// The run: who, its points and items, its best drops, and what it did this session.
/// When the mini UPE box shows, for how long, and its text colour (Java `ContestPage`).
fn upe_mini_controls(app: &mut PupApp, ui: &mut egui::Ui, changed: &mut bool) {
    let pal = app.pal;
    if !app.settings.flag("upe.mini", false) {
        return;
    }
    const MODES: [(&str, &str); 3] = [
        ("always", "Always visible"),
        ("timed", "Timed (when points increase)"),
        ("hover", "Auto-hide (show on hover)"),
    ];
    let now = app
        .settings
        .get_or("upe.mini.display", "always")
        .to_string();
    let i = MODES.iter().position(|(k, _)| *k == now).unwrap_or(0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Mini UPE display")
                .font(draw::bold(13.0))
                .color(pal.ink),
        );
        let labels: Vec<&str> = MODES.iter().map(|m| m.1).collect();
        if let Some(n) = widgets::chips(ui, &pal, &labels, i) {
            app.settings.set("upe.mini.display", MODES[n].0);
            app.ui_state.upe_mini = Default::default(); // a first short showing in the new mode
            *changed = true;
        }
    });
    let timed = i == 1;
    ui.horizontal(|ui| {
        let secs = crate::upe_mini::seconds(app);
        ui.add_enabled_ui(timed && secs > 1, |ui| {
            if widgets::chips(ui, &pal, &["−"], 1).is_some() {
                app.settings.set("upe.mini.seconds", (secs - 1).to_string());
                *changed = true;
            }
        });
        ui.label(
            RichText::new(format!(
                "{secs} {}",
                if secs == 1 { "second" } else { "seconds" }
            ))
            .font(draw::bold(12.0))
            .color(if timed { pal.ink } else { pal.muted }),
        );
        ui.add_enabled_ui(timed && secs < 60, |ui| {
            if widgets::chips(ui, &pal, &["+"], 1).is_some() {
                app.settings.set("upe.mini.seconds", (secs + 1).to_string());
                *changed = true;
            }
        });
        ui.add_space(16.0);
        ui.label(
            RichText::new("Font colour")
                .font(draw::bold(13.0))
                .color(pal.ink),
        );
        let c = crate::upe_mini::font_colour(app);
        let mut rgb = [c.r(), c.g(), c.b()];
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            app.settings.set(
                "upe.mini.fontColor",
                format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]),
            );
            *changed = true;
        }
    });
}

fn upe_run(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let s = &app.settings;
    let on = s.flag("contest.on", false);
    let char_id: i32 = s
        .get("contest.charId")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(-1);
    let items = s.get_or("contest.items", "0").trim().to_string();
    let who = format!(
        "{} {}",
        s.get_or("contest.class", ""),
        s.get_or("contest.name", "")
    )
    .trim()
    .to_string();
    let died_to = s.get_or("contest.diedTo", "").trim().to_string();
    let run_file = app
        .settings
        .path
        .parent()
        .map(|d| d.join("upe-contest.txt"))
        .unwrap_or_else(|| "upe-contest.txt".into());
    let lines: Vec<String> = std::fs::read(&run_file)
        .map(|b| {
            String::from_utf8_lossy(&b)
                .lines()
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    // Biscuit's scoring wins when it has this run (it's what the guild scoreboard counts, hand-added items too)
    let run = crate::upe_mini::Run::of(&app.settings);
    let from_biscuit = crate::upe_mini::biscuit(app, &run);
    let rank = if run.playing() {
        crate::upe_mini::latest(app, &run)
    } else {
        None
    };
    let season = app
        .ui_state
        .upe_rank
        .lock()
        .ok()
        .and_then(|r| r.season.clone());
    let has_link = crate::upe_mini::biscuit_link(&app.settings).is_some();
    let best = match &from_biscuit {
        Some(i) => i.items.clone().unwrap_or_default(),
        None => wbp_upe::contest::best_of(&lines),
    };
    let shown = from_biscuit.as_ref().map_or(run.total, |i| i.total);
    // when this contest character was picked (Unix seconds, 0 if unknown)
    let picked_at: i64 = app
        .settings
        .get("contest.started")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    let w = ui.available_width();
    let session: Vec<String> = app.state.upe.iter().take(50).cloned().collect();
    let pics = &mut app.pics;
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, pics, "loot", "This run");
        if !on {
            widgets::hint(ui, &pal, "Contest mode is off.");
            return;
        }
        widgets::hint(
            ui,
            &pal,
            &if char_id < 0 {
                if died_to.is_empty() {
                    "No UPE character picked yet: load in on it and press \"Use the character I'm on now\".".to_string()
                } else {
                    format!("The last run ended: killed by {died_to}.")
                }
            } else if who.is_empty() {
                format!("Character #{char_id}")
            } else {
                format!("{who} (#{char_id})")
            },
        );
        let fresh = s.get_or("contest.fresh", "").trim().to_string();
        if char_id >= 0 && !fresh.is_empty() {
            ui.add_space(4.0);
            widgets::hint(
                ui,
                &pal,
                &format!("\u{2713} Fresh character at the start: {fresh}"),
            );
        }
        // no season, or a character picked before this one started: its posts don't count
        if let (Some(s), true) = (&season, char_id >= 0) {
            let name = if s.name.is_empty() {
                "UPE season"
            } else {
                &s.name
            };
            if !s.open {
                ui.add_space(4.0);
                widgets::hint(ui, &pal, "No UPE season is running right now, so new posts don't count. Biscuit will say when the next one starts.");
            } else if s.start > 0 && picked_at < s.start {
                let when = chrono::DateTime::from_timestamp(s.start, 0)
                    .map(|t| {
                        t.with_timezone(&chrono::Local)
                            .format("%-d %b %Y, %H:%M")
                            .to_string()
                    })
                    .unwrap_or_default();
                ui.add_space(4.0);
                widgets::hint(ui, &pal, &format!("{name} started on {when}, but this character was picked before that, so its posts won't count. Load in on your new UPE character and press Use the character I'm on now."));
            }
        }
        ui.add_space(10.0);
        let tile_w = (ui.available_width() - 24.0) / 3.0;
        let items_n: i32 = items.parse().unwrap_or(0);
        let score_under = if !run.playing() {
            "No contest character yet".to_string()
        } else if let Some(b) = &from_biscuit {
            format!(
                "Biscuit's count · {} item{}{}",
                best.len(),
                if best.len() == 1 { "" } else { "s" },
                if b.total != run.total {
                    format!(" (your pup: {})", run.total)
                } else {
                    String::new()
                }
            )
        } else {
            format!(
                "{} · {items_n} item{}",
                run.name,
                if items_n == 1 { "" } else { "s" }
            )
        };
        let rank_big = rank
            .as_ref()
            .filter(|r| r.rank > 0)
            .map_or("-".to_string(), |r| {
                format!(
                    "#{}{}",
                    r.rank,
                    if r.of > 0 {
                        format!(" of {}", r.of)
                    } else {
                        String::new()
                    }
                )
            });
        let rank_under = if !run.playing() {
            "Set a contest character".to_string()
        } else if !has_link {
            "Needs your Biscuit link (/pup link)".to_string()
        } else {
            rank.as_ref()
                .map_or("Asking Biscuit...".to_string(), |r| r.line())
        };
        let (best_big, best_under) = match best.first() {
            Some(b) => (format!("+{}", b[1]), b[0].clone()),
            None => ("-".to_string(), "nothing scored yet".to_string()),
        };
        let shown_text = shown.to_string();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            widgets::number_tile(
                ui,
                &pal,
                pics,
                Tone::Lavender,
                "upe",
                (&shown_text, &score_under),
                tile_w,
            );
            widgets::number_tile(
                ui,
                &pal,
                pics,
                Tone::Peach,
                "heart",
                (&rank_big, &rank_under),
                tile_w,
            );
            widgets::number_tile(
                ui,
                &pal,
                pics,
                Tone::Mint,
                "loot",
                (&best_big, &best_under),
                tile_w,
            );
        });
        ui.add_space(12.0);
        if best.is_empty() {
            widgets::hint(ui, &pal, "Nothing has scored on this run yet.");
        } else {
            ui.label(
                RichText::new("Best drops")
                    .font(draw::bold(13.0))
                    .color(pal.ink),
            );
            for b in best.iter().take(12) {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} pts", b[1]))
                            .font(draw::heavy(14.0))
                            .color(pal.peach_ink),
                    );
                    ui.label(RichText::new(&b[0]).color(pal.ink));
                    if !b[2].is_empty() {
                        ui.label(RichText::new(&b[2]).font(draw::text(12.0)).color(pal.muted));
                    }
                });
            }
        }
        if !session.is_empty() {
            ui.add_space(12.0);
            ui.label(
                RichText::new("This session")
                    .font(draw::bold(13.0))
                    .color(pal.ink),
            );
            for l in &session {
                ui.label(RichText::new(l).font(draw::text(12.5)).color(pal.ink));
            }
        }
    });
}

fn settings(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    row(app, ui, "settings", &[1.3, 1.0], |app, ui, i| {
        if i == 0 {
            discord_card(app, ui)
        } else {
            look_card(app, ui)
        }
    });
    ui.add_space(18.0);
    procs_card(app, ui);
    ui.add_space(18.0);
    crate::recap_card::show(app, ui);
    ui.add_space(18.0);
    crate::accounts_card::show(app, ui);
    ui.add_space(18.0);
    crate::presence::card(app, ui);
    ui.add_space(18.0);
    crate::app_card::show(app, ui);
    ui.add_space(18.0);
    crate::doctor_card::show(app, ui);
    ui.add_space(18.0);
    let w = ui.available_width();
    let file = app.settings.path.display().to_string();
    let items = app.state.items_known;
    let problem = app.settings_problem.clone();
    let pics = &mut app.pics;
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, pics, "me", "About this pup");
        widgets::hint(
            ui,
            &pal,
            &format!(
                "{} {} in Rust. Settings are shared with the Java pup: {file}.",
                wbp_core::app_name::get(),
                wbp_core::version::shown()
            ),
        );
        widgets::hint(
            ui,
            &pal,
            &match items {
                Some(n) => format!("Read {n} items from the game files."),
                None => "The game files haven't been read (yet): items show by number.".to_string(),
            },
        );
        if let Some(p) = problem {
            ui.label(RichText::new(p).color(pal.pink_ink));
        }
    });
}

fn field(ui: &mut egui::Ui, pal: &Palette, label: &str, text: &mut String, hint: &str) -> bool {
    ui.label(RichText::new(label).font(draw::bold(13.0)).color(pal.ink));
    let r = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .margin(egui::Margin::symmetric(10, 7)),
    );
    ui.add_space(6.0);
    r.changed()
}

fn discord_card(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    widgets::card_title(ui, &pal, &mut app.pics, "chat", "Discord");
    widgets::hint(
        ui,
        &pal,
        "Where bags and deaths are posted: a Discord webhook, or your Biscuit link (/pup link).",
    );
    ui.add_space(8.0);
    field(
        ui,
        &pal,
        "Bags go to",
        &mut app.ui_state.webhook,
        "https://discord.com/api/webhooks/...",
    );
    field(
        ui,
        &pal,
        "Deaths go to (empty: the same place)",
        &mut app.ui_state.deaths_url,
        "https://discord.com/api/webhooks/...",
    );
    field(
        ui,
        &pal,
        "Ping me (your Discord user ID)",
        &mut app.ui_state.ping,
        "123456789012345678",
    );
    ui.horizontal(|ui| {
        if widgets::big_button(ui, &pal, "Save").clicked() {
            app.save_links();
        }
        if let Some((line, at)) = &app.ui_state.saved {
            if at.elapsed().as_secs() < 8 {
                ui.label(RichText::new(line).color(pal.mint_ink));
            }
        }
    });
    ui.add_space(10.0);
    let mut flags = [
        (
            "rust.posting",
            false,
            "Post from this pup (off while the Java pup does the posting)",
        ),
        ("deaths.on", true, "Post guildmates' deaths"),
        (
            "screenshot",
            false,
            "Add a picture of the game to bag posts",
        ),
        (
            "online.on",
            true,
            "Tell my guild's Biscuit when I'm online (for /online)",
        ),
    ];
    let mut changed = false;
    for (key, default, label) in flags.iter_mut() {
        let mut on = app.settings.flag(key, *default);
        if widgets::switch(ui, &pal, &mut on, label) {
            app.settings.set(key, on.to_string());
            changed = true;
        }
        if *key == "online.on" {
            widgets::hint(
                ui,
                &pal,
                "Needs a Biscuit link. Shares your name, class, where you are and guildmates near you, and fills in \
                 your femcore.gay player page.",
            );
        }
    }
    if changed {
        app.save_settings();
        app.posting_changed();
    }
}

/// A proc setting changed: its key, on or off, and a sound to preview (the item, ready or not).
type Picked = (String, bool, Option<(wbp_core::procs::Family, bool)>);

/// Proc cooldowns (Java 2.34.50/70): the overlay, and each item's show switch and sounds, shared with the Java pup.
fn procs_card(app: &mut PupApp, ui: &mut egui::Ui) {
    use wbp_core::procs::Family;
    let pal = app.pal;
    let w = ui.available_width();
    let pics = &mut app.pics;
    // (setting, on, a sound to preview)
    let mut picked: Vec<Picked> = Vec::new();
    let s = &app.settings;
    let mut on = s.flag("proc.overlay", false);
    let mut compact = s.flag("proc.overlay.compact", false);
    let mut hide = s.flag("proc.overlay.hideReady", false);
    let items = [
        (Family::Matrix, "Protective Matrix"),
        (Family::Amulet, "Amulet of Restoration"),
        (Family::Refinery, "Coral Juice Refinery"),
    ];
    let mut each: Vec<(Family, &str, bool, bool, bool)> = items
        .iter()
        .map(|&(f, name)| {
            (
                f,
                name,
                s.get(&format!("proc.show.{}", f.key())) != Some("false"),
                crate::sound::proc_setting(s, "proc.sound", f),
                crate::sound::proc_setting(s, "proc.readySound", f),
            )
        })
        .collect();
    widgets::card(ui, &pal, w, false, |ui| {
        widgets::card_title(ui, &pal, pics, "upe", "Proc cooldowns");
        widgets::hint(
            ui,
            &pal,
            "A small box on top of the game with your Protective Matrix, Amulet of Restoration or Coral Juice Refinery \
             and the time until it's ready again. Like the game, the Matrix and amulet timers reset when you change area \
             or take a portal; the refinery's starts when you drink from it and carries on. Drag the box anywhere, drag \
             its corner to make it bigger or smaller (double-click the corner for normal size); the × turns it off.",
        );
        ui.add_space(8.0);
        if widgets::switch(
            ui,
            &pal,
            &mut on,
            "Show proc cooldowns (Protective Matrix, Amulet of Restoration, Coral Juice Refinery)",
        ) {
            picked.push(("proc.overlay".into(), on, None));
        }
        if widgets::switch(
            ui,
            &pal,
            &mut compact,
            "Compact layout (icons only, time on the icon)",
        ) {
            picked.push(("proc.overlay.compact".into(), compact, None));
        }
        if widgets::switch(
            ui,
            &pal,
            &mut hide,
            "Hide items when they're ready (off: a pink outline shows they're ready)",
        ) {
            picked.push(("proc.overlay.hideReady".into(), hide, None));
        }
        ui.add_space(6.0);
        // each item on its own: show it, its proc sound, its ready sound
        for (f, name, show, proc_sound, ready_sound) in each.iter_mut() {
            ui.horizontal(|ui| {
                if widgets::switch(ui, &pal, show, name) {
                    picked.push((format!("proc.show.{}", f.key()), *show, None));
                }
                if !f.used() {
                    // the refinery has no proc sound: you press it yourself
                    ui.add_space(14.0);
                    if widgets::switch(ui, &pal, proc_sound, "Proc sound") {
                        picked.push((
                            format!("proc.sound.{}", f.key()),
                            *proc_sound,
                            Some((*f, false)),
                        ));
                    }
                }
                ui.add_space(14.0);
                if widgets::switch(ui, &pal, ready_sound, "Ready sound") {
                    picked.push((
                        format!("proc.readySound.{}", f.key()),
                        *ready_sound,
                        Some((*f, true)),
                    ));
                }
            });
        }
        widgets::hint(
            ui,
            &pal,
            "Your own sounds go in the sounds folder next to the settings, like proc-matrix.wav or \
             proc-ready-refinery.wav. Ready sounds don't play when a new area resets the Matrix or amulet.",
        );
    });
    if picked.is_empty() {
        return;
    }
    for (key, v, preview) in picked {
        app.settings.set(&key, v.to_string());
        app.save_settings();
        // a little preview
        let s = crate::sound::Sounds::of(&app.settings);
        match (preview, v) {
            (Some((f, false)), true) => s.proc(f),
            (Some((f, true)), true) => s.proc_ready(f),
            _ => {}
        }
    }
}

fn look_card(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    use crate::theme::Look;
    widgets::card_title(ui, &pal, &mut app.pics, "heart", "The pup's look");
    widgets::hint(
        ui,
        &pal,
        match pal.look {
            Look::Plushie => "The Plushie look, in the main colour you like.",
            Look::Midnight => {
                "Midnight: near-black and neutral grey, flat hairline cards and a slim sidebar. Always dark, with its own dusty rose."
            }
            Look::Mono => {
                "Mono: black and white with one pink accent, big thin numbers and a bar across the top. Always dark."
            }
            Look::Glass => {
                "Glass: frosted see-through cards over a soft pink, lilac and peach glow, the Outfit font and pink-to-lilac buttons."
            }
        },
    );
    ui.add_space(8.0);
    let names: Vec<&str> = Look::ALL.iter().map(|l| l.label()).collect();
    let now = Look::ALL.iter().position(|l| *l == pal.look).unwrap_or(0);
    if let Some(i) = widgets::chips(ui, &pal, &names, now) {
        app.settings.set("theme.look", Look::ALL[i].key());
        app.save_settings();
        app.restyle(ui.ctx());
    }
    ui.add_space(8.0);
    if !pal.look.sleek() {
        let mut dark = app.settings.flag("theme.dark", false);
        if widgets::switch(ui, &pal, &mut dark, "Dark mode") {
            app.settings.set("theme.dark", dark.to_string());
            app.save_settings();
            app.restyle(ui.ctx());
        }
    }
    // the name it goes by (Java 2.34.51): the title bar, its pages and the posts it sends to Discord
    let mut ouppy = wbp_core::app_name::get() == wbp_core::app_name::OUPPY;
    if widgets::switch(
        ui,
        &pal,
        &mut ouppy,
        &format!("Call me {}", wbp_core::app_name::OUPPY),
    ) {
        let name = if ouppy {
            wbp_core::app_name::OUPPY
        } else {
            wbp_core::app_name::DEFAULT
        };
        wbp_core::app_name::set(name);
        if wbp_core::app_name::is_custom() {
            app.settings
                .set("app.name", wbp_core::app_name::OUPPY_SETTING);
        } else {
            app.settings.remove("app.name");
        }
        app.save_settings();
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Title(name.to_string()));
        app.note(format!("*boop* I'm {name} now!"));
    }
    ui.add_space(10.0);
    ui.label(
        RichText::new("Background")
            .font(draw::bold(13.0))
            .color(pal.ink),
    );
    ui.add_space(4.0);
    use crate::backgrounds::Preset;
    let now = app.background();
    let have = app.picture.have();
    let mut restyle = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        // "Your picture" only when there's a background.png
        for p in Preset::ALL
            .into_iter()
            .filter(|p| *p != Preset::Picture || have)
        {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(58.0, 46.0), Sense::click());
            if p == Preset::Picture {
                app.picture.preview(ui, r.shrink(3.0));
            } else {
                app.backgrounds.preview(ui, p, &pal, r.shrink(3.0));
            }
            let on = p == now;
            ui.painter().rect_stroke(
                r.shrink(1.5),
                draw::rr(6.0),
                egui::Stroke::new(
                    if on { 3.0 } else { 2.0 },
                    if on { pal.pink } else { pal.line },
                ),
                egui::StrokeKind::Middle,
            );
            let tip = if p == Preset::Picture {
                "Your picture (background.png)"
            } else {
                p.label()
            };
            let resp = resp.on_hover_text(tip);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() && !on {
                app.settings.set("background.preset", p.key());
                app.save_settings();
                restyle = true;
            }
        }
    });
    if restyle {
        app.restyle(ui.ctx());
    }
    picture_options(app, ui);
    ui.add_space(10.0);
    icon_picker(app, ui);
    ui.add_space(10.0);
    ui.label(
        RichText::new("Main colour")
            .font(draw::bold(13.0))
            .color(pal.ink),
    );
    if pal.look.sleek() {
        widgets::hint(
            ui,
            &pal,
            "Midnight and Mono have their own pink: the main colour is for the Plushie look.",
        );
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for a in Accent::ALL {
            let on = pal.accent == a;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(86.0, 64.0), Sense::click());
            let p = ui.painter();
            p.rect_filled(
                r,
                draw::rr(16.0),
                if on { pal.primary_soft } else { pal.lav_soft },
            );
            if on {
                p.rect_stroke(
                    r.shrink(1.0),
                    draw::rr(15.0),
                    egui::Stroke::new(2.0, pal.primary),
                    egui::StrokeKind::Middle,
                );
            }
            p.circle_filled(Pos2::new(r.center().x, r.top() + 22.0), 12.0, a.swatch());
            p.text(
                Pos2::new(r.center().x, r.bottom() - 9.0),
                Align2::CENTER_BOTTOM,
                a.label(),
                draw::bold(12.0),
                if on { pal.ink } else { pal.muted },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() && !on {
                app.settings.set("theme.accent", a.key());
                app.save_settings();
                app.restyle(ui.ctx());
            }
        }
    });
}

/// "App icon (window and taskbar)": a tile for each icon, the chosen one in pink; the badge ones stay grey (with a
/// little padlock) until some account has their badge.
fn icon_picker(app: &mut PupApp, ui: &mut egui::Ui) {
    use crate::app_icon::{open, unlocked, Icon};
    let pal = app.pal;
    ui.label(
        RichText::new("App icon (window and taskbar)")
            .font(draw::bold(13.0))
            .color(pal.ink),
    );
    ui.add_space(4.0);
    let chosen = Icon::of(app.settings.get("app.icon"));
    let dir = crate::live::data_dir(&app.settings);
    let badges = app.ui_state.unlocked_cache.get(
        app.state.files_version,
        "",
        std::time::Duration::from_secs(5),
        || unlocked(&dir),
    );
    let month = chrono::Datelike::month(&chrono::Local::now());
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for i in Icon::ALL {
            let can = open(i, &badges);
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
            let on = i == chosen;
            let fill = if !can {
                pal.lav_soft
            } else if on {
                pal.pink_soft
            } else if resp.hovered() {
                pal.primary_soft
            } else {
                pal.sheet
            };
            let edge = if on { pal.pink } else { pal.line };
            ui.painter().rect_filled(r, draw::rr(12.0), fill);
            ui.painter().rect_stroke(
                r.shrink(1.0),
                draw::rr(11.0),
                egui::Stroke::new(if on { 3.0 } else { 2.0 }, edge),
                egui::StrokeKind::Middle,
            );
            app.pics.app_icon(
                ui,
                i,
                month,
                Rect::from_center_size(r.center(), Vec2::splat(32.0)),
                !can,
            );
            if !can {
                // a little padlock in the corner
                let l = Pos2::new(r.right() - 15.0, r.bottom() - 15.0);
                let p = ui.painter();
                p.rect_filled(
                    Rect::from_min_size(l + Vec2::new(0.0, 4.0), Vec2::new(10.0, 8.0)),
                    1.0,
                    pal.ink,
                );
                p.rect_stroke(
                    Rect::from_min_size(l + Vec2::new(2.0, 0.0), Vec2::new(6.0, 6.0)),
                    2.0,
                    egui::Stroke::new(1.5, pal.ink),
                    egui::StrokeKind::Middle,
                );
            }
            let tip = match (can, i.badge()) {
                (false, Some((_, name))) => {
                    format!("{}: unlock it with the {name} badge", i.label())
                }
                _ if i == Icon::Pup => format!("{} (in this month's hat)", i.label()),
                _ => i.label().to_string(),
            };
            let resp = resp.on_hover_text(tip);
            if can && resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if can && resp.clicked() && !on {
                picked = Some(i);
            }
        }
    });
    if let Some(i) = picked {
        app.set_icon(i);
    }
}

/// Your picture: how it fits the window, which part stays in view, and how solid the cards are over it; or how to
/// add one.
fn picture_options(app: &mut PupApp, ui: &mut egui::Ui) {
    use crate::backgrounds::Preset;
    let pal = app.pal;
    let dir = crate::live::data_dir(&app.settings);
    if !app.picture.have() {
        ui.add_space(4.0);
        widgets::hint(
            ui,
            &pal,
            "Put a picture called background.png next to the settings to use your own, then press Look again.",
        );
        if widgets::chips(ui, &pal, &["Look again"], 1).is_some() {
            app.picture.find(ui.ctx(), &dir, true);
            app.restyle(ui.ctx());
        }
        return;
    }
    if app.background() != Preset::Picture {
        return;
    }
    let mut changed = false;
    ui.add_space(6.0);
    let fits = ["fill", "fit", "stretch"];
    let fit = app
        .settings
        .get_or("background.fit", "fill")
        .trim()
        .to_lowercase();
    let at = fits.iter().position(|f| *f == fit).unwrap_or(0);
    ui.label(
        RichText::new("Picture")
            .font(draw::bold(12.5))
            .color(pal.muted),
    );
    if let Some(i) = widgets::chips(ui, &pal, &["Fill the window", "Show it all", "Stretch"], at) {
        app.settings.set("background.fit", fits[i]);
        changed = true;
    }
    let spots = ["center", "top", "bottom", "left", "right"];
    let pos = app
        .settings
        .get_or("background.position", "center")
        .trim()
        .to_lowercase();
    let at = spots.iter().position(|f| *f == pos).unwrap_or(0);
    if let Some(i) = widgets::chips(ui, &pal, &["Centre", "Top", "Bottom", "Left", "Right"], at) {
        app.settings.set("background.position", spots[i]);
        changed = true;
    }
    let mut pct: i32 = app
        .settings
        .get("card.opacity")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(45);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Cards")
                .font(draw::bold(12.5))
                .color(pal.muted),
        );
        if ui
            .add(egui::Slider::new(&mut pct, 0..=100).suffix("% solid"))
            .changed()
        {
            app.settings.set("card.opacity", pct.to_string());
            changed = true;
        }
    });
    if widgets::chips(ui, &pal, &["Look again"], 1).is_some() {
        app.picture.find(ui.ctx(), &dir, true);
        changed = true;
    }
    if changed {
        app.save_settings();
        app.restyle(ui.ctx());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_as_the_java_says_them() {
        assert_eq!(greeting(3, None), "Hi, night owl!");
        assert_eq!(greeting(13, Some(" Sophie ")), "Good afternoon, Sophie");
        assert_eq!(and_list(&["White"]), "White");
        assert_eq!(
            and_list(&["White", "Boosted White", "Red"]),
            "White, Boosted White and Red"
        );
    }
}
