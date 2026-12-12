//! One direction of a game connection: TCP payloads in, decrypted game packets out.
//!
//! Port of RealmShark's `PacketConstructor`, `ROTMGPacketConstructor`, `TickAligner` and `RC4Aligner` (MIT),
//! with White Bag Puppy's changes (a connection seen from its start is in step from byte zero).
//!
//! A game packet is `[size: i32][type: u8][payload: size - 5 bytes]`, with the payload RC4-encrypted. The cipher
//! runs over every payload byte since the connection began, so when the pup starts mid-connection it has to work
//! out where in the keystream it is. Ticks make that possible: NEWTICK (server) and MOVE (client) start with a tick
//! number that goes up by one each time. Two ticks with a known number of payload bytes between them pin down the
//! keystream offset ([`find_offset`]).

use crate::rc4::Rc4;

/// Packet types the cipher sync uses: their payload starts with a tick number that goes up by one.
pub const NEWTICK: u8 = 10;
pub const MOVE: u8 = 62;

/// The largest game packet the pup accepts (as the Java one).
pub const MAX_PACKET: usize = 200_000;

/// How far into the keystream the sync looks (as the Java one).
pub const SEARCH_SIZE: usize = 10_000_000;

/// A decrypted game packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub payload: Vec<u8>,
}

/// What a stream noticed, for the pup's connection checks and logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Found the keystream position; packets from here on are read.
    Synced { offset: usize, tick: i32 },
    /// Two ticks didn't line up with any position within the search.
    SyncFailed,
    /// A tick wasn't the one expected: the stream lost its place and is looking again.
    LostSync { expected: i32, got: i32 },
    /// A packet size that can't be right: the bytes since are dropped until a fresh start.
    BadSize(i64),
}

pub struct Stream {
    rc4: Rc4,
    // frame assembly
    buf: Vec<u8>,
    want: usize,
    wait_small: bool,
    // cipher sync
    synced: bool,
    fresh: bool,
    current_tick: i32,
    tick_a: Option<[u8; 4]>,
    bytes_since: usize,
    events: Vec<Event>,
}

impl Stream {
    /// A stream for this direction's key. It starts out of step: call [`Stream::start_fresh`] when the connection
    /// was seen from its first byte.
    pub fn new(key_hex: &str) -> Stream {
        Stream {
            rc4: Rc4::from_hex(key_hex),
            buf: Vec::with_capacity(4096),
            want: 0,
            wait_small: false,
            synced: false,
            fresh: false,
            current_tick: -1,
            tick_a: None,
            bytes_since: 0,
            events: Vec::new(),
        }
    }

    /// The pup started watching a connection already in progress: ignore TCP payloads until one that isn't full
    /// size, since the next one most likely starts with a packet's size (Java's `startResets`).
    pub fn start_mid_connection(&mut self) {
        self.wait_small = true;
        self.buf.clear();
        self.want = 0;
        self.synced = false;
        self.tick_a = None;
        self.bytes_since = 0;
    }

    /// The connection was seen from its start: the cipher is in step from byte zero (White Bag Puppy's `startFresh`).
    pub fn start_fresh(&mut self) {
        self.wait_small = false;
        self.rc4.reset();
        self.buf.clear();
        self.want = 0;
        self.synced = true;
        self.fresh = true;
        self.current_tick = -1;
        self.bytes_since = 0;
        self.tick_a = None;
    }

    pub fn is_synced(&self) -> bool {
        self.synced
    }

    /// What happened since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Feeds one TCP payload (in order); calls `out` for each game packet that could be decrypted.
    pub fn feed(&mut self, data: &[u8], mut out: impl FnMut(Frame)) {
        if self.wait_small {
            if data.len() < 1460 {
                self.wait_small = false;
            }
            return;
        }
        let mut rest = data;
        while !rest.is_empty() {
            if self.want == 0 {
                let need = 4 - self.buf.len();
                let take = need.min(rest.len());
                self.buf.extend_from_slice(&rest[..take]);
                rest = &rest[take..];
                if self.buf.len() < 4 {
                    return;
                }
                let size = i32::from_be_bytes(self.buf[..4].try_into().unwrap()) as i64;
                if !(5..=MAX_PACKET as i64).contains(&size) {
                    // out of step with the packet boundaries: wait for a payload that starts one
                    self.events.push(Event::BadSize(size));
                    self.start_mid_connection();
                    return;
                }
                self.want = size as usize;
            }
            let take = (self.want - self.buf.len()).min(rest.len());
            self.buf.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
            if self.buf.len() == self.want {
                let frame = std::mem::replace(&mut self.buf, Vec::with_capacity(4096));
                self.want = 0;
                if let Some(f) = self.packet(frame) {
                    out(f);
                }
            }
        }
    }

    /// A whole encrypted packet: decrypted if the cipher is in step (or used to get it in step).
    fn packet(&mut self, mut frame: Vec<u8>) -> Option<Frame> {
        let size = frame.len();
        let kind = frame[4];
        let tick_kind = kind == NEWTICK || kind == MOVE;
        if self.synced {
            if tick_kind && size >= 9 {
                let mut peek = self.rc4.clone();
                let mut t = [frame[5], frame[6], frame[7], frame[8]];
                peek.apply(&mut t);
                let tick = i32::from_be_bytes(t);
                self.current_tick = self.current_tick.wrapping_add(1);
                if self.fresh {
                    self.fresh = false;
                    self.current_tick = tick;
                }
                if self.current_tick != tick {
                    self.events.push(Event::LostSync {
                        expected: self.current_tick,
                        got: tick,
                    });
                    self.rc4.reset();
                    self.synced = false;
                    self.tick_a = None;
                }
            }
            if self.synced {
                self.bytes_since += size - 5;
            }
        }
        if !self.synced {
            if tick_kind && size >= 9 {
                let tick: [u8; 4] = frame[5..9].try_into().unwrap();
                match self.tick_a.take() {
                    Some(a) => {
                        self.rc4.reset();
                        match find_offset(&self.rc4, &a, &tick, self.bytes_since) {
                            Some(offset) => {
                                self.rc4.skip(offset).skip(self.bytes_since);
                                let mut t = tick;
                                self.rc4.apply(&mut t);
                                self.rc4.skip(size - 9);
                                self.current_tick = i32::from_be_bytes(t);
                                self.synced = true;
                                self.events.push(Event::Synced {
                                    offset,
                                    tick: self.current_tick,
                                });
                            }
                            None => self.events.push(Event::SyncFailed),
                        }
                        self.bytes_since = 0;
                    }
                    None => {
                        self.tick_a = Some(tick);
                        self.bytes_since = size - 5;
                    }
                }
            } else {
                self.bytes_since += size - 5;
            }
            return None;
        }
        self.rc4.apply(&mut frame[5..]);
        frame.drain(..5);
        Some(Frame {
            kind,
            payload: frame,
        })
    }
}

/// Where in the keystream (from `start`) tick packet A's payload began, given B's began `between` bytes later and
/// its tick is one more. Java's `RC4Aligner.syncCipher`, done in one pass: a window of keystream `between + 4`
/// bytes long slides along, instead of copying the cipher state twice per position.
pub fn find_offset(start: &Rc4, a: &[u8; 4], b: &[u8; 4], between: usize) -> Option<usize> {
    let mut gen = start.clone();
    let span = between + 4;
    let mut win: std::collections::VecDeque<u8> =
        std::collections::VecDeque::with_capacity(span + 1);
    for _ in 0..span {
        win.push_back(gen.next_byte());
    }
    let dec = |w: &std::collections::VecDeque<u8>, at: usize, x: &[u8; 4]| {
        i32::from_be_bytes([
            x[0] ^ w[at],
            x[1] ^ w[at + 1],
            x[2] ^ w[at + 2],
            x[3] ^ w[at + 3],
        ])
    };
    for offset in 0..SEARCH_SIZE {
        let ta = dec(&win, 0, a);
        let tb = dec(&win, between, b);
        if ta.wrapping_add(1) == tb {
            return Some(offset);
        }
        win.pop_front();
        win.push_back(gen.next_byte());
    }
    None
}
