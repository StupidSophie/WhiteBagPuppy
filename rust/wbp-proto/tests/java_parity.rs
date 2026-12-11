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
    }
}

// ------------------------------------------------------------------------------------------------ running the Java
fn java_harness() -> Option<(PathBuf, PathBuf)> {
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

#[test]
fn packets_match_java() {
    let Some((jar, classes)) = java_harness() else {
        return;
    };
    let mut r = Rng(0x5eed_f00d_cafe_b0ba);
    let packets: Vec<(u8, Vec<u8>)> = (0..20000).map(|_| packet(&mut r)).collect();
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("parity/packets.txt");
    let body: String = packets
        .iter()
        .map(|(k, d)| format!("{k} {}\n", hex(d)))
        .collect();
    std::fs::write(&file, body).unwrap();
    let java = run_java(&jar, &classes, &[file.to_str().unwrap()]);
    let java: Vec<&str> = java.lines().collect();
    assert_eq!(java.len(), packets.len());
    let mut wrong = 0;
    for (n, ((k, d), j)) in packets.iter().zip(&java).enumerate() {
        let rust = match Packet::decode_counted(*k, d) {
            Ok((p, used)) => format!("{} used {}/{}", show(&p), used, d.len()),
            Err(_) => "ERROR".into(),
        };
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
        "java_parity: {} packets, {} unreadable by both, {wrong} differ",
        packets.len(),
        errors
    );
    assert_eq!(wrong, 0);
}
