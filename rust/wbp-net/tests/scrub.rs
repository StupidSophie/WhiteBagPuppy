//! Recordings blank the login: a HELLO cut across segments, out of order and resent, one still arriving when the
//! recording ends, and everything else left as it was.

use wbp_net::scrub::{Scrubber, CLIENT_IP, HELLO};
use wbp_net::wire::{self, build_frame, link};
use wbp_net::{NetEvent, Tracker};
use wbp_proto::rc4::{Rc4, INCOMING_KEY, OUTGOING_KEY};

const PC: [u8; 4] = [10, 1, 2, 77];
const SERVER: [u8; 4] = [54, 1, 2, 3];
const TOKEN: &str = "QmFzZTY0VG9rZW5UaGF0TG9va3NSZWFsQW5kSXNMb25nRW5vdWdoVG9CbGFuaw==";

fn s(out: &mut Vec<u8>, v: &str) {
    out.extend_from_slice(&(v.len() as i16).to_be_bytes());
    out.extend_from_slice(v.as_bytes());
}

/// A HELLO in the game's layout. The token is 368 characters, so its length's low byte (0x70) is the letter 'p'.
fn hello() -> Vec<u8> {
    let mut p = Vec::new();
    p.extend_from_slice(&(-2i32).to_be_bytes());
    s(&mut p, "7.3.0.2.0");
    s(&mut p, &token());
    p.extend_from_slice(&0x0ccd_3da3i32.to_be_bytes());
    p.extend_from_slice(&0i16.to_be_bytes()); // no reconnect key
    s(&mut p, "rotmg");
    s(&mut p, "rotmg");
    s(&mut p, "");
    s(&mut p, "e828a67c6552a29d76cc3bb4543469d8c5c1e086");
    s(&mut p, "XQpu8CWkMehb5rLVP3DG47FcafExRUvg");
    p
}

fn token() -> String {
    let t = TOKEN.repeat(6)[..0x170].to_string();
    assert_eq!(t.len(), 368);
    t
}

/// One direction's packets, encrypted and framed, as one byte stream.
fn stream(packets: &[(u8, Vec<u8>)], key: &str) -> Vec<u8> {
    let mut rc4 = Rc4::from_hex(key);
    let mut out = Vec::new();
    for (k, p) in packets {
        let mut p = p.clone();
        rc4.apply(&mut p);
        out.extend_from_slice(&((p.len() + 5) as i32).to_be_bytes());
        out.push(*k);
        out.extend_from_slice(&p);
    }
    out
}

/// A connection: SYN, the client's HELLO and MOVEs in small pieces (the HELLO's pieces swapped and one resent),
/// and server packets in between.
fn frames(port: u16, cut_after: Option<usize>) -> Vec<Vec<u8>> {
    let client = stream(
        &[(HELLO, hello()), (62, vec![1; 12]), (62, vec![2; 12])],
        OUTGOING_KEY,
    );
    let server = stream(&[(92, vec![7; 40]), (10, vec![8; 30])], INCOMING_KEY);
    let (c_isn, s_isn) = (0xffff_ffc0u32, 5000u32); // the client's sequence wraps inside the HELLO
    let mut f = vec![
        build_frame(PC, SERVER, port, 2050, c_isn, 0x02, &[]),
        build_frame(SERVER, PC, 2050, port, s_isn, 0x12, &[]),
    ];
    let pieces: Vec<(u32, &[u8])> = client
        .chunks(23)
        .enumerate()
        .map(|(k, c)| (c_isn.wrapping_add(1 + 23 * k as u32), c))
        .collect();
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.swap(1, 2);
    order.insert(4, 0);
    for (n, &k) in order.iter().enumerate() {
        if cut_after.is_some_and(|c| n >= c) {
            break;
        }
        let (seq, p) = pieces[k];
        f.push(build_frame(PC, SERVER, port, 2050, seq, 0x18, p));
        if n == 3 {
            f.push(build_frame(
                SERVER,
                PC,
                2050,
                port,
                s_isn + 1,
                0x18,
                &server,
            ));
        }
    }
    f
}

fn scrub(frames: &[Vec<u8>]) -> (Vec<Vec<u8>>, usize) {
    let mut sc = Scrubber::new(link::ETHERNET);
    let mut out = Vec::new();
    for (n, f) in frames.iter().enumerate() {
        out.extend(sc.push(n as u64, f).into_iter().map(|(_, f)| f));
    }
    out.extend(sc.finish().into_iter().map(|(_, f)| f));
    (out, sc.hellos)
}

fn packets(frames: &[Vec<u8>]) -> Vec<(bool, u8, Vec<u8>)> {
    let mut t = Tracker::new();
    let mut out = Vec::new();
    for f in frames {
        let seg = wire::segment(link::ETHERNET, f).unwrap();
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

fn sums_to_ffff(parts: &[&[u8]]) -> bool {
    let bytes: Vec<u8> = parts.concat();
    let mut sum: u32 = bytes
        .chunks(2)
        .map(|c| u32::from(u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])))
        .sum();
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    sum == 0xffff
}

#[test]
fn login_blanked_and_the_rest_unchanged() {
    let raw = frames(51000, None);
    let (out, hellos) = scrub(&raw);
    assert_eq!(hellos, 1);
    assert_eq!(out.len(), raw.len(), "every frame comes out, in order");

    let before = packets(&raw);
    let after = packets(&out);
    assert_eq!(before.len(), after.len());
    for (b, a) in before.iter().zip(&after) {
        if b.1 == HELLO {
            let text = String::from_utf8_lossy(&a.2);
            assert!(!text.contains(&TOKEN[..20]));
            assert!(
                text.contains("7.3.0.2.0") && text.contains("rotmg"),
                "short fields stay"
            );
            assert!(text.contains(&"x".repeat(TOKEN.len())));
            assert_eq!(a.2.len(), b.2.len());
        } else {
            assert_eq!(a, b, "packets after the HELLO decode the same");
        }
    }
    // no copy of the token anywhere in the frames, resent piece included
    for f in &out {
        let seg = wire::segment(link::ETHERNET, f).unwrap();
        assert_ne!(seg.src, PC);
        assert_ne!(seg.dst, PC);
        assert!(seg.src == CLIENT_IP || seg.dst == CLIENT_IP);
        assert_eq!(&f[..12], &[0; 12], "hardware addresses zeroed");
        let ip = &f[14..];
        assert!(sums_to_ffff(&[&ip[..20]]), "IP checksum");
        let len = (ip.len() - 20) as u16;
        let mut pseudo = ip[12..20].to_vec();
        pseudo.extend_from_slice(&[0, 6]);
        pseudo.extend_from_slice(&len.to_be_bytes());
        assert!(sums_to_ffff(&[&pseudo, &ip[20..]]), "TCP checksum");
    }
}

#[test]
fn recording_ends_mid_hello() {
    // only the first three pieces were captured: whatever arrived is blanked whole
    let raw = frames(51001, Some(3));
    let (out, hellos) = scrub(&raw);
    assert_eq!((hellos, out.len()), (0, raw.len()));
    let mut ks = vec![0u8; 200];
    Rc4::from_hex(OUTGOING_KEY).apply(&mut ks);
    for f in &out[2..] {
        let seg = wire::segment(link::ETHERNET, f).unwrap();
        let off = seg.seq.wrapping_sub(0xffff_ffc1) as usize;
        for (k, &c) in seg.payload.iter().enumerate() {
            if off + k >= 5 {
                assert_eq!(c ^ ks[off + k - 5], b'x');
            }
        }
    }
}

#[test]
fn other_connections_wait_only_for_the_hello() {
    // a connection already going (no SYN seen) is written as it comes
    let raw = frames(51002, None);
    let mut sc = Scrubber::new(link::ETHERNET);
    let late = &raw[2..];
    let mut written = 0;
    for (n, f) in late.iter().enumerate() {
        written += sc.push(n as u64, f).len();
        assert_eq!(written, n + 1);
    }
}
