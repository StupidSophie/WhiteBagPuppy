//! The bag tracker's rules, one scenario each, with the outcome the pup's Java `BagTracker` gives (its timers are
//! replaced by the times given here).

use wbp_core::bags::{BagDrop, BagKind, BagTracker, Delivery, COLLECT_MS, OVERFLOW_MS};
use wbp_core::enchant::Rarity;
use wbp_proto::packets::{MapInfo, NewTick, Object, ObjectStatus, Pos, Stat, StatValue, Update};

fn slot(s: u8, item: i32) -> Stat {
    Stat {
        id: 8 + s,
        value: StatValue::Int(item),
        extra: 0,
    }
}

fn appear(bags: &[(i32, BagKind, f32, f32, &[i32])]) -> Update {
    Update {
        pos: Pos::default(),
        level_type: 0,
        tiles: vec![],
        new_objects: bags
            .iter()
            .map(|(id, kind, x, y, items)| Object {
                kind: kind.object_type() as u16,
                status: ObjectStatus {
                    id: *id,
                    pos: Pos { x: *x, y: *y },
                    stats: items
                        .iter()
                        .enumerate()
                        .map(|(k, &i)| slot(k as u8, i))
                        .collect(),
                },
            })
            .collect(),
        drops: vec![],
    }
}

fn gone(ids: &[i32]) -> Update {
    Update {
        pos: Pos::default(),
        level_type: 0,
        tiles: vec![],
        new_objects: vec![],
        drops: ids.to_vec(),
    }
}

fn stats(id: i32, s: Vec<Stat>) -> NewTick {
    NewTick {
        tick_id: 0,
        tick_time: 0,
        server_real_time_ms: 0,
        server_last_rtt_ms: 0,
        statuses: vec![ObjectStatus {
            id,
            pos: Pos::default(),
            stats: s,
        }],
    }
}

fn map(name: &str) -> MapInfo {
    MapInfo {
        width: 0,
        height: 0,
        name: name.into(),
        display_name: String::new(),
        realm_name: String::new(),
        seed: 0,
        background: 0,
        difficulty: 0.0,
        allow_teleport: false,
        no_save: false,
        show_displays: false,
        max_players: 0,
        game_opened_time: 0,
        version: String::new(),
        unknown1: 0,
        view_distance: 0,
        unknown2: false,
        unknown_int: 0,
        modifiers: String::new(),
        bg_color: 0,
        realm_score: None,
    }
}

fn ids(d: &Delivery) -> Vec<i32> {
    d.drop.items().iter().map(|(id, _)| *id).collect()
}

fn tracker() -> BagTracker {
    let mut t = BagTracker::new();
    t.map_info(&map("{s.realm_of_the_mad_god}"));
    t
}

#[test]
fn waits_for_items_then_reports() {
    let mut t = tracker();
    assert!(t
        .update(&appear(&[(1, BagKind::White, 10.0, 10.0, &[])]), 0)
        .is_empty());
    // the items arrive in a tick a moment later, with their rarity data
    let rare = "AAIEEQGxBf3__f8=".to_string(); // 0x111, 0x5b1, -3, -3
    let got = t.new_tick(
        &stats(
            1,
            vec![
                slot(0, 0xc1d),
                Stat {
                    id: 80,
                    value: StatValue::Text(rare),
                    extra: 0,
                },
            ],
        ),
        400,
    );
    assert!(got.is_empty(), "still waiting");
    assert!(t.poll(COLLECT_MS - 1).is_empty());
    let got = t.poll(COLLECT_MS);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].drop.items(), [(0xc1d, Rarity::Rare)]);
    assert_eq!(got[0].drop.map_name, "Realm Of The Mad God");
    assert!(got[0].watched);
    assert!(t.poll(10_000).is_empty(), "reported once");
}

#[test]
fn leaving_view_reports_at_once() {
    let mut t = tracker();
    t.update(&appear(&[(1, BagKind::Blue, 0.0, 0.0, &[0xae9])]), 0);
    let got = t.update(&gone(&[1]), 100);
    assert_eq!(got.len(), 1);
    assert!(!got[0].watched, "blue isn't watched by default");
    assert!(t.poll(5000).is_empty());
}

#[test]
fn the_same_bag_is_reported_once() {
    let mut t = tracker();
    t.update(&appear(&[(1, BagKind::White, 0.0, 0.0, &[1])]), 0);
    t.update(&appear(&[(1, BagKind::White, 0.0, 0.0, &[1])]), 100);
    assert_eq!(t.poll(2000).len(), 1);
    // a new area starts over: the same object number is a new bag there
    t.map_info(&map("Nexus"));
    t.update(&appear(&[(1, BagKind::White, 0.0, 0.0, &[1])]), 3000);
    let got = t.poll(5000);
    assert_eq!((got.len(), got[0].drop.map_name.as_str()), (1, "Nexus"));
}

#[test]
fn a_full_bag_and_its_overflow_are_one_post() {
    let mut t = tracker();
    let full: Vec<i32> = (1..=8).collect();
    t.update(
        &appear(&[
            (1, BagKind::Blue, 5.0, 5.0, &full),
            (2, BagKind::White, 6.0, 5.5, &[99]),
        ]),
        0,
    );
    let got = t.poll(COLLECT_MS);
    assert_eq!(got.len(), 1, "one post");
    assert_eq!(got[0].drop.kind, BagKind::White, "for the rarer colour");
    assert_eq!(
        ids(&got[0]),
        [99, 1, 2, 3, 4, 5, 6, 7, 8],
        "with every item"
    );
    assert!(t.poll(5000).is_empty(), "the overflow isn't posted again");
}

#[test]
fn same_colour_overflow_goes_to_the_fuller_bag() {
    let mut t = tracker();
    let full: Vec<i32> = (1..=8).collect();
    t.update(
        &appear(&[
            (1, BagKind::Blue, 5.0, 5.0, &[50, 51]),
            (2, BagKind::Blue, 5.5, 5.0, &full),
        ]),
        0,
    );
    let got = t.poll(COLLECT_MS);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].drop.object_id, 2);
    assert_eq!(ids(&got[0]), [1, 2, 3, 4, 5, 6, 7, 8, 50, 51]);
}

#[test]
fn an_overflow_after_its_bag_was_posted_is_dropped() {
    let mut t = tracker();
    let full: Vec<i32> = (1..=8).collect();
    t.update(&appear(&[(1, BagKind::White, 5.0, 5.0, &full)]), 0);
    assert_eq!(t.poll(COLLECT_MS).len(), 1);
    // its overflow shows up a moment later, next to it
    t.update(&appear(&[(2, BagKind::White, 6.0, 5.0, &[9])]), 1000);
    assert!(t.poll(3000).is_empty());
}

#[test]
fn bags_apart_or_not_full_are_their_own_posts() {
    let mut t = tracker();
    let full: Vec<i32> = (1..=8).collect();
    // too far apart
    t.update(
        &appear(&[
            (1, BagKind::White, 0.0, 0.0, &full),
            (2, BagKind::White, 10.0, 0.0, &[9]),
        ]),
        0,
    );
    assert_eq!(t.poll(COLLECT_MS).len(), 2);
    // side by side, but neither full
    t.update(
        &appear(&[
            (3, BagKind::White, 0.0, 0.0, &[1]),
            (4, BagKind::White, 1.0, 0.0, &[2]),
        ]),
        10_000,
    );
    assert_eq!(t.poll(10_000 + COLLECT_MS).len(), 2);
    // full and side by side, but too long apart
    t.update(&appear(&[(5, BagKind::White, 0.0, 0.0, &full)]), 20_000);
    // (bag 5's wait ends before bag 6 appears, so this update reports it)
    let first = t.update(
        &appear(&[(6, BagKind::White, 1.0, 0.0, &[2])]),
        20_000 + OVERFLOW_MS + 1,
    );
    assert_eq!(first.len() + t.poll(30_000).len(), 2);
}

#[test]
fn changing_area_forgets_waiting_bags() {
    let mut t = tracker();
    t.update(&appear(&[(1, BagKind::White, 0.0, 0.0, &[1])]), 0);
    t.map_info(&map("Nexus"));
    assert!(t.poll(5000).is_empty());
}

#[test]
fn which_bags_are_watched() {
    let mut t = tracker();
    t.watched = [BagKind::Red].into();
    t.update(
        &appear(&[
            (1, BagKind::Red, 0.0, 0.0, &[1]),
            (2, BagKind::White, 50.0, 0.0, &[2]),
            (3, BagKind::Blue, 99.0, 0.0, &[0x5150]),
        ]),
        0,
    );
    let got = t.poll(COLLECT_MS);
    let watched: Vec<(i32, bool)> = got.iter().map(|d| (d.drop.object_id, d.watched)).collect();
    assert_eq!(watched, [(1, true), (2, false), (3, false)]);
    // with "shiny only", a bag of any colour with a shiny in it counts too
    let mut t = tracker();
    t.watched = [].into();
    t.shiny_any_bag = true;
    t.is_shiny = Some(Box::new(|id| id == 0x5150));
    t.update(
        &appear(&[
            (1, BagKind::Blue, 0.0, 0.0, &[0x5150]),
            (2, BagKind::Blue, 50.0, 0.0, &[7]),
        ]),
        0,
    );
    let got: Vec<bool> = t.poll(COLLECT_MS).iter().map(|d| d.watched).collect();
    assert_eq!(got, [true, false]);
}

#[test]
fn bags_report_in_the_order_they_appeared() {
    let mut t = tracker();
    t.update(&appear(&[(5, BagKind::White, 0.0, 0.0, &[1])]), 0);
    t.update(&appear(&[(3, BagKind::White, 50.0, 0.0, &[2])]), 100);
    t.update(&appear(&[(4, BagKind::White, 99.0, 0.0, &[3])]), 200);
    let order: Vec<i32> = t.poll(5000).iter().map(|d| d.drop.object_id).collect();
    assert_eq!(order, [5, 3, 4]);
}

/// A bag from where the pup didn't see you arrive: the place its items come from, kept for the next bags until
/// a real area change (Java 2.34.34).
#[test]
fn guessed_place() {
    let mut t = BagTracker::new();
    let home = wbp_core::lootbook::places("Tlatoani's Shroud")[0];
    let mut a = BagDrop::with_items(1, BagKind::White, "", "Me", 0, &[]);
    t.guess_place(&mut a, ["Potion of Life", "Tlatoani's Shroud"]);
    assert_eq!((a.map_name.as_str(), a.map_guessed), (home, true));
    // the next bag says nothing itself: same guess
    let mut b = BagDrop::with_items(2, BagKind::Blue, "", "Me", 0, &[]);
    t.guess_place(&mut b, ["Potion of Life"]);
    assert_eq!((b.map_name.as_str(), b.map_guessed), (home, true));
    // a bag where the pup knows the place keeps it
    let mut c = BagDrop::with_items(3, BagKind::Blue, "Nexus", "Me", 0, &[]);
    t.guess_place(&mut c, ["Tlatoani's Shroud"]);
    assert_eq!((c.map_name.as_str(), c.map_guessed), ("Nexus", false));
    // a real area change: no more guessing
    t.map_info(&map("Realm"));
    let mut d = BagDrop::with_items(4, BagKind::Blue, "", "Me", 0, &[]);
    t.guess_place(&mut d, ["Potion of Life"]);
    assert_eq!((d.map_name.as_str(), d.map_guessed), ("", false));
}

fn quiet(id: i32, object_type: u16, items: &[i32]) -> Update {
    let mut u = appear(&[(id, BagKind::White, 0.0, 0.0, items)]);
    u.new_objects[0].kind = object_type;
    u
}

#[test]
fn quiet_bags_are_looked_inside() {
    let mut t = tracker();
    // a purple bag: never posted, but handed over (marked quiet) when its items are in
    assert!(t.update(&quiet(5, 1287, &[0xa22]), 0).is_empty());
    let got = t.poll(COLLECT_MS);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].drop.quiet.as_deref(), Some("Purple"));
    assert!(!got[0].watched);
    assert_eq!(ids(&got[0]), [0xa22]);
    assert!(t.update(&quiet(5, 1287, &[0xa22]), 2000).is_empty(), "once");
    // leaving view hands it over at once
    t.update(&quiet(6, 1283, &[0xb11]), 3000);
    let got = t.update(&gone(&[6]), 3100);
    assert_eq!(got[0].drop.quiet.as_deref(), Some("Soulbound"));
}

#[test]
fn a_bag_of_what_you_just_dropped_is_skipped() {
    let mut t = tracker();
    t.you_dropped(0xa22, 0);
    t.update(&quiet(5, 1280, &[0xa22]), 100);
    assert!(t.poll(100 + COLLECT_MS).is_empty(), "yours");
    // that drop was used up: the same item in another bag is news
    t.update(&quiet(6, 1280, &[0xa22]), 2000);
    assert_eq!(t.poll(2000 + COLLECT_MS).len(), 1);
    // a bag with something else in it too is news
    t.you_dropped(0xa22, 4000);
    t.update(&quiet(7, 1280, &[0xa22, 0xb11]), 4000);
    assert_eq!(t.poll(4000 + COLLECT_MS).len(), 1);
    // and a drop too long ago doesn't count
    t.you_dropped(0xc00, 10_000);
    t.update(&quiet(8, 1280, &[0xc00]), 17_000);
    assert_eq!(t.poll(17_000 + COLLECT_MS).len(), 1);
}

#[test]
fn all_yours_counts_each_drop_once() {
    use wbp_core::bags::all_yours;
    assert!(all_yours(&[1, 1], &[(1, 0), (1, 10)], 100));
    assert!(!all_yours(&[1, 1], &[(1, 0)], 100));
    assert!(!all_yours(&[], &[(1, 0)], 100));
}

/// Java 2.34.67: a key's code holds its grade and modifiers.
#[test]
fn key_text() {
    use wbp_core::enchant::{key_text, Code};
    let c = Code {
        slots: None,
        grade: 'B',
        key_mods: vec![0x55, 7],
    };
    let names = |t: i32| (t == 0x55).then(|| "Weakboss III".to_string());
    assert_eq!(key_text(Some(&c), names), "grade B: Weakboss III, mod 7");
    let plain = Code {
        grade: '#',
        ..c.clone()
    };
    assert_eq!(key_text(Some(&plain), names), "Weakboss III, mod 7");
    let none = Code {
        grade: 'A',
        key_mods: vec![],
        slots: None,
    };
    assert_eq!(key_text(Some(&none), names), "grade A");
    let not_key = Code { grade: '\0', ..c };
    assert_eq!(key_text(Some(&not_key), names), "");
    assert_eq!(key_text(None, names), "");
}
