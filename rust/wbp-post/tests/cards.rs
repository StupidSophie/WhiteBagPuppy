//! The post pictures against the pup's Java (`LootImage`): sprites made the game's way must match pixel for pixel;
//! whole cards (anti-aliased shapes and text) must be the same size and look the same. Made-up sprites: no game art.
//! Side-by-side pictures of each card (the Java's on the left) are kept in the build's temporary folder.

use std::path::{Path, PathBuf};
use std::process::Command;

use wbp_core::enchant::Rarity as Enchant;
use wbp_items::{Rarity, Sprite};
use wbp_post::card::{bag_icon_png, bag_png, game_icon, loot_png, CardItem};
use wbp_post::message::PostItem;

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
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A made-up sprite: a blob of a few colours, some cells see-through.
fn sprite(r: &mut Rng, w: u32, h: u32) -> Sprite {
    let mut s = Sprite::new(w, h);
    let colours = [
        0xFFE5_3935u32,
        0xFF1E_88E5,
        0xFFFD_D835,
        0xFF5B_4A5E,
        0x80FF_FFFF,
    ];
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            if d < cx.min(cy) * 0.8 || r.below(9) == 0 {
                s.set_argb(x, y, colours[r.below(colours.len())]);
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
            "cards: skipped (needs javac and the pup's jar at {})",
            jar.display()
        );
        return None;
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("card-parity");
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

fn java(cmd: &str, dir: &Path, input: &[String]) -> Option<Vec<String>> {
    let (jar, classes) = harness()?;
    std::fs::create_dir_all(dir).unwrap();
    let file = dir.join("input.txt");
    std::fs::write(&file, input.join("\n") + "\n").unwrap();
    let cp = format!(
        "{}{}{}",
        jar.display(),
        if cfg!(windows) { ";" } else { ":" },
        classes.display()
    );
    let o = Command::new("java")
        .current_dir(dir)
        .args([
            "-Djava.awt.headless=true",
            "-Dfile.encoding=UTF-8",
            "-Dstdout.encoding=UTF-8",
            "-cp",
        ])
        .arg(cp)
        .args(["whitebag.PostParity", cmd])
        .arg(&file)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    Some(
        String::from_utf8(o.stdout)
            .unwrap()
            .lines()
            .map(String::from)
            .collect(),
    )
}

#[test]
fn sprite_icons_match_java_exactly() {
    let mut r = Rng(0x0001_c075);
    let mut input = Vec::new();
    let mut rust = Vec::new();
    for _ in 0..600 {
        let (w, h) = (1 + r.below(16) as u32, 1 + r.below(16) as u32);
        let s = if r.below(20) == 0 {
            Sprite::new(w, h)
        } else {
            sprite(&mut r, w, h)
        };
        let fit = [20u32, 44, 56, 96, 2, 200][r.below(6)];
        input.push(format!(
            "{fit} {w} {h} {}",
            sprite_text(&s).splitn(3, '.').nth(2).unwrap()
        ));
        rust.push(match game_icon(&s, fit) {
            Some(i) => format!(
                "{} {} {}",
                i.w,
                i.h,
                sprite_text(&i).splitn(3, '.').nth(2).unwrap()
            ),
            None => "null".into(),
        });
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("card-run-icons");
    let Some(java) = java("icons", &dir, &input) else {
        return;
    };
    let wrong = java.iter().zip(&rust).filter(|(j, r)| j != r).count();
    eprintln!("sprite icons: {} sprites, {wrong} differ", input.len());
    assert_eq!(wrong, 0);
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

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) {
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(rgba).unwrap();
}

/// How far apart two pictures are: the share of pixels off by more than 48 in some channel (colours over a white
/// background, so see-through counts as white). Anti-aliased edges differ a little; anything misplaced shows.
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

/// Puts the Java's picture beside the Rust's, on white, to look at.
fn side_by_side(path: &Path, java: &(u32, u32, Vec<u8>), rust: &(u32, u32, Vec<u8>)) {
    let (w, h) = (java.0 + rust.0 + 12, java.1.max(rust.1));
    let mut px = vec![255u8; (w * h * 4) as usize];
    for (img, ox) in [(java, 0), (rust, java.0 + 12)] {
        for y in 0..img.1 {
            for x in 0..img.0 {
                let s = ((y * img.0 + x) * 4) as usize;
                let d = ((y * w + ox + x) * 4) as usize;
                let a = img.2[s + 3] as u32;
                for c in 0..3 {
                    px[d + c] = ((img.2[s + c] as u32 * a + 255 * (255 - a)) / 255) as u8;
                }
            }
        }
    }
    write_png(path, w, h, &px);
}

#[test]
fn cards_look_like_java() {
    let mut r = Rng(0x000c_a7d5);
    let badges: [(&str, Rarity); 8] = [
        ("UT", Rarity::Ut),
        ("ST", Rarity::St),
        ("T12", Rarity::Tiered),
        ("T5", Rarity::Tiered),
        ("Legendary", Rarity::Legendary),
        ("Potion", Rarity::None),
        ("Shard", Rarity::None),
        ("", Rarity::None),
    ];
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("card-run-cards");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut input = Vec::new();
    let mut rust = Vec::new();
    for n in 0..12 {
        let count = [1, 2, 3, 4, 5, 8, 9, 10, 1, 4, 6, 2][n];
        let bag = (n % 3 != 2).then(|| sprite(&mut r, 8, 8));
        let mut posts = Vec::new();
        let mut sprites = Vec::new();
        let mut rarities = Vec::new();
        for k in 0..count {
            let (badge, rarity) = badges[r.below(badges.len())];
            let enchant = Enchant::ALL[r.below(5)];
            posts.push(PostItem {
                id: 100 + k,
                name: format!("Item {k}"),
                badge: badge.into(),
                enchant,
                shiny: false,
            });
            rarities.push(rarity);
            sprites.push((r.below(6) != 0 || n == 0).then(|| {
                let side = [8u32, 8, 8, 16, 10][r.below(5)];
                sprite(&mut r, side, side)
            }));
        }
        let items: Vec<CardItem> = posts
            .iter()
            .zip(&rarities)
            .zip(&sprites)
            .map(|((p, r), s)| CardItem {
                item: p,
                rarity: *r,
                sprite: s.as_ref(),
            })
            .collect();
        let card = loot_png(&items);
        let bag_pic = bag_png(bag.as_ref());
        let icon = bag_icon_png(bag.as_ref());
        for (name, png) in [("card", &card), ("bag", &bag_pic), ("icon", &icon)] {
            if let Some(b) = png {
                std::fs::write(dir.join(format!("rust-{name}-{n}.png")), b).unwrap();
            }
        }
        rust.push(format!(
            "{} {} {}",
            card.is_some(),
            bag_pic.is_some(),
            icon.is_some()
        ));
        let item_text: Vec<String> = posts
            .iter()
            .zip(&rarities)
            .zip(&sprites)
            .map(|((p, r), s)| {
                format!(
                    "{}:{}:{}:{:06X}:{}:{}",
                    p.id,
                    hex(p.name.as_bytes()),
                    hex(p.badge.as_bytes()),
                    r.rgb(),
                    p.enchant.java_name(),
                    s.as_ref().map_or("-".into(), sprite_text)
                )
            })
            .collect();
        input.push(format!(
            "{n} 1292 {} {}",
            bag.as_ref().map_or("-".into(), sprite_text),
            item_text.join(";")
        ));
    }
    let Some(java) = java("cards", &dir, &input) else {
        return;
    };
    assert_eq!(java, rust, "which pictures each side makes");
    let mut worst: f64 = 0.0;
    for n in 0..12 {
        for name in ["card", "bag", "icon"] {
            let (Some(j), Some(r)) = (
                read_png(&dir.join(format!("{name}-{n}.png"))),
                read_png(&dir.join(format!("rust-{name}-{n}.png"))),
            ) else {
                continue;
            };
            assert_eq!((j.0, j.1), (r.0, r.1), "{name} {n}: the same size");
            let d = difference(&j.2, &r.2);
            worst = worst.max(d);
            eprintln!(
                "{name} {n}: {}x{}, {:.2}% of pixels differ",
                j.0,
                j.1,
                d * 100.0
            );
            side_by_side(&dir.join(format!("compare-{name}-{n}.png")), &j, &r);
        }
    }
    assert!(
        worst < 0.01,
        "a picture differs from the Java's in {:.2}% of its pixels",
        worst * 100.0
    );
}
