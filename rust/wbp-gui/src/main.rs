//! White Bag Puppy's window (Rust): watches the game like the Java pup and shows it in the Plushie look.
//!
//!     white-bag-puppy                     watch live (Npcap on Windows, as administrator; libpcap and root elsewhere)
//!     white-bag-puppy --replay play.pcap  show a recording instead
//!     white-bag-puppy --page loot         open on a page (home, loot, fights, me, chat, upe, settings)
//!     white-bag-puppy --screenshot a.png  save a picture of the window once it has settled, and close
//!
//! Settings are the Java pup's `whitebag-notifier.properties`, in the folder it's started in (or `--settings <file>`).

#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod backgrounds;
mod chat_page;
mod draw;
mod fights;
mod icons;
mod live;
mod me;
mod pages;
mod pup_art;
mod sidebar;
mod state;
mod theme;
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
    };
    // the window's icon: the pup, awake
    let px = pup_art::frame(
        pup_art::Face::Open,
        pup_art::Ears::Up,
        pup_art::Tail::Side,
        None,
    );
    let rgba: Vec<u8> = px
        .iter()
        .flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8])
        .collect();
    let icon = egui::IconData {
        rgba,
        width: pup_art::W as u32,
        height: pup_art::H as u32,
    };
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("White Bag Puppy")
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([640.0, 280.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "White Bag Puppy",
        native,
        Box::new(move |cc| Ok(Box::new(app::PupApp::new(cc, opts)))),
    )
}
