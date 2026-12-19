//! Item names and badges match White Bag Puppy's Java (`ItemInfo.of`), for the items in `tests/data/xml`: tiers in
//! labels or only in the XML, UT/ST/Legendary, potions and treats, keys, shards, materials, text keys as names,
//! the Beehemoth armours, and ids the files don't have.
//!
//! Needs `java`, `javac` and the pup's jar (`build/WhiteBagPuppy.jar`, or `WBP_JAR`); without them the test says
//! so and passes. Set `WBP_GAME_XML` to a folder of the game's XML (the Java pup's `assets/xml`) to compare every
//! item in the game too.

use std::path::{Path, PathBuf};
use std::process::Command;

use wbp_items::Items;

/// Ids that aren't items in the fixture: a bag, a monster, and ones the files don't have.
const EXTRA: [i32; 4] = [1292, 0x701, 99999, -1];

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
            "items java_parity: skipped (needs javac and the pup's jar at {})",
            jar.display()
        );
        return None;
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("item-parity");
    std::fs::create_dir_all(&out).unwrap();
    let ok = Command::new("javac")
        .args(["-nowarn", "-encoding", "UTF-8", "-cp"])
        .arg(&jar)
        .arg("-d")
        .arg(&out)
        .arg(here.join("../parity/ItemParity.java"))
        .status()
        .unwrap()
        .success();
    assert!(ok, "ItemParity.java didn't compile");
    Some((jar, out))
}

/// The Java's lines for the XML in `xml_dir`, run in a fresh folder holding a copy of it as assets/xml.
fn java(jar: &Path, classes: &Path, xml_dir: &Path, name: &str) -> String {
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("item-run-{name}"));
    let _ = std::fs::remove_dir_all(&work);
    let xml = work.join("assets/xml");
    std::fs::create_dir_all(&xml).unwrap();
    for e in std::fs::read_dir(xml_dir).unwrap().flatten() {
        std::fs::copy(e.path(), xml.join(e.file_name())).unwrap();
    }
    let cp = format!(
        "{}{}{}",
        jar.display(),
        if cfg!(windows) { ";" } else { ":" },
        classes.display()
    );
    let o = Command::new("java")
        .current_dir(&work)
        .args([
            "-Xmx1g",
            "-Djava.awt.headless=true",
            "-Dfile.encoding=UTF-8",
            "-Dstdout.encoding=UTF-8",
        ])
        .arg("-cp")
        .arg(cp)
        .arg("whitebag.ItemParity")
        .args(EXTRA.iter().map(|i| i.to_string()))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

fn rust(items: &Items) -> String {
    let mut ids = items.item_ids();
    ids.extend(EXTRA);
    ids.sort_unstable();
    ids.dedup();
    let mut out = String::new();
    for id in ids {
        let i = items.info(id);
        let cd = items.object(id).map_or(0, |o| o.longest_cooldown);
        out += &format!(
            "{id}\t{}\t{}\t{:06X}\t{cd}\n",
            i.name,
            i.badge,
            i.rarity.rgb()
        );
    }
    out
}

fn compare(java: &str, rust: &str) {
    let (j, r): (Vec<_>, Vec<_>) = (java.lines().collect(), rust.lines().collect());
    let diffs: Vec<String> = j
        .iter()
        .zip(&r)
        .filter(|(a, b)| a != b)
        .take(30)
        .map(|(a, b)| format!("  java: {a}\n  rust: {b}"))
        .collect();
    assert!(
        diffs.is_empty() && j.len() == r.len(),
        "{} lines from Java, {} from Rust; differences:\n{}",
        j.len(),
        r.len(),
        diffs.join("\n")
    );
}

#[test]
fn names_and_badges_match_java() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/xml");
    let items = Items::from_xml_dir(&dir).unwrap();
    let r = rust(&items);
    // a few that matter, whether or not Java is here
    assert!(r.contains("3101\tDemon Lord's Skull\tUT\tB98CFF\t"));
    assert!(r.contains("2579\tStaff of the Cosmic Whole\tT12\t7DB7FF\t"));
    assert!(r.contains("99999\tItem #99999\t\t"));
    let Some((jar, classes)) = harness() else {
        return;
    };
    compare(&java(&jar, &classes, &dir, "fixture"), &r);
}

#[test]
fn whole_game_matches_java() {
    let Some(dir) = std::env::var_os("WBP_GAME_XML").map(PathBuf::from) else {
        eprintln!(
            "items whole_game_matches_java: skipped (set WBP_GAME_XML to the game's XML folder)"
        );
        return;
    };
    let Some((jar, classes)) = harness() else {
        return;
    };
    let items = Items::from_xml_dir(&dir).unwrap();
    compare(&java(&jar, &classes, &dir, "game"), &rust(&items));
}

/// The longest cooldown, for proc timers (Java 2.34.50): what each made-up proc item gives.
#[test]
fn proc_cooldowns() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/xml");
    let items = Items::from_xml_dir(&dir).unwrap();
    let cd = |id: i32| items.object(id).unwrap().longest_cooldown;
    assert_eq!(cd(0x7a01), 180, "an attribute on a child");
    assert_eq!(cd(0x7a02), 1800, "a <Cooldown> deep inside");
    assert_eq!(
        cd(0x7a03),
        150,
        "milliseconds, and a <Cooldown> with an element inside doesn't count"
    );
    assert_eq!(
        cd(0x7a04),
        75,
        "the object's own, CDATA, any case, and silly numbers left out"
    );
    assert_eq!(
        cd(0x7a05),
        7,
        "7200500 is past 7200 s even as milliseconds; 6.5 rounds up"
    );
    assert_eq!(cd(0x7a06), 0);
}
