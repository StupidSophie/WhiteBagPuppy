//! A whole play session as a pcap recording, the way the game sends it, replayed through capture, TCP, cipher and
//! packet decoding: from the connection's start, joined part way through, and with segments out of order and resent.

use wbp_net::pcapfile;
use wbp_net::wire::{self, build_frame, link};
use wbp_net::{NetEvent, Tracker};
use wbp_proto::packets::{kind, Packet, StatValue};
use wbp_proto::rc4::{Rc4, INCOMING_KEY, OUTGOING_KEY};
use wbp_proto::stream::{Event, MOVE};

const CLIENT: [u8; 4] = [192, 168, 1, 20];
const SERVER: [u8; 4] = [54, 1, 2, 3];
const CPORT: u16 = 51234;

#[derive(Default)]
struct W(Vec<u8>);

impl W {
    fn i16(&mut self, v: i16) -> &mut Self {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }
    fn i32(&mut self, v: i32) -> &mut Self {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }
    fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    fn s(&mut self, v: &str) -> &mut Self {
        self.i16(v.len() as i16);
        self.0.extend_from_slice(v.as_bytes());
        self
    }
    fn c(&mut self, v: i32) -> &mut Self {
        let neg = v < 0;
        let mut u = v.unsigned_abs();
        let mut b = (u & 0x3f) as u8 | if neg { 0x40 } else { 0 };
        u >>= 6;
        loop {
            if u != 0 {
                b |= 0x80;
            }
            self.0.push(b);
            if u == 0 {
                break;
            }
            b = (u & 0x7f) as u8;
            u >>= 7;
        }
        self
    }
    fn status(&mut self, id: i32, x: f32, y: f32, stats: &[(u8, i32)]) -> &mut Self {
        self.c(id)
            .i32(x.to_bits() as i32)
            .i32(y.to_bits() as i32)
            .c(stats.len() as i32);
        for (s, v) in stats {
            self.u8(*s).c(*v).c(0);
        }
        self
    }
}

fn mapinfo(name: &str) -> Vec<u8> {
    let mut w = W::default();
    w.i32(256)
        .i32(256)
        .s(name)
        .s(name)
        .s("")
        .i32(7)
        .i32(0)
        .i32(1f32.to_bits() as i32);
    w.u8(1)
        .u8(0)
        .u8(0)
        .i16(85)
        .i32(0)
        .s("6.10.0")
        .i16(0)
        .i16(15)
        .u8(0)
        .i32(0)
        .s("Hard;;;|S")
        .i16(0);
    w.0
}

/// Game packets in order: (type, plain payload).
type Packets = Vec<(u8, Vec<u8>)>;

/// The server's packets for a short session, and the client's MOVEs.
fn session() -> (Packets, Packets) {
    let mut server = vec![(kind::MAPINFO, mapinfo("Oryx's Sanctuary"))];
    server.push((
        kind::CREATE_SUCCESS,
        W::default().i32(77).i32(274).s("").0.clone(),
    ));
    let mut client = Vec::new();
    for t in 0..200 {
        // filler the pup doesn't read, of many sizes, so TCP segments break inside packets
        server.push((kind::UPDATE, {
            let mut w = W::default();
            w.i32(0).i32(0).u8(0).c(0);
            if t == 120 {
                // a white bag with two items appears
                w.c(1)
                    .i16(1292)
                    .status(9001, 12.5, 30.25, &[(8, 0x2a15), (9, 0x7d6), (10, -1)]);
            } else {
                w.c(0);
            }
            w.c(0);
            w.0
        }));
        server.push((99, vec![t as u8; 37 + (t as usize * 131) % 2900]));
        let mut tick = W::default();
        tick.i32(5000 + t).i32(200).i32(0).i16(0);
        if t == 150 {
            tick.i16(1).status(9001, 12.5, 30.25, &[(10, 0x9ab)]); // a third item lands in the bag
        } else {
            tick.i16(0);
        }
        server.push((kind::NEWTICK, tick.0));
        client.push((MOVE, W::default().i32(5000 + t).i32(0).0.clone()));
    }
    (server, client)
}

/// TCP segments (sequence number, payload) for one direction's packets: bursts, cut at 1460 bytes.
fn segments(packets: &[(u8, Vec<u8>)], key: &str, isn: u32) -> Vec<(u32, Vec<u8>)> {
    let mut rc4 = Rc4::from_hex(key);
    let mut seq = isn.wrapping_add(1);
    let mut out = Vec::new();
    for burst in packets.chunks(3) {
        let mut bytes = Vec::new();
        for (k, p) in burst {
            let mut p = p.clone();
            rc4.apply(&mut p);
            bytes.extend_from_slice(&((p.len() + 5) as i32).to_be_bytes());
            bytes.push(*k);
            bytes.extend_from_slice(&p);
        }
        for chunk in bytes.chunks(1460) {
            out.push((seq, chunk.to_vec()));
            seq = seq.wrapping_add(chunk.len() as u32);
        }
    }
    out
}

/// The recording: SYNs, then both directions interleaved.
fn recording(with_syn: bool, skip_first: usize, shuffle: bool) -> Vec<u8> {
    let (server, client) = session();
    let s_isn = 0xffff_f000; // wraps past 2^32 during the session
    let c_isn = 1_000;
    let mut s = segments(&server, INCOMING_KEY, s_isn);
    let c = segments(&client, OUTGOING_KEY, c_isn);
    if shuffle {
        // swap neighbours now and then, and resend some
        for k in (1..s.len()).step_by(7) {
            s.swap(k - 1, k);
        }
        for k in (5..s.len()).step_by(11) {
            let again = s[k - 3].clone();
            s.insert(k, again);
        }
    }
    let mut w = pcapfile::Writer::new(Vec::new(), link::ETHERNET).unwrap();
    let mut ts = 1_700_000_000_000_000u64;
    if with_syn {
        w.write(
            ts,
            &build_frame(CLIENT, SERVER, CPORT, 2050, c_isn, 0x02, &[]),
        )
        .unwrap();
        w.write(
            ts,
            &build_frame(SERVER, CLIENT, 2050, CPORT, s_isn, 0x12, &[]),
        )
        .unwrap();
    }
    let mut ci = c.iter();
    for (n, (seq, p)) in s.iter().enumerate() {
        ts += 1000;
        if n >= skip_first {
            w.write(ts, &build_frame(SERVER, CLIENT, 2050, CPORT, *seq, 0x18, p))
                .unwrap();
            if let Some((cs, cp)) = ci.next() {
                w.write(ts, &build_frame(CLIENT, SERVER, CPORT, 2050, *cs, 0x18, cp))
                    .unwrap();
            }
        } else {
            ci.next();
        }
    }
    w.write(ts, &build_frame(SERVER, CLIENT, 2050, CPORT, 0, 0x04, &[]))
        .unwrap();
    w.into_inner()
}

#[derive(Default, Debug)]
struct Seen {
    areas: Vec<String>,
    chars: Vec<i32>,
    bags: Vec<(u16, Vec<i32>)>,
    bag_changes: Vec<Vec<i32>>,
    synced: usize,
    closed: usize,
    fresh: Option<bool>,
}

fn replay(pcap: &[u8]) -> Seen {
    let mut rec = pcapfile::Reader::new(pcap).unwrap();
    let mut t = Tracker::new();
    let mut seen = Seen::default();
    while let Some(r) = rec.next_record().unwrap() {
        let seg = wire::segment(rec.link_type, &r.data).unwrap();
        t.segment(&seg, |e| match e {
            NetEvent::Opened { fresh, server, .. } => {
                assert_eq!(server, SERVER);
                seen.fresh = Some(fresh);
            }
            NetEvent::Stream {
                event: Event::Synced { .. },
                ..
            } => seen.synced += 1,
            NetEvent::Closed { .. } => seen.closed += 1,
            NetEvent::Packet {
                incoming: true,
                frame,
                ..
            } => match Packet::decode(frame.kind, &frame.payload).unwrap() {
                Packet::MapInfo(m) => seen.areas.push(m.name),
                Packet::CreateSuccess(c) => seen.chars.push(c.char_id),
                Packet::Update(u) => {
                    for o in u.new_objects {
                        let items = o.status.stats.iter().filter_map(|s| s.int()).collect();
                        seen.bags.push((o.kind, items));
                    }
                }
                Packet::NewTick(nt) => {
                    for s in nt.statuses {
                        seen.bag_changes.push(
                            s.stats
                                .iter()
                                .map(|x| {
                                    if let StatValue::Int(v) = x.value {
                                        v
                                    } else {
                                        0
                                    }
                                })
                                .collect(),
                        );
                    }
                }
                Packet::Other(_) => {}
            },
            _ => {}
        });
    }
    seen
}

#[test]
fn whole_session_from_the_start() {
    let pcap = recording(true, 0, false);
    std::fs::write(
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("session.pcap"),
        &pcap,
    )
    .unwrap();
    let seen = replay(&pcap);
    assert_eq!(seen.fresh, Some(true));
    assert_eq!(seen.areas, ["Oryx's Sanctuary"]);
    assert_eq!(seen.chars, [274]);
    assert_eq!(seen.bags, [(1292, vec![0x2a15, 0x7d6, -1])]);
    assert_eq!(seen.bag_changes, [vec![0x9ab]]);
    assert_eq!(seen.closed, 1);
}

#[test]
fn joined_part_way_through() {
    // the pup started after the area info and character were sent, but before the bag dropped
    let seen = replay(&recording(false, 60, false));
    assert_eq!(seen.fresh, Some(false));
    assert!(seen.areas.is_empty());
    assert_eq!(seen.synced, 2, "both directions should find the cipher");
    assert_eq!(seen.bags, [(1292, vec![0x2a15, 0x7d6, -1])]);
    assert_eq!(seen.bag_changes, [vec![0x9ab]]);
}

#[test]
fn out_of_order_and_resent() {
    let seen = replay(&recording(true, 0, true));
    assert_eq!(seen.areas, ["Oryx's Sanctuary"]);
    assert_eq!(seen.bags, [(1292, vec![0x2a15, 0x7d6, -1])]);
    assert_eq!(seen.bag_changes, [vec![0x9ab]]);
}
