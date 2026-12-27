//! What a UPE run does with bags, crafts, upgrades and deaths: the diary lines and posts, as the pup's
//! `WhiteBagNotifier` makes them, and finding what the Forge made.

use std::sync::Arc;

use wbp_core::bags::{BagDrop, BagKind};
use wbp_core::enchant::Rarity as Enchant;
use wbp_core::players::Thing;
use wbp_items::Items;
use wbp_upe::contest::{Contest, It, Props};
use wbp_upe::flow;

const WIZARD: i32 = 0x30e;

fn contest(name: &str) -> Contest {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("upe-flow-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let items = Items::from_xml_dir(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/xml"),
    )
    .unwrap();
    let mut p = Props::new();
    p.insert("contest.on".into(), "true".into());
    let mut c = Contest::new(p, &dir.join("upe-contest.txt"), Arc::new(items));
    c.pick("acc", 7, "Sophie", "Wizard");
    c
}

fn bag(map: &str, items: &[(i32, Enchant)]) -> BagDrop {
    BagDrop::with_items(100, BagKind::White, map, "Sophie", 0, items)
}

#[test]
fn a_bag_on_the_upe_character() {
    let mut c = contest("bag");
    let d = bag(
        "Oryx's Sanctuary",
        &[(0x1001, Enchant::Rare), (0x1016, Enchant::None)],
    );
    let o = flow::bag(&mut c, &d, None, WIZARD, 7, &["Staff of Tiers".into()]);
    let (note, why) = o.bag_post.unwrap();
    assert_eq!(
        note,
        "+15 points  \u{b7}  Total: 15  \u{b7}  Wizard Sophie #7"
    );
    assert_eq!(
        why,
        "Staff of Tiers: tier 4 (10) + rare (2) + white from Oryx's Sanctuary (3) = 15\n\u{1F4DC} **Divinity Blueprint**: blueprint, logged (0 points)"
    );
    assert_eq!(o.log.len(), 2);
    assert!(o.log[1].starts_with("*BARK!* UPE +15 points: Staff of Tiers"));
    // the same bag again (the pup restarted, say): not counted twice
    let again = flow::bag(&mut c, &d, None, WIZARD, 7, &[]);
    assert!(again.bag_post.is_none() && again.log.is_empty());
    assert_eq!(c.total(), 15);
}

#[test]
fn a_bag_on_another_character_doesnt_count() {
    let mut c = contest("other");
    let d = bag("Nexus", &[(0x1001, Enchant::None)]);
    let o = flow::bag(&mut c, &d, None, WIZARD, 9, &["Staff of Tiers".into()]);
    assert!(o.bag_post.is_none());
    assert_eq!(o.log, ["*sniffs* White bag with Staff of Tiers, but you're not on your UPE character, so it doesn't count."]);
    assert_eq!(c.total(), 0);
}

#[test]
fn nothing_for_the_upe() {
    let mut c = contest("nothing");
    let o = flow::bag(
        &mut c,
        &bag("Nexus", &[(0x1015, Enchant::None)]),
        None,
        WIZARD,
        7,
        &[],
    );
    assert_eq!(o, flow::Outcome::default(), "a tiered item: nothing to say");
    // an item the class can't wear: logged, no post
    let o = flow::bag(
        &mut c,
        &bag("Nexus", &[(0x1002, Enchant::None)]),
        None,
        WIZARD,
        7,
        &[],
    );
    assert!(o.bag_post.is_none());
    assert_eq!(o.log, ["*sniffs* UPE, no points: Dagger of Tiers: can't be equipped by a Wizard (0). Total: 0."]);
}

#[test]
fn no_character_picked() {
    let mut c = contest("none");
    c.died("Oryx");
    let o = flow::bag(
        &mut c,
        &bag("Nexus", &[(0x1001, Enchant::None)]),
        None,
        WIZARD,
        7,
        &[],
    );
    assert!(o.log[0]
        .starts_with("*tilts head* UPE: Staff of Tiers dropped, but no UPE character is picked"));
}

#[test]
fn crafts_and_upgrades_post() {
    let mut c = contest("craft");
    let items = c.items().clone();
    let staff = It::of(&items, 0x1001, Enchant::Uncommon);
    let o = flow::craft(&mut c, &staff, WIZARD, 7, true);
    assert_eq!(o.log, ["*BARK!* UPE +16 points: Staff of Tiers: forged with Concentrated Soul Fire (5) + tier 4 (10) + uncommon (1) = 16. Total: 16."]);
    assert_eq!(
        o.json.unwrap(),
        "{\"username\":\"White Bag Puppy\",\"embeds\":[{\"title\":\"Forged with Concentrated Soul Fire\",\"description\":\"**+16 points  \u{b7}  Total: 16  \u{b7}  Wizard Sophie #7**\\nStaff of Tiers: forged with Concentrated Soul Fire (5) + tier 4 (10) + uncommon (1) = 16\",\"color\":15234094}]}"
    );
    let o = flow::upgrade(
        &mut c,
        &It::of(&items, 0x1001, Enchant::None),
        WIZARD,
        7,
        Enchant::Legendary,
    );
    assert_eq!(o.log, ["*BARK!* UPE +2 points: Staff of Tiers: upgraded, uncommon to legendary (+2). Total: 18."]);
    assert!(o.json.unwrap().contains("\"title\":\"Upgraded an item\""));
    // not on the UPE character: nothing
    assert_eq!(
        flow::upgrade(
            &mut c,
            &It::of(&items, 0x1001, Enchant::None),
            WIZARD,
            8,
            Enchant::Divine
        ),
        flow::Outcome::default()
    );
}

#[test]
fn the_run_ends_when_its_character_dies() {
    let mut c = contest("died");
    let (log, over) = flow::died(&mut c, 9, 9, "Medusa", "");
    assert!(!over);
    assert!(log[0].contains("your UPE character is Wizard Sophie #7, so the run keeps going"));
    let (log, over) = flow::died(&mut c, 7, 7, "Oryx the Mad God 3", "");
    assert!(over);
    assert_eq!(
        log,
        ["*sad whimper* your UPE character died to Oryx the Mad God 3. Final total: 0 points."]
    );
    assert_eq!(c.char_id(), -1);
}

/// A character with these items in its slots (and this rarity data).
fn character(slots: &[(usize, i32)], unique: &str) -> Thing {
    let mut t = Thing::new(WIZARD);
    for (k, s) in flow::SLOT_STATS.iter().enumerate() {
        t.ints.insert(
            *s,
            slots
                .iter()
                .find(|(i, _)| *i == k)
                .map_or(-1, |(_, id)| *id),
        );
    }
    t.strings.insert(80, unique.into());
    t
}

#[test]
fn what_the_forge_made() {
    let items = Items::from_xml_dir(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/xml"),
    )
    .unwrap();
    assert!(flow::uses_soul_fire(&items, &[0x1001, 0x101e]));
    assert!(!flow::uses_soul_fire(&items, &[0x1001, -1]));
    assert_eq!(
        flow::forged_item(&items, -1, &[(4, 0x1001)]),
        -1,
        "dismantling"
    );
    assert_eq!(
        flow::forged_item(&items, 0x1001, &[(4, 0x1001), (5, 0x1002)]),
        0x1001
    );
    assert_eq!(
        flow::forged_item(&items, 0x1001, &[(4, 0x1002)]),
        0x1002,
        "the one item it made"
    );
    assert_eq!(flow::forged_slot(0x1001, &[(4, 0x1002), (6, 0x1001)]), 6);
    // a copy already in slot 4 (plain); the new one lands in slot 6, rare
    let rare = "AAIEEQH___3__f8="; // 0x111, an empty unlocked slot, two locked: rare
    let before = vec![-1, -1, -1, -1, 0x1001, -1, -1];
    let mut before = before;
    before.resize(28, -1);
    let ch = character(&[(4, 0x1001), (6, 0x1001)], &format!(",,,,,,{rare}"));
    assert_eq!(
        flow::forged_enchant(0x1001, Some(&before), Some(&ch), 6),
        Enchant::Rare
    );
    // not known which copy is new: the best one held
    assert_eq!(
        flow::forged_enchant(0x1001, None, Some(&ch), -1),
        Enchant::Rare
    );
    assert_eq!(flow::forged_enchant(0x1001, None, None, 6), Enchant::None);
}

/// 2.34.68: the UPE only starts on a fresh character (level 5, 50 fame at most), with nothing UT/ST worn (the Java's
/// `upeFreshCharacter` test).
#[test]
fn fresh_character() {
    use wbp_upe::contest::fresh_problems;
    let none: Vec<(String, String)> = vec![];
    assert!(fresh_problems(1, 0, 32, 31, &none).is_empty(), "brand new");
    assert!(
        fresh_problems(5, 50, 32, 32, &none).is_empty(),
        "level 5 and 50 fame"
    );
    assert!(
        fresh_problems(-1, -1, 3, -1, &none).is_empty(),
        "nothing known"
    );
    assert_eq!(
        fresh_problems(18, 2412, 12, 31, &none),
        [
            "Level 18 (5 or less)",
            "Fame 2,412 (50 or less)",
            "Not your newest character: #12 (I've seen #31)"
        ]
    );
    assert_eq!(fresh_problems(6, 0, 1, -1, &none).len(), 1);
    let worn = vec![
        ("T0".to_string(), "Short Sword".to_string()),
        ("UT".to_string(), "Doom Bow".to_string()),
    ];
    assert_eq!(
        fresh_problems(1, 0, 40, 40, &worn),
        ["Wearing UT: Doom Bow"]
    );

    let mut c = contest("fresh");
    c.pick_fresh("acc", 32, "Sophie", "Wizard", "level 1, 0 fame");
    assert_eq!(c.fresh(), "level 1, 0 fame");
    assert!(c
        .summary_text(false)
        .contains("Fresh at start: level 1, 0 fame"));
    c.pick("acc", 33, "Sophie", "Wizard");
    assert_eq!(c.fresh(), "");
}
