//! Game connections: TCP segments in, decrypted game packets out, per connection and direction.
//!
//! Port of the routing in White Bag Puppy's `Sniffer` (each client port is its own connection, so a reconnect to a
//! new server doesn't mix with the old one). A connection seen from its SYN is read from byte zero; one already
//! going when the pup started is joined part way and the cipher found from its ticks.

use std::collections::HashMap;

use wbp_proto::rc4::{INCOMING_KEY, OUTGOING_KEY};
use wbp_proto::stream::{Event, Frame, Stream};

use crate::tcp::{Gap, Piece, Reassembler};
use crate::wire::Segment;

/// The game server's port.
pub const GAME_PORT: u16 = 2050;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetEvent {
    /// A connection the pup hadn't seen: `fresh` if from its very start.
    Opened {
        conn: u32,
        fresh: bool,
        server: [u8; 4],
    },
    /// A decrypted game packet (`incoming`: from the server).
    Packet {
        conn: u32,
        incoming: bool,
        frame: Frame,
    },
    /// The cipher was found, lost, etc.
    Stream {
        conn: u32,
        incoming: bool,
        event: Event,
    },
    /// TCP data that never arrived.
    Gap {
        conn: u32,
        incoming: bool,
        gap: Gap,
    },
    Closed {
        conn: u32,
    },
}

struct Half {
    tcp: Reassembler,
    stream: Stream,
    open: bool,
}

impl Half {
    fn new(key: &str, fresh: bool) -> Half {
        let mut stream = Stream::new(key);
        if fresh {
            stream.start_fresh();
        } else {
            stream.start_mid_connection();
        }
        Half {
            tcp: Reassembler::new(),
            stream,
            open: true,
        }
    }
}

struct Conn {
    id: u32,
    incoming: Half,
    outgoing: Half,
}

#[derive(Default)]
pub struct Tracker {
    conns: HashMap<u16, Conn>,
    next_id: u32,
}

impl Tracker {
    pub fn new() -> Tracker {
        Tracker {
            conns: HashMap::new(),
            next_id: 1,
        }
    }

    pub fn open_connections(&self) -> usize {
        self.conns.len()
    }

    /// One TCP segment (any; ones not to or from the game port are ignored).
    pub fn segment(&mut self, s: &Segment, mut out: impl FnMut(NetEvent)) {
        let (incoming, client_port, server) = if s.src_port == GAME_PORT {
            (true, s.dst_port, s.src)
        } else if s.dst_port == GAME_PORT {
            (false, s.src_port, s.dst)
        } else {
            return;
        };
        if !self.conns.contains_key(&client_port) {
            if s.fin || (s.rst && !s.syn) {
                return; // the tail of a connection the pup never saw
            }
            let id = self.next_id;
            self.next_id += 1;
            let fresh = s.syn;
            self.conns.insert(
                client_port,
                Conn {
                    id,
                    incoming: Half::new(INCOMING_KEY, fresh),
                    outgoing: Half::new(OUTGOING_KEY, fresh),
                },
            );
            out(NetEvent::Opened {
                conn: id,
                fresh,
                server,
            });
        }
        let c = self.conns.get_mut(&client_port).unwrap();
        let id = c.id;
        if s.rst && !s.syn {
            self.conns.remove(&client_port);
            out(NetEvent::Closed { conn: id });
            return;
        }
        let half = if incoming {
            &mut c.incoming
        } else {
            &mut c.outgoing
        };
        if s.syn {
            half.tcp.start_at(s.seq.wrapping_add(1)); // data starts one past the SYN
            half.open = true;
            return;
        }
        let stream = &mut half.stream;
        half.tcp.push(s.seq, s.payload, |piece| match piece {
            Piece::Bytes(bytes) => {
                stream.feed(bytes, |frame| {
                    out(NetEvent::Packet {
                        conn: id,
                        incoming,
                        frame,
                    })
                });
                for event in stream.take_events() {
                    out(NetEvent::Stream {
                        conn: id,
                        incoming,
                        event,
                    });
                }
            }
            Piece::Gap(gap) => {
                out(NetEvent::Gap {
                    conn: id,
                    incoming,
                    gap,
                });
                // what's after the hole is mid-stream for the cipher: find it again
                stream.start_mid_connection();
            }
        });
        if s.fin {
            half.open = false;
            if !c.incoming.open && !c.outgoing.open {
                self.conns.remove(&client_port);
                out(NetEvent::Closed { conn: id });
            }
        }
    }
}
