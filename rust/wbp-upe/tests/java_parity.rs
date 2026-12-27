//! The UPE contest against the pup's Java (`Contest`): the same script of picks, bags, crafts, upgrades, reloads and
//! old run files through both, compared step by step, the run file included (timestamps masked).
//!
//! Needs `java`, `javac` and the pup's jar (`build/WhiteBagPuppy.jar`, or `WBP_JAR`); without them it says so and
//! passes. Also the pup's own `upeTierFixes` test.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use regex::Regex;
use wbp_core::bags::{BagDrop, BagKind};
use wbp_core::enchant::Rarity as Enchant;
use wbp_items::Items;
use wbp_upe::contest::{blueprint_lines, chest_lines, shard_lines, Contest, It, Props, TIER_FIXES};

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

fn hexo(s: Option<&str>) -> String {
    s.map_or("-".into(), hex)
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/xml")
}

const ITEMS: [i32; 31] = [
    0x1001, 0x1002, 0x1003, 0x1004, 0x1005, 0x1006, 0x1007, 0x1008, 0x1009, 0x100a, 0x100b, 0x100c,
    0x100d, 0x100e, 0x100f, 0x1010, 0x1011, 0x1012, 0x1013, 0x1014, 0x1015, 0x1016, 0x1017, 0x1018,
    0x1019, 0x101a, 0x101b, 0x101c, 0x101d, 0x101e, 0x9999,
];

fn enchant(r: &mut Rng) -> Enchant {
    Enchant::ALL[if r.chance(55) { 0 } else { r.below(5) }]
}

fn items_spec(list: &[(i32, Enchant)]) -> String {
    list.iter()
        .map(|(id, e)| format!("{id}:{}", e.java_name()))
        .collect::<Vec<_>>()
        .join(",")
}

/// Runs one script step on the Rust side, giving the line the Java harness prints for it.
struct Runner {
    items: Arc<Items>,
    file: PathBuf,
    props: Props,
    c: Option<Contest>,
    last: Option<(Vec<wbp_upe::Score>, BagDrop)>,
}

impl Runner {
    fn c(&mut self) -> &mut Contest {
        self.c.as_mut().unwrap()
    }

    fn step(&mut self, s: &str) -> String {
        let p: Vec<&str> = s.split(' ').collect();
        let unhex = |h: &str| -> Option<String> {
            if h == "-" {
                return None;
            }
            let b: Vec<u8> = (0..h.len() / 2)
                .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
                .collect();
            Some(String::from_utf8(b).unwrap())
        };
        let it = |items: &Items, spec: &str| {
            let f: Vec<&str> = spec.split(':').collect();
            let e = Enchant::ALL
                .into_iter()
                .find(|e| e.java_name() == f[1])
                .unwrap();
            It::of(items, f[0].parse().unwrap(), e)
        };
        let list = |spec: &str| -> Vec<(i32, Enchant)> {
            if spec.is_empty() {
                return vec![];
            }
            spec.split(',')
                .map(|x| {
                    let f: Vec<&str> = x.split(':').collect();
                    (
                        f[0].parse().unwrap(),
                        Enchant::ALL
                            .into_iter()
                            .find(|e| e.java_name() == f[1])
                            .unwrap(),
                    )
                })
                .collect()
        };
        match p[0] {
            "prop" => {
                let target = match self.c.as_mut() {
                    Some(c) => &mut c.p,
                    None => &mut self.props,
                };
                match unhex(p[2]) {
                    Some(v) => target.insert(p[1].into(), v),
                    None => target.remove(p[1]),
                };
                String::new()
            }
            "new" => {
                let props = self
                    .c
                    .as_ref()
                    .map(|c| c.p.clone())
                    .unwrap_or_else(|| self.props.clone());
                self.c = Some(Contest::new(props, &self.file, self.items.clone()));
                String::new()
            }
            "fixes" => {
                // what the file says scored last, before the fixes write their rows: as a fresh contest reads it
                let before: Vec<String> = std::fs::read_to_string(&self.file)
                    .unwrap_or_default()
                    .lines()
                    .map(String::from)
                    .collect();
                let fresh = self.c().last.is_empty();
                let (a, b) = (self.c().load_fix(), self.c().load_reskin_fix());
                if fresh {
                    let from_file = self.c().last_in_file(&before);
                    assert_eq!(from_file, self.c().last, "last_of");
                }
                format!("{a} {b} {}", self.c().total())
            }
            "pick" => {
                let (acc, name, cls) = (
                    unhex(p[1]).unwrap(),
                    unhex(p[3]).unwrap(),
                    unhex(p[4]).unwrap(),
                );
                self.c().pick(&acc, p[2].parse().unwrap(), &name, &cls);
                self.c().who()
            }
            "score" => {
                let kind = BagKind::by_object_type(p[2].parse().unwrap()).unwrap();
                let map = unhex(p[1]).unwrap();
                let drop =
                    BagDrop::with_items(p[3].parse().unwrap(), kind, &map, "", 0, &list(p[6]));
                let boss = unhex(p[4]);
                let scores = self
                    .c()
                    .score(&drop, boss.as_deref(), p[5].parse().unwrap());
                let out = scores
                    .iter()
                    .map(|x| {
                        format!(
                            "{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                            x.kind,
                            x.tier,
                            x.base,
                            x.bonus,
                            hex(&x.bonus_why),
                            x.points,
                            x.place,
                            hex(&x.place_why),
                            x.extra,
                            x.modifier,
                            hex(&x.mod_name),
                            x.shiny,
                            hex(&x.up_why),
                            hex(&x.line())
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(";");
                self.last = Some((scores, drop));
                out
            }
            "add" => {
                let (scores, drop) = self.last.clone().unwrap();
                self.c().add(&scores, &drop);
                let c = self.c();
                format!("{} {} {}", c.total(), c.items_counted(), hex(&c.last))
            }
            "counted" => {
                let drop = self.last.as_ref().unwrap().1.clone();
                self.c().already_counted(&drop).to_string()
            }
            "craft" => {
                let item = it(&self.items, p[1]);
                let line = self.c().craft(&item, p[2].parse().unwrap(), p[3] == "1");
                let c = self.c();
                format!(
                    "{} {} {}",
                    hexo(line.as_deref()),
                    c.total(),
                    c.items_counted()
                )
            }
            "upgrade" => {
                let item = it(&self.items, &format!("{}:NONE", p[1]));
                let to = Enchant::ALL
                    .into_iter()
                    .find(|e| e.java_name() == p[3])
                    .unwrap();
                let line = self.c().upgrade(&item, p[2].parse().unwrap(), to);
                format!("{} {}", hexo(line.as_deref()), self.c().total())
            }
            "died" => {
                let k = unhex(p[1]).unwrap();
                self.c().died(&k);
                String::new()
            }
            "note" => hex(&self.c().bag_note(p[1].parse().unwrap())),
            "summary" => hex(&self.c().summary_json(p[1] == "1", p[2] == "1")),
            "zero" => {
                let drop = BagDrop::with_items(1, BagKind::White, "", "", 0, &list(p[1]));
                let c = self.c();
                format!(
                    "{} {} {}",
                    hex(&blueprint_lines(&c.blueprints(&drop))),
                    hex(&chest_lines(&c.chests(&drop))),
                    hex(&shard_lines(&c.shards(&drop)))
                )
            }
            "info" => {
                let item = it(&self.items, p[1]);
                let class: i32 = p[2].parse().unwrap();
                let c = self.c();
                let key = c.score_key(&item);
                format!(
                    "{} {} {} {} {} {}",
                    c.counts(&item),
                    hex(&key),
                    c.tier(item.id),
                    c.game_tier(item.id),
                    c.can_equip(class, item.id),
                    c.tiered_reskin(&item)
                )
            }
            "raw" => {
                use std::io::Write;
                let mut f = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.file)
                    .unwrap();
                writeln!(f, "{}", unhex(p[1]).unwrap()).unwrap();
                String::new()
            }
            "file" => {
                let t = Regex::new(r"^\d+\|").unwrap();
                let at = Regex::new(r"#\d{9,}\|").unwrap();
                let hd = Regex::new(r" started .* ==$").unwrap();
                let mut lines: Vec<String> = std::fs::read_to_string(&self.file)
                    .unwrap_or_default()
                    .lines()
                    .map(|l| {
                        let l = t.replace(l, "T|");
                        let l = at.replace_all(&l, "#T|");
                        hd.replace(&l, " started D ==").into_owned()
                    })
                    .collect();
                lines.sort();
                hex(&lines.join("\n"))
            }
            "props" => {
                let c = self.c();
                format!(
                    "{} {} {} {} {}",
                    c.total(),
                    c.items_counted(),
                    c.char_id(),
                    hexo(c.p.get("contest.diedTo").map(String::as_str)),
                    hex(&c.last)
                )
            }
            _ => "?".into(),
        }
    }
}

/// A random run: settings, a pick, then bags, crafts, upgrades, reloads and checks.
fn run_script(r: &mut Rng, s: &mut Vec<String>, n: usize, pool: &[i32]) {
    let maps = [
        "Oryx's Sanctuary",
        "Moonlight Village",
        "The Shatters",
        "Nexus",
        "Lost Halls",
        "",
    ];
    let bosses = ["Kitsune Umi", "Umi Goddess of Revelry", "Thessal", "-"];
    let classes = ["782", "768", "-1", "2457"];
    if r.chance(40) {
        let (k, v) = [
            ("contest.points.tier4", "12"),
            ("contest.points.shiny", "6"),
            ("contest.points.whiteFrom", "Lost Halls=2; The Shatters=9"),
            (
                "contest.points.itemBonus",
                "Staff of Tiers=3; Neo Laser Rifle=7",
            ),
            ("contest.tiers", "Plain UT Ring=4; Low Wand=x"),
            ("contest.points.st", " 8 "),
            ("contest.points.soulFireCraft", "6"),
            ("contest.points.neoGear", "bad"),
        ][r.below(8)];
        s.push(format!("prop {k} {}", hex(v)));
    }
    s.push("new".into());
    let (name, cls) = (
        ["Sophie", "Kiinguu", ""][r.below(3)],
        ["Wizard", "Rogue", ""][r.below(3)],
    );
    s.push(format!(
        "pick {} {} {} {}",
        hex("acc1"),
        7 + n,
        hex(name),
        hex(cls)
    ));
    // items scored so far: only those can be upgraded
    let mut scored: Vec<i32> = Vec::new();
    for _ in 0..40 {
        match r.below(20) {
            0..=9 => {
                let most = if r.chance(8) { 12 } else { 4 };
                let k = r.below(most) + 1;
                let list: Vec<(i32, Enchant)> = (0..k)
                    .map(|_| (pool[r.below(pool.len())], enchant(r)))
                    .collect();
                scored.extend(list.iter().map(|(id, _)| *id));
                let kind = [1292, 1296, 1291, 1708, 1294][r.below(5)];
                let map = hex(r.pick(&maps));
                let id = r.below(500);
                let boss = match r.pick(&bosses) {
                    "-" => "-".to_string(),
                    b => hex(b),
                };
                let class = r.pick(&classes);
                s.push(format!(
                    "score {map} {kind} {id} {boss} {class} {}",
                    items_spec(&list)
                ));
                if r.chance(85) {
                    s.push("add".into());
                }
                if r.chance(20) {
                    s.push("counted".into());
                }
            }
            10 | 11 => {
                let (id, e, c, soul) = (
                    pool[r.below(pool.len())],
                    enchant(r).java_name(),
                    r.pick(&classes),
                    r.below(2),
                );
                s.push(format!("craft {id}:{e} {c} {soul}"));
            }
            12 | 13 => {
                // mostly an item scored earlier, going up to a real rarity
                let id = if !scored.is_empty() && r.chance(80) {
                    scored[r.below(scored.len())]
                } else {
                    pool[r.below(pool.len())]
                };
                let (c, e) = (r.pick(&classes), Enchant::ALL[1 + r.below(4)].java_name());
                s.push(format!("upgrade {id} {c} {e}"));
            }
            14 => s.push(format!("note {}", r.below(30))),
            15 => s.push(format!("summary {} {}", r.below(2), r.below(2))),
            16 => {
                let list: Vec<(i32, Enchant)> = (0..1 + r.below(5))
                    .map(|_| (pool[r.below(pool.len())], Enchant::None))
                    .collect();
                s.push(format!("zero {}", items_spec(&list)));
            }
            17 => {
                let (id, e, c) = (
                    pool[r.below(pool.len())],
                    enchant(r).java_name(),
                    r.pick(&classes),
                );
                s.push(format!("info {id}:{e} {c}"));
            }
            18 => {
                s.push("new".into()); // the pup restarted mid-run
                s.push("fixes".into());
            }
            _ => s.push("props".into()),
        }
    }
    if r.chance(50) {
        s.push(format!("died {}", hex("Oryx the Mad God 3")));
        s.push("summary 1 1".into());
    }
    s.push("props".into());
    s.push("file".into());
}

/// A run file in older pups' shapes, then loaded: the make-up and reskin fixes.
fn old_file(r: &mut Rng, s: &mut Vec<String>) {
    let now = 1_765_000_000i64;
    let rows: Vec<String> = vec![
        // no why (8 fields): a tier fixed since, a UT scored 0 before no-tier UTs counted, STs at the old flat points
        format!("{now}|{}|Esben's Wedding Ring|3|0|7|Nexus|k#7#7,", 0x1007),
        format!("{now}|{}|Plain UT Ring|0|0|0|Nexus|k#8#8,", 0x1003),
        format!("{now}|{}|Boundless Vessel|-1|0|7|Nexus|k#9#9,", 0x100a),
        format!("{now}|{}|Boundless Vessel|-1|0|9|The Shatters|k#10#10,", 0x100a),
        // with a why, no modification fields: the shiny in the why
        format!("{now}|{}|Staff of Tiers|4|2|12|Nexus|k#1#1,|staff of tiers|rare", 0x1001),
        format!("{now}|{}|Staff of Tiers Shiny|4|6|2|Nexus|k#2#2,|staff of tiers|rare + shiny", 0x100b),
        // an item and its reskin saved under two keys
        format!("{now}|{}|Ancient Stone Sword|3|0|7|Nexus|k#3#3,|ancient stone sword||0|0", 0x1012),
        format!("{now}|{}|Acidic Slasher|3|1|8|Nexus|k#4#4,|acidic slasher|uncommon|1|0", 0x1013),
        // a reskin of tiered gear that once counted
        format!("{now}|{}|Advent Seal|0|0|7|Nexus|k#5#5,|advent seal||0|0", 0x1014),
        // crafts: an old Soul Fire line (worth 2 back then) and a newer one
        format!("{now}|{}|Low Wand (forged)|0|2|2|The Forge|forge#1#1|forged:low wand|forged with Concentrated Soul Fire", 0x1005),
        format!("{now}|{}|Low Wand (forged)|0|5|3|The Forge|forge#1#2|forged:low wand|forged with Concentrated Soul Fire|5|0", 0x1005),
        // fix lines already written, and a merge line
        format!("{now}|{}|Plain UT Ring|0|0|3|Nexus|k#2#2,|plain ut ring|{}|0|0", 0x1003, wbp_upe::contest::FIX),
        format!("{now}|{}|Acidic Slasher|3|0|-1|Nexus|k#4#4,|ancient stone sword|{}|0|0", 0x1013, wbp_upe::contest::RESKIN_FIX),
        format!("{now}|{}|Dagger of Tiers|5|0|15|Nexus|k#6#6,|dagger of tiers|{}|0|0", 0x1002, wbp_upe::contest::MERGE_FIX),
        // the oldest shape (7 fields), with nothing owed
        format!("{now}|{}|Oryx Thing|5|0|15|Nexus", 0x1004),
    ];
    let mut chosen: Vec<&String> = rows.iter().filter(|_| r.chance(75)).collect();
    if r.chance(50) {
        // the run started after the first few
        let header = "== Wizard Sophie #7 started Sat Dec 12 21:34:05 AEDT 2026 ==".to_string();
        let at = r.below(chosen.len() + 1);
        s.push(format!(
            "prop contest.total {}",
            hex(&(r.below(200) + 50).to_string())
        ));
        for (k, row) in chosen.iter().enumerate() {
            if k == at {
                s.push(format!("raw {}", hex(&header)));
            }
            s.push(format!("raw {}", hex(row)));
        }
    } else {
        if r.chance(20) {
            chosen.insert(r.below(chosen.len() + 1), &rows[0]); // a repeat
        }
        for row in &chosen {
            s.push(format!("raw {}", hex(row)));
        }
        if r.chance(15) {
            s.push(format!(
                "raw {}",
                hex(&format!("{now}|1|Broken|x|zz|q|Nexus"))
            )); // stops the reading
            s.push(format!(
                "raw {}",
                hex(&format!("{now}|{}|Mid Robe|3|0|7|Nexus", 0x1006))
            ));
        }
    }
    s.push("new".into());
    s.push("fixes".into());
    s.push("props".into());
    s.push(format!(
        "score {} 1292 9 - 782 {}:RARE,{}:NONE",
        hex("Nexus"),
        0x1001,
        0x1012
    ));
    s.push("file".into());
}

/// The Java side, compiled once for the whole run: the tests run side by side, and one compiling into the folder
/// while another's Java reads the classes from it made them fail now and then.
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
            "upe java_parity: skipped (needs javac and the pup's jar at {})",
            jar.display()
        );
        return None;
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("upe-parity");
    std::fs::create_dir_all(&out).unwrap();
    let ok = Command::new("javac")
        .args(["-nowarn", "-encoding", "UTF-8", "-cp"])
        .arg(&jar)
        .arg("-d")
        .arg(&out)
        .arg(here.join("../parity/ContestParity.java"))
        .arg(here.join("../parity/PostParity.java"))
        .status()
        .unwrap()
        .success();
    assert!(ok, "ContestParity.java didn't compile");
    Some((jar, out))
}

/// One script through both, in fresh folders.
fn compare(name: &str, script: &[String]) {
    compare_in(name, script, &fixture());
}

fn compare_in(name: &str, script: &[String], xml: &Path) {
    let Some((jar, classes)) = harness() else {
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("upe-run-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/xml")).unwrap();
    for e in std::fs::read_dir(xml).unwrap().flatten() {
        if e.path().extension().is_some_and(|x| x == "xml") {
            std::fs::copy(e.path(), dir.join("assets/xml").join(e.file_name())).unwrap();
        }
    }
    std::fs::write(dir.join("script.txt"), script.join("\n") + "\n").unwrap();
    let cp = format!(
        "{}{}{}",
        jar.display(),
        if cfg!(windows) { ";" } else { ":" },
        classes.display()
    );
    let o = Command::new("java")
        .current_dir(&dir)
        .args([
            "-Djava.awt.headless=true",
            "-Dfile.encoding=UTF-8",
            "-Dstdout.encoding=UTF-8",
            "-cp",
        ])
        .arg(cp)
        .args(["whitebag.ContestParity", "script.txt"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let java = String::from_utf8(o.stdout).unwrap();
    let java: Vec<&str> = java.lines().collect();
    let rdir = dir.join("rust");
    std::fs::create_dir_all(&rdir).unwrap();
    let mut run = Runner {
        items: Arc::new(Items::from_xml_dir(xml).unwrap()),
        file: rdir.join("upe-contest.txt"),
        props: Props::new(),
        c: None,
        last: None,
    };
    assert_eq!(java.len(), script.len(), "{name}: line counts");
    let mut wrong = 0;
    for (k, (step, j)) in script.iter().zip(&java).enumerate() {
        let r = run.step(step);
        if step == "fixes" && std::env::var_os("SHOW_FIXES").is_some() {
            eprintln!("fixes: {r}");
        }
        if r != *j {
            wrong += 1;
            if wrong <= 4 {
                let un = |h: &str| -> String {
                    if !h.len().is_multiple_of(2)
                        || h.is_empty()
                        || !h.bytes().all(|b| b.is_ascii_hexdigit())
                    {
                        return h.to_string();
                    }
                    String::from_utf8_lossy(
                        &(0..h.len() / 2)
                            .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
                            .collect::<Vec<_>>(),
                    )
                    .into_owned()
                };
                eprintln!(
                    "{name} step {k}: {step}\n  java: {}\n  rust: {}",
                    un(j),
                    un(&r)
                );
            }
        }
    }
    eprintln!(
        "upe java_parity {name}: {} steps, {wrong} differ",
        script.len()
    );
    assert_eq!(wrong, 0);
}

#[test]
fn contest_runs_match_java() {
    wbp_core::app_name::set("White Bag Puppy"); // the Java pup's name, as its posts have
    let mut r = Rng(0x00c0_7e57);
    let mut script = Vec::new();
    for n in 0..30 {
        run_script(&mut r, &mut script, n, &ITEMS);
    }
    compare("runs", &script);
}

/// The same runs on the real game's items (the XML at the top of the repo), when it's there: every 23rd item
/// that the game files call an item, so UTs, STs, tiered gear, keys, shards, chests and the rest all come up.
#[test]
fn contest_runs_match_java_on_the_game_items() {
    wbp_core::app_name::set("White Bag Puppy"); // the Java pup's name, as its posts have
    let xml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !xml.join("equip.xml").is_file() {
        eprintln!("upe java_parity game items: no equip.xml at the top of the repo, skipped");
        return;
    }
    let items = Items::from_xml_dir(&xml).unwrap();
    let mut ids: Vec<i32> = items.item_ids();
    ids.sort();
    let pool: Vec<i32> = ids.iter().copied().step_by(23).collect();
    eprintln!(
        "upe java_parity game items: {} items, {} in the pool",
        ids.len(),
        pool.len()
    );
    let mut r = Rng(0x0bad_5eed);
    let mut script = Vec::new();
    for n in 0..40 {
        run_script(&mut r, &mut script, n, &pool);
    }
    compare_in("game", &script, &xml);
}

#[test]
fn old_run_files_match_java() {
    let mut r = Rng(0x0001_d0f1);
    for n in 0..40 {
        let mut script = Vec::new();
        old_file(&mut r, &mut script);
        compare(&format!("old-{n}"), &script);
    }
}

#[test]
fn upe_tier_fixes() {
    // the pup's own test (Boundless Vessel is tier 5): each entry in TIER_FIXES reads back as its tier
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("upe-fixes");
    std::fs::create_dir_all(&dir).unwrap();
    let c = Contest::new(
        Props::new(),
        &dir.join("upe-contest.txt"),
        Arc::new(Items::default()),
    );
    assert_eq!(
        c.fix_for(-1, Some("Boundless Vessel")),
        Some(5),
        "Boundless Vessel is tier 5"
    );
    let mut bad = 0;
    for part in TIER_FIXES.split(';') {
        let Some(eq) = part.rfind('=') else { continue };
        if eq == 0 {
            continue;
        }
        if c.fix_for(-1, Some(part[..eq].trim())) != part[eq + 1..].trim().parse().ok() {
            bad += 1;
        }
    }
    assert_eq!(bad, 0, "every tier fix reads back");
}

#[test]
fn the_oldest_run_files_load() {
    // 7-field lines with points owed: the Java stops loading the run (it reads an 8th field they don't have); this
    // loads it and makes up the points
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("upe-oldest");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("upe-contest.txt");
    std::fs::write(
        &file,
        format!("1765000000|{}|Esben's Wedding Ring|3|0|7|Nexus\n", 0x1007),
    )
    .unwrap();
    let mut c = Contest::new(
        Props::new(),
        &file,
        Arc::new(Items::from_xml_dir(&fixture()).unwrap()),
    );
    assert_eq!(
        c.load_fix(),
        8,
        "tier 3 (7) was scored; it's tier 5 now (15)"
    );
    assert_eq!(c.total(), 8);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text
        .lines()
        .nth(1)
        .unwrap()
        .ends_with("|Nexus||esben's wedding ring|fix: points the old counting missed|0|0"));
}
