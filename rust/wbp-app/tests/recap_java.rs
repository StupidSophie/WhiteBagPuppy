//! The recap posts match the Java's `Recap.build` on the badge test logs: daily and weekly, every 3.5 days over
//! six weeks, each account (acc1 owns the lines with no account). In UTC, as the Java was run.

use std::path::Path;
use wbp_app::badges::Logs;
use wbp_app::recap::{self, Extra, Period, COLOURS};

#[test]
fn recaps_match_the_java() {
    wbp_core::app_name::set("White Bag Puppy"); // the Java pup's name, as its posts have
    std::env::set_var("TZ", "UTC");
    let xml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !xml.join("equip.xml").is_file() {
        eprintln!("recap: no game XML at the top of the repo, skipped");
        return;
    }
    let items = wbp_items::Items::from_xml_dir(&xml).unwrap();
    let book = wbp_app::collection::Book::of(&items);
    let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/badges");
    let l = Logs {
        bags: wbp_core::lootlog::read(&d.join("loot-l.in")),
        runs: wbp_core::runlog::read(&d.join("runs-l.in")),
        dps: wbp_core::fightlog::read_dps(&d.join("dps-l.in")),
        fame: wbp_core::history::read_fame(&d.join("fame-l.in")),
        play: wbp_core::history::read_play(&d.join("play-l.in")),
        trades: Vec::new(),
        owned: Vec::new(),
        events: Vec::new(),
        worn: Vec::new(),
        unlocks: Vec::new(),
    };
    let java = std::fs::read_to_string(d.join("recap-java.txt")).unwrap();
    let mut lines = java.lines();
    let mut n = 0;
    let mut wrong = 0;
    while let (Some(head), Some(want)) = (lines.next(), lines.next()) {
        let f: Vec<&str> = head.split(' ').collect();
        let p = if f[1] == "DAILY" {
            Period::Daily
        } else {
            Period::Weekly
        };
        let end: i64 = f[2].parse().unwrap();
        let acc = f.get(3).copied().unwrap_or("");
        let start = end
            - if p == Period::Daily {
                86_400
            } else {
                7 * 86_400
            };
        let x = Extra {
            name: String::new(),
            titled: String::new(),
            items: Some(&items),
            book: Some(&book),
            skip: Default::default(),
        };
        let got = match recap::build(p, start, end, acc, "acc1", &COLOURS, false, &l, &x) {
            Some(b) => recap::finish(&b, 0, 0, false, &l, start, end, acc, "acc1"),
            None => "null".into(),
        };
        if got != want {
            wrong += 1;
            if wrong <= 3 {
                eprintln!("{head}\n  java: {want}\n  rust: {got}");
            }
        }
        n += 1;
    }
    assert_eq!(n, 46);
    assert_eq!(wrong, 0);
}

/// The friends leaderboard's numbers match the Java's `Leaderboard.payload` on the same logs (both accounts).
#[test]
fn leaderboard_matches_the_java() {
    let xml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !xml.join("equip.xml").is_file() {
        eprintln!("leaderboard: no game XML at the top of the repo, skipped");
        return;
    }
    let items = wbp_items::Items::from_xml_dir(&xml).unwrap();
    let book = wbp_app::collection::Book::of(&items);
    let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/badges");
    let l = Logs {
        bags: wbp_core::lootlog::read(&d.join("loot-l.in")),
        runs: wbp_core::runlog::read(&d.join("runs-l.in")),
        dps: wbp_core::fightlog::read_dps(&d.join("dps-l.in")),
        fame: wbp_core::history::read_fame(&d.join("fame-l.in")),
        play: wbp_core::history::read_play(&d.join("play-l.in")),
        trades: Vec::new(),
        owned: wbp_app::collection::read_owned(&d.join("owned-items.in")),
        events: Vec::new(),
        worn: Vec::new(),
        unlocks: wbp_app::badges::read_unlocks(&d.join("badges.in")),
    };
    let java = std::fs::read_to_string(d.join("leaderboard-java.txt")).unwrap();
    let mut lines = java.lines();
    let version = lines.next().unwrap().to_string();
    for (acc, name, want) in [
        ("acc1", "Sophie", lines.next().unwrap()),
        ("acc2", "Bobby", lines.next().unwrap()),
    ] {
        // "now" as it was when the Java ran: its first day is eight days before
        let first = &want[want.find("\"days\":{\"").unwrap() + 9..][..10];
        let day = chrono::NaiveDate::parse_from_str(first, "%Y-%m-%d").unwrap()
            + chrono::Duration::days(8);
        let now = day.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
        let x = wbp_app::leaderboard::Extra {
            name: name.into(),
            titled: String::new(),
            items: Some(&items),
            book: Some(&book),
            chars: Vec::new(),
            version: version.clone(),
            now,
        };
        let mine = |a: &str| a == acc || (a.is_empty() && acc == "acc1");
        let got = wbp_app::leaderboard::payload(acc, &mine, &l, &x).unwrap();
        assert_eq!(got, want, "{acc}");
    }
}
