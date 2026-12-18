//! Putting one direction of a TCP connection back in order.
//!
//! Like the Java `TcpStreamBuilder`: segments are held until the bytes before them have arrived, then passed on in
//! order. Differences, all for robustness: sequence numbers wrap at 2^32 (Java's stalled there), a retransmission
//! that overlaps bytes already passed on is trimmed instead of stalling the stream, and if a segment is truly lost
//! the stream skips the hole after a while and says so ([`Gap`]), so the caller can get the cipher back in step.

use std::collections::HashMap;

/// Held-back data past which a missing segment is given up on.
const MAX_HELD_SEGMENTS: usize = 256;
const MAX_HELD_BYTES: usize = 4 << 20;

/// Bytes that never arrived: what follows can't be read until the cipher is found again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub missing: u32,
}

/// What comes out, in order: bytes, or a hole where bytes never arrived.
#[derive(Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    Bytes(&'a [u8]),
    Gap(Gap),
}

#[derive(Default)]
pub struct Reassembler {
    next: Option<u32>,
    held: HashMap<u32, Vec<u8>>,
    held_bytes: usize,
}

/// How far `b` is ahead of `a` in sequence space (negative: behind).
fn ahead(a: u32, b: u32) -> i32 {
    b.wrapping_sub(a) as i32
}

impl Reassembler {
    pub fn new() -> Reassembler {
        Reassembler::default()
    }

    /// The connection's SYN was seen: its data starts at this sequence number.
    pub fn start_at(&mut self, seq: u32) {
        self.next = Some(seq);
        self.held.clear();
        self.held_bytes = 0;
    }

    pub fn reset(&mut self) {
        self.next = None;
        self.held.clear();
        self.held_bytes = 0;
    }

    /// A segment; `out` gets what is now in order: bytes, and a gap where a lost segment was given up on.
    pub fn push(&mut self, seq: u32, payload: &[u8], mut out: impl FnMut(Piece)) {
        if payload.is_empty() {
            return;
        }
        let next = *self.next.get_or_insert(seq); // joined mid-connection: start with the first segment seen
        let d = ahead(next, seq);
        if d > 0 {
            let keep = match self.held.get(&seq) {
                Some(old) => payload.len() > old.len(),
                None => true,
            };
            if keep {
                if let Some(old) = self.held.insert(seq, payload.to_vec()) {
                    self.held_bytes -= old.len();
                }
                self.held_bytes += payload.len();
            }
            if self.held.len() > MAX_HELD_SEGMENTS || self.held_bytes > MAX_HELD_BYTES {
                // the missing segment isn't coming: carry on from the earliest one held
                let first = *self.held.keys().min_by_key(|&&k| ahead(next, k)).unwrap();
                out(Piece::Gap(Gap {
                    missing: first.wrapping_sub(next),
                }));
                self.next = Some(first);
                self.drain(&mut out);
            }
            return;
        }
        self.take(seq, payload, &mut out);
        self.drain(&mut out);
    }

    /// Passes on the part of a segment at or after `next` (nothing if it's all old).
    fn take(&mut self, seq: u32, payload: &[u8], out: &mut impl FnMut(Piece)) {
        let next = self.next.unwrap();
        let skip = ahead(seq, next); // bytes of this segment already passed on
        if skip < 0 || skip as usize >= payload.len() {
            return;
        }
        let fresh = &payload[skip as usize..];
        out(Piece::Bytes(fresh));
        self.next = Some(next.wrapping_add(fresh.len() as u32));
    }

    /// Passes on held segments that are now in order.
    fn drain(&mut self, out: &mut impl FnMut(Piece)) {
        loop {
            let next = self.next.unwrap();
            // a held segment that starts at or before `next` (an overlapping retransmission can start before)
            let Some(&k) = self
                .held
                .keys()
                .filter(|&&k| ahead(next, k) <= 0)
                .min_by_key(|&&k| ahead(k, next))
            else {
                return;
            };
            let data = self.held.remove(&k).unwrap();
            self.held_bytes -= data.len();
            self.take(k, &data, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(r: &mut Reassembler, segs: &[(u32, &[u8])]) -> (Vec<u8>, Vec<Gap>) {
        let mut got = Vec::new();
        let mut gaps = Vec::new();
        for (seq, p) in segs {
            r.push(*seq, p, |piece| match piece {
                Piece::Bytes(b) => got.extend_from_slice(b),
                Piece::Gap(g) => gaps.push(g),
            });
        }
        (got, gaps)
    }

    #[test]
    fn out_of_order_duplicates_and_overlaps() {
        let mut r = Reassembler::new();
        r.start_at(100);
        let (got, gaps) = run(
            &mut r,
            &[
                (105, b"fgh"),
                (100, b"abc"),
                (100, b"abc"),
                (102, b"cde"),
                (108, b"ij"),
            ],
        );
        assert_eq!(got, b"abcdefghij");
        assert!(gaps.is_empty());
    }

    #[test]
    fn wraps_at_2_to_the_32() {
        let mut r = Reassembler::new();
        r.start_at(u32::MAX - 1);
        let (got, _) = run(&mut r, &[(0, b"cd"), (u32::MAX - 1, b"ab"), (2, b"e")]);
        assert_eq!(got, b"abcde");
    }

    #[test]
    fn gives_up_on_a_lost_segment() {
        let mut r = Reassembler::new();
        r.start_at(0);
        let mut segs: Vec<(u32, Vec<u8>)> = vec![(0, vec![1; 10])];
        // segment at 10 is lost; lots after it
        for k in 0..300u32 {
            segs.push((20 + k * 10, vec![2; 10]));
        }
        let mut got = 0;
        let mut gaps = Vec::new();
        for (s, p) in &segs {
            r.push(*s, p, |piece| match piece {
                Piece::Bytes(b) => got += b.len(),
                Piece::Gap(g) => gaps.push(g),
            });
        }
        assert_eq!(gaps, [Gap { missing: 10 }]);
        assert_eq!(got, 10 + 300 * 10);
    }

    /// The Java's 2.34.41 test: an ACK with no data doesn't move the stream or pass anything on.
    #[test]
    fn ack_only_packets_pass_nothing_on() {
        let mut r = Reassembler::new();
        r.start_at(2000);
        let mut calls = 0;
        r.push(2000, b"", |_| calls += 1);
        r.push(2005, b"", |_| calls += 1);
        assert_eq!(calls, 0);
        let (got, gaps) = run(&mut r, &[(2000, b"OK"), (2002, b"!")]);
        assert_eq!(got, b"OK!");
        assert!(gaps.is_empty());
    }

    /// The Java's 2.34.41 and 2.34.49 tests: each lost segment is one warning (not one per packet behind it), the
    /// stream carries on after it, and a second loss later is a second warning. Nothing stops the capture.
    #[test]
    fn one_warning_per_loss_and_it_carries_on() {
        let mut r = Reassembler::new();
        r.start_at(0);
        let mut got = Vec::new();
        let mut gaps = Vec::new();
        let mut seq = 0u32;
        for round in 0..2 {
            r.push(seq, &[1; 10], |p| match p {
                Piece::Bytes(b) => got.extend_from_slice(b),
                Piece::Gap(g) => gaps.push(g),
            });
            seq += 10 + 1000 * (round + 1); // a lost stretch, bigger the second time
            for _ in 0..400 {
                r.push(seq, &[2; 10], |p| match p {
                    Piece::Bytes(b) => got.extend_from_slice(b),
                    Piece::Gap(g) => gaps.push(g),
                });
                seq += 10;
            }
        }
        assert_eq!(gaps, [Gap { missing: 1000 }, Gap { missing: 2000 }]);
        assert_eq!(got.len(), 2 * (10 + 400 * 10));
        // and it's in step: the next segment comes straight out
        let (more, none) = run(&mut r, &[(seq, b"next")]);
        assert_eq!(more, b"next");
        assert!(none.is_empty());
    }
}
