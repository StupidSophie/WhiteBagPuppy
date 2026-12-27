//! Posts match the pup's Java (`DiscordWebhook`): the same bags, links, error hints and upload bodies through both,
//! compared byte for byte. Item names come from the item fixture in wbp-items/tests/data/xml.
//!
//! Needs `java`, `javac` and the pup's jar (`build/WhiteBagPuppy.jar`, or `WBP_JAR`); without them each test says so
//! and passes.

use std::path::{Path, PathBuf};
use std::process::Command;

use wbp_core::bags::{BagDrop, BagKind};
use wbp_core::enchant::Rarity;
use wbp_items::Items;
use wbp_post::message::*;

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

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hexs(s: Option<&str>) -> String {
    s.map_or("-".into(), |s| hex(s.as_bytes()))
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../wbp-items/tests/data/xml")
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
            "post java_parity: skipped (needs javac and the pup's jar at {})",
            jar.display()
        );
        return None;
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("post-parity");
    std::fs::create_dir_all(&out).unwrap();
    let ok = Command::new("javac")
        .args(["-nowarn", "-encoding", "UTF-8", "-cp"])
        .arg(&jar)
        .arg("-d")
        .arg(&out)
        .arg(here.join("../parity/PostParity.java"))
        .status()
        .unwrap()
        .success();
    assert!(ok, "PostParity.java didn't compile");
    Some((jar, out))
}

fn compare(name: &str, input: &[String], rust: &[String]) {
    let Some((jar, classes)) = harness() else {
        return;
    };
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("post-run-{name}"));
    let _ = std::fs::remove_dir_all(&work);
    let xml = work.join("assets/xml");
    std::fs::create_dir_all(&xml).unwrap();
    for e in std::fs::read_dir(fixture()).unwrap().flatten() {
        std::fs::copy(e.path(), xml.join(e.file_name())).unwrap();
    }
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
        .args(["whitebag.PostParity", name])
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
            if wrong <= 4 {
                eprintln!("{name} line {k}: {}\n  java: {j}\n  rust: {r}", input[k]);
            }
        }
    }
    eprintln!(
        "post java_parity {name}: {} inputs, {wrong} differ",
        input.len()
    );
    assert_eq!(wrong, 0);
}

// ------------------------------------------------------------------------------------------------ links

fn link(r: &mut Rng) -> String {
    let mut u = String::new();
    u += r.pick(&[
        "https://",
        "http://",
        "",
        "",
        "//",
        "HTTPS://",
        "ftp://",
        " https://",
    ]);
    u += r.pick(&[
        "discord.com/api/webhooks/123456789012345678/AbC_d-ef",
        "ptb.discord.com/api/v10/webhooks/1/x",
        "canary.discordapp.com/api/webhooks/99/tok/",
        "discord.com/api/webhooks/abc/x",
        "discord.com/api/webhooks/1/x y",
        "femcore.gay/pup/post?code=ab-1",
        "femcore.gay/pup/post?code=ab-1&kind=bags",
        "femcore.gay/pup/post?code=ab-1&kind=upe&char=7",
        "femcore-production.up.railway.app/pup/post?code=Zz9",
        "FEMCORE-production.up.Railway.app/pup/post?code=Zz9",
        "femcore-production.up.railway.app",
        "femcore-production.up.railway.app.evil.com/x",
        "femcore-production.up.railway.app#x?https://femcore-production.up.railway.app/",
        "femcore.gay/pup/post?code=",
        "fém.gay/pup/post?code=x",
        "example.com/hook",
        "123456789012345678",
        "1234567890123",
        "",
    ]);
    if r.chance(15) {
        u += r.pick(&[" ", "\n", "/", "&kind=x", "\t"]);
    }
    if r.chance(10) {
        u = format!(" {u}");
    }
    u
}

#[test]
fn links_match_java() {
    let mut r = Rng(0x0011_9c5a);
    let mut inputs = Vec::new();
    let mut rust = Vec::new();
    for _ in 0..4000 {
        let u = link(&mut r);
        inputs.push(hex(u.as_bytes()));
        rust.push(format!(
            "{} {} {} {} {} {} {}",
            is_valid_url(&u),
            is_discord_webhook(&u),
            is_biscuit_link(&u),
            hex(with_scheme(&u).as_bytes()),
            hex(for_kind(&u, "badges").as_bytes()),
            is_valid_discord_id(&u),
            hex(wbp_post::links::moved_biscuit(&u).as_bytes())
        ));
    }
    compare("links", &inputs, &rust);
}

#[test]
fn hints_match_java() {
    let mut inputs = Vec::new();
    let mut rust = Vec::new();
    for discord in [false, true] {
        for code in [
            -1, 200, 400, 401, 403, 404, 413, 422, 429, 500, 502, 503, 504, 520,
        ] {
            for bytes in [
                0u64,
                262_144,
                1_048_576,
                1_363_149,
                9_437_184,
                26_214_400,
                2_000_000_000,
            ] {
                inputs.push(format!("{} {code} {bytes}", discord as u8));
                rust.push(hex(hint(discord, code, bytes).as_bytes()));
            }
        }
    }
    compare("hints", &inputs, &rust);
}

#[test]
fn multipart_matches_java() {
    let mut r = Rng(0x3a77);
    let mut inputs = Vec::new();
    let mut rust = Vec::new();
    for _ in 0..200 {
        let boundary = format!("----WhiteBag{:x}", r.next());
        let json = format!("{{\"a\":\"{}\"}}", r.pick(&["x", "é \u{1F43E}", ""]));
        let mut files = Vec::new();
        for k in 0..r.below(4) {
            let name = ["bag.png", "loot.png", "bagicon.png", "game.jpg"][k];
            let data: Vec<u8> = (0..r.below(40)).map(|_| r.next() as u8).collect();
            files.push((name.to_string(), data));
        }
        let fl: Vec<String> = files
            .iter()
            .map(|(n, d)| format!("{}:{}", hex(n.as_bytes()), hex(d)))
            .collect();
        inputs.push(format!(
            "{} {} {}",
            hex(boundary.as_bytes()),
            hex(json.as_bytes()),
            fl.join(",")
        ));
        rust.push(hex(&multipart(&boundary, &json, &files)));
    }
    compare("multipart", &inputs, &rust);
}

// ------------------------------------------------------------------------------------------------ bags

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The rarity data giving a rarity.
fn entry(r: Rarity) -> String {
    let ids: &[i16] = match r {
        Rarity::None => return String::new(),
        Rarity::Uncommon => &[0x111, -3, -3, -3],
        Rarity::Rare => &[0x111, -1, -3, -3],
        Rarity::Legendary => &[0x111, 0x22, -1, -3],
        Rarity::Divine => &[1, 2, 3, 4],
    };
    let mut b = vec![0u8, 2, 4];
    for id in ids {
        b.extend_from_slice(&id.to_le_bytes());
    }
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            s.push(if k <= c.len() {
                B64[(n >> (18 - 6 * k)) as usize & 63] as char
            } else {
                '='
            });
        }
    }
    s
}

#[test]
fn bag_posts_match_java() {
    wbp_core::app_name::set("White Bag Puppy"); // the Java pup's name, as its posts have
    let items = Items::from_xml_dir(&fixture()).unwrap();
    let mut ids: Vec<i32> = items.item_ids();
    ids.extend([99999, 1292, 0x701]); // not in the files, a bag, a monster
    let words = [
        "",
        "Nexus",
        "Oryx's \"Sanctuary\"",
        "Lost Halls\nnew line",
        "tab\there",
        "back\\slash",
        "ü 🐾 ✨",
        "   ",
        "@everyone",
    ];
    let mut r = Rng(0x0000_ba95);
    let mut inputs = Vec::new();
    let mut rust = Vec::new();
    for _ in 0..3000 {
        let object_id = r.below(1_000_000) as i32 - 5;
        let kind = BagKind::ALL[r.below(14)];
        let dropped_at = 1_765_000_000 + r.below(10_000_000) as i64;
        let mention = match r.below(5) {
            0 => None,
            1 => Some("123456789012345678".to_string()),
            2 => Some(" 98765432109876543 ".to_string()),
            3 => Some("12345".to_string()),
            _ => Some("abc".to_string()),
        };
        let map = r.pick(&words).to_string();
        let player = r.pick(&words).to_string();
        let pics = Pictures {
            bag: r.chance(50),
            loot: r.chance(50),
            icon: r.chance(50),
        };
        let extras = Extras {
            note: r.chance(20).then(|| r.pick(&words).to_string()),
            detail: r.chance(20).then(|| r.pick(&words).to_string()),
            new_to_collection: if r.chance(20) {
                (0..1 + r.below(3))
                    .map(|_| r.pick(&words).to_string())
                    .collect()
            } else {
                vec![]
            },
        };
        let n = if r.chance(10) {
            0
        } else if r.chance(10) {
            9 + r.below(6)
        } else {
            1 + r.below(8)
        };
        let list: Vec<(i32, Rarity)> = (0..n)
            .map(|_| {
                (
                    ids[r.below(ids.len())],
                    Rarity::ALL[if r.chance(60) { 0 } else { r.below(5) }],
                )
            })
            .collect();
        let mut drop = BagDrop::with_items(object_id, kind, &map, &player, 0, &list);
        drop.map_guessed = r.chance(25);
        let post = post_items(&drop, Some(&items));
        rust.push(bag_json(
            mention.as_deref(),
            &drop,
            dropped_at,
            &post,
            &extras,
            pics,
        ));
        let item_text: Vec<String> = list
            .iter()
            .map(|(id, e)| format!("{id}:{}", hex(entry(*e).as_bytes())))
            .collect();
        let fresh: Vec<String> = extras
            .new_to_collection
            .iter()
            .map(|w| hex(w.as_bytes()))
            .collect();
        inputs.push(format!(
            "{object_id} {} {dropped_at} {} {} {} {}{}{}{} {} {} {} {}",
            kind.object_type(),
            hexs(mention.as_deref()),
            hexs(Some(&map)),
            hexs(Some(&player)),
            pics.bag as u8,
            pics.loot as u8,
            pics.icon as u8,
            drop.map_guessed as u8,
            hexs(extras.note.as_deref()),
            hexs(extras.detail.as_deref()),
            if fresh.is_empty() {
                "-".to_string()
            } else {
                fresh.join(",")
            },
            item_text.join(",")
        ));
    }
    let shiny = rust.iter().filter(|j| j.contains("**Shiny**")).count();
    assert!(
        shiny > 100,
        "the bags should have shinies in them ({shiny})"
    );
    compare("bags", &inputs, &rust);
}

#[test]
fn post_links_match_java() {
    let links = [
        "",
        "https://discord.com/api/webhooks/1/x",
        "https://discord.com/api/webhooks/2/y",
        "https://femcore.gay/pup/post?code=ab-1",
        "https://femcore.gay/pup/post?code=ab-1&kind=bags",
        " https://femcore.gay/pup/post?code=cd-2 ",
        "junk",
    ];
    let keys = ["webhook.url", "deaths.url", "badges.url", "contest.webhook"];
    let mut r = Rng(0x0057_0011);
    let mut inputs = Vec::new();
    let mut rust = Vec::new();
    for _ in 0..3000 {
        let mut settings = std::collections::HashMap::new();
        let mut words = Vec::new();
        for k in keys {
            if r.chance(60) {
                let v = r.pick(&links).to_string();
                words.push(hex(v.as_bytes()));
                settings.insert(k.to_string(), v);
            } else {
                words.push("-".into());
            }
        }
        if r.chance(20) {
            settings.insert("biscuit.preferWebhooks".into(), "true".into());
            words.push(hex(b"true"));
        } else {
            words.push("-".into());
        }
        let own = r.pick(&links).to_string();
        let kind = r.pick(&["deaths", "badges", "bags", ""]);
        words.push(hex(own.as_bytes()));
        words.push(if kind.is_empty() {
            "-".into()
        } else {
            hex(kind.as_bytes())
        });
        inputs.push(words.join(" "));
        rust.push(hex(wbp_post::links::post_url(
            &settings,
            &own,
            (!kind.is_empty()).then_some(kind),
        )
        .as_bytes()));
    }
    compare("posturl", &inputs, &rust);
}

/// The Bag Diary's hiding (Java 2.34.38): what leaves the computer is what the Java pup would send.
#[test]
fn diary_lines_match_java() {
    let mut r = Rng(0xd1a7_5e1f);
    let bits = [
        "White bag!",
        " ",
        "  ",
        "\t",
        "\n",
        "\r\n",
        "Sophie",
        "caf\u{e9}",
        "\u{1F436}",
        "\u{2764}\u{FE0F}",
        "\u{2192}",
        "\u{2B50}",
        "\u{2C00}",
        "\u{FE0F}",
        "\u{1F9E1}",
        "C:\\Users\\Sophie\\AppData\\x.txt",
        "c:\\USERS\\Bob Smith\\a",
        "D:\\users\\",
        "/home/sophie/pup",
        "/Users/kiin guu/x",
        "/home/",
        "https://femcore.gay/pup/post?code=AbC-12",
        "http://discord.com/api/webhooks/123/abc)",
        "HTTPS://Example.COM/x'y",
        "femcore.gay/pup/post?code=x",
        "a.b.COM/recap/9",
        "x-y.io/API/k",
        "my.site.org/other",
        "code=abc.d-e",
        "KEY=zz",
        "token=",
        "mycode=1",
        "WBP-AB-12",
        "xWBP-1",
        "WBP-",
        "sophie.p+1@mail.example.com",
        "a@b",
        "@x.y",
        "12345678901234567",
        "123456789012345678901",
        "1234567890123456",
        "\u{e9}12345678901234567",
        "_12345678901234567890",
        "(",
        ")",
        "\"",
        "'",
        "?",
        "#",
        "/",
        "\\",
        ".",
        "-",
        "=",
        "%USERPROFILE%",
    ];
    let homes = [
        "",
        "ab",
        "/home/sophie",
        "C:\\Users\\Sophie",
        "/root",
        "abcd",
    ];
    let mut inputs = Vec::new();
    let mut rust = Vec::new();
    for _ in 0..4000 {
        let home = homes[r.below(homes.len())];
        let mut msg = String::new();
        for _ in 0..r.below(9) {
            let b = bits[r.below(bits.len())];
            msg.push_str(if r.chance(10) { home } else { b });
        }
        inputs.push(format!("{} {}", hex(home.as_bytes()), hex(msg.as_bytes())));
        let line = wbp_post::diary::redact(&wbp_post::diary::no_emoji(&msg), home)
            .replace(['\n', '\r'], " ");
        rust.push(hex(line.as_bytes()));
    }
    compare("diary", &inputs, &rust);
}
