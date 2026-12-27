//! The game logic reads the same as the pup's Java: rarity entries, name tidying, death notices and the UPE upgrade
//! watcher, fed the same made-up inputs (good, broken and odd) through both and compared line by line.
//!
//! Needs `java`, `javac` and the pup's jar (`build/WhiteBagPuppy.jar`, or `WBP_JAR`); without them each test says so
//! and passes.

use std::path::{Path, PathBuf};
use std::process::Command;

use wbp_core::bags::clean_map_name;
use wbp_core::deaths::{clean_killer, clean_name, death_notice, PLAYER_DEATH};
use wbp_core::enchant::{slots, unlocked_slots, Rarity};
use wbp_core::upgrades::{Upgrade, UpgradeWatch};
use wbp_proto::game::Notification;
use wbp_proto::packets::{Stat, StatValue};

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
    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

fn shex(s: &str) -> String {
    format!("s{}", hex(s))
}

/// The Java side, compiled once for all the tests here (they run at the same time: compiling for each one let a test
/// start Java while another was still writing the class file).
fn harness() -> Option<(PathBuf, PathBuf)> {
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
            "core java_parity: skipped (needs javac and the pup's jar at {})",
            jar.display()
        );
        return None;
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("core-parity");
    std::fs::create_dir_all(&out).unwrap();
    let ok = Command::new("javac")
        .args(["-nowarn", "-encoding", "UTF-8", "-cp"])
        .arg(&jar)
        .arg("-d")
        .arg(&out)
        .arg(here.join("../parity/CoreParity.java"))
        .status()
        .unwrap()
        .success();
    assert!(ok, "CoreParity.java didn't compile");
    Some((jar, out))
}

/// Runs a command over these input lines in Java and compares with the Rust's lines.
fn compare(name: &str, input: &[String], rust: &[String]) {
    let Some((jar, classes)) = harness() else {
        return;
    };
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("core-run-{name}"));
    std::fs::create_dir_all(&work).unwrap();
    let file = work.join("input.txt");
    std::fs::write(&file, input.join("\n") + "\n").unwrap();
    let cp = format!(
        "{}{}{}",
        jar.display(),
        if cfg!(windows) { ";" } else { ":" },
        classes.display()
    );
    let o = Command::new("java")
        .current_dir(&work)
        .args([
            "-Djava.awt.headless=true",
            "-Dfile.encoding=UTF-8",
            "-Dstdout.encoding=UTF-8",
            "-cp",
        ])
        .arg(cp)
        .args(["whitebag.CoreParity", name])
        .arg(&file)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let java = String::from_utf8(o.stdout).unwrap();
    let java: Vec<&str> = java.lines().collect();
    assert_eq!(java.len(), rust.len(), "{name}: line counts");
    let mut wrong = 0;
    for (k, (j, r)) in java.iter().zip(rust).enumerate() {
        if j != r {
            wrong += 1;
            if wrong <= 6 {
                eprintln!("{name} line {k}: {}\n  java: {j}\n  rust: {r}", input[k]);
            }
        }
    }
    eprintln!(
        "core java_parity {name}: {} inputs, {wrong} differ",
        input.len()
    );
    assert_eq!(wrong, 0);
}

// ------------------------------------------------------------------------------------------------ rarity entries

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64(b: &[u8], pad: bool) -> String {
    b64_in(b, pad, B64)
}

fn b64_in(b: &[u8], pad: bool, alphabet: &[u8]) -> String {
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                s.push(alphabet[(n >> (18 - 6 * k)) as usize & 63] as char);
            } else if pad {
                s.push('=');
            }
        }
    }
    s
}

fn entry(r: &mut Rng) -> String {
    if r.chance(10) {
        return r
            .pick(&[
                "",
                " ",
                "  \t",
                "=",
                "AAIE",
                "AAIE=",
                "AA==",
                "A",
                "AAIE+/",
                "abc$",
                "é",
                "AAIE AAAA",
            ])
            .to_string();
    }
    // 2.34.67: codes as records (keys, slots, unlocks, rerolls, meters, and ones the pup doesn't know)
    if r.chance(45) {
        let mut b = vec![if r.chance(95) { 0u8 } else { 1 }];
        for _ in 0..r.below(4) {
            let t = [1u8, 2, 2, 3, 4, 5, 6, 0][r.below(8)];
            b.push(t);
            match t {
                1 => {
                    b.push([b'A', b'C', b'S', b'#', 3, 0xC0][r.below(6)]);
                    let n = r.below(4) as u8;
                    b.push(n);
                    for _ in 0..n {
                        b.extend_from_slice(&(r.next() as u16).to_le_bytes());
                    }
                }
                2 => {
                    let n = r.below(6) as u8;
                    b.push(n);
                    for _ in 0..n {
                        let id: i16 = [-1, -2, -3, -4, 17, 0x4642, r.next() as i16][r.below(7)];
                        b.extend_from_slice(&id.to_le_bytes());
                    }
                }
                3 => {
                    let n: i16 = [0, 1, 2, -1][r.below(4)];
                    b.extend_from_slice(&n.to_le_bytes());
                    for _ in 0..n.max(0) {
                        b.extend_from_slice(&(r.next() as u16).to_le_bytes());
                    }
                }
                4 => b.push(r.next() as u8),
                5 => {
                    let n = r.below(3) as u8;
                    b.push(n);
                    for _ in 0..n {
                        b.push(r.next() as u8);
                        b.extend_from_slice(&(r.next() as u16).to_le_bytes());
                    }
                }
                _ => b.push(r.next() as u8),
            }
        }
        if r.chance(10) {
            b.truncate(r.below(b.len() + 1)); // cut short
        }
        let std = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let alphabet: &[u8] = if r.chance(35) { std } else { B64 };
        return b64_in(&b, r.chance(50), alphabet);
    }
    let mut b = if r.chance(90) {
        vec![0u8, 2, 4]
    } else {
        vec![r.below(3) as u8, 2, r.below(6) as u8]
    };
    let n = r.below(7);
    for _ in 0..n {
        let id: i16 = match r.below(6) {
            0 => -1,
            1 => -2,
            2 => -3,
            3 => -(r.below(6) as i16) - 1,
            _ => r.next() as i16,
        };
        b.extend_from_slice(&id.to_le_bytes());
    }
    if r.chance(10) {
        b.push(r.next() as u8); // an odd length
    }
    let mut s = b64(&b, r.chance(50));
    if r.chance(5) {
        s = format!(" {s}\t");
    }
    if r.chance(5) && !s.is_empty() {
        let at = r.below(s.len());
        s.insert(
            at,
            r.pick(&["=", "+", "/", "*", "A"]).chars().next().unwrap(),
        );
    }
    if r.chance(1) {
        s = "A".repeat(4100);
    }
    s
}

#[test]
fn rarity_entries_match_java() {
    let mut r = Rng(0xe1c4_a17e);
    let inputs: Vec<String> = (0..20000).map(|_| entry(&mut r)).collect();
    let rust: Vec<String> = inputs
        .iter()
        .map(|e| {
            let sl = match slots(Some(e)) {
                Some(v) => format!(
                    "[{}]",
                    v.iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None => "null".into(),
            };
            let code = match wbp_core::enchant::read(e) {
                None => "null".to_string(),
                Some(c) => format!(
                    "{} [{}]",
                    if c.grade == '\0' { '-' } else { c.grade },
                    c.key_mods
                        .iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            };
            format!(
                "{} {sl} {} {code}",
                Rarity::of(e).java_name(),
                unlocked_slots(Some(e))
            )
        })
        .collect();
    compare(
        "enchant",
        &inputs.iter().map(|e| hex(e)).collect::<Vec<_>>(),
        &rust,
    );
}

// ------------------------------------------------------------------------------------------------ names

fn name_piece(r: &mut Rng) -> String {
    r.pick(&[
        "",
        " ",
        "Nexus",
        "{s.nexus}",
        "{dungeons.Lair_of_Draconis}",
        "{x}",
        "{}",
        "{a.b.}",
        "{s.ocean_trench}",
        "  {s.vault} ",
        "Sophie,a19d,9a12",
        ",abc",
        "  Sophie  ",
        "ß",
        "{s.ßtraße_émile}",
        "{s.oryx__castle}",
        "Oryx's Sanctuary",
        "{.}",
        "{s.inferno}",
        "s.lord_ruthven",
        "realm.Lord_of_the_Lost_Lands",
        "a.b",
        "1.2",
        "{s.x_y",
        "Ünïcode.name",
        "\t",
    ])
    .to_string()
}

#[test]
fn names_match_java() {
    let mut r = Rng(0x0007_a3e5);
    let mut inputs = Vec::new();
    let mut rust = Vec::new();
    for _ in 0..5000 {
        let mut n = name_piece(&mut r);
        if r.chance(30) {
            n += &name_piece(&mut r);
        }
        let d = name_piece(&mut r);
        inputs.push(format!("{} {}", hex(&n), hex(&d)));
        rust.push(format!(
            "{} {} {}",
            shex(&clean_map_name(&n, &d)),
            shex(&clean_name(&n)),
            shex(&clean_killer(&n))
        ));
    }
    compare("names", &inputs, &rust);
}

// ------------------------------------------------------------------------------------------------ death notices

fn death_message(r: &mut Rng) -> String {
    let names = [
        "Sophie",
        "Kiinguu",
        "Altie,a19d,9a12",
        "",
        " Lead",
        "ÄnnaBé",
        "x",
    ];
    let killers = [
        "Inferno",
        "{s.inferno}",
        "{s.lord_ruthven}",
        "Oryx the Mad God 3",
        "",
        "a.b_c",
        "Ghost of Skuld.",
    ];
    if r.chance(50) {
        // as text
        let ws = |r: &mut Rng| r.pick(&[" ", "  ", "\t", " \n "]).to_string();
        let mut m = String::new();
        if r.chance(20) {
            m += "<b>";
        }
        m += r.pick(&names);
        if r.chance(20) {
            m += "</b>";
        }
        if r.chance(30) {
            m += &format!("{}the {}", ws(r), r.pick(&["Wizard", "Ninja", "great"]));
        }
        m += &ws(r);
        m += r.pick(&[
            "died at level",
            "DIED AT LEVEL",
            "died at  level",
            "died at Level",
        ]);
        m += &ws(r);
        m += r.pick(&["20", "1", "0", "99999999999", "x"]);
        m += r.pick(&[",", "", " ,"]);
        m += &ws(r);
        m += r.pick(&["killed by", "Killed By", "killed  by"]);
        m += &ws(r);
        m += r.pick(&killers);
        m += r.pick(&[".", "", " .", "..", "\r"]);
        if r.chance(10) {
            m = r
                .pick(&[
                    "Someone left",
                    "",
                    "died at level 5 killed by X",
                    "A died at level 5 killed by ",
                ])
                .to_string();
        }
        m
    } else {
        // the game's JSON
        let keys = [
            "player",
            "name",
            "playerName",
            "level",
            "lvl",
            "Level",
            "enemy",
            "killer",
            "killedBy",
            "by",
            "source",
            "k",
            "other",
        ];
        let mut fields = Vec::new();
        for _ in 0..1 + r.below(5) {
            let k = r.pick(&keys);
            let v = match r.below(6) {
                0 => format!("{}", r.below(100)),
                1 => r.pick(&["true", "null", "1.0", "1e2", "-5"]).to_string(),
                2 => format!("{{\"x\":\"{}\"}}", r.pick(&names)),
                3 => format!("\"{}\"", r.pick(&killers)),
                _ => format!("\"{}\"", r.pick(&names)),
            };
            fields.push(format!("\"{k}\":{v}"));
        }
        let comma = if r.chance(50) { "," } else { "" };
        let inner = format!("{{{}{comma}}}", fields.join(","));
        let mut m = if r.chance(70) {
            format!("{{\"k\":\"s.player_died\",\"t\":{inner}{comma}}}")
        } else {
            inner
        };
        if r.chance(10) {
            let mut at = r.below(m.len());
            while !m.is_char_boundary(at) {
                at -= 1;
            }
            m.truncate(at);
        }
        if r.chance(10) {
            m = format!("  {m}\n");
        }
        m
    }
}

#[test]
fn death_notices_match_java() {
    let mut r = Rng(0x000d_ea74);
    let inputs: Vec<String> = (0..6000).map(|_| death_message(&mut r)).collect();
    let rust: Vec<String> = inputs
        .iter()
        .map(|m| {
            let n = Notification {
                effect: PLAYER_DEATH,
                message: Some(m.clone()),
                picture_type: 0x723,
                ..Default::default()
            };
            match death_notice(&n) {
                Some(d) => format!(
                    "{} {} {} {}",
                    shex(&d.name),
                    d.level,
                    shex(&d.killer),
                    d.grave
                ),
                None => "null".into(),
            }
        })
        .collect();
    compare(
        "deaths",
        &inputs.iter().map(|m| hex(m)).collect::<Vec<_>>(),
        &rust,
    );
}

// ------------------------------------------------------------------------------------------------ the upgrade watcher

fn show(ups: &[Upgrade]) -> String {
    let parts: Vec<String> = ups
        .iter()
        .map(|u| {
            format!(
                "{},{},{},{}",
                u.item,
                u.slot,
                u.from.java_name(),
                u.to.java_name()
            )
        })
        .collect();
    format!("[{}]", parts.join(" "))
}

fn rarity_entry(r: &mut Rng) -> String {
    let mut b = vec![0u8, 2, 4];
    let ids: &[i16] = match r.below(9) {
        0 => &[-3, -3, -3, -3],
        1 => &[0x111, -3, -3, -3],
        2 => &[0x111, -1, -3, -3],
        3 => &[0x111, 0x5b1, -3, -3],
        4 => &[0x222, 0x333, -3, -3],
        5 => &[0x111, 0x5b1, 0x77, -3],
        6 => &[0x111, 0x5b1, 0x77, 0x88],
        7 => &[-1, -1, -3, -3],
        _ => return r.pick(&["", "junk", "AAIE"]).to_string(),
    };
    for id in ids {
        b.extend_from_slice(&id.to_le_bytes());
    }
    b64(&b, true)
}

#[test]
fn upgrade_watch_matches_java() {
    let mut r = Rng(0x00b9_7ade);
    let items = [0x1000, 0x2000, 0xc1e, -1, 0];
    let stats_for = [8u8, 9, 10, 11, 12, 19, 131, 138];
    let mut script = Vec::new();
    let mut rust = Vec::new();
    // one watcher for the whole script, as the Java harness has
    let mut w = UpgradeWatch::new();
    for _ in 0..40 {
        script.push("C 1".to_string());
        w.character(1);
        rust.push(String::new());
        let mut now = 0i64;
        for _ in 0..150 {
            now += [0, 50, 200, 700, 2600, 6000][r.below(6)];
            match r.below(20) {
                0 => {
                    script.push("F".into());
                    w.forget();
                    rust.push(String::new());
                }
                1 => {
                    let c = 1 + r.below(2) as i32;
                    script.push(format!("C {c}"));
                    w.character(c);
                    rust.push(String::new());
                }
                2..=5 => {
                    script.push(format!("D {now}"));
                    rust.push(show(&w.due(now)));
                }
                _ => {
                    let mut stats = Vec::new();
                    let mut words = Vec::new();
                    for _ in 0..r.below(3) {
                        let id = stats_for[r.below(stats_for.len())];
                        let item = items[r.below(items.len())];
                        stats.push(Stat {
                            id,
                            value: StatValue::Int(item),
                            extra: 0,
                        });
                        words.push(format!("{id}:{item}"));
                    }
                    if r.chance(60) {
                        let n = r.below(22);
                        let parts: Vec<String> = (0..n).map(|_| rarity_entry(&mut r)).collect();
                        let text = parts.join(",");
                        words.push(format!("80:{}", shex(&text)));
                        stats.push(Stat {
                            id: 80,
                            value: StatValue::Text(text),
                            extra: 0,
                        });
                    }
                    script.push(
                        format!("U {now} {}", words.join(" "))
                            .trim_end()
                            .to_string(),
                    );
                    rust.push(show(&w.update(&stats, now)));
                }
            }
        }
    }
    let made = rust.iter().filter(|l| l.len() > 2).count();
    eprintln!(
        "upgrade script: {} steps, {made} gave upgrades",
        script.len()
    );
    assert!(made > 20, "the script should give some upgrades to compare");
    compare("upgrades", &script, &rust);
}

// ------------------------------------------------------------------------------------------------ proc cooldowns

struct ProcItems;

const PROC_ITEMS: [(i32, &str, i32); 7] = [
    (100, "Protective Matrix", 0),
    (101, "Neo Heavy Protective Matrix (Shiny)", 150),
    (200, "Amulet of Restoration", 0),
    (201, "Amulet of Restoration (Shiny)", 1500),
    (300, "Ring of Paramount Attack", 0),
    (400, "Coral Juice Refinery", 0),
    (401, "Coral Juice Refinery (Shiny)", 20),
];

impl wbp_core::procs::ItemLookup for ProcItems {
    fn name(&self, id: i32) -> String {
        PROC_ITEMS
            .iter()
            .find(|i| i.0 == id)
            .map_or(String::new(), |i| i.1.to_string())
    }
    fn cooldown(&self, id: i32, f: wbp_core::procs::Family) -> i32 {
        f.cooldown(PROC_ITEMS.iter().find(|i| i.0 == id).map_or(0, |i| i.2))
    }
}

fn proc_rows(w: &wbp_core::procs::ProcWatch, now: i64) -> String {
    use wbp_core::procs::{ago, clock, live, short_clock};
    let mut b = format!("seen={} live={}", w.last_seen(), live(w.last_seen(), now));
    for r in w.rows(&ProcItems) {
        b += &format!(
            " | {},{},{},{},{},{},{},{},{:.6},{},{},{}",
            r.item_id,
            r.family.key(),
            shex(&r.name),
            r.proc_at,
            r.until,
            r.total_ms,
            r.left_ms(now),
            r.ready(now),
            r.left_fraction(now),
            clock(r.left_ms(now)),
            short_clock(r.left_ms(now)),
            shex(&ago(now - r.proc_at))
        );
    }
    b
}

fn said(s: &[wbp_core::procs::Signal]) -> String {
    use wbp_core::procs::Signal;
    s.iter()
        .map(|x| match x {
            Signal::Proc(f) => format!("P:{}", f.key()),
            Signal::Ready(f) => format!("R:{}", f.key()),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Proc cooldowns (Java 2.34.50): random play against Java's ProcWatch, through its packet listeners.
#[test]
fn proc_watch_matches_java() {
    use wbp_core::procs::{ProcWatch, DAZED, INVULNERABLE};
    use wbp_proto::packets::{NewTick, Object, ObjectStatus, Pos, Update};
    let mut r = Rng(0x9_0c5);
    let mut script = Vec::new();
    let mut rust = Vec::new();
    let mut w = ProcWatch::new();
    for (id, name, cd) in PROC_ITEMS {
        script.push(format!("I {id} {} {cd}", hex(name)));
        rust.push(String::new());
    }
    let gear_items = [100, 101, 200, 201, 300, 0, -1];
    let conds = [
        0,
        DAZED,
        INVULNERABLE,
        INVULNERABLE | DAZED,
        0x4,
        INVULNERABLE | 0x4,
        -1,
    ];
    let (mut now, mut max_hp, mut cur) = (1_000i64, 1000, 7);
    script.push("K 616363742e31".into()); // acct.1
    w.set_character(Some("acct.1".into()));
    rust.push(String::new());
    for _ in 0..12000 {
        now += if r.chance(92) {
            [0, 40, 100, 200, 300, 600][r.below(6)]
        } else {
            [2100, 9000, 60_000, 200_000, 900_000, 1_800_000][r.below(6)]
        };
        let me = if r.chance(92) {
            cur
        } else {
            [7, 8][r.below(2)]
        };
        let mut stats = Vec::new();
        let mut words = Vec::new();
        let mut stat = |id: u8, v: i32, words: &mut Vec<String>| {
            stats.push(Stat {
                id,
                value: StatValue::Int(v),
                extra: 0,
            });
            words.push(format!("{id}:{v}"));
        };
        let roll = r.below(100);
        if roll < 50 || (55..70).contains(&roll) {
            // stats about you: gear now and then, HP often, conditions often
            if r.chance(6) {
                for slot in 8u8..12 {
                    if r.chance(50) {
                        stat(slot, gear_items[r.below(gear_items.len())], &mut words);
                    }
                }
            }
            if r.chance(10) {
                max_hp = [600, 800, 1000, 1400][r.below(4)];
                stat(0, max_hp, &mut words);
            }
            if r.chance(60) {
                let pct = [1.0, 0.9, 0.6, 0.52, 0.5, 0.45, 0.3, 0.21, 0.2, 0.1, 0.05][r.below(11)];
                stat(1, (max_hp as f64 * pct) as i32, &mut words);
            }
            if r.chance(55) {
                let c = if r.chance(70) {
                    [0, INVULNERABLE | DAZED, INVULNERABLE][r.below(3)]
                } else {
                    conds[r.below(conds.len())]
                };
                stat(29, c, &mut words);
            }
            if r.chance(8) {
                // the inventory and backpack: where a refinery can be
                let slot = [12u8, 15, 19, 127, 131, 138, 146][r.below(7)];
                stat(slot, [400, 401, 300, -1, 0][r.below(5)], &mut words);
            }
        }
        let status = ObjectStatus {
            id: me,
            pos: Pos::default(),
            stats: stats.clone(),
        };
        let (line, out) = match roll {
            0..=49 => (
                format!("T {now} {me} {}", words.join(" ")),
                said(&w.new_tick(
                    &NewTick {
                        tick_id: 0,
                        tick_time: 0,
                        server_real_time_ms: 0,
                        server_last_rtt_ms: 0,
                        statuses: vec![status],
                    },
                    now,
                    &ProcItems,
                )),
            ),
            50..=54 => (
                format!("T {now} -"),
                said(&w.new_tick(
                    &NewTick {
                        tick_id: 0,
                        tick_time: 0,
                        server_real_time_ms: 0,
                        server_last_rtt_ms: 0,
                        statuses: vec![],
                    },
                    now,
                    &ProcItems,
                )),
            ),
            55..=69 => (
                format!("U {now} {me} {}", words.join(" ")),
                said(&w.update(
                    &Update {
                        pos: Pos::default(),
                        level_type: 0,
                        tiles: vec![],
                        new_objects: vec![Object { kind: 782, status }],
                        drops: vec![],
                    },
                    now,
                    &ProcItems,
                )),
            ),
            70..=73 => {
                let id = [7, 8][r.below(2)];
                cur = id;
                w.create_success(id);
                (format!("C {id}"), String::new())
            }
            74..=75 => {
                w.area_changed();
                ("M".to_string(), String::new())
            }
            77..=79 => {
                let id = [400, 401, 300, 0][r.below(4)];
                w.used(id, now, &ProcItems);
                (format!("X {now} {id}"), String::new())
            }
            76 => {
                let c = ["acct.1", "acct.1", "acct.2", ""][r.below(4)];
                w.set_character(Some(c.to_string()));
                let k = if c.is_empty() {
                    "-".to_string()
                } else {
                    hex(c)
                };
                (format!("K {k}"), String::new())
            }
            _ => (format!("R {now}"), proc_rows(&w, now)),
        };
        script.push(line.trim_end().to_string());
        rust.push(out);
    }
    let procs = rust.iter().filter(|l| l.contains("P:")).count();
    let readies = rust.iter().filter(|l| l.contains("R:")).count();
    let running = rust.iter().filter(|l| l.contains(",false,")).count();
    eprintln!(
        "proc script: {} steps, {procs} procs, {readies} ready again, {running} rows counting down",
        script.len()
    );
    assert!(
        procs > 20 && readies > 5 && running > 20,
        "the script should exercise it"
    );
    compare("procs", &script, &rust);
}
