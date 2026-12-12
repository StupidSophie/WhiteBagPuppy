//! Makes a recording safe to share: the login in each HELLO is blanked, and the PC's own addresses replaced.
//!
//! The first packet the game client sends on a new connection is a HELLO, and it carries the account's login token
//! (and a hash and key). The scrubber holds frames back while a new connection's HELLO is still arriving, then
//! decrypts it, turns the text of every field of 16 or more characters into `x` (same lengths, so the packet still
//! reads and the TCP stream and cipher position stay as they were), encrypts it again and lets the frames go, in the
//! order they came.
//!
//! It also sets Ethernet/Linux-capture hardware addresses to zero and the PC's IP to 192.168.1.20, and fixes the
//! IP and TCP checksums.

use std::collections::HashMap;

use wbp_proto::rc4::{Rc4, OUTGOING_KEY};

use crate::conn::GAME_PORT;
use crate::wire::{self, link};

/// The client's first packet on a connection.
pub const HELLO: u8 = 74;
/// The PC's address in a scrubbed recording.
pub const CLIENT_IP: [u8; 4] = [192, 168, 1, 20];
/// Text fields this long (or longer) are blanked.
const TOKEN_RUN: usize = 16;
/// Frames held back at most while waiting for a HELLO; past this the parts that did arrive are blanked whole.
const MAX_HELD: usize = 4096;
/// A HELLO bigger than this isn't one (its size field is wrong): blank what arrived instead.
const MAX_HELLO: usize = 64 * 1024;

/// Where a byte of a client stream is in the held frames.
#[derive(Clone, Copy)]
struct At {
    frame: usize,
    byte: usize,
}

/// A new connection whose HELLO hasn't all arrived.
struct Pending {
    start: u32,
    /// stream offset -> each copy of it (resent segments make more than one)
    bytes: HashMap<usize, Vec<At>>,
}

pub struct Scrubber {
    link_type: u32,
    held: Vec<(u64, Vec<u8>)>,
    /// index of `held[0]` in all frames seen, so `At::frame` stays valid as frames go out
    first: usize,
    pending: HashMap<([u8; 4], u16), Pending>,
    clients: Vec<[u8; 4]>,
    /// HELLOs blanked so far
    pub hellos: usize,
}

impl Scrubber {
    pub fn new(link_type: u32) -> Scrubber {
        Scrubber {
            link_type,
            held: Vec::new(),
            first: 0,
            pending: HashMap::new(),
            clients: Vec::new(),
            hellos: 0,
        }
    }

    /// Takes a captured frame; gives back the frames that are ready to be written (scrubbed), in order.
    pub fn push(&mut self, ts_us: u64, frame: &[u8]) -> Vec<(u64, Vec<u8>)> {
        let index = self.first + self.held.len();
        self.held.push((ts_us, frame.to_vec()));
        let frame = &self.held.last().unwrap().1;
        if let Ok(seg) = wire::segment(self.link_type, frame) {
            // the PC is whichever side isn't the game server, in either direction
            let pc = if seg.src_port == GAME_PORT {
                seg.dst
            } else {
                seg.src
            };
            if !self.clients.contains(&pc) {
                self.clients.push(pc);
            }
            if seg.dst_port == GAME_PORT {
                let key = (seg.src, seg.src_port);
                if seg.syn {
                    self.pending.insert(
                        key,
                        Pending {
                            start: seg.seq.wrapping_add(1),
                            bytes: HashMap::new(),
                        },
                    );
                } else if let Some(p) = self.pending.get_mut(&key) {
                    let at = seg.payload.as_ptr() as usize - frame.as_ptr() as usize;
                    let off = seg.seq.wrapping_sub(p.start) as usize;
                    for k in 0..seg.payload.len() {
                        if off + k < MAX_HELLO {
                            p.bytes.entry(off + k).or_default().push(At {
                                frame: index,
                                byte: at + k,
                            });
                        }
                    }
                    if self.try_hello(key) {
                        self.pending.remove(&key);
                    }
                }
            } else if seg.src_port == GAME_PORT && seg.rst {
                // refused or reset before the client spoke
                let key = (seg.dst, seg.dst_port);
                if self.pending.get(&key).is_some_and(|p| p.bytes.is_empty()) {
                    self.pending.remove(&key);
                }
            }
        }
        if self.held.len() > MAX_HELD {
            let keys: Vec<_> = self.pending.keys().copied().collect();
            for k in keys {
                self.blank_all(k);
            }
            self.pending.clear();
        }
        if self.pending.is_empty() {
            self.release()
        } else {
            Vec::new()
        }
    }

    /// Everything still held (at the end of a recording), with any unfinished HELLO blanked whole.
    pub fn finish(&mut self) -> Vec<(u64, Vec<u8>)> {
        let keys: Vec<_> = self.pending.keys().copied().collect();
        for k in keys {
            self.blank_all(k);
        }
        self.pending.clear();
        self.release()
    }

    fn byte(&self, at: At) -> u8 {
        self.held[at.frame - self.first].1[at.byte]
    }

    fn set(&mut self, at: At, v: u8) {
        self.held[at.frame - self.first].1[at.byte] = v;
    }

    /// Blanks the HELLO if all of it is here. False if it's still arriving.
    fn try_hello(&mut self, key: ([u8; 4], u16)) -> bool {
        let p = &self.pending[&key];
        let have = |k: usize| p.bytes.get(&k).map(|v| v[0]);
        let mut head = [0u8; 5];
        for (k, h) in head.iter_mut().enumerate() {
            match have(k) {
                Some(at) => *h = self.byte(at),
                None => return false,
            }
        }
        let size = i32::from_be_bytes(head[..4].try_into().unwrap());
        if head[4] != HELLO || size < 5 || size as usize > MAX_HELLO {
            // not a HELLO after all: nothing to blank
            return true;
        }
        let size = size as usize;
        let mut cipher = Vec::with_capacity(size - 5);
        for k in 5..size {
            match have(k) {
                Some(at) => cipher.push(self.byte(at)),
                None => return false,
            }
        }
        let mut ks = vec![0u8; size - 5];
        Rc4::from_hex(OUTGOING_KEY).apply(&mut ks);
        let plain: Vec<u8> = cipher.iter().zip(&ks).map(|(c, k)| c ^ k).collect();
        let blank = blank_tokens(&plain);
        let places: Vec<(usize, Vec<At>)> = (5..size)
            .filter(|&k| blank[k - 5] != plain[k - 5])
            .map(|k| (k, p.bytes[&k].clone()))
            .collect();
        for (k, ats) in places {
            for at in ats {
                self.set(at, blank[k - 5] ^ ks[k - 5]);
            }
        }
        self.hellos += 1;
        true
    }

    /// For a HELLO that never all arrived: every byte after its header that did, set to `x` (as plain text).
    fn blank_all(&mut self, key: ([u8; 4], u16)) {
        let Some(p) = self.pending.get(&key) else {
            return;
        };
        let mut ks = Rc4::from_hex(OUTGOING_KEY);
        let mut stream = Vec::new();
        let places: Vec<(usize, Vec<At>)> = p
            .bytes
            .iter()
            .filter(|(&k, _)| k >= 5)
            .map(|(&k, v)| (k, v.clone()))
            .collect();
        let end = places.iter().map(|(k, _)| k + 1).max().unwrap_or(0);
        if end > 5 {
            stream.resize(end - 5, 0);
            ks.apply(&mut stream);
        }
        for (k, ats) in places {
            for at in ats {
                self.set(at, b'x' ^ stream[k - 5]);
            }
        }
    }

    fn release(&mut self) -> Vec<(u64, Vec<u8>)> {
        self.first += self.held.len();
        let mut out = std::mem::take(&mut self.held);
        for (_, f) in &mut out {
            anonymise(self.link_type, f, &self.clients);
        }
        out
    }
}

/// The plain HELLO with every long text field's contents turned into `x`: each string the game writes as a 2-byte
/// length and then its text, where the text is 16 or more printable characters (the login token, its hash and key;
/// the build version and "rotmg" are shorter). Only the text is changed, never a length, so the packet still reads.
/// A length under 8192 starts with a byte below 0x20, so blanking printable bytes can't reach into one.
///
/// Then, in case the game adds a login field written some other way: any run of 24 or more token-like characters
/// left over, except a first character right after a byte below 0x20 (it could be a length's low byte).
pub fn blank_tokens(plain: &[u8]) -> Vec<u8> {
    let printable = |b: u8| (0x20..0x7f).contains(&b);
    let token_like = |b: u8| b.is_ascii_alphanumeric() || b"+/=_-.".contains(&b);
    let mut out = plain.to_vec();
    let mut p = 0;
    while p + 2 <= out.len() {
        let n = u16::from_be_bytes([out[p], out[p + 1]]) as usize;
        let text = p + 2..p + 2 + n;
        if n >= TOKEN_RUN
            && text.end <= out.len()
            && out[text.clone()].iter().all(|&b| printable(b))
        {
            out[text.clone()].fill(b'x');
            p = text.end;
        } else {
            p += 1;
        }
    }
    let mut k = 0;
    while k < out.len() {
        if token_like(out[k]) && out[k] != b'x' {
            let mut start = k;
            while k < out.len() && token_like(out[k]) {
                k += 1;
            }
            if start > 0 && out[start - 1] < 0x20 {
                start += 1;
            }
            if k.saturating_sub(start) >= 24 {
                out[start..k].fill(b'x');
            }
        } else {
            k += 1;
        }
    }
    out
}

fn checksum(parts: &[&[u8]]) -> u16 {
    let mut sum: u32 = 0;
    let mut odd: Option<u8> = None;
    for part in parts {
        for &b in *part {
            match odd.take() {
                Some(hi) => sum += u32::from(u16::from_be_bytes([hi, b])),
                None => odd = Some(b),
            }
        }
    }
    if let Some(hi) = odd {
        sum += u32::from(hi) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// Zero hardware addresses, the PC's IP to [`CLIENT_IP`], and the checksums made right again.
fn anonymise(link_type: u32, frame: &mut [u8], clients: &[[u8; 4]]) {
    match link_type {
        link::ETHERNET if frame.len() >= 12 => frame[..12].fill(0),
        link::LINUX_SLL if frame.len() >= 14 => frame[6..14].fill(0),
        link::LINUX_SLL2 if frame.len() >= 20 => frame[12..20].fill(0),
        _ => {}
    }
    let Ok(ip) = wire::ip_of(link_type, frame) else {
        return;
    };
    let at = ip.as_ptr() as usize - frame.as_ptr() as usize;
    let ip = &mut frame[at..];
    if ip.len() < 20 || ip[0] >> 4 != 4 || ip[9] != 6 {
        return;
    }
    let ihl = (ip[0] & 0x0f) as usize * 4;
    let total = u16::from_be_bytes([ip[2], ip[3]]) as usize;
    if ihl < 20 || total < ihl + 20 || ip.len() < total {
        return; // cut short by the capture: leave the checksums alone
    }
    for a in [12, 16] {
        if clients.iter().any(|c| c[..] == ip[a..a + 4]) {
            ip[a..a + 4].copy_from_slice(&CLIENT_IP);
        }
    }
    ip[10..12].fill(0);
    let c = checksum(&[&ip[..ihl]]);
    ip[10..12].copy_from_slice(&c.to_be_bytes());
    let frag = u16::from_be_bytes([ip[6], ip[7]]);
    if frag & 0x3fff != 0 {
        return;
    }
    let len = (total - ihl) as u16;
    let pseudo = {
        let mut p = [0u8; 12];
        p[..8].copy_from_slice(&ip[12..20]);
        p[9] = 6;
        p[10..].copy_from_slice(&len.to_be_bytes());
        p
    };
    let tcp = &mut ip[ihl..total];
    tcp[16..18].fill(0);
    let c = checksum(&[&pseudo, tcp]);
    tcp[16..18].copy_from_slice(&c.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blanks_text_not_lengths() {
        // a 368-character token: its length's low byte is 0x70, 'p', right before the token's text
        let token = "A".repeat(304) + &"b.c_d-e".repeat(9) + "Z";
        assert_eq!(token.len(), 0x170);
        let mut plain = Vec::new();
        for f in [
            "7.3.0.2.0",
            &token,
            "rotmg",
            "0123456789abcdef0123456789abcdef01234567",
        ] {
            plain.extend_from_slice(&(f.len() as u16).to_be_bytes());
            plain.extend_from_slice(f.as_bytes());
        }
        let out = blank_tokens(&plain);
        assert_eq!(out.len(), plain.len());
        assert_eq!(&out[..11], &plain[..11], "the build version stays");
        assert_eq!(&out[11..13], &[0x01, 0x70], "the token's length stays");
        assert!(out[13..13 + 0x170].iter().all(|&b| b == b'x'));
        assert_eq!(&out[13 + 0x170..13 + 0x170 + 7], b"\x00\x05rotmg");
        assert!(out[13 + 0x170 + 9..].iter().all(|&b| b == b'x'));
        // a long token-like run that isn't a counted string, after a byte that could be a length
        let loose = [
            &[0x00u8, 0x01][..],
            b"Kqwertyuiopasdfghjklzxcvbnm123",
            &[0xff],
        ]
        .concat();
        let out = blank_tokens(&loose);
        assert_eq!(&out[..3], b"\x00\x01K");
        assert!(out[3..32].iter().all(|&b| b == b'x'));
    }

    #[test]
    fn checksum_of_a_known_header() {
        // RFC 1071's example IPv4 header
        let h = [
            0x45, 0x00, 0x00, 0x73, 0x00, 0x00, 0x40, 0x00, 0x40, 0x11, 0x00, 0x00, 0xc0, 0xa8,
            0x00, 0x01, 0xc0, 0xa8, 0x00, 0xc7,
        ];
        assert_eq!(checksum(&[&h]), 0xb861);
    }
}
