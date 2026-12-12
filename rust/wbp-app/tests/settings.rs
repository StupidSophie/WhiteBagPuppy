//! The settings file against Java's `Properties`, as the pup reads and writes `whitebag-notifier.properties`
//! (`parity/PropsParity.java`): 3,000 made-up files (comments, continued lines, every separator, escapes good and
//! broken, Latin-1, UTF-8 and UTF-16 with their marks) read by both, and 1,500 sets of settings written by both, byte
//! for byte apart from the date line.
//!
//! Needs `java` and `javac` (not the pup's jar); without them it says so and passes. The rest runs anyway.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use wbp_app::settings::{self, Settings};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, pct: usize) -> bool {
        self.below(100) < pct
    }
}

fn hex(s: &str) -> String {
    if s.is_empty() {
        return "-".into();
    }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

/// A bit of a line in a settings file, escapes and all.
const BITS: &[&str] = &[
    "a",
    "b",
    "k",
    "Z",
    "0",
    "9",
    ".",
    "_",
    "-",
    " ",
    " ",
    "\t",
    "\x0c",
    "=",
    ":",
    "#",
    "!",
    "\\",
    "\\\\",
    "\\u00E9",
    "\\u263a",
    "\\uD83D\\uDE00",
    "\\t",
    "\\n",
    "\\r",
    "\\f",
    "\\ ",
    "\\=",
    "\\:",
    "\\#",
    "\\x",
    "é",
    "ÿ",
    "☃",
    "😀",
    "\u{e000}",
    "\x00",
    "\x7f",
    "webhook.url",
    "https://discord.com/api/webhooks/1/x",
];

fn bits(r: &mut Rng, n: usize, out: &mut String) {
    for _ in 0..r.below(n) {
        if r.chance(1) {
            // a broken \u escape
            out.push_str(["\\u12", "\\uZZZZ", "\\u", "\\u0g00"][r.below(4)]);
        } else {
            out.push_str(BITS[r.below(BITS.len())]);
        }
    }
}

/// A made-up settings file's text.
fn file_text(r: &mut Rng) -> String {
    let mut t = String::new();
    for _ in 0..r.below(8) + 1 {
        match r.below(12) {
            0 => t.push_str(["# a comment", "!bang", "  # indented \\", "#"][r.below(4)]),
            1 => t.push_str(["", "   ", "\t\x0c "][r.below(3)]),
            _ => {
                if r.chance(20) {
                    t.push_str([" ", "\t", "  \x0c"][r.below(3)]);
                }
                bits(r, 6, &mut t);
                t.push_str(["=", ":", " ", "\t", " = ", "::", " : ", "", "=="][r.below(9)]);
                bits(r, 10, &mut t);
            }
        }
        t.push_str(
            [
                "\n", "\n", "\r\n", "\r", "\\\n", "\\\r\n", "\\\\\n", "\\\n   ", "\\\n\n",
                "\\\n#c\n",
            ][r.below(10)],
        );
    }
    if r.chance(10) {
        t.push('\\'); // a continuation at the very end
    }
    t
}

/// The file's bytes: Latin-1 (most), or UTF-8 or UTF-16 with a byte-order mark.
fn file_bytes(r: &mut Rng, t: &str) -> Vec<u8> {
    match r.below(10) {
        0 | 1 => {
            let mut b = vec![0xEF, 0xBB, 0xBF];
            b.extend_from_slice(t.as_bytes());
            b
        }
        2 | 3 => {
            let le = r.chance(50);
            let mut b = if le {
                vec![0xFF, 0xFE]
            } else {
                vec![0xFE, 0xFF]
            };
            for u in t.encode_utf16() {
                b.extend_from_slice(&if le { u.to_le_bytes() } else { u.to_be_bytes() });
            }
            if r.chance(10) {
                b.push(0x41); // half a character
            }
            b
        }
        _ => t
            .chars()
            .map(|c| if (c as u32) < 256 { c as u8 } else { b'?' })
            .chain((0..r.below(3)).map(|_| 0x80 + r.below(128) as u8))
            .collect(),
    }
}

/// Some made-up settings.
fn some_settings(r: &mut Rng) -> BTreeMap<String, String> {
    const CHARS: &[&str] = &[
        "a", "Z", "0", ".", " ", "\t", "\n", "\r", "\x0c", "=", ":", "#", "!", "\\", "é", "ÿ", "☃",
        "😀", "\u{e000}", "\u{1}", "\x7f", "~", ">", "<", "\"",
    ];
    let word = |r: &mut Rng| {
        let mut s = String::new();
        for _ in 0..r.below(7) {
            s.push_str(CHARS[r.below(CHARS.len())]);
        }
        s
    };
    let mut m = BTreeMap::new();
    for _ in 0..r.below(12) {
        let k = word(r);
        let v = word(r);
        m.insert(k, v);
    }
    // the pup's own, so real ones are in there too
    if r.chance(50) {
        m.insert(
            "webhook.url".into(),
            "https://discord.com/api/webhooks/1/abc".into(),
        );
        m.insert("bag.white".into(), "true".into());
        m.insert("contest.items".into(), "Pirate King's Cutlass (UT)".into());
    }
    m
}

fn java(mode: &str, dir: &Path) -> Option<String> {
    let classes = Path::new(env!("CARGO_TARGET_TMPDIR")).join("props-parity");
    if Command::new("javac").arg("-version").output().is_err() {
        eprintln!("settings java parity: skipped (needs javac)");
        return None;
    }
    std::fs::create_dir_all(&classes).unwrap();
    let ok = Command::new("javac")
        .args(["-nowarn", "-encoding", "UTF-8", "-d"])
        .arg(&classes)
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/PropsParity.java"))
        .status()
        .unwrap()
        .success();
    assert!(ok, "PropsParity.java didn't compile");
    let o = Command::new("java")
        .arg("-cp")
        .arg(&classes)
        .arg("PropsParity")
        .arg(mode)
        .arg(dir)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    Some(String::from_utf8(o.stdout).unwrap())
}

fn folder(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Java's order for strings: by UTF-16 unit.
fn java_order(m: &BTreeMap<String, String>) -> Vec<(&String, &String)> {
    let mut v: Vec<_> = m.iter().collect();
    v.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    v
}

fn compare(what: &str, ours: &str, theirs: &str) {
    if ours == theirs {
        return;
    }
    let (a, b): (Vec<_>, Vec<_>) = (ours.lines().collect(), theirs.lines().collect());
    let k = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    panic!(
        "{what} differ from Java at line {k}:\n  rust: {}\n  java: {}",
        a.get(k).unwrap_or(&"(end)"),
        b.get(k).unwrap_or(&"(end)")
    );
}

#[test]
fn reading_matches_java() {
    let dir = folder("props-load");
    let mut r = Rng(0x5e77_1265);
    let mut ours = String::new();
    for n in 0..3000 {
        let text = file_text(&mut r);
        let bytes = file_bytes(&mut r, &text);
        let file = dir.join(format!("case-{n}.bin"));
        std::fs::write(&file, &bytes).unwrap();
        let (s, problem) = Settings::load(&file);
        ours += &format!("case case-{n}.bin\n");
        for (k, v) in java_order(&s.map) {
            ours += &format!("{} {}\n", hex(k), hex(v));
        }
        if let Some(p) = problem {
            // "couldn't read all of <file>: <why>"
            ours += &format!("error {}\n", p.rsplit(": ").next().unwrap());
        }
    }
    if let Some(theirs) = java("load", &dir) {
        compare("settings read", &ours, &theirs);
    }
}

#[test]
fn writing_matches_java() {
    let dir = folder("props-store");
    let mut r = Rng(0x0057_04e5);
    let mut ours = String::new();
    for n in 0..1500 {
        let m = some_settings(&mut r);
        let list: String = m
            .iter()
            .map(|(k, v)| format!("{}\t{}\n", hex(k), hex(v)))
            .collect();
        std::fs::write(dir.join(format!("case-{n}.txt")), list).unwrap();
        let b = settings::store(&m, Some(settings::COMMENT), "DATE", settings::NEWLINE);
        let date_line = format!("#DATE{}", settings::NEWLINE);
        let text: String = b.iter().map(|&c| c as char).collect();
        let text = text.replacen(&date_line, "", 1);
        let h: String = text.chars().map(|c| format!("{:02x}", c as u32)).collect();
        ours += &format!("case case-{n}.txt {h}\n");
        // and it reads back as written
        assert_eq!(settings::parse(&settings::decode(&b)).0, m);
    }
    if let Some(theirs) = java("store", &dir) {
        compare("settings written", &ours, &theirs);
    }
}

#[test]
fn the_date_line_is_javas() {
    assert_eq!(settings::java_date(0), "Thu Jan 01 00:00:00 UTC 1970");
    assert_eq!(
        settings::java_date(1_797_102_180),
        "Sat Dec 12 19:03:00 UTC 2026"
    );
    assert_eq!(
        settings::java_date(951_782_400),
        "Tue Feb 29 00:00:00 UTC 2000"
    );
}

#[test]
fn settings_keep_every_key_and_read_as_java_does() {
    let dir = folder("props-file");
    let file = dir.join(settings::FILE);
    // as the Java pup leaves it, with a key the Rust pup doesn't use
    std::fs::write(
        &file,
        "#White Bag Notifier settings (keep your webhook URL private)\r\n#Sun Dec 13 06:13:13 AEDT 2026\r\n\
         bag.white=true\r\nping.userId=123\r\nrecap.mode=weekly\r\nwebhook.url=https\\://discord.com/api/webhooks/1/x\r\n",
    )
    .unwrap();
    let (mut s, problem) = Settings::load(&file);
    assert_eq!(problem, None);
    assert_eq!(
        s.get("webhook.url"),
        Some("https://discord.com/api/webhooks/1/x")
    );
    assert!(s.flag("bag.white", false));
    assert!(s.flag("deaths.on", true), "missing: the default");
    s.set("theme.dark", "TRUE");
    assert!(s.flag("theme.dark", false), "parseBoolean ignores case");
    s.set("note", "snowman ☃ and 😀");
    s.save().unwrap();
    let (again, _) = Settings::load(&file);
    assert_eq!(again.map, s.map);
    assert_eq!(again.get("recap.mode"), Some("weekly"));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("note=snowman \\u2603 and \\uD83D\\uDE00"),
        "{text}"
    );
    // no file yet: no settings, and nothing wrong
    let (none, problem) = Settings::load(&dir.join("nothing.properties"));
    assert!(none.map.is_empty() && problem.is_none());
}
