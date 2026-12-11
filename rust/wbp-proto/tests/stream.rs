//! A server stream made the way the game makes it (packets, RC4 over every payload byte, sent in bursts cut into
//! 1460-byte TCP payloads), read from the start, joined part way through, and with a payload lost.

use wbp_proto::rc4::{Rc4, INCOMING_KEY};
use wbp_proto::stream::{Event, Frame, Stream, NEWTICK};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Plain packets: a tick every few packets (tick numbers counting up from `first_tick`), others in between.
fn plain(r: &mut Rng, count: usize, first_tick: i32) -> Vec<Frame> {
    let mut tick = first_tick;
    (0..count)
        .map(|n| {
            if n % 4 == 0 {
                let mut p = tick.to_be_bytes().to_vec();
                tick += 1;
                p.extend((0..r.below(300)).map(|_| r.next() as u8));
                Frame {
                    kind: NEWTICK,
                    payload: p,
                }
            } else {
                let len = [3, 40, 900, 3000, 9000][r.below(5) as usize];
                Frame {
                    kind: 42,
                    payload: (0..len).map(|_| r.next() as u8).collect(),
                }
            }
        })
        .collect()
}

/// The TCP payloads that carry them: bursts of a few packets, each burst cut into 1460-byte pieces.
fn wire(r: &mut Rng, frames: &[Frame]) -> (Vec<Vec<u8>>, Vec<usize>) {
    let mut rc4 = Rc4::from_hex(INCOMING_KEY);
    let mut segments = Vec::new();
    let mut first_frame = Vec::new(); // for each segment, the first frame starting in it (if a burst starts there)
    let mut k = 0;
    while k < frames.len() {
        let n = 1 + r.below(3) as usize;
        let mut burst = Vec::new();
        let start = k;
        for f in &frames[k..(k + n).min(frames.len())] {
            let mut payload = f.payload.clone();
            rc4.apply(&mut payload);
            burst.extend_from_slice(&((payload.len() + 5) as i32).to_be_bytes());
            burst.push(f.kind);
            burst.extend_from_slice(&payload);
            k += 1;
        }
        for (c, chunk) in burst.chunks(1460).enumerate() {
            segments.push(chunk.to_vec());
            first_frame.push(if c == 0 { start } else { usize::MAX });
        }
    }
    (segments, first_frame)
}

fn read(stream: &mut Stream, segments: &[Vec<u8>]) -> Vec<Frame> {
    let mut out = Vec::new();
    for s in segments {
        stream.feed(s, |f| out.push(f));
    }
    out
}

#[test]
fn from_the_start() {
    let mut r = Rng(11);
    let frames = plain(&mut r, 400, 1000);
    let (segments, _) = wire(&mut r, &frames);
    let mut s = Stream::new(INCOMING_KEY);
    s.start_fresh();
    let got = read(&mut s, &segments);
    assert_eq!(got, frames);
    assert!(s.take_events().is_empty());
}

#[test]
fn joined_part_way_through() {
    let mut r = Rng(22);
    let frames = plain(&mut r, 600, 52_000);
    let (segments, first) = wire(&mut r, &frames);
    let join = segments.len() / 2;
    let mut s = Stream::new(INCOMING_KEY);
    s.start_mid_connection();
    let got = read(&mut s, &segments[join..]);
    let events = s.take_events();
    assert!(
        matches!(events.as_slice(), [Event::Synced { .. }]),
        "{events:?}"
    );
    // everything after the sync is exactly what was sent
    let last = got.len();
    assert!(last > 100, "only {last} packets after the sync");
    assert_eq!(got[..], frames[frames.len() - last..]);
    // and the sync happened within a few packets of the first whole burst after joining
    let first_burst = first[join..]
        .iter()
        .find(|&&f| f != usize::MAX)
        .copied()
        .unwrap();
    assert!(frames.len() - last - first_burst < 16);
}

#[test]
fn a_lost_payload_is_noticed_and_recovered() {
    let mut r = Rng(33);
    let frames = plain(&mut r, 800, 7);
    let (mut segments, _) = wire(&mut r, &frames);
    let lost = segments.len() / 3;
    segments.remove(lost);
    let mut s = Stream::new(INCOMING_KEY);
    s.start_fresh();
    let got = read(&mut s, &segments);
    let events = s.take_events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::LostSync { .. } | Event::BadSize(_))),
        "{events:?}"
    );
    assert!(
        events.iter().any(|e| matches!(e, Event::Synced { .. })),
        "{events:?}"
    );
    // the end of the stream is read correctly again
    assert_eq!(got.last(), frames.last());
}
