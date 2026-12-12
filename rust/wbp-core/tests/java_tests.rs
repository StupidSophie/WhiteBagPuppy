//! The pup's own Java tests for bags and UPE upgrades (`src/test/java/whitebag/AllTests.java`), ported with the same
//! game messages and the same checks. Where the Java sleeps, these give the times instead.
//!
//! Not ported here: `slowBagDoesNotStallTheGame` (the Rust returns bags to report rather than posting them on the
//! packet thread, so a slow post can't hold up reading), and the health chip, running-behind, Biscuit link, tier-fix
//! and picture tests, which belong to later parts (the window and posting).

use wbp_core::bags::{BagKind, BagTracker, Delivery};
use wbp_core::enchant::Rarity;
use wbp_core::router::{Routed, Router};
use wbp_core::upgrades::{MyUpgrades, Upgrade, UpgradeWatch};
use wbp_proto::packets::{
    CreateSuccess, MapInfo, NewTick, Object, ObjectStatus, Packet, Pos, Stat, StatValue, Update,
};

// ------------------------------------------------------------------------------------------------ fake game messages, as TestKit

/// One slot's rarity data: enchantment ids, -1 an empty unlocked slot, -3 a locked one.
fn enchants(ids: &[i16]) -> String {
    let mut b = vec![0u8, 2, 4];
    for id in ids {
        b.extend_from_slice(&id.to_le_bytes());
    }
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            s.push(if k <= c.len() {
                A[(n >> (18 - 6 * k)) as usize & 63] as char
            } else {
                '='
            });
        }
    }
    s
}

fn none() -> String {
    enchants(&[-3, -3, -3, -3])
}
fn uncommon() -> String {
    enchants(&[0x111, -3, -3, -3])
}
fn uncommon_empty2() -> String {
    enchants(&[0x111, -1, -3, -3])
}
fn rare() -> String {
    enchants(&[0x111, 0x5b1, -3, -3])
}
fn rare_other() -> String {
    enchants(&[0x222, 0x333, -3, -3])
}

fn slot(s: u8, item: i32) -> Stat {
    Stat {
        id: 8 + s,
        value: StatValue::Int(item),
        extra: 0,
    }
}

fn text(id: u8, v: &str) -> Stat {
    Stat {
        id,
        value: StatValue::Text(v.into()),
        extra: 0,
    }
}

/// The rarity data for every slot: the given ones first, the rest plain.
fn rarity(given: &[String]) -> Stat {
    let mut parts: Vec<String> = given.to_vec();
    while parts.len() < 20 {
        parts.push(none());
    }
    text(80, &parts.join(","))
}

fn map(name: &str) -> Packet {
    Packet::MapInfo(MapInfo {
        width: 0,
        height: 0,
        name: name.into(),
        display_name: name.into(),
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
    })
}

fn me(object_id: i32) -> Packet {
    Packet::CreateSuccess(CreateSuccess {
        object_id,
        char_id: 1,
        text: String::new(),
    })
}

fn object(id: i32, kind: u16, stats: Vec<Stat>) -> Packet {
    Packet::Update(Update {
        pos: Pos::default(),
        level_type: 0,
        tiles: vec![],
        new_objects: vec![Object {
            kind,
            status: ObjectStatus {
                id,
                pos: Pos::default(),
                stats,
            },
        }],
        drops: vec![],
    })
}

/// Your own character appearing, with its account id and name.
fn self_(id: i32, account: &str, name: &str) -> Packet {
    object(id, 0x0310, vec![text(38, account), text(31, name)])
}

/// A loot bag appearing with these items.
fn bag(id: i32, bag_type: u16, items: &[i32]) -> Packet {
    object(
        id,
        bag_type,
        items
            .iter()
            .enumerate()
            .map(|(k, &i)| slot(k as u8, i))
            .collect(),
    )
}

fn tick(id: i32, object_id: i32, mine: Vec<Stat>) -> NewTick {
    NewTick {
        tick_id: id,
        tick_time: 0,
        server_real_time_ms: 0,
        server_last_rtt_ms: 0,
        statuses: vec![ObjectStatus {
            id: object_id,
            pos: Pos::default(),
            stats: mine,
        }],
    }
}

fn n(l: Vec<Upgrade>) -> usize {
    l.len()
}

// ------------------------------------------------------------------------------------------------ upgradeRules

#[test]
fn upgrade_rules() {
    let (x, y) = (0x1000, 0x2000);
    let mut w = UpgradeWatch::new();
    w.character(1);
    w.update(
        &[
            slot(4, x),
            rarity(&[none(), none(), none(), none(), uncommon()]),
        ],
        0,
    );
    let early =
        n(w.update(&[rarity(&[none(), none(), none(), none(), rare()])], 1000)) + n(w.due(2000));
    let late = n(w.due(4000));
    assert!(
        early == 0 && late == 1,
        "a real upgrade counts once, after it settles"
    );

    let mut w = UpgradeWatch::new();
    w.character(1);
    w.update(
        &[
            slot(4, x),
            rarity(&[none(), none(), none(), none(), none()]),
        ],
        0,
    );
    let mut c = n(w.update(
        &[rarity(&[none(), none(), none(), none(), rare_other()])],
        100,
    ));
    c += n(w.update(&[slot(4, y)], 300)) + n(w.due(5000));
    assert_eq!(
        c, 0,
        "rarity data arriving a tick before a new item isn't an upgrade"
    );

    let mut w = UpgradeWatch::new();
    w.character(1);
    w.update(
        &[
            slot(4, x),
            slot(5, x),
            rarity(&[none(), none(), none(), none(), rare(), none()]),
        ],
        0,
    );
    let c = n(w.update(
        &[rarity(&[none(), none(), none(), none(), none(), rare()])],
        100,
    )) + n(w.due(5000));
    assert_eq!(c, 0, "two copies swapping places isn't an upgrade");

    let mut w = UpgradeWatch::new();
    w.character(1);
    w.update(
        &[
            slot(4, x),
            rarity(&[none(), none(), none(), none(), uncommon()]),
        ],
        0,
    );
    let c = n(w.update(
        &[rarity(&[none(), none(), none(), none(), rare_other()])],
        100,
    )) + n(w.due(5000));
    assert_eq!(c, 0, "a different copy of the same item isn't an upgrade");

    let mut w = UpgradeWatch::new();
    w.character(1);
    w.update(&[slot(0, x), rarity(&[uncommon()])], 0);
    w.update(&[rarity(&[uncommon_empty2()])], 100);
    assert_eq!(
        n(w.due(5000)),
        1,
        "unlocking an empty enchantment slot is an upgrade"
    );

    let mut w = UpgradeWatch::new();
    w.character(1);
    w.update(&[slot(1, x), rarity(&[none(), uncommon()])], 0);
    w.forget();
    let c = n(w.update(
        &[rarity(&[none(), enchants(&[0x111, 0x444, -3, -3])])],
        120000,
    )) + n(w.due(130000));
    assert_eq!(c, 0, "after missed messages the old picture isn't compared");
}

// ------------------------------------------------------------------------------------------------ upgradeAfterBusyMoment / RealGap

/// The tome is in slot 1, Uncommon; tick 1, then a 6 s gap, then the tick with it going Rare (id `then`), then a
/// tick every 100 ms.
fn tome(then: i32) -> Vec<String> {
    let mut m = MyUpgrades::new();
    let mut got = Vec::new();
    let Packet::CreateSuccess(c) = me(7) else {
        unreachable!()
    };
    m.create_success(&c);
    let Packet::Update(u) = object(
        7,
        0x0310,
        vec![slot(1, 0xc1e), rarity(&[none(), uncommon()])],
    ) else {
        unreachable!()
    };
    let mut t = 1_000_000i64;
    got.extend(m.update(&u, t));
    got.extend(m.new_tick(&tick(1, 7, vec![]), t));
    t += 6000;
    got.extend(m.new_tick(&tick(then, 7, vec![rarity(&[none(), rare()])]), t));
    for id in then + 1..then + 38 {
        t += 100;
        got.extend(m.new_tick(&tick(id, 7, vec![]), t));
    }
    got.iter()
        .map(|u| format!("{}->{}", u.from.java_name(), u.to.java_name()))
        .collect()
}

#[test]
fn upgrade_after_busy_moment() {
    // Kiinguu's tome (2.34.27): the pup was busy 6 s, then read the upgrade in the next tick in order. It counts.
    assert_eq!(tome(2), ["UNCOMMON->RARE"], "the tome going Rare counts");
}

#[test]
fn upgrade_after_real_gap() {
    // ticks really missing (2..499): the slots start over, so nothing is compared wrongly
    assert!(
        tome(500).is_empty(),
        "nothing is counted from an unknown starting point"
    );
}

// ------------------------------------------------------------------------------------------------ areaChangeAndAccountSwitch

#[test]
fn area_change_and_account_switch() {
    // Kiinguu's "white bag of potions in the Vault" (2.34.26/2.34.28): after an area change the old connection still
    // sent a bag with the same object number. Then switching to an alt makes a second account, which is shown.
    let mut r = Router::new();
    let mut trackers: Vec<BagTracker> = vec![BagTracker::new()];
    let mut posted: Vec<String> = Vec::new();
    let mut shown: Vec<String> = Vec::new();
    let mut now = 0i64;
    let mut feed =
        |r: &mut Router, trackers: &mut Vec<BagTracker>, conn: u32, p: Packet, now: i64| {
            let mut out: Vec<Delivery> = Vec::new();
            for e in r.packet(conn, "", p) {
                match e {
                    Routed::NewAccount(_) => trackers.push(BagTracker::new()),
                    Routed::Playing(a) => shown.push(r.accounts[a].key.clone().unwrap_or_default()),
                    Routed::Packet {
                        account, packet, ..
                    } => {
                        let t = &mut trackers[account];
                        // every bag colour, as the test's stand-in app watches them all
                        t.watched = BagKind::ALL.into();
                        match &packet {
                            Packet::MapInfo(m) => t.map_info(m),
                            Packet::CreateSuccess(c) => t.create_success(c),
                            Packet::Update(u) => out.extend(t.update(u, now)),
                            Packet::NewTick(nt) => out.extend(t.new_tick(nt, now)),
                            _ => {}
                        }
                    }
                    Routed::Log(_) => {}
                }
            }
            out
        };
    let mut deliveries = Vec::new();
    let steps: Vec<(u32, Packet)> = vec![
        (1, map("Vault")),
        (1, me(10)),
        (1, self_(10, "X", "Kiinguu")),
        (2, map("Crystal Cavern")),
        (2, me(20)),
        (2, self_(20, "X", "Kiinguu")),
        (1, bag(100, 1292, &[0xb05])), // the old Vault connection's white bag
        (2, bag(100, 1291, &[0x236E, 0xae9])), // the dungeon's blue bag, same object number
    ];
    for (conn, p) in steps {
        deliveries.extend(feed(&mut r, &mut trackers, conn, p, now));
        now += 1;
    }
    r.closed(1);
    for (conn, p) in [
        (3, map("Nexus")),
        (3, me(30)),
        (3, self_(30, "Y", "Altie")),
        (3, bag(200, 1292, &[0xbac])),
    ] {
        deliveries.extend(feed(&mut r, &mut trackers, conn, p, now));
        now += 1;
    }
    now += 1500;
    for t in &mut trackers {
        deliveries.extend(t.poll(now));
    }
    posted.extend(
        deliveries
            .iter()
            .map(|d| format!("{}@{}", d.drop.kind.name(), d.drop.map_name)),
    );
    assert!(
        posted.contains(&"Blue@Crystal Cavern".to_string()),
        "the dungeon's blue bag is posted where it dropped"
    );
    assert!(
        !posted.contains(&"White@Crystal Cavern".to_string())
            && !posted.contains(&"White@Vault".to_string()),
        "the old connection's bag isn't mixed in: {posted:?}"
    );
    assert!(
        posted.contains(&"White@Nexus".to_string()),
        "the alt's bag is posted"
    );
    assert_eq!(r.accounts.len(), 2, "the alt gets its own account");
    assert_eq!(
        shown,
        ["X", "Y"],
        "the pup shows whichever account is being played"
    );
    let blue = deliveries
        .iter()
        .find(|d| d.drop.kind == BagKind::Blue)
        .unwrap();
    assert_eq!(
        blue.drop.items(),
        [(0x236E, Rarity::None), (0xae9, Rarity::None)]
    );
}
