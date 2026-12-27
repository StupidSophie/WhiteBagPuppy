//! Death posts against the pup's Java (`WhiteBagNotifier.postDeath`, called on the real class): the same deaths
//! through both, the message and link compared exactly (the Java's random comfort note and time are read from its
//! post and used here), the death card compared like the bag cards. Made-up sprites: no game art.

use std::path::{Path, PathBuf};
use std::process::Command;

use wbp_items::{Items, Sprite};
use wbp_post::card::{death_png, CardItem};
use wbp_post::death::{comfort_lines, death_items, death_json, death_target, Death};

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
    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    String::from_utf8(b).unwrap()
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../wbp-items/tests/data/xml")
}

fn sprite(r: &mut Rng, side: u32) -> Sprite {
    let mut s = Sprite::new(side, side);
    let colours = [0xFFE5_3935u32, 0xFF1E_88E5, 0xFFFD_D835, 0xFF5B_4A5E];
    let c = side as f32 / 2.0;
    for y in 0..side as i32 {
        for x in 0..side as i32 {
            if ((x as f32 + 0.5 - c).powi(2) + (y as f32 + 0.5 - c).powi(2)).sqrt() < c * 0.8 {
                s.set_argb(x, y, colours[r.below(4)]);
            }
        }
    }
    s
}

fn sprite_text(s: &Sprite) -> String {
    let mut t = format!("{}.{}.", s.w, s.h);
    for y in 0..s.h as i32 {
        for x in 0..s.w as i32 {
            t += &format!("{:08x}", s.argb(x, y));
        }
    }
    t
}

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn entry(ids: &[i16]) -> String {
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

fn harness() -> Option<(PathBuf, PathBuf)> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jar = std::env::var_os("WBP_JAR")
        .map(PathBuf::from)
        .unwrap_or_else(|| here.join("../../build/WhiteBagPuppy.jar"));
    if !jar.exists() || Command::new("javac").arg("-version").output().is_err() {
        eprintln!(
            "deaths: skipped (needs javac and the pup's jar at {})",
            jar.display()
        );
        return None;
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("death-parity");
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

fn read_png(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = png::Decoder::new(std::fs::File::open(path).ok()?);
    d.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut rd = d.read_info().ok()?;
    let mut buf = vec![0; rd.output_buffer_size()];
    let info = rd.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    Some((info.width, info.height, buf))
}

/// The share of pixels off by more than 48 in some channel, over white.
fn difference(a: &[u8], b: &[u8]) -> f64 {
    let flat = |p: &[u8]| -> [i32; 3] {
        let al = p[3] as i32;
        [0, 1, 2].map(|c| (p[c] as i32 * al + 255 * (255 - al)) / 255)
    };
    let off = a
        .chunks(4)
        .zip(b.chunks(4))
        .filter(|(x, y)| flat(x).iter().zip(flat(y)).any(|(p, q)| (p - q).abs() > 48))
        .count();
    off as f64 / (a.len() / 4) as f64
}

/// A class's name as the pup's `AboutMe.objectName` gives it: the name the game shows, else its internal name.
fn class_name(items: &Items, t: i32) -> String {
    items
        .object(t)
        .map(|o| {
            if o.display.is_empty() {
                o.id_name.clone()
            } else {
                o.display.clone()
            }
        })
        .unwrap_or_default()
}

#[test]
fn death_posts_match_java() {
    wbp_core::app_name::set("White Bag Puppy"); // the Java pup's name, as its posts have
    let items = Items::from_xml_dir(&fixture()).unwrap();
    let ids = items.item_ids();
    let mut r = Rng(0x0dea_7400);
    let names = [
        "Sophie",
        "Kiinguu",
        "Test Pup",
        "Só \"phie\"",
        "Your character",
        "a&b=c",
    ];
    let killers = [
        "",
        "Inferno",
        "MV Pattern Helper 3",
        "Oryx's \"Henchman\"",
        "ü&k",
    ];
    let urls = [
        "https://discord.com/api/webhooks/1/x",
        "https://femcore.gay/pup/post?code=ab-1&kind=deaths",
        "https://femcore.gay/pup/post?code=ab-1",
    ];
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("death-run");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/xml")).unwrap();
    for e in std::fs::read_dir(fixture()).unwrap().flatten() {
        std::fs::copy(e.path(), dir.join("assets/xml").join(e.file_name())).unwrap();
    }
    let mut cases = Vec::new();
    let mut input = Vec::new();
    for n in 0..600 {
        let gear = [0, 1, 2, 3].map(|_| {
            if r.below(5) == 0 {
                -1
            } else {
                ids[r.below(ids.len())]
            }
        });
        let gear_data = match r.below(4) {
            0 => None,
            _ => Some(
                (0..r.below(6))
                    .map(|_| match r.below(6) {
                        0 => entry(&[0x111, -3, -3, -3]),
                        1 => entry(&[0x111, -1, -3, -3]),
                        2 => entry(&[1, 2, 3, -3]),
                        3 => entry(&[1, 2, 3, 4]),
                        4 => String::new(),
                        _ => "junk".to_string(),
                    })
                    .collect::<Vec<_>>(),
            ),
        };
        let d = Death {
            name: r.pick(&names).to_string(),
            class_type: [0x30e, 0x310, -1, 999][r.below(4)],
            level: [20, 1, -1, 0][r.below(4)],
            base_fame: [-1, 0, 1677, 900][r.below(4)],
            total_fame: [-1, 0, 2695, 6000][r.below(4)],
            killer: r.pick(&killers).to_string(),
            stats: r.pick(&["", "3/8", "8/8"]).to_string(),
            last_hits: r
                .pick(&[
                    "",
                    "MV Pattern Helper 3 120, 95  \u{b7}  something unseen 30",
                ])
                .to_string(),
            gear,
            // 2.34.54: the skin (one with a picture, one without) and dyes (not drawn here: no game files)
            look: [
                [0, 0x7001, 0x7002][r.below(3)],
                [0, 0x1288, 0x0100_ff00][r.below(3)],
                [0, 0x1288][r.below(2)],
            ],
            gear_data,
            test: r.below(8) == 0,
        };
        let url = r.pick(&urls).to_string();
        let gear_query = r
            .pick(&["", "&gname=Sophie&gear=1,2,3,4&gchar=7"])
            .to_string();
        // sprites for some of it
        let mut sprites: Vec<(i32, Sprite)> = Vec::new();
        if n < 40 || r.below(3) == 0 {
            if d.class_type > 0 && r.below(4) != 0 {
                sprites.push((d.class_type, sprite(&mut r, 8)));
            }
            if d.look[0] == 0x7001 && r.below(4) != 0 {
                sprites.push((0x7001, sprite(&mut r, 8)));
            }
            for &g in &gear {
                if g > 0 && r.below(3) != 0 && !sprites.iter().any(|(i, _)| *i == g) {
                    sprites.push((g, sprite(&mut r, 8)));
                }
            }
        }
        let sp: Vec<String> = sprites
            .iter()
            .map(|(i, s)| format!("{i}={}", sprite_text(s)))
            .collect();
        let data_text = d.gear_data.as_ref().map_or("-".to_string(), |v| {
            v.iter()
                .map(|e| hex(e.as_bytes()))
                .collect::<Vec<_>>()
                .join(",")
        });
        input.push(format!(
            "{n} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
            hex(url.as_bytes()),
            hex(gear_query.as_bytes()),
            hex(d.name.as_bytes()),
            d.class_type,
            d.level,
            d.base_fame,
            d.total_fame,
            hex(d.killer.as_bytes()),
            hex(d.stats.as_bytes()),
            hex(d.last_hits.as_bytes()),
            gear.map(|g| g.to_string()).join(","),
            data_text,
            d.test as u8,
            sp.join(";"),
            d.look.map(|v| v.to_string()).join(",")
        ));
        cases.push((d, url, gear_query, sprites));
    }
    let Some((jar, classes)) = harness() else {
        return;
    };
    let file = dir.join("input.txt");
    std::fs::write(&file, input.join("\n") + "\n").unwrap();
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
        .args(["whitebag.PostParity", "deaths"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let java = String::from_utf8(o.stdout).unwrap();
    let java: Vec<&str> = java.lines().collect();
    assert_eq!(java.len(), cases.len());
    let (mut wrong, mut pictures, mut worst) = (0, 0, 0f64);
    for (n, ((d, url, gear_query, sprites), line)) in cases.iter().zip(&java).enumerate() {
        let parts: Vec<&str> = line.split(' ').collect();
        assert_eq!(parts.len(), 3, "line {n}: {line}");
        let (j_url, j_json) = (unhex(parts[0]), unhex(parts[1]));
        assert_eq!(parts[2], "death");
        // the Java's time and comfort note
        let t: i64 = j_json
            .split("died <t:")
            .nth(1)
            .unwrap()
            .split(':')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let comfort = comfort_lines(d.total_fame)
            .iter()
            .position(|c| j_json.contains(c))
            .expect("one of the comfort notes");
        let post = death_items(d, Some(&items));
        let sprite_of = |id: i32| sprites.iter().find(|(i, _)| *i == id).map(|(_, s)| s);
        let cards: Vec<CardItem> = post
            .iter()
            .map(|p| CardItem {
                item: p,
                rarity: items.info(p.id).rarity,
                sprite: sprite_of(p.id),
            })
            .collect();
        let plain = |t: i32| sprite_of(t).map(|s| std::sync::Arc::new(s.clone()));
        let who = wbp_items::sprites::look_sprite(
            d.class_type,
            d.look[0],
            d.look[1],
            d.look[2],
            &plain,
            &|_, _, _| None,
        );
        let pic = death_png(who.as_deref(), &cards);
        let rust_json = death_json(d, t, comfort, pic.is_some());
        let rust_url = death_target(url, d, &class_name(&items, d.class_type), gear_query);
        if rust_json != j_json || rust_url != j_url {
            wrong += 1;
            if wrong <= 3 {
                eprintln!("death {n}:\n  java: {j_url} {j_json}\n  rust: {rust_url} {rust_json}");
            }
        }
        let jp = dir.join(format!("death-{n}.png"));
        assert_eq!(
            jp.exists(),
            pic.is_some(),
            "death {n}: whether there's a picture"
        );
        if let (Some(p), Some(j)) = (pic, read_png(&jp)) {
            std::fs::write(dir.join(format!("rust-death-{n}.png")), &p).unwrap();
            let rimg = read_png(&dir.join(format!("rust-death-{n}.png"))).unwrap();
            assert_eq!((j.0, j.1), (rimg.0, rimg.1), "death {n}: the card's size");
            worst = worst.max(difference(&j.2, &rimg.2));
            pictures += 1;
        }
    }
    eprintln!(
        "death posts: {} deaths, {wrong} differ; {pictures} cards, worst {:.2}% of pixels",
        cases.len(),
        worst * 100.0
    );
    assert_eq!(wrong, 0);
    assert!(pictures > 20);
    assert!(
        worst < 0.02,
        "a death card differs from the Java's in {:.2}% of its pixels",
        worst * 100.0
    );
}
