//! The Rust port reads packets exactly like White Bag Puppy's Java parser.
//!
//! Makes a few thousand packets (well-formed, cut short and with random bytes changed), has both parsers read them,
//! and compares every field. Also compares the RC4 keystreams. Needs `java`, `javac` and the pup's jar
//! (`build/WhiteBagPuppy.jar`, or `WBP_JAR`); without them the test says so and passes, so `cargo test` still works
//! on a machine with no Java.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use wbp_proto::packets::{kind, Packet, StatValue};
use wbp_proto::rc4::{Rc4, INCOMING_KEY, OUTGOING_KEY};

// ------------------------------------------------------------------------------------------------ random packets
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

#[derive(Default)]
struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn i16(&mut self, v: i16) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn string(&mut self, s: &str) {
        self.i16(s.len() as i16);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn compressed(&mut self, v: i32) {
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
    }
}

const WORDS: [&str; 8] = [
    "",
    "Nexus",
    "Oryx's Sanctuary",
    "Sophie",
    "Hard;Mode;|S",
    "a;b;c;d;|A+",
    "x|y",
    "Café ☆ ♡",
];

fn text(r: &mut Rng) -> String {
    WORDS[r.below(WORDS.len() as u64) as usize].to_string()
}

fn number(r: &mut Rng) -> i32 {
    match r.below(4) {
        0 => r.below(64) as i32,
        1 => r.below(100_000) as i32 - 50_000,
        2 => r.next() as i32,
        _ => [i32::MIN, i32::MAX, -1, 0][r.below(4) as usize],
    }
}

fn status(r: &mut Rng, w: &mut W) {
    w.compressed(number(r));
    w.i32(r.next() as i32);
    w.i32(r.next() as i32);
    let n = r.below(6) as i32;
    w.compressed(n);
    for _ in 0..n {
        let id = r.below(256) as u8;
        w.u8(id);
        if wbp_proto::packets::is_string_stat(id) {
            w.string(&text(r));
        } else {
            w.compressed(number(r));
        }
        w.compressed(number(r));
    }
}

fn packet(r: &mut Rng) -> (u8, Vec<u8>) {
    let mut w = W::default();
    let k = [
        kind::UPDATE,
        kind::NEWTICK,
        kind::MAPINFO,
        kind::CREATE_SUCCESS,
    ][r.below(4) as usize];
    match k {
        kind::UPDATE => {
            w.i32(r.next() as i32);
            w.i32(r.next() as i32);
            w.u8(r.next() as u8);
            let n = r.below(4) as i32;
            w.compressed(n);
            for _ in 0..n {
                w.i16(r.next() as i16);
                w.i16(r.next() as i16);
                w.i16(r.next() as i16);
            }
            let n = r.below(4) as i32;
            w.compressed(n);
            for _ in 0..n {
                w.i16(r.next() as i16);
                status(r, &mut w);
            }
            let n = r.below(4) as i32;
            w.compressed(n);
            for _ in 0..n {
                w.compressed(number(r));
            }
        }
        kind::NEWTICK => {
            w.i32(number(r));
            w.i32(number(r));
            w.i32(r.next() as i32);
            w.i16(r.next() as i16);
            let n = r.below(4) as i16;
            w.i16(n);
            for _ in 0..n {
                status(r, &mut w);
            }
        }
        kind::MAPINFO => {
            w.i32(number(r));
            w.i32(number(r));
            for _ in 0..3 {
                w.string(&text(r));
            }
            w.i32(number(r));
            w.i32(number(r));
            w.i32(r.next() as i32);
            for _ in 0..3 {
                w.u8(r.below(3) as u8);
            }
            w.i16(r.next() as i16);
            w.i32(number(r));
            w.string(&text(r));
            w.i16(r.next() as i16);
            w.i16(r.next() as i16);
            w.u8(r.below(2) as u8);
            w.i32(number(r));
            w.string(&text(r));
            w.i16(r.next() as i16);
            if r.chance(50) {
                w.i32(number(r));
                w.i32(number(r));
            }
        }
        _ => {
            w.i32(number(r));
            w.i32(number(r));
            w.string(&text(r));
        }
    }
    let mut data = w.0;
    // some cut short, some with random bytes changed, some left over bytes
    match r.below(10) {
        0 | 1 if !data.is_empty() => data.truncate(r.below(data.len() as u64) as usize),
        2 | 3 if !data.is_empty() => {
            for _ in 0..1 + r.below(3) {
                let at = r.below(data.len() as u64) as usize;
                data[at] = r.next() as u8;
            }
        }
        4 => data.extend_from_slice(&[1, 2, 3]),
        _ => {}
    }
    (k, data)
}

// ------------------------------------------------------------------------------------------------ the other packets
//
// Each layout in a few letters, in the order the fields are read: b byte, B unsigned byte, h short, i int, k a small
// int (codes), f float, z boolean, s string, c compressed int, and L<count>(...) a list whose count is a short (h),
// byte (b), unsigned byte (B), int (i), compressed int (c) or the vault's compressed count (v).
// (CLAIM_REWARDS_INFO_PROMPT isn't here: the Rust reads the game's current layout, the Java an older one.)
const LAYOUTS: [(u8, &str); 28] = [
    (
        kind::QUEST_FETCH_RESPONSE,
        "Lh(s s s s i i Lh(i) Lh(i) z z z) h",
    ),
    (kind::SERVERPLAYERSHOOT, "h i i f f f h i b b f"),
    (kind::TRADEACCEPTED, "Lh(z) Lh(z)"),
    (kind::GOTO, "i f f i"),
    (kind::ENEMYHIT, "i h i i z i"),
    (kind::TRADECHANGED, "Lh(z)"),
    (kind::PLAYERSHOOT, "i h h b f f f z b b f f"),
    (kind::TRADEDONE, "k s"),
    (kind::TEXT, "s i h B s s s z i"),
    (kind::DEATH, "s c s i c Lc(s c c) s"),
    (kind::CHANGETRADE, "Lh(z)"),
    (kind::MOVE, "i i Lh(i f f)"),
    (kind::AOE, "f f f h B f h i z"),
    (kind::GLOBAL_NOTIFICATION, "i s"),
    (kind::HELLO, "i s s i Lh(b) s s s s s"),
    (kind::DAMAGE, "i LB(B) h z h i"),
    (kind::ACTIVEPETUPDATE, "i"),
    (kind::QUESTOBJID, "i Lc(c)"),
    (kind::TRADESTART, "Lh(i i z z s) s Lh(i i z z s) i b"),
    (kind::PLAYERHIT, "h i"),
    (kind::EXALTATION_BONUS_CHANGED, "h c c c c c c c c"),
    (
        kind::VAULT_UPDATE,
        "z c c c c c Lv(c) Lv(c) Lv(c) Lv(c) Lv(c) h h h h h s s s",
    ),
    (kind::FORGE_REQUEST, "i Li(i i i)"),
    (kind::FORGE_RESULT, "z Lb(i i i)"),
    (kind::CLAIM_CHEST_REWARD, "z i i i b"),
    (kind::CHEST_REWARD_RESULT, "Lh(i)"),
    (kind::INCOMING_PARTY_MEMBER_INFO, "i h b Lh(h s h h) s"),
    (kind::PARTY_MEMBER_ADDED, "h s h h"),
];

/// A NOTIFICATION's fields after its kind and extra byte, by kind.
fn notification_rest(effect: i8, extra: i8) -> &'static str {
    match effect {
        0 | 1 | 2 | 3 | 9 => "s",
        4 => "s h",
        5 => "i h",
        6 => "s i i",
        7 | 8 => "s i",
        10 => "s i h",
        11 if extra == 0 => "",
        11 if extra & 3 != 0 => "s i h",
        11 => "i h",
        12 => "s i i",
        13 => "i i",
        _ => "",
    }
}

/// Writes random values for a layout. Lists are usually short; now and then a count is negative or far too big.
fn fill(r: &mut Rng, w: &mut W, layout: &str) {
    let b = layout.as_bytes();
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        k += 1;
        match c {
            b' ' => {}
            b'b' | b'B' => w.u8(r.next() as u8),
            b'h' => w.i16(if r.chance(50) {
                r.below(200) as i16
            } else {
                r.next() as i16
            }),
            b'i' => w.i32(number(r)),
            b'k' => w.i32(if r.chance(90) {
                r.below(3) as i32
            } else {
                number(r)
            }),
            b'f' => w.i32(if r.chance(50) {
                (r.below(1000) as f32 / 7.0).to_bits() as i32
            } else {
                r.next() as i32
            }),
            b'z' => w.u8(if r.chance(90) {
                r.below(2) as u8
            } else {
                r.next() as u8
            }),
            b's' => w.string(&text(r)),
            b'c' => w.compressed(number(r)),
            b'L' => {
                let count = b[k];
                // the list's item layout, up to the matching ')'
                let start = k + 2;
                let mut depth = 1;
                let mut end = start;
                while depth > 0 {
                    match b[end] {
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    end += 1;
                }
                let item = &layout[start..end - 1];
                k = end;
                let n: i64 = if r.chance(3) {
                    -1 - r.below(5) as i64
                } else if r.chance(2) {
                    30_000
                } else {
                    r.below(5) as i64
                };
                match count {
                    b'h' => w.i16(n as i16),
                    b'b' => w.u8(n as i8 as u8),
                    b'B' => w.u8(n.clamp(0, 255) as u8),
                    b'i' => w.i32(n as i32),
                    _ => w.compressed(n as i32),
                }
                for _ in 0..n.clamp(0, 6) {
                    fill(r, w, item);
                }
            }
            other => panic!("unknown layout letter {}", other as char),
        }
    }
}

fn more_packet(r: &mut Rng) -> (u8, Vec<u8>) {
    let mut w = W::default();
    let k = if r.below(LAYOUTS.len() as u64 + 3) >= LAYOUTS.len() as u64 {
        kind::NOTIFICATION
    } else {
        let (k, layout) = LAYOUTS[r.below(LAYOUTS.len() as u64) as usize];
        fill(r, &mut w, layout);
        k
    };
    if k == kind::NOTIFICATION {
        let effect: i8 = if r.chance(5) {
            [17, 30, -1][r.below(3) as usize]
        } else {
            [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 20, 21, 22, 23,
            ][r.below(21) as usize]
        };
        let extra: i8 = if r.chance(30) { 0 } else { r.next() as i8 };
        w.u8(effect as u8);
        w.u8(extra as u8);
        fill(r, &mut w, notification_rest(effect, extra));
    }
    let mut data = w.0;
    match r.below(10) {
        0 | 1 if !data.is_empty() => data.truncate(r.below(data.len() as u64) as usize),
        2 | 3 if !data.is_empty() => {
            for _ in 0..1 + r.below(3) {
                let at = r.below(data.len() as u64) as usize;
                data[at] = r.next() as u8;
            }
        }
        4 => data.extend_from_slice(&[1, 2, 3]),
        _ => {}
    }
    (k, data)
}

// ------------------------------------------------------------------------------------------------ printing, as Parity.java
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn s(v: &str) -> String {
    format!("s{}", hex(v.as_bytes()))
}

fn so(v: &Option<String>) -> String {
    v.as_deref().map(s).unwrap_or_else(|| "-".into())
}

fn f(v: f32) -> String {
    (v.to_bits() as i32).to_string()
}

fn status_str(o: &wbp_proto::packets::ObjectStatus) -> String {
    let mut out = format!("{{{} {},{} [", o.id, f(o.pos.x), f(o.pos.y));
    for st in &o.stats {
        let v = match &st.value {
            StatValue::Int(v) => v.to_string(),
            StatValue::Text(t) => s(t),
        };
        let _ = write!(out, "{}:{}:{} ", st.id, v, st.extra);
    }
    out + "]}"
}

fn show(p: &Packet) -> String {
    match p {
        Packet::Update(u) => {
            let mut out = format!(
                "UPDATE {},{} {} tiles[",
                f(u.pos.x),
                f(u.pos.y),
                u.level_type
            );
            for t in &u.tiles {
                let _ = write!(out, "{},{},{} ", t.x, t.y, t.kind);
            }
            out += "] objs[";
            for o in &u.new_objects {
                let _ = write!(out, "{}{} ", o.kind, status_str(&o.status));
            }
            let drops: Vec<String> = u.drops.iter().map(|d| d.to_string()).collect();
            out + &format!("] drops[{}]", drops.join(", "))
        }
        Packet::NewTick(t) => {
            let mut out = format!(
                "NEWTICK {} {} {} {} [",
                t.tick_id, t.tick_time, t.server_real_time_ms, t.server_last_rtt_ms
            );
            for o in &t.statuses {
                out += &status_str(o);
                out += " ";
            }
            out + "]"
        }
        Packet::MapInfo(m) => {
            let (mods, grade) = m.modifier_parts();
            let (max, cur) = m.realm_score.unwrap_or((-1, -1));
            format!(
                "MAPINFO {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} mods {} {} {} {} grade {} {} {} {}",
                m.width, m.height, s(&m.name), s(&m.display_name), s(&m.realm_name), m.seed, m.background,
                f(m.difficulty), m.allow_teleport, m.no_save, m.show_displays, m.max_players, m.game_opened_time,
                s(&m.version), m.unknown1, m.view_distance, m.unknown2, m.unknown_int, so(&mods[0]), so(&mods[1]),
                so(&mods[2]), so(&mods[3]), so(&grade), m.bg_color, max, cur
            )
        }
        Packet::CreateSuccess(c) => format!(
            "CREATE_SUCCESS {} {} {}",
            c.object_id,
            c.char_id,
            s(&c.text)
        ),
        Packet::Other(_) => "OTHER".into(),
        other => match other.fields() {
            Some((name, fields)) => format!("{name} {fields}"),
            None => "OTHER".into(),
        },
    }
}

// ------------------------------------------------------------------------------------------------ running the Java
/// The Java side, compiled once for all the tests here (they run at the same time: compiling for each one let a test
/// start Java while another was still writing the class file).
fn java_harness() -> Option<(PathBuf, PathBuf)> {
    static ONCE: std::sync::OnceLock<Option<(PathBuf, PathBuf)>> = std::sync::OnceLock::new();
    ONCE.get_or_init(compile_harness).clone()
}

fn compile_harness() -> Option<(PathBuf, PathBuf)> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jar = std::env::var_os("WBP_JAR")
        .map(PathBuf::from)
        .unwrap_or_else(|| here.join("../../build/WhiteBagPuppy.jar"));
    if !jar.exists() || Command::new("javac").arg("-version").output().is_err() {
        eprintln!(
            "java_parity: skipped (needs javac and the pup's jar at {})",
            jar.display()
        );
        return None;
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("parity");
    std::fs::create_dir_all(&out).unwrap();
    let ok = Command::new("javac")
        .args(["-nowarn", "-cp"])
        .arg(&jar)
        .arg("-d")
        .arg(&out)
        .arg(here.join("../parity/Parity.java"))
        .status()
        .unwrap()
        .success();
    assert!(ok, "Parity.java didn't compile");
    Some((jar, out))
}

fn run_java(jar: &Path, classes: &Path, args: &[&str]) -> String {
    let cp = format!(
        "{}{}{}",
        jar.display(),
        if cfg!(windows) { ";" } else { ":" },
        classes.display()
    );
    let o = Command::new("java")
        .arg("-Xmx256m")
        .arg("-cp")
        .arg(cp)
        .arg("Parity")
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn keystreams_match_java() {
    let Some((jar, classes)) = java_harness() else {
        return;
    };
    let java = run_java(&jar, &classes, &["keystream", "100000"]);
    let lines: Vec<&str> = java.lines().collect();
    for (k, key) in [INCOMING_KEY, OUTGOING_KEY].iter().enumerate() {
        let mut c = Rc4::from_hex(key);
        let ks: Vec<u8> = (0..100_000).map(|_| c.next_byte()).collect();
        assert_eq!(lines[k], hex(&ks), "keystream {k} differs");
    }
}

fn compare_with_java(name: &str, packets: &[(u8, Vec<u8>)]) {
    let Some((jar, classes)) = java_harness() else {
        return;
    };
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("parity/{name}.txt"));
    let body: String = packets
        .iter()
        .map(|(k, d)| format!("{k} {}\n", hex(d)))
        .collect();
    std::fs::write(&file, body).unwrap();
    let java = run_java(&jar, &classes, &[file.to_str().unwrap()]);
    let java: Vec<&str> = java.lines().collect();
    assert_eq!(java.len(), packets.len());
    let mut wrong = 0;
    let mut by_kind: std::collections::BTreeMap<u8, (usize, usize)> = Default::default();
    for (n, ((k, d), j)) in packets.iter().zip(&java).enumerate() {
        let rust = match Packet::decode_counted(*k, d) {
            Ok((p, used)) => format!("{} used {}/{}", show(&p), used, d.len()),
            Err(_) => "ERROR".into(),
        };
        let e = by_kind.entry(*k).or_default();
        e.0 += 1;
        if *j == "ERROR" {
            e.1 += 1;
        }
        if rust != *j {
            wrong += 1;
            if wrong <= 5 {
                eprintln!(
                    "packet {n} (type {k}, {}):\n  java: {j}\n  rust: {rust}",
                    hex(d)
                );
            }
        }
    }
    let errors = java.iter().filter(|l| **l == "ERROR").count();
    eprintln!(
        "java_parity {name}: {} packets of {} types, {} unreadable by both, {wrong} differ",
        packets.len(),
        by_kind.len(),
        errors
    );
    // every type was tried, and most of each read (so the comparison isn't only of errors)
    for (k, (n, err)) in &by_kind {
        assert!(*err * 2 < *n, "type {k}: {err} of {n} unreadable");
    }
    assert_eq!(wrong, 0);
}

#[test]
fn packets_match_java() {
    let mut r = Rng(0x5eed_f00d_cafe_b0ba);
    let packets: Vec<(u8, Vec<u8>)> = (0..20000).map(|_| packet(&mut r)).collect();
    compare_with_java("first-four", &packets);
}

#[test]
fn more_packets_match_java() {
    let mut r = Rng(0x0dd5_eed5_1234_5678);
    let packets: Vec<(u8, Vec<u8>)> = (0..40000).map(|_| more_packet(&mut r)).collect();
    compare_with_java("more", &packets);
}
