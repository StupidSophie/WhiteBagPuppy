//! Rust Puppy, White Bag Puppy's window in Rust: watches the game like the Java pup and shows it in the Plushie look.
//!
//!     rust-puppy                          watch live (Npcap on Windows, as administrator; libpcap and root elsewhere)
//!     rust-puppy      --replay play.pcap  show a recording instead
//!     rust-puppy      --page loot         open on a page (home, loot, fights, me, chat, upe, settings)
//!     rust-puppy      --screenshot a.png  save a picture of the window once it has settled, and close
//!     rust-puppy      --proc-demo         the proc cooldown overlay with made-up rows (to check its look)
//!
//! Settings are the Java pup's `whitebag-notifier.properties`, in the folder it's started in (or `--settings <file>`).

#![cfg_attr(windows, windows_subsystem = "windows")]

mod accounts_card;
mod alerts;
mod app;
mod app_card;
mod app_icon;
mod backgrounds;
mod badges_page;
mod cache;
mod callout;
mod chat_page;
mod collection;
mod crash;
mod doctor_card;
mod dps_calc;
mod draw;
mod fame_page;
mod fights;
mod finder;
mod gate;
mod health;
mod icons;
mod live;
mod loot_pages;
mod me;
mod mini_overlay;
mod pages;
mod pats;
mod pet_card;
mod picture;
mod presence;
mod presence_pics;
mod proc_overlay;
mod pup_art;
mod puzzle_page;
mod quests_page;
mod realm_events;
mod recap_card;
mod search;
mod setup;
mod sidebar;
mod single;
mod sleek;
mod sound;
mod squeak;
mod startup;
mod state;
mod theme;
mod titles_page;
mod toast;
mod total_loot;
mod tray;
mod tray_ask;
mod updater;
mod upe_mini;
mod vault_page;
mod wardrobe;
mod widget_bar;
mod widgets;

use std::path::PathBuf;

use eframe::egui;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|k| args.get(k + 1))
            .cloned()
    };
    let opts = app::Options {
        replay: opt("--replay").map(PathBuf::from),
        screenshot: opt("--screenshot").map(PathBuf::from),
        page: opt("--page").map(|p| sidebar::Page::of(&p)),
        settings: opt("--settings")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(wbp_app::settings::FILE)),
        proc_demo: args.iter().any(|a| a == "--proc-demo"),
        tab: opt("--tab").and_then(|t| t.split('.').next()?.parse().ok()),
        subtab: opt("--tab").and_then(|t| t.split('.').nth(1)?.parse().ok()),
        mode: opt("--tab").and_then(|t| t.split('.').nth(2)?.parse().ok()),
        search: opt("--search"),
        startup: args.iter().any(|a| a == "--startup"),
    };
    // a crash is written down (and shown, while starting) instead of the window just vanishing
    let dir = opts
        .settings
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    crate::crash::install(&dir);
    // the window's icon: the one picked on Settings ("app.icon", shared with the Java pup)
    let (settings, _) = wbp_app::Settings::load(&opts.settings);
    let icon = app::icon_data(app_icon::Icon::of(settings.get("app.icon")));
    // the name it goes by (Java 2.34.51): the title bar, its pages and its posts
    wbp_core::app_name::set(wbp_core::app_name::from_setting(settings.get("app.name")));
    let name = wbp_core::app_name::get();
    // WBP_SIZE=1100x2400: a bigger window, for screenshots of long pages
    let size = std::env::var("WBP_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some([w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?])
        })
        .unwrap_or([1100.0, 760.0]);
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(name.clone())
            .with_inner_size(size)
            .with_min_inner_size([640.0, 280.0])
            .with_icon(icon),
        ..Default::default()
    };
    // only one pup at a time: opening it again brings the running one to the front (not for a recording)
    if opts.replay.is_none() && opts.screenshot.is_none() && !single::claim(opts.startup) {
        return Ok(());
    }
    eframe::run_native(
        &name,
        native,
        Box::new(move |cc| Ok(Box::new(app::PupApp::new(cc, opts)))),
    )
}
