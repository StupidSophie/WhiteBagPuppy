//! The players in view: who died (a gravestone where they stood), who left (vanished close by), and who only walked
//! out of view (far away); your party first.

use wbp_core::dps::GameInfo;
use wbp_core::roster::Roster;
use wbp_proto::game::{Move, MoveRecord, PartyMemberAdded};
use wbp_proto::packets::{
    CreateSuccess, NewTick, Object, ObjectStatus, Pos, Stat, StatValue, Update,
};

const WIZARD: i32 = 0x030e;
const GRAVE: i32 = 0x0720;

struct Info;
impl GameInfo for Info {
    fn name(&self, t: i32) -> Option<String> {
        (t == GRAVE).then(|| "Gravestone".into())
    }
    fn labels(&self, _: i32) -> String {
        String::new()
    }
    fn class(&self, t: i32) -> String {
        if t == WIZARD {
            "Player".into()
        } else {
            "GameObject".into()
        }
    }
    fn projectile(&self, _: i32, _: i32) -> Option<(i32, i32, bool)> {
        None
    }
    fn slot_type(&self, _: i32) -> i32 {
        -1
    }
}

fn player(id: i32, name: &str, x: f32) -> Object {
    Object {
        kind: WIZARD as u16,
        status: ObjectStatus {
            id,
            pos: Pos { x, y: 0.0 },
            stats: vec![Stat {
                id: 31,
                value: StatValue::Text(name.into()),
                extra: 0,
            }],
        },
    }
}

fn update(new: Vec<Object>, drops: Vec<i32>) -> Update {
    Update {
        pos: Pos::default(),
        level_type: 0,
        tiles: vec![],
        new_objects: new,
        drops,
    }
}

fn tick() -> NewTick {
    NewTick {
        tick_id: 0,
        tick_time: 0,
        server_real_time_ms: 0,
        server_last_rtt_ms: 0,
        statuses: vec![],
    }
}

#[test]
fn died_left_or_out_of_view() {
    let i = &Info;
    let mut r = Roster::new();
    r.create_success(&CreateSuccess {
        object_id: 1,
        char_id: 1,
        text: String::new(),
    });
    r.moved(
        &Move {
            tick_id: 0,
            time: 0,
            records: vec![MoveRecord {
                time: 0,
                pos: Pos { x: 0.0, y: 0.0 },
            }],
        },
        0,
    );
    r.party_member_added(&PartyMemberAdded {
        player_id: 0,
        name: "Cat".into(),
        class_id: 0,
        skin_id: 0,
    });
    r.update(
        &update(
            vec![
                player(2, "Ann", 3.0),
                player(3, "Bob", 8.0),
                player(4, "Cat", 50.0),
            ],
            vec![],
        ),
        0,
        i,
    );
    let names: Vec<String> = r.players().iter().map(|p| p.thing.name()).collect();
    assert_eq!(names, ["Cat", "Ann", "Bob"], "your party first");
    // Ann vanishes and a gravestone appears where she stood; Bob vanishes close by; Cat, far off, walks away
    r.update(&update(vec![], vec![2]), 1000, i);
    r.update(
        &update(
            vec![Object {
                kind: GRAVE as u16,
                status: ObjectStatus {
                    id: 9,
                    pos: Pos { x: 3.0, y: 0.0 },
                    stats: vec![],
                },
            }],
            vec![3],
        ),
        1200,
        i,
    );
    r.update(&update(vec![], vec![4]), 1300, i);
    r.new_tick(&tick(), 2000, i);
    assert!(r.gone().is_empty(), "decided after 2.5 s");
    r.new_tick(&tick(), 4000, i);
    let gone: Vec<(String, bool)> = r.gone().iter().map(|g| (g.name.clone(), g.died)).collect();
    assert_eq!(
        gone,
        [("Bob".to_string(), false), ("Ann".to_string(), true)]
    );
    assert_eq!(r.just_gone.len(), 2);
}

/// Java 2.34.55: one gravestone is one death: whoever vanished closest to it, not everyone standing beside it.
#[test]
fn one_gravestone_one_death() {
    let i = &Info;
    let mut r = Roster::new();
    r.create_success(&CreateSuccess {
        object_id: 1,
        char_id: 1,
        text: String::new(),
    });
    r.update(
        &update(
            vec![
                player(2, "Ann", 3.0),
                player(3, "Bob", 4.0),
                player(4, "Cat", 4.5),
            ],
            vec![],
        ),
        0,
        i,
    );
    // all three vanish together with one gravestone by Bob: he died, the others nexused with him
    r.update(
        &update(
            vec![Object {
                kind: GRAVE as u16,
                status: ObjectStatus {
                    id: 9,
                    pos: Pos { x: 4.1, y: 0.0 },
                    stats: vec![],
                },
            }],
            vec![2, 3, 4],
        ),
        1000,
        i,
    );
    r.new_tick(&tick(), 4000, i);
    let died: Vec<String> = r
        .gone()
        .iter()
        .filter(|g| g.died)
        .map(|g| g.name.clone())
        .collect();
    assert_eq!(died, ["Bob"]);
}
