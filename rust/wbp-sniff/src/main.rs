//! White Bag Puppy (Rust), so far: watches the game and logs where you are, your character, every loot bag that drops
//! with its items (a full bag and its overflow as one), your UPE upgrades, and deaths (yours and your guild's). Each
//! game account's packets are kept apart. No window yet.
//!
//!     wbp-sniff                       watch live (needs Npcap on Windows, libpcap elsewhere; run as admin/root)
//!     wbp-sniff --record play.pcap    watch live and keep a recording of the game traffic
//!     wbp-sniff --replay play.pcap    read a recording instead
//!     wbp-sniff --scrub old.pcap new.pcap   blank the login in a recording made before recordings did that
//!     wbp-sniff --items [list.txt]    read the game's items, and write them all to a list
//!     wbp-sniff --items list.txt --compare-xml <WhiteBagPuppy>\assets\xml
//!                                     also check the game files read the same as the Java pup's copy of them
//!     wbp-sniff --webhook <Discord webhook or Biscuit link>   post bags (white ones, or --bags red,orange,... or all;
//!                                     --mention <your Discord id> to be pinged)
//!                                     deaths (yours and your guild's) go there too, or to --deaths <link>; --no-deaths;
//!                                     --screenshot puts a picture of the game under bag posts (Windows)
//!     wbp-sniff --save-posts posts    save each bag's post (its message and pictures) to a folder instead, to look at
//!     wbp-sniff --upe                 the UPE contest on (upe.properties, upe-contest.txt): bags, upgrades and Forge
//!                                     crafts on the UPE character score; its posts go to --upe-webhook <link> or the
//!                                     Biscuit link; --upe-pick makes the character you're on the UPE character
//!     wbp-sniff --sprites <WhiteBagPuppy folder>
//!                                     check the sprites read from the game files match the Java pup's copies
//!                                     (assets\sprites, assets\flatbuffer), and write a few to sprites-check\
//!
//! Item names come from the game's own files (`resources.assets`), found where the game installs, or given with
//! `--game <file or folder>`.
//!
//! Recordings have the login in each HELLO blanked and the PC's own addresses replaced (see `wbp_net::scrub`), so
//! they're safe to share.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use wbp_app::{Engine, Event, PostConfig, UpeConfig};
use wbp_core::bags::BagKind;
use wbp_items::Items;
use wbp_net::live::Pcap;
use wbp_net::pcapfile;
use wbp_net::scrub::Scrubber;

/// Prints what the engine reports: notes about connections, the game files and posting to stderr, the game to stdout.
fn print(e: Event) {
    if let Some(line) = e.line() {
        if e.is_note() {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|k| args.get(k + 1))
            .cloned()
    };
    let game_file = match opt("--game") {
        Some(p) => Some(
            wbp_items::game_file(std::path::Path::new(&p))
                .unwrap_or_else(|| fail(&format!("no resources.assets at or under {p}"))),
        ),
        None => wbp_items::find_game(),
    };

    if args.iter().any(|a| a == "--items") {
        items_command(&args, game_file);
        return;
    }
    if let Some(pup) = opt("--sprites") {
        sprites_command(&pup, game_file);
        return;
    }

    let mut game = Engine::new(Arc::new(print));
    let scrubbing = args.iter().any(|a| a == "--scrub");
    match game_file.filter(|_| !scrubbing) {
        // a recording isn't live: read the game files first, so its bags get their item names
        Some(path) => game.load_game_files(path, opt("--replay").is_some()),
        None if scrubbing => {}
        None => eprintln!(
            "(game files not found, so items show as numbers: give their place with --game)"
        ),
    }
    if let Some(p) = posting(&args, &opt) {
        game.set_posting(p);
    }
    if args.iter().any(|a| a == "--upe" || a == "--upe-pick") {
        let props_file = PathBuf::from("upe.properties");
        let mut props = wbp_app::engine::load_props(&props_file);
        props.insert("contest.on".into(), "true".into());
        if let Some(w) = opt("--upe-webhook") {
            props.insert("contest.webhook".into(), wbp_post::message::with_scheme(&w));
        }
        let pick = args.iter().any(|a| a == "--upe-pick");
        game.set_upe(UpeConfig {
            props,
            props_file: Some(props_file),
            run_file: PathBuf::from("upe-contest.txt"),
            pick,
        });
        eprintln!(
            "UPE contest on (run kept in upe-contest.txt){}",
            if pick {
                ": the character you're on will be the UPE character"
            } else {
                ""
            }
        );
    }
    let started = Instant::now();

    if let Some(from) = opt("--scrub") {
        let to = args
            .iter()
            .position(|a| a == "--scrub")
            .and_then(|k| args.get(k + 2))
            .unwrap_or_else(|| {
                fail("--scrub needs two files: the recording, and where to write it")
            });
        let file =
            std::fs::File::open(&from).unwrap_or_else(|e| fail(&format!("can't open {from}: {e}")));
        let mut rec = pcapfile::Reader::new(std::io::BufReader::new(file))
            .unwrap_or_else(|e| fail(&e.to_string()));
        let out =
            std::fs::File::create(to).unwrap_or_else(|e| fail(&format!("can't write {to}: {e}")));
        let mut w = pcapfile::Writer::new(std::io::BufWriter::new(out), rec.link_type)
            .unwrap_or_else(|e| fail(&e.to_string()));
        let mut scrub = Scrubber::new(rec.link_type);
        while let Some(r) = rec.next_record().unwrap_or_else(|e| fail(&e.to_string())) {
            for (ts, f) in scrub.push(r.ts_us, &r.data) {
                w.write(ts, &f).unwrap_or_else(|e| fail(&e.to_string()));
            }
        }
        for (ts, f) in scrub.finish() {
            w.write(ts, &f).unwrap_or_else(|e| fail(&e.to_string()));
        }
        eprintln!(
            "Wrote {to}: the login blanked in {} HELLO packets",
            scrub.hellos
        );
        return;
    }

    if let Some(path) = opt("--replay") {
        let file =
            std::fs::File::open(&path).unwrap_or_else(|e| fail(&format!("can't open {path}: {e}")));
        let mut rec = pcapfile::Reader::new(std::io::BufReader::new(file))
            .unwrap_or_else(|e| fail(&e.to_string()));
        let link = rec.link_type;
        while let Some(r) = rec.next_record().unwrap_or_else(|e| fail(&e.to_string())) {
            game.frame(link, &r.data, r.ts_us);
        }
        // the last bags, whose wait the recording ended in, and the posts still being made
        game.finish();
        eprintln!(
            "Read {} game packets in {:.2?}",
            game.packets(),
            started.elapsed()
        );
        return;
    }

    let pcap = Arc::new(Pcap::load().unwrap_or_else(|e| fail(&e)));
    let devices = pcap.devices().unwrap_or_else(|e| fail(&e));
    if devices.is_empty() {
        fail("no network interfaces (on Windows, run as administrator; elsewhere, as root)");
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (rx, failed, _threads) = pcap
        .start(&devices, stop.clone())
        .unwrap_or_else(|e| fail(&e));
    for (name, why) in &failed {
        eprintln!("(not watching {name}: {why})");
    }
    eprintln!(
        "Watching {} interfaces for the game. Play, and bags show up here.",
        devices.len() - failed.len()
    );
    // written straight to the file (no buffer), so the recording is whole even if the pup is closed mid-way; only
    // the frames of a connection's first moment wait, until its HELLO has been blanked
    let record_path = opt("--record");
    let mut record: Option<(pcapfile::Writer<std::fs::File>, Scrubber)> = None;
    let mut chosen: Option<usize> = None;
    for c in rx {
        if wbp_net::wire::segment(c.link_type, &c.data).is_err() {
            continue;
        }
        match chosen {
            None => {
                chosen = Some(c.device);
                let d = &devices[c.device];
                eprintln!(
                    "Game traffic on {}",
                    if d.description.trim().is_empty() {
                        &d.name
                    } else {
                        &d.description
                    }
                );
            }
            Some(d) if d != c.device => continue,
            _ => {}
        }
        if let Some(path) = &record_path {
            if record.is_none() {
                let f = std::fs::File::create(path)
                    .unwrap_or_else(|e| fail(&format!("can't write {path}: {e}")));
                record = Some((
                    pcapfile::Writer::new(f, c.link_type).unwrap_or_else(|e| fail(&e.to_string())),
                    Scrubber::new(c.link_type),
                ));
            }
            let (w, scrub) = record.as_mut().unwrap();
            for (ts, f) in scrub.push(c.ts_us, &c.data) {
                let _ = w.write(ts, &f);
            }
        }
        game.frame(c.link_type, &c.data, c.ts_us);
    }
    stop.store(true, Ordering::Relaxed);
}

/// `--webhook <link>`, `--mention <id>`, `--bags white,red,...`, `--deaths <link>`, `--no-deaths`, `--screenshot` and
/// `--save-posts <folder>`.
fn posting(args: &[String], opt: &dyn Fn(&str) -> Option<String>) -> Option<PostConfig> {
    let url = opt("--webhook").map(|u| wbp_post::message::with_scheme(&u));
    let save = opt("--save-posts").map(PathBuf::from);
    if url.is_none() && save.is_none() {
        return None;
    }
    if let Some(u) = &url {
        if !wbp_post::message::is_valid_url(u) {
            fail("that isn't a Discord webhook or a Biscuit link (type /pup link in Discord for one)");
        }
    }
    if let Some(d) = &save {
        std::fs::create_dir_all(d)
            .unwrap_or_else(|e| fail(&format!("can't make {}: {e}", d.display())));
    }
    // white bags by default, as the pup
    let kinds: std::collections::HashSet<BagKind> = match opt("--bags") {
        None => PostConfig::default_kinds(),
        Some(list) if list.eq_ignore_ascii_case("all") => BagKind::ALL.into(),
        Some(list) => {
            let want: Vec<String> = list.split(',').map(|w| w.trim().to_lowercase()).collect();
            // "red" takes the boosted red too
            BagKind::ALL
                .into_iter()
                .filter(|k| {
                    want.iter().any(|w| {
                        k.colour().name().to_lowercase().starts_with(w.as_str())
                            || k.name().eq_ignore_ascii_case(w)
                    })
                })
                .collect()
        }
    };
    let mut names: Vec<&str> = BagKind::ALL
        .iter()
        .filter(|k| kinds.contains(k))
        .map(|k| k.name())
        .collect();
    names.dedup();
    eprintln!(
        "Posting {} bags{}{}",
        names.join(", "),
        url.as_ref()
            .map(|_| " to the link given")
            .unwrap_or_default(),
        save.as_ref()
            .map(|d| format!(" (saved to {})", d.display()))
            .unwrap_or_default()
    );
    Some(PostConfig {
        deaths_url: opt("--deaths").map(|u| wbp_post::message::with_scheme(&u)),
        deaths: !args.iter().any(|a| a == "--no-deaths"),
        screenshot: args.iter().any(|a| a == "--screenshot") && opt("--replay").is_none(),
        url,
        mention: opt("--mention"),
        save,
        kinds,
        links: Default::default(),
        min_rarity: 0,
        user_agent: format!("WhiteBagPuppy/rust-{}", env!("CARGO_PKG_VERSION")),
        outbox: PathBuf::from("outbox"),
        online: false, // the command line never says who's on
    })
}

/// Reads a PNG as R G B A bytes (none if it can't).
fn read_png(path: &std::path::Path) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?));
    d.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    Some((info.width, info.height, buf))
}

fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut e = png::Encoder::new(f, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().map_err(std::io::Error::other)?;
    w.write_image_data(rgba).map_err(std::io::Error::other)
}

/// `--sprites <pup folder>`: the sprites read straight from the game file against the Java pup's extracted copies.
fn sprites_command(pup: &str, game_file: Option<PathBuf>) {
    use wbp_items::sprites::{piece_from, Rect};
    let path = game_file.unwrap_or_else(|| {
        fail("the game files weren't found where the game installs: give their place with --game")
    });
    let pup = std::path::Path::new(pup);
    let t = Instant::now();
    let mut f = std::io::BufReader::new(
        std::fs::File::open(&path).unwrap_or_else(|e| fail(&e.to_string())),
    );
    let data = wbp_items::unity::game_data_in(&mut f).unwrap_or_else(|e| fail(&e.to_string()));
    eprintln!(
        "Read the game file's list in {:.2?}: {} text files, sprite sheets {:?}",
        t.elapsed(),
        data.texts.len(),
        data.sheets
            .iter()
            .map(|s| format!("{} {}x{}", s.name, s.width, s.height))
            .collect::<Vec<_>>()
    );
    // spritesheetf, byte for byte
    let flat = data.texts.iter().rev().find(|t| t.name == "spritesheetf");
    match (
        flat,
        std::fs::read(pup.join("assets").join("flatbuffer").join("spritesheetf")),
    ) {
        (Some(ours), Ok(theirs)) if ours.data == theirs => {
            let places = wbp_items::sprites::read_spritesheetf(&ours.data);
            let n: usize = places.values().map(|m| m.len()).sum();
            eprintln!(
                "spritesheetf: the same as the pup's ({} bytes, {} sheets, {n} sprites)",
                theirs.len(),
                places.len()
            );
        }
        (Some(ours), Ok(theirs)) => eprintln!(
            "spritesheetf: DIFFERENT ({} bytes here, {} in the pup's)",
            ours.data.len(),
            theirs.len()
        ),
        (None, _) => eprintln!("spritesheetf: not in the game file"),
        (_, Err(e)) => eprintln!("spritesheetf: the pup's copy couldn't be read ({e})"),
    }
    // every pixel of each atlas
    for name in wbp_items::unity::SHEET_NAMES {
        let Some(s) = data.sheets.iter().rev().find(|s| s.name == name) else {
            eprintln!("{name}: not in the game file");
            continue;
        };
        let png = pup
            .join("assets")
            .join("sprites")
            .join(format!("{name}.png"));
        let t = Instant::now();
        let Some((w, h, theirs)) = read_png(&png) else {
            eprintln!("{name}: the pup's {} couldn't be read", png.display());
            continue;
        };
        if (w, h) != (s.width, s.height) {
            eprintln!(
                "{name}: DIFFERENT size ({}x{} here, {w}x{h} in the pup's)",
                s.width, s.height
            );
            continue;
        }
        let whole = Rect {
            x: 0,
            y: 0,
            w: w as i32,
            h: h as i32,
            atlas: 0,
        };
        let ours = piece_from(&mut f, s, whole).unwrap_or_else(|e| fail(&e.to_string()));
        let (mut opaque, mut partly) = (0u64, 0u64);
        let mut examples = Vec::new();
        for (k, (a, b)) in ours.rgba.chunks(4).zip(theirs.chunks(4)).enumerate() {
            // a see-through pixel's colour doesn't show
            if a != b && !(a[3] == 0 && b[3] == 0) {
                if a[3] == 255 && b[3] == 255 {
                    opaque += 1;
                } else {
                    partly += 1;
                }
                if examples.len() < 3 {
                    examples.push(format!(
                        "({}, {}) here {:?}, pup's {:?}",
                        k as u32 % w,
                        k as u32 / w,
                        a,
                        b
                    ));
                }
            }
        }
        if opaque + partly == 0 {
            eprintln!(
                "{name}: every pixel the same as the pup's ({w}x{h}, {:.2?})",
                t.elapsed()
            );
        } else {
            eprintln!(
                "{name}: {} pixels DIFFERENT ({opaque} solid, {partly} partly see-through), e.g. {}",
                opaque + partly,
                examples.join("; ")
            );
        }
    }
    // a few to look at
    let game = wbp_items::GameFiles::open(&path).unwrap_or_else(|e| fail(&e.to_string()));
    let out = std::path::Path::new("sprites-check");
    let _ = std::fs::create_dir_all(out);
    let mut wrote = 0;
    let mut ids: Vec<i32> = vec![1292, 1291, 1708];
    ids.extend(
        game.items
            .item_ids()
            .into_iter()
            .filter(|&id| game.items.info(id).badge == "UT")
            .take(12),
    );
    for id in ids {
        if let Some(sp) = game.sprite(id) {
            let name: String = game
                .items
                .info(id)
                .name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == ' ' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            if write_png(&out.join(format!("{id} {name}.png")), sp.w, sp.h, &sp.rgba).is_ok() {
                wrote += 1;
            }
        }
    }
    eprintln!("Wrote {wrote} sprites to sprites-check\\ to look at");
}

/// `--items`: reads the game's items, says how long it took, and writes them all to a list; with `--compare-xml`,
/// checks the game files read the same as the Java pup's extracted copy of them.
fn items_command(args: &[String], game_file: Option<PathBuf>) {
    let after = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|k| args.get(k + 1))
            .filter(|v| !v.starts_with("--"))
            .cloned()
    };
    let compare = after("--compare-xml");
    if let Some(dir) = &compare {
        if !std::path::Path::new(dir).is_dir() {
            fail(&format!(
                "there's no folder {dir}: give the assets\\xml folder inside your White Bag Puppy folder"
            ));
        }
    }
    let path = game_file.unwrap_or_else(|| {
        fail("the game files weren't found where the game installs: give their place with --game")
    });
    eprintln!("Game files: {}", path.display());
    let t = Instant::now();
    let texts = wbp_items::unity::text_assets(&path).unwrap_or_else(|e| fail(&e.to_string()));
    let read = t.elapsed();
    let xml: Vec<_> = texts
        .iter()
        .filter(|a| wbp_items::unity::is_xml(a))
        .collect();
    let items = Items::from_xml(xml.iter().map(|a| &a.data[..]));
    eprintln!(
        "Read {} text files ({} XML) in {read:.2?}, and {} objects ({} items) from them in {:.2?}",
        texts.len(),
        xml.len(),
        items.len(),
        items.item_ids().len(),
        t.elapsed() - read
    );
    let list = |items: &Items| {
        let mut out = String::new();
        for id in items.item_ids() {
            let i = items.info(id);
            out += &format!("{id}\t{}\t{}\n", i.name, i.badge);
        }
        out
    };
    let ours = list(&items);
    if let Some(to) = after("--items") {
        std::fs::write(&to, &ours).unwrap_or_else(|e| fail(&format!("can't write {to}: {e}")));
        eprintln!("Wrote every item to {to}");
    }
    let Some(dir) = compare else {
        return;
    };
    // the Java writes each XML text asset as <name>.xml, numbering repeated names (name2, name3...)
    let mut seen = std::collections::HashSet::new();
    let (mut same, mut differ, mut missing) = (0, Vec::new(), Vec::new());
    for a in &xml {
        let mut name = a.name.clone();
        let mut n = 1;
        while !seen.insert(name.clone()) {
            n += 1;
            name = format!("{}{n}", a.name);
        }
        match std::fs::read(std::path::Path::new(&dir).join(format!("{name}.xml"))) {
            Ok(d) if d == a.data => same += 1,
            Ok(_) => differ.push(name),
            Err(_) => missing.push(name),
        }
    }
    eprintln!(
        "Compared with {dir}: {same} files the same, {} different, {} not there",
        differ.len(),
        missing.len()
    );
    for n in differ.iter().take(10) {
        eprintln!("  different: {n}.xml");
    }
    for n in missing.iter().take(10) {
        eprintln!("  not there: {n}.xml");
    }
    let theirs =
        Items::from_xml_dir(std::path::Path::new(&dir)).unwrap_or_else(|e| fail(&e.to_string()));
    let theirs = list(&theirs);
    if theirs == ours {
        eprintln!("Every item's name and badge is the same from both.");
    } else {
        let (a, b): (Vec<_>, Vec<_>) = (ours.lines().collect(), theirs.lines().collect());
        eprintln!(
            "Item lists differ ({} items from the game, {} from the folder):",
            a.len(),
            b.len()
        );
        for (x, y) in a.iter().zip(&b).filter(|(x, y)| x != y).take(10) {
            eprintln!("  game:   {x}\n  folder: {y}");
        }
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("White Bag Puppy: {msg}");
    std::process::exit(1)
}
