//! The DPS tracker's rules as scenarios: a boss fought by you and another player, your shots worked out from the
//! weapon's range and the boss's defence, the kill, the whole run, and what's saved when the run ends (or straight
//! away for a realm boss).

use wbp_core::dps::{damage_with_defense, DpsTracker, GameInfo, Kind, Rng, YOU};
use wbp_proto::game::{Damage, EnemyHit, PlayerShoot};
use wbp_proto::packets::{
    CreateSuccess, MapInfo, NewTick, Object, ObjectStatus, Pos, Stat, StatValue, Update,
};

const ME: i32 = 1;
const BOB: i32 = 2;
const BOSS: i32 = 100;
const BOSS_TYPE: i32 = 0x0e00;
const WIZARD: i32 = 0x030e;
const STAFF: i32 = 0x0a00;

struct Info;

impl GameInfo for Info {
    fn name(&self, t: i32) -> Option<String> {
        match t {
            BOSS_TYPE => Some("Marble Colossus".into()),
            WIZARD => Some("Wizard".into()),
            _ => None,
        }
    }
    fn labels(&self, t: i32) -> String {
        if t == BOSS_TYPE {
            "BOSS,LH".into()
        } else {
            String::new()
        }
    }
    fn class(&self, t: i32) -> String {
        if t == WIZARD {
            "Player".into()
        } else {
            "Character".into()
        }
    }
    fn projectile(&self, w: i32, id: i32) -> Option<(i32, i32, bool)> {
        (w == STAFF && id == 0).then_some((100, 200, false))
    }
    fn slot_type(&self, t: i32) -> i32 {
        if t == STAFF {
            17
        } else {
            -1
        }
    }
}

fn int(id: u8, v: i32) -> Stat {
    Stat {
        id,
        value: StatValue::Int(v),
        extra: 0,
    }
}

fn name(n: &str) -> Stat {
    Stat {
        id: 31,
        value: StatValue::Text(n.into()),
        extra: 0,
    }
}

fn map(name: &str, seed: i32) -> MapInfo {
    MapInfo {
        width: 0,
        height: 0,
        name: name.into(),
        display_name: String::new(),
        realm_name: String::new(),
        seed,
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

fn appear(objs: Vec<(i32, i32, Vec<Stat>)>) -> Update {
    Update {
        pos: Pos::default(),
        level_type: 0,
        tiles: vec![],
        new_objects: objs
            .into_iter()
            .map(|(id, kind, stats)| Object {
                kind: kind as u16,
                status: ObjectStatus {
                    id,
                    pos: Pos { x: 5.0, y: 5.0 },
                    stats,
                },
            })
            .collect(),
        drops: vec![],
    }
}

fn hp(id: i32, v: i32) -> NewTick {
    NewTick {
        tick_id: 0,
        tick_time: 0,
        server_real_time_ms: 0,
        server_last_rtt_ms: 0,
        statuses: vec![ObjectStatus {
            id,
            pos: Pos { x: 5.0, y: 5.0 },
            stats: vec![int(1, v)],
        }],
    }
}

fn bob_hits(dmg: u16) -> Damage {
    Damage {
        target_id: BOSS,
        effects: vec![],
        damage_amount: dmg,
        damage_properties: false,
        bullet_id: 0,
        object_id: BOB,
    }
}

fn shoot(bullet: i16) -> PlayerShoot {
    PlayerShoot {
        time: 0,
        bullet_id: bullet,
        weapon_id: STAFF as u16,
        projectile_id: 0,
        starting_pos: Pos::default(),
        angle: 0.0,
        is_burst: false,
        pattern_idx: 0,
        attack_type: 0,
        player_position: Pos::default(),
    }
}

fn hit(bullet: i16, kill: bool) -> EnemyHit {
    EnemyHit {
        time: 0,
        bullet_id: bullet,
        shooter_id: ME,
        target_id: BOSS,
        kill,
        main_id: 0,
    }
}

/// A fight in a dungeon: Bob hits for 3,000, you land three shots, the boss dies; leaving saves the run.
fn fight(map_name: &str) -> DpsTracker {
    let i = &Info;
    let mut t = DpsTracker::new();
    t.map_info(&map(map_name, 12345), 0, i);
    t.create_success(&CreateSuccess {
        object_id: ME,
        char_id: 7,
        text: String::new(),
    });
    t.update(
        &appear(vec![
            (
                ME,
                WIZARD,
                vec![name("Sophie,9a"), int(1, 600), int(20, 75), int(8, STAFF)],
            ),
            (BOB, WIZARD, vec![name("Bob"), int(8, STAFF)]),
            (
                BOSS,
                BOSS_TYPE,
                vec![int(0, 50_000), int(1, 50_000), int(21, 30)],
            ),
        ]),
        0,
        i,
    );
    t.damage(&bob_hits(1000), 1000, i);
    t.damage(&bob_hits(2000), 2000, i);
    for b in 0..3 {
        t.player_shoot(&shoot(b), i);
        t.enemy_hit(&hit(b, b == 2), 3000 + b as i64 * 500, i);
    }
    t
}

/// Your three shots, rolled as the game does: 100-200 from the map's dice, times (75 + 25) x 0.02, less 30 defence.
fn my_damage() -> i64 {
    let mut rng = Rng::new(12345);
    (0..3)
        .map(|_| {
            let roll = (100 + rng.roll() % 100) as i32;
            let dmg = (roll as f32 * 2.0) as i32;
            damage_with_defense(dmg, false, 30, 0, 0) as i64
        })
        .sum()
}

#[test]
fn a_boss_board_with_your_worked_out_damage() {
    let i = &Info;
    let t = fight("Lost Halls");
    let runs = t.runs();
    assert_eq!(runs.len(), 1);
    let boards = runs[0].boards(i);
    assert_eq!(boards.len(), 2, "the boss, then the whole run");
    let b = &boards[0];
    assert_eq!(
        (b.kind, b.title.as_str(), b.killed),
        (Kind::Boss, "Marble Colossus", true)
    );
    let mine = my_damage();
    assert_eq!(b.total, 3000 + mine);
    assert_eq!(b.rows[0].name, "Bob");
    assert_eq!(b.rows[0].damage, 3000);
    let you = b.rows.iter().find(|r| r.you).unwrap();
    assert_eq!(you.name, "Sophie (you)");
    assert_eq!(you.damage, mine);
    assert!((b.rows[0].percent + you.percent - 100.0).abs() < 1e-9);
    assert_eq!(b.rows[0].class_type, WIZARD);
    assert_eq!(b.rows[0].gear.as_deref(), Some(&[STAFF, -1, -1, -1][..]));
    assert_eq!(boards[1].kind, Kind::WholeRun);
    // not saved until the run ends (a dungeon)
    assert!(t.saved.is_empty());
}

#[test]
fn leaving_saves_the_run_and_a_realm_boss_is_saved_at_once() {
    let i = &Info;
    let mut t = fight("Lost Halls");
    t.map_info(&map("Nexus", 1), 10_000, i);
    assert_eq!(t.saved.len(), 1);
    assert_eq!(t.saved[0].map, "Lost Halls");
    assert_eq!(t.saved[0].boards.len(), 2);

    // in the realm: the boss is saved the moment it goes
    let mut r = fight("Realm of the Mad God");
    r.update(
        &Update {
            pos: Pos::default(),
            level_type: 0,
            tiles: vec![],
            new_objects: vec![],
            drops: vec![BOSS],
        },
        6000,
        i,
    );
    assert_eq!(r.saved.len(), 1);
    assert_eq!(r.saved[0].boards.len(), 1);
    assert!(r.saved[0].boards[0].end_ms > 0);
    // and not again when the run ends
    r.map_info(&map("Nexus", 1), 10_000, i);
    let again = &r.saved[1].boards;
    assert!(again.iter().any(|b| b.saved_early));
}

#[test]
fn without_game_files_your_damage_is_the_health_nobody_else_explains() {
    let none = &wbp_core::dps::NoInfo;
    let mut t = DpsTracker::new();
    t.map_info(&map("Lost Halls", 1), 0, none);
    t.create_success(&CreateSuccess {
        object_id: ME,
        char_id: 7,
        text: String::new(),
    });
    // with no game files, players are known by their account id
    t.update(
        &appear(vec![
            (
                ME,
                WIZARD,
                vec![
                    name("Sophie"),
                    Stat {
                        id: 38,
                        value: StatValue::Text("a".into()),
                        extra: 0,
                    },
                ],
            ),
            (
                BOB,
                WIZARD,
                vec![
                    name("Bob"),
                    Stat {
                        id: 38,
                        value: StatValue::Text("b".into()),
                        extra: 0,
                    },
                ],
            ),
            (BOSS, BOSS_TYPE, vec![int(0, 50_000), int(1, 50_000)]),
        ]),
        0,
        none,
    );
    t.damage(&bob_hits(1000), 1000, none);
    t.enemy_hit(&hit(0, false), 1500, none);
    t.new_tick(&hp(BOSS, 47_000), 2000);
    let b = &t.runs()[0].boards(none)[0];
    // a 50,000 HP enemy gets a board even without its labels
    assert_eq!(b.kind, Kind::Other);
    assert_eq!(b.title, "Enemy #3584");
    let you = b.rows.iter().find(|r| r.you).unwrap();
    assert_eq!(you.damage, 2000);
    assert_eq!(YOU, "\u{0}you");
}

/// Run with --ignored --nocapture: how long a long realm visit's boards take to work out (the engine does it twice a
/// second while there's damage).
#[test]
#[ignore]
fn realm_boards_time() {
    let i = &Info;
    let mut t = DpsTracker::new();
    t.map_info(&map("Realm of the Mad God", 1), 0, i);
    t.create_success(&CreateSuccess {
        object_id: ME,
        char_id: 7,
        text: String::new(),
    });
    let mut objs: Vec<(i32, i32, Vec<Stat>)> = vec![(ME, WIZARD, vec![name("Sophie")])];
    for p in 0..30 {
        objs.push((
            1000 + p,
            WIZARD,
            vec![name(&format!("Player{p}")), int(8, STAFF)],
        ));
    }
    // 1,500 enemies, 40 of them big
    for e in 0..1500 {
        let hp = if e % 37 == 0 { 50_000 } else { 2_000 };
        objs.push((
            10_000 + e,
            if e % 37 == 0 { BOSS_TYPE } else { 0x0100 },
            vec![int(0, hp), int(1, hp)],
        ));
    }
    t.update(&appear(objs), 0, i);
    let mut now = 0;
    for e in 0..1500 {
        for p in 0..30 {
            now += 3;
            t.damage(
                &Damage {
                    target_id: 10_000 + e,
                    effects: vec![],
                    damage_amount: 100,
                    damage_properties: false,
                    bullet_id: 0,
                    object_id: 1000 + p,
                },
                now,
                i,
            );
        }
        t.got_hit(now);
    }
    let start = std::time::Instant::now();
    let n = 20;
    let mut boards = 0;
    for _ in 0..n {
        boards = t.current().unwrap().boards(i).len();
    }
    eprintln!("{boards} boards: {:?} each time", start.elapsed() / n);
}

fn gear_tick(id: i32, weapon: i32) -> NewTick {
    NewTick {
        tick_id: 0,
        tick_time: 0,
        server_real_time_ms: 0,
        server_last_rtt_ms: 0,
        statuses: vec![ObjectStatus {
            id,
            pos: Pos { x: 5.0, y: 5.0 },
            stats: vec![int(8, weapon)],
        }],
    }
}

/// Java V1: a board shows the gear each player did the most damage in, not what they had on at the end; and how
/// many hits they landed (2.34.74).
#[test]
fn boards_show_the_gear_that_did_the_damage() {
    let i = &Info;
    let mut t = fight("Lost Halls");
    // a fresh fight on a second boss: Bob hits a little with his staff, a lot with another, then swaps at the end
    t.update(
        &appear(vec![(
            BOSS + 1,
            BOSS_TYPE,
            vec![int(0, 50_000), int(1, 50_000), int(21, 30)],
        )]),
        5000,
        i,
    );
    let hit_2 = |dmg: u16| Damage {
        target_id: BOSS + 1,
        ..bob_hits(dmg)
    };
    t.damage(&hit_2(500), 6000, i);
    t.new_tick(&gear_tick(BOB, STAFF + 1), 6100);
    t.damage(&hit_2(4000), 6200, i);
    t.damage(&hit_2(4000), 6300, i);
    t.new_tick(&gear_tick(BOB, STAFF + 2), 6400);
    let runs = t.runs();
    let boards = runs[0].boards(i);
    let bob = |b: usize| {
        boards[b]
            .rows
            .iter()
            .find(|r| r.name == "Bob")
            .unwrap()
            .clone()
    };
    // the first boss: all with the staff
    assert_eq!(bob(0).gear.as_deref(), Some(&[STAFF, -1, -1, -1][..]));
    assert_eq!(bob(0).hits, 2);
    // the second: most of it with the other weapon, though he ended on a third
    assert_eq!(bob(1).gear.as_deref(), Some(&[STAFF + 1, -1, -1, -1][..]));
    assert_eq!(bob(1).hits, 3);
    // the whole run: 3,500 with the staff, 8,000 with the other
    let whole = boards.iter().find(|b| b.kind == Kind::WholeRun).unwrap();
    let w = whole.rows.iter().find(|r| r.name == "Bob").unwrap();
    assert_eq!(w.gear.as_deref(), Some(&[STAFF + 1, -1, -1, -1][..]));
    assert_eq!(w.hits, -1, "only fight boards count hits");
    // your hits: your three shots
    assert_eq!(boards[0].rows.iter().find(|r| r.you).unwrap().hits, 3);
}

/// Java 2.34.76: damage enchants and Exaltation Mastery scale your shots like the game, truncated (not rounded).
#[test]
fn shot_scaling_like_the_game() {
    use wbp_core::dps::{mastery_multiplier, scale_damage, scale_shot_damage};
    assert_eq!(
        scale_shot_damage(100, 1.05, 1.0),
        104,
        "100 x 1.05f is 104.99..."
    );
    assert_eq!(scale_damage(100, 1.05, 1.0), 105, "the tooltip rounds");
    assert_eq!(mastery_multiplier(None), 1.0);
    assert_eq!(
        mastery_multiplier(Some(&[75; 8])),
        1.1,
        "capped at 4 levels"
    );
    assert_eq!(
        mastery_multiplier(Some(&[75, 75, 75, 75, 75, 75, 75, 14])),
        1.025
    );
    assert_eq!(mastery_multiplier(Some(&[30; 8])), 1.075);
    assert_eq!(mastery_multiplier(Some(&[4; 8])), 1.0);
    assert_eq!(
        mastery_multiplier(Some(&[100; 7])),
        1.0,
        "incomplete: neutral"
    );
    // a fight with both: the roll on the scaled range, the dice kept in step
    let i = &Info;
    let mut t = DpsTracker::new();
    t.map_info(&map("Lost Halls", 12345), 0, i);
    t.create_success(&CreateSuccess {
        object_id: ME,
        char_id: 7,
        text: String::new(),
    });
    t.set_mastery(1.025);
    let mut b = wbp_core::dps::ShotBonus::default();
    b.min.insert(-1, 1.05);
    b.max.insert(-1, 1.05);
    t.set_weapon_bonus(b);
    t.update(
        &appear(vec![
            (
                ME,
                WIZARD,
                vec![name("Sophie"), int(1, 600), int(20, 75), int(8, STAFF)],
            ),
            (
                BOSS,
                BOSS_TYPE,
                vec![int(0, 50_000), int(1, 50_000), int(21, 30)],
            ),
        ]),
        0,
        i,
    );
    t.player_shoot(&shoot(0), i);
    t.enemy_hit(&hit(0, false), 1000, i);
    let mut rng = Rng::new(12345);
    let (lo, hi) = (
        scale_shot_damage(100, 1.05, 1.025),
        scale_shot_damage(200, 1.05, 1.025),
    );
    assert_eq!((lo, hi), (107, 215));
    let dmg = ((lo as i64 + rng.roll() % (hi - lo) as i64) as f32 * 2.0) as i32;
    let want = damage_with_defense(dmg, false, 30, 0, 0) as i64;
    let boards = t.current().unwrap().boards(i);
    assert_eq!(boards[0].rows.iter().find(|r| r.you).unwrap().damage, want);
}
