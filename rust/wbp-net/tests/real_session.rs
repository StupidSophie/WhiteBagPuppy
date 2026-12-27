//! A real play session recorded with `wbp-sniff --record` on Windows (Npcap, December 2026): the vault, the nexus,
//! the realm and a Pirate Cave, across 8 game connections. Two connections were already open when the recording
//! started, so the cipher has to be found from their ticks.
//!
//! The login fields of each HELLO (token, hash, keys) are blanked to `x` with the same lengths, and the PC's
//! addresses replaced, so the TCP stream and the cipher are unchanged and every HELLO still reads.

use std::collections::BTreeMap;

use wbp_net::pcapfile;
use wbp_net::wire;
use wbp_net::{NetEvent, Tracker};
use wbp_proto::packets::{kind, Packet};
use wbp_proto::stream::Event;

const RECORDING: &[u8] = include_bytes!("data/play.pcap");

#[derive(Default, Debug)]
struct Conn {
    fresh: bool,
    synced_in: Option<i32>,
    synced_out: Option<i32>,
    areas: Vec<String>,
    chars: Vec<(i32, i32)>,
    incoming: usize,
    outgoing: usize,
    broken: usize,
    closed: bool,
}

fn replay() -> BTreeMap<u32, Conn> {
    let mut rec = pcapfile::Reader::new(RECORDING).unwrap();
    let mut t = Tracker::new();
    let mut conns: BTreeMap<u32, Conn> = BTreeMap::new();
    while let Some(r) = rec.next_record().unwrap() {
        let Ok(seg) = wire::segment(rec.link_type, &r.data) else {
            continue; // not TCP
        };
        t.segment(&seg, |e| match e {
            NetEvent::Opened { conn, fresh, .. } => {
                conns.entry(conn).or_default().fresh = fresh;
            }
            NetEvent::Stream {
                conn,
                incoming,
                event: Event::Synced { tick, .. },
            } => {
                let c = conns.get_mut(&conn).unwrap();
                if incoming {
                    c.synced_in = Some(tick);
                } else {
                    c.synced_out = Some(tick);
                }
            }
            NetEvent::Packet {
                conn,
                incoming,
                frame,
            } => {
                let c = conns.get_mut(&conn).unwrap();
                if !incoming {
                    c.outgoing += 1;
                    return;
                }
                c.incoming += 1;
                match Packet::decode(frame.kind, &frame.payload) {
                    Ok(Packet::MapInfo(m)) => c.areas.push(m.name),
                    Ok(Packet::CreateSuccess(s)) => c.chars.push((s.char_id, s.object_id)),
                    Ok(_) => {}
                    Err(_) => c.broken += 1,
                }
            }
            NetEvent::Closed { conn } => conns.get_mut(&conn).unwrap().closed = true,
            _ => {}
        });
    }
    conns
}

#[test]
fn every_connection_and_area() {
    let conns = replay();
    assert_eq!(conns.len(), 8);
    let fresh: Vec<bool> = conns.values().map(|c| c.fresh).collect();
    assert_eq!(fresh, [false, true, true, false, true, true, true, true]);

    let areas: Vec<&str> = conns
        .values()
        .flat_map(|c| c.areas.iter().map(String::as_str))
        .collect();
    assert_eq!(
        areas,
        [
            "Vault",
            "Nexus",
            "Nexus",
            "Realm of the Mad God",
            "Pirate Cave",
            "Realm of the Mad God"
        ]
    );
    let chars: Vec<(i32, i32)> = conns
        .values()
        .flat_map(|c| c.chars.iter().copied())
        .collect();
    assert_eq!(
        chars,
        [
            (23, 585),
            (23, 17782),
            (19, 17830),
            (19, 213213),
            (19, 1498),
            (19, 215319)
        ]
    );
    for (n, c) in &conns {
        assert_eq!(c.broken, 0, "connection {n}: packets that didn't decode");
    }
    // all but the last were closed before the recording stopped
    assert!(conns.values().take(7).all(|c| c.closed));
    assert!(!conns[&8].closed);
}

#[test]
fn cipher_found_when_joined_part_way() {
    let conns = replay();
    // the first connection was mid-session: both sides find their place from the same tick
    let first = &conns[&1];
    assert!(!first.fresh);
    assert_eq!(first.synced_in, Some(238));
    assert_eq!(first.synced_out, Some(238));
    assert!(first.incoming > 0 && first.outgoing > 0);
}

/// Every decrypted packet in the recording, both directions: (incoming, type, payload).
fn all_packets() -> Vec<(bool, u8, Vec<u8>)> {
    let mut rec = pcapfile::Reader::new(RECORDING).unwrap();
    let mut t = Tracker::new();
    let mut out = Vec::new();
    while let Some(r) = rec.next_record().unwrap() {
        let Ok(seg) = wire::segment(rec.link_type, &r.data) else {
            continue;
        };
        t.segment(&seg, |e| {
            if let NetEvent::Packet {
                incoming, frame, ..
            } = e
            {
                out.push((incoming, frame.kind, frame.payload));
            }
        });
    }
    out
}

#[test]
fn the_login_is_scrubbed() {
    // every HELLO still reads, with its token, hash and key all `x`
    let mut hellos = 0;
    for (_, k, payload) in all_packets() {
        if k != kind::HELLO {
            continue;
        }
        hellos += 1;
        let Ok(Packet::Hello(h)) = Packet::decode(k, &payload) else {
            panic!("a HELLO doesn't read after scrubbing");
        };
        assert_eq!(h.build_version, "7.3.0.2.0");
        assert_eq!(h.user_platform, "rotmg");
        for field in [&h.access_token, &h.client_token, &h.user_token] {
            assert!(
                field.len() >= 32 && field.bytes().all(|b| b == b'x'),
                "a login field wasn't blanked"
            );
        }
    }
    assert_eq!(hellos, 6);
}

#[test]
fn every_packet_reads_whole() {
    // each packet the pup reads, in both directions, decodes and uses all its bytes
    let mut read: BTreeMap<u8, usize> = BTreeMap::new();
    for (incoming, k, payload) in all_packets() {
        match Packet::decode_counted(k, &payload) {
            Ok((Packet::Other(_), _)) => {}
            Ok((_, used)) => {
                assert_eq!(
                    used,
                    payload.len(),
                    "type {k} (incoming {incoming}) left bytes unread"
                );
                *read.entry(k).or_default() += 1;
            }
            Err(e) => panic!("type {k} (incoming {incoming}) didn't read: {e}"),
        }
    }
    let kinds: Vec<u8> = read.keys().copied().collect();
    assert_eq!(
        kinds,
        [10, 12, 13, 25, 30, 42, 44, 62, 67, 74, 75, 82, 90, 92, 101, 114, 117, 170],
        "the types this session has"
    );
}

#[test]
fn reward_chest_prompts() {
    let prompts: Vec<(i32, u8, usize)> = all_packets()
        .into_iter()
        .filter(|(_, k, _)| *k == kind::CLAIM_REWARDS_INFO_PROMPT)
        .map(|(_, k, p)| match Packet::decode(k, &p).unwrap() {
            Packet::ClaimRewardsInfoPrompt(c) => (c.chest, c.unknown, c.contents.len()),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(
        prompts,
        [
            (41283, 2, 8),
            (41282, 3, 54),
            (8971, 3, 20),
            (65491, 2, 3),
            (8866, 3, 144),
            (26551, 2, 19),
            (26235, 2, 12),
            (41234, 2, 8)
        ]
    );
}

#[test]
fn whole_recording_decodes() {
    let conns = replay();
    let total: usize = conns.values().map(|c| c.incoming + c.outgoing).sum();
    assert_eq!(total, 4371);
}
