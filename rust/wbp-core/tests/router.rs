//! Which account a connection's packets go to, beyond the Java test: holding packets until a second game's account is
//! known, knowing an account again by its login, and falling back when the game never says whose account it is.

use wbp_core::router::{Routed, Router};
use wbp_proto::game::Hello;
use wbp_proto::packets::{
    CreateSuccess, Object, ObjectStatus, Packet, Pos, Stat, StatValue, Update,
};

fn me(id: i32) -> Packet {
    Packet::CreateSuccess(CreateSuccess {
        object_id: id,
        char_id: 1,
        text: String::new(),
    })
}

fn self_(id: i32, stats: Vec<(u8, &str)>) -> Packet {
    Packet::Update(Update {
        pos: Pos::default(),
        level_type: 0,
        tiles: vec![],
        new_objects: vec![Object {
            kind: 0x0310,
            status: ObjectStatus {
                id,
                pos: Pos::default(),
                stats: stats
                    .into_iter()
                    .map(|(s, v)| Stat {
                        id: s,
                        value: StatValue::Text(v.into()),
                        extra: 0,
                    })
                    .collect(),
            },
        }],
        drops: vec![],
    })
}

fn hello(token: &str) -> Packet {
    Packet::Hello(Hello {
        access_token: token.into(),
        ..Default::default()
    })
}

fn delivered(out: &[Routed]) -> Vec<(usize, &'static str)> {
    out.iter()
        .filter_map(|e| match e {
            Routed::Packet {
                account, packet, ..
            } => Some((
                *account,
                match packet {
                    Packet::Hello(_) => "hello",
                    Packet::CreateSuccess(_) => "me",
                    Packet::Update(_) => "update",
                    _ => "other",
                },
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn a_second_game_waits_for_its_account() {
    let mut r = Router::new();
    // the first game takes the first account
    r.packet(1, "", me(10));
    r.packet(1, "", self_(10, vec![(38, "A"), (31, "Main")]));
    // a second game: every account is taken, so its packets wait
    assert!(delivered(&r.packet(2, "", hello("tok-B"))).is_empty());
    assert!(delivered(&r.packet(2, "", me(20))).is_empty());
    let out = r.packet(2, "", self_(20, vec![(38, "B"), (31, "Alt,123")]));
    assert!(out.contains(&Routed::NewAccount(1)));
    assert!(out.contains(&Routed::Playing(1)));
    assert_eq!(
        delivered(&out),
        [(1, "hello"), (1, "me"), (1, "update")],
        "held, then replayed in order"
    );
    assert_eq!(r.accounts[1].key.as_deref(), Some("B"));
    assert_eq!(r.accounts[1].label.as_deref(), Some("Alt"));
}

#[test]
fn a_known_login_finds_its_account_at_once() {
    let mut r = Router::new();
    r.packet(1, "", hello("tok-A"));
    r.packet(1, "", me(10));
    r.packet(1, "", self_(10, vec![(38, "A")]));
    r.closed(1);
    // another account's game, then back to the first: its login says which account it is straight away
    r.packet(2, "", me(20));
    r.packet(2, "", self_(20, vec![(38, "B")]));
    r.closed(2);
    let out = r.packet(3, "", hello("tok-A"));
    assert!(out.contains(&Routed::Playing(0)));
    assert_eq!(delivered(&out), [(0, "hello")]);
}

#[test]
fn no_account_id_uses_the_known_account() {
    let mut r = Router::new();
    r.known_keys = ["SAVED".to_string()].into();
    r.packet(1, "", me(10));
    let mut logs = Vec::new();
    for _ in 0..3 {
        for e in r.packet(1, "", self_(10, vec![(31, "Sophie")])) {
            if let Routed::Log(l) = e {
                logs.push(l);
            }
        }
    }
    assert_eq!(
        r.accounts[0].key.as_deref(),
        Some("SAVED"),
        "after three tries"
    );
    assert_eq!(logs.len(), 1);
    assert!(logs[0].contains("for Sophie") && logs[0].contains("using the account I already know"));
}
