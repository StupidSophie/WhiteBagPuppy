//! White Bag Puppy (Rust), first step: watches the game and logs where you are, your character and every loot bag
//! that drops, with its items. No window yet.
//!
//!     wbp-sniff                       watch live (needs Npcap on Windows, libpcap elsewhere; run as admin/root)
//!     wbp-sniff --record play.pcap    watch live and keep a recording of the game traffic
//!     wbp-sniff --replay play.pcap    read a recording instead
//!     wbp-sniff --scrub old.pcap new.pcap   blank the login in a recording made before recordings did that
//!     wbp-sniff --items [list.txt]    read the game's items, and write them all to a list
//!     wbp-sniff --items list.txt --compare-xml <WhiteBagPuppy>\assets\xml
//!                                     also check the game files read the same as the Java pup's copy of them
//!
//! Item names come from the game's own files (`resources.assets`), found where the game installs, or given with
//! `--game <file or folder>`.
//!
//! Recordings have the login in each HELLO blanked and the PC's own addresses replaced (see `wbp_net::scrub`), so
//! they're safe to share.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use wbp_items::Items;
use wbp_net::live::Pcap;
use wbp_net::pcapfile;
use wbp_net::scrub::Scrubber;
use wbp_net::wire;
use wbp_net::{NetEvent, Tracker};
use wbp_proto::packets::{ObjectStatus, Packet, StatValue};
use wbp_proto::stream::Event;

/// The bags the pup knows (object type, name), as `BagType` in the Java.
const BAGS: [(u16, &str); 14] = [
    (1292, "White"),
    (1296, "Boosted White"),
    (1708, "Red"),
    (1728, "Boosted Red"),
    (1295, "Orange"),
    (1727, "Boosted Orange"),
    (1294, "Gold"),
    (1724, "Boosted Gold"),
    (1288, "Egg Basket"),
    (1723, "Boosted Egg Basket"),
    (1291, "Blue"),
    (1726, "Boosted Blue"),
    (1289, "Cyan"),
    (1725, "Boosted Cyan"),
];

/// Inventory slots are stats 8 to 15 (an item's object type, -1 for empty).
const INVENTORY: std::ops::RangeInclusive<u8> = 8..=15;

struct Bag {
    name: &'static str,
    items: [i32; 8],
}

#[derive(Default)]
struct Game {
    area: String,
    bags: HashMap<i32, Bag>,
    packets: u64,
    /// the game's items, once read (in the background, so watching starts straight away)
    items: Arc<OnceLock<Items>>,
}

fn items_of(status: &ObjectStatus, items: &mut [i32; 8]) -> bool {
    let mut changed = false;
    for st in &status.stats {
        if INVENTORY.contains(&st.id) {
            if let StatValue::Int(v) = st.value {
                let slot = (st.id - 8) as usize;
                changed |= items[slot] != v;
                items[slot] = v;
            }
        }
    }
    changed
}

fn show_items(items: &[i32; 8], known: Option<&Items>) -> String {
    let ids: Vec<String> = items
        .iter()
        .filter(|&&i| i > 0)
        .map(|&i| match known {
            Some(k) => {
                let info = k.info(i);
                if info.badge.is_empty() {
                    info.name
                } else {
                    format!("{} [{}]", info.name, info.badge)
                }
            }
            None => i.to_string(),
        })
        .collect();
    if ids.is_empty() {
        "empty".into()
    } else {
        ids.join(", ")
    }
}

impl Game {
    fn packet(&mut self, incoming: bool, kind: u8, payload: &[u8]) {
        self.packets += 1;
        if !incoming {
            return;
        }
        let p = match Packet::decode(kind, payload) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("  couldn't read a type {kind} packet: {e}");
                return;
            }
        };
        match p {
            Packet::MapInfo(m) => {
                self.bags.clear();
                self.area = m.name.clone();
                let (mods, grade) = m.modifier_parts();
                let mods: Vec<String> = mods
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect();
                println!(
                    "Entered {}{}{}",
                    m.name,
                    if mods.is_empty() {
                        String::new()
                    } else {
                        format!(" (modifiers: {})", mods.join("; "))
                    },
                    grade.map(|g| format!(" grade {g}")).unwrap_or_default()
                );
            }
            Packet::CreateSuccess(c) => {
                println!("Playing character #{} (object {})", c.char_id, c.object_id)
            }
            Packet::Update(u) => {
                for o in &u.new_objects {
                    if let Some(&(_, name)) = BAGS.iter().find(|(t, _)| *t == o.kind) {
                        let mut items = [-1; 8];
                        items_of(&o.status, &mut items);
                        println!(
                            "{name} bag in {} at ({:.1}, {:.1}): {}",
                            self.area,
                            o.status.pos.x,
                            o.status.pos.y,
                            show_items(&items, self.items.get())
                        );
                        self.bags.insert(o.status.id, Bag { name, items });
                    }
                }
                for gone in &u.drops {
                    self.bags.remove(gone);
                }
            }
            Packet::NewTick(t) => {
                for s in &t.statuses {
                    if let Some(bag) = self.bags.get_mut(&s.id) {
                        if items_of(s, &mut bag.items) {
                            println!(
                                "  {} bag now: {}",
                                bag.name,
                                show_items(&bag.items, self.items.get())
                            );
                        }
                    }
                }
            }
            _ => {} // packets this logger doesn't show
        }
    }
}

fn run(events: &mut Vec<NetEvent>, game: &mut Game) {
    for e in events.drain(..) {
        match e {
            NetEvent::Opened {
                conn,
                fresh,
                server,
            } => eprintln!(
                "[connection {conn}] to {}.{}.{}.{} ({})",
                server[0],
                server[1],
                server[2],
                server[3],
                if fresh {
                    "from its start"
                } else {
                    "already going: finding the cipher"
                }
            ),
            NetEvent::Stream {
                conn,
                incoming,
                event,
            } => {
                let dir = if incoming { "server" } else { "client" };
                match event {
                    Event::Synced { offset, tick } => {
                        eprintln!("[connection {conn}] {dir} side in step (keystream offset {offset}, tick {tick})")
                    }
                    other => eprintln!("[connection {conn}] {dir} side: {other:?}"),
                }
            }
            NetEvent::Gap {
                conn,
                incoming,
                gap,
            } => eprintln!(
                "[connection {conn}] {} lost {} bytes",
                if incoming { "server" } else { "client" },
                gap.missing
            ),
            NetEvent::Closed { conn } => eprintln!("[connection {conn}] closed"),
            NetEvent::Packet {
                incoming, frame, ..
            } => game.packet(incoming, frame.kind, &frame.payload),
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

    let mut game = Game::default();
    let scrubbing = args.iter().any(|a| a == "--scrub");
    match game_file.filter(|_| !scrubbing) {
        Some(path) => {
            let cell = game.items.clone();
            std::thread::spawn(move || {
                let t = Instant::now();
                match Items::from_game(&path) {
                    Ok(items) => {
                        eprintln!(
                            "(read {} items from the game files in {:.2?})",
                            items.item_ids().len(),
                            t.elapsed()
                        );
                        let _ = cell.set(items);
                    }
                    Err(e) => eprintln!(
                        "(couldn't read the game files at {}: {e}; items show as numbers)",
                        path.display()
                    ),
                }
            });
        }
        None => eprintln!(
            "(game files not found, so items show as numbers: give their place with --game)"
        ),
    }
    let mut tracker = Tracker::new();
    let mut events = Vec::new();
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
            if let Ok(seg) = wire::segment(link, &r.data) {
                tracker.segment(&seg, |e| events.push(e));
                run(&mut events, &mut game);
            }
        }
        eprintln!(
            "Read {} game packets in {:.2?}",
            game.packets,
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
        let Ok(seg) = wire::segment(c.link_type, &c.data) else {
            continue;
        };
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
        tracker.segment(&seg, |e| events.push(e));
        run(&mut events, &mut game);
    }
    stop.store(true, Ordering::Relaxed);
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
