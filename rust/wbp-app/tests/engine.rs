//! The engine reports what happens as events: the real recorded session, and made-up bags, deaths and posts.

use std::sync::{Arc, Mutex};

use wbp_app::{Engine, Event, PostConfig};
use wbp_core::bags::{BagKind, COLLECT_MS};
use wbp_core::deaths::PLAYER_DEATH;
use wbp_net::pcapfile;
use wbp_proto::game::Notification;
use wbp_proto::packets::{
    CreateSuccess, MapInfo, Object, ObjectStatus, Packet, Pos, Stat, StatValue, Update,
};

/// An engine whose events are kept.
fn engine() -> (Engine, Arc<Mutex<Vec<Event>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let keep = seen.clone();
    let e = Engine::new(Arc::new(move |ev| keep.lock().unwrap().push(ev)));
    (e, seen)
}

#[test]
fn the_real_session_as_events() {
    let (mut e, seen) = engine();
    let file = std::fs::File::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../wbp-net/tests/data/play.pcap"
    ))
    .unwrap();
    let mut rec = pcapfile::Reader::new(std::io::BufReader::new(file)).unwrap();
    let link = rec.link_type;
    while let Some(r) = rec.next_record().unwrap() {
        e.frame(link, &r.data, r.ts_us);
    }
    e.finish();
    assert_eq!(e.packets(), 4371);
    let seen = seen.lock().unwrap();
    let areas: Vec<String> = seen
        .iter()
        .filter_map(|ev| match ev {
            Event::Entered { map, .. } => Some(map.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        areas,
        [
            "Vault",
            "Nexus",
            "Nexus",
            "Realm of the Mad God",
            "Pirate Cave",
            "Realm of the Mad God"
        ]
    );
    let cave = seen
        .iter()
        .find_map(|ev| match ev {
            Event::Entered {
                map,
                modifiers,
                grade,
                ..
            } if map == "Pirate Cave" => Some((modifiers.clone(), grade.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        cave,
        (
            vec!["ELITEBOSS_3".to_string(), "WEAK_2".to_string()],
            Some("B".to_string())
        )
    );
    let chars: Vec<i32> = seen
        .iter()
        .filter_map(|ev| match ev {
            Event::Character { char_id, .. } => Some(*char_id),
            _ => None,
        })
        .collect();
    assert_eq!(chars, [23, 23, 19, 19, 19, 19]);
    let opened = seen
        .iter()
        .filter(|ev| matches!(ev, Event::Opened { .. }))
        .count();
    assert_eq!(opened, 8);
    assert!(seen.iter().any(|ev| matches!(ev, Event::Synced { .. })));
    // one account all along, so lines don't name it
    assert!(seen.iter().all(|ev| !matches!(ev, Event::Playing { .. })));
    assert_eq!(
        seen.iter()
            .find(|ev| matches!(ev, Event::Character { .. }))
            .unwrap()
            .line()
            .unwrap(),
        "Playing character #23 (object 585)"
    );
}

fn map(name: &str) -> Packet {
    Packet::MapInfo(MapInfo {
        width: 0,
        height: 0,
        name: name.into(),
        display_name: String::new(),
        realm_name: String::new(),
        seed: 0,
        background: 0,
        difficulty: 0.0,
        allow_teleport: false,
        no_save: false,
        show_displays: false,
        max_players: 0,
        game_opened_time: 0,
        version: String::new(),
        unknown1: 0,
        view_distance: 0,
        unknown2: false,
        unknown_int: 0,
        modifiers: String::new(),
        bg_color: 0,
        realm_score: None,
    })
}

fn bag(id: i32, kind: BagKind, items: &[i32]) -> Packet {
    Packet::Update(Update {
        pos: Pos::default(),
        level_type: 0,
        tiles: vec![],
        new_objects: vec![Object {
            kind: kind.object_type() as u16,
            status: ObjectStatus {
                id,
                pos: Pos { x: 10.25, y: 20.5 },
                stats: items
                    .iter()
                    .enumerate()
                    .map(|(k, &i)| Stat {
                        id: 8 + k as u8,
                        value: StatValue::Int(i),
                        extra: 0,
                    })
                    .collect(),
            },
        }],
        drops: vec![],
    })
}

fn notice(text: &str) -> Packet {
    Packet::Notification(Notification {
        effect: PLAYER_DEATH,
        message: Some(text.into()),
        ..Default::default()
    })
}

#[test]
fn bags_come_out_once_their_wait_is_over_and_are_saved_when_posting() {
    let dir = std::env::temp_dir().join(format!("wbp-app-posts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut e, seen) = engine();
    e.set_posting(PostConfig {
        save: Some(dir.clone()),
        kinds: PostConfig::default_kinds(),
        deaths: true,
        outbox: dir.join("outbox"),
        ..Default::default()
    });
    e.decoded(1, map("Nexus"), 0);
    e.decoded(
        1,
        Packet::CreateSuccess(CreateSuccess {
            object_id: 77,
            char_id: 5,
            text: String::new(),
        }),
        0,
    );
    e.decoded(1, bag(900, BagKind::White, &[0xc06, -1, 0xa1e]), 1000);
    e.decoded(1, bag(901, BagKind::Gold, &[0xa1e]), 1000);
    let bags = |seen: &Mutex<Vec<Event>>| {
        seen.lock()
            .unwrap()
            .iter()
            .filter(|ev| matches!(ev, Event::Bag { .. }))
            .count()
    };
    assert_eq!(bags(&seen), 0, "a bag waits while its items arrive");
    e.poll(1000 + COLLECT_MS + 1);
    assert_eq!(bags(&seen), 2);
    {
        let seen = seen.lock().unwrap();
        let white = seen
            .iter()
            .find_map(|ev| match ev {
                Event::Bag { drop, items, .. } if drop.kind == BagKind::White => {
                    Some((drop.clone(), items.clone()))
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(white.0.map_name, "Nexus");
        assert_eq!(
            white.1.iter().map(|i| i.id).collect::<Vec<_>>(),
            [0xc06, 0xa1e]
        );
        // no game files here: items show by number
        assert!(white.1.iter().all(|i| i.name.is_none()));
        let line = Event::Bag {
            account: wbp_app::Account { index: 0, of: 1 },
            drop: white.0.clone(),
            items: white.1.clone(),
        }
        .line()
        .unwrap();
        assert_eq!(line, "White bag in Nexus at (10.2, 20.5): 3078, 2590");
    }
    // a guildmate's death, said once in 90 s
    e.decoded(
        1,
        notice("Bob died at level 12, killed by Oryx the Mad God."),
        2000,
    );
    e.decoded(
        1,
        notice("Bob died at level 12, killed by Oryx the Mad God."),
        3000,
    );
    e.finish();
    let seen = seen.lock().unwrap();
    let deaths: Vec<String> = seen
        .iter()
        .filter(|ev| matches!(ev, Event::GuildDeath { .. }))
        .map(|ev| ev.line().unwrap())
        .collect();
    assert_eq!(deaths, ["Bob died at level 12, killed by Oryx the Mad God"]);
    // only the white bag is posted (white bags by default; not the gold one), and the death
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|f| f.ok())
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".json"))
        .collect();
    files.sort();
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(files.iter().any(|f| f.ends_with("White.json")), "{files:?}");
    assert!(files.iter().any(|f| f.contains("death Bob")), "{files:?}");
    assert!(seen
        .iter()
        .any(|ev| matches!(ev, Event::Note(n) if n.starts_with("(saved the White bag post"))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_second_account_is_named() {
    let a = wbp_app::Account { index: 1, of: 2 };
    let ev = Event::Character {
        account: a,
        char_id: 3,
        object_id: 9,
    };
    assert_eq!(
        ev.line().unwrap(),
        "[account 2] Playing character #3 (object 9)"
    );
    let one = wbp_app::Account { index: 0, of: 1 };
    assert_eq!(one.to_string(), "");
}

#[test]
fn only_bags_rare_enough_are_posted() {
    use wbp_core::enchant::Rarity;
    let dir = std::env::temp_dir().join(format!("wbp-app-rare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut e, seen) = engine();
    e.set_posting(PostConfig {
        url: Some("https://discord.com/api/webhooks/0/not-sent".into()),
        save: Some(dir.clone()),
        kinds: PostConfig::default_kinds(),
        min_rarity: Rarity::Rare as u8,
        outbox: dir.join("outbox"),
        ..Default::default()
    });
    e.decoded(1, map("Nexus"), 0);
    // no enchantment data: every item is plain, so nothing is rare enough
    e.decoded(1, bag(900, BagKind::White, &[0xc06]), 1000);
    e.poll(1000 + COLLECT_MS + 1);
    let said: Vec<String> = seen
        .lock()
        .unwrap()
        .iter()
        .filter_map(|ev| match ev {
            Event::Note(n) => Some(n.clone()),
            _ => None,
        })
        .collect();
    assert!(
        said.iter()
            .any(|n| n == "*sniffs* nothing Rare or better in it, so it stays off Discord."),
        "{said:?}"
    );
    e.finish();
    let posts = std::fs::read_dir(&dir).map_or(0, |d| {
        d.flatten()
            .filter(|f| f.file_name().to_string_lossy().ends_with(".json"))
            .count()
    });
    assert_eq!(posts, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The UPE contest in the engine, its settings reported instead of written (as the window keeps them): picking the
/// character you're on, and a UT drop that scores.
#[test]
fn the_upe_reports_its_settings() {
    use std::collections::BTreeMap;
    use std::sync::OnceLock;
    let dir = std::env::temp_dir().join(format!("wbp-app-upe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let files = Arc::new(OnceLock::new());
    let items = wbp_items::Items::from_xml_dir(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../wbp-upe/tests/data/xml"
    )))
    .unwrap();
    let _ = files.set(wbp_items::GameFiles {
        items,
        sprites: wbp_items::sprites::Sprites::new(std::path::Path::new(""), &[], &[]),
        enchants: Default::default(),
        mods: Default::default(),
        enchant_names: Default::default(),
        texts: 0,
    });
    let seen = Arc::new(Mutex::new(Vec::new()));
    let keep = seen.clone();
    let mut e = Engine::with_game_files(Arc::new(move |ev| keep.lock().unwrap().push(ev)), files);
    let mut props = BTreeMap::new();
    props.insert("contest.on".to_string(), "true".to_string());
    props.insert("theme.dark".to_string(), "true".to_string());
    e.set_upe(wbp_app::UpeConfig {
        props,
        props_file: None,
        run_file: dir.join("upe-contest.txt"),
        pick: false,
    });
    // nothing has changed yet
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .all(|ev| !matches!(ev, Event::UpeSettings(_))));
    e.decoded(1, map("Realm of the Mad God"), 0);
    e.decoded(
        1,
        Packet::CreateSuccess(CreateSuccess {
            object_id: 77,
            char_id: 7,
            text: String::new(),
        }),
        0,
    );
    e.decoded(
        1,
        Packet::Update(Update {
            pos: Pos::default(),
            level_type: 0,
            tiles: vec![],
            new_objects: vec![Object {
                kind: 0x030e,
                status: ObjectStatus {
                    id: 77,
                    pos: Pos::default(),
                    stats: vec![Stat {
                        id: wbp_core::players::stat::NAME,
                        value: StatValue::Text("Sophie".into()),
                        extra: 0,
                    }],
                },
            }],
            drops: vec![],
        }),
        100,
    );
    assert!(
        e.upe_pick_now(),
        "the character's known, so it's picked now"
    );
    let changes = |seen: &Mutex<Vec<Event>>| -> BTreeMap<String, Option<String>> {
        let mut all = BTreeMap::new();
        for ev in seen.lock().unwrap().iter() {
            if let Event::UpeSettings(m) = ev {
                all.extend(m.clone());
            }
        }
        all
    };
    let c = changes(&seen);
    assert_eq!(
        c.get("contest.charId"),
        Some(&Some("7".to_string())),
        "{c:?}"
    );
    assert_eq!(c.get("contest.name"), Some(&Some("Sophie".to_string())));
    assert!(
        c.keys().all(|k| k.starts_with("contest.")),
        "only the contest's keys: {c:?}"
    );
    // a UT staff the wizard can use drops
    e.decoded(1, bag(900, BagKind::White, &[0x1001]), 1000);
    e.poll(1000 + COLLECT_MS + 1);
    let c = changes(&seen);
    let total: i32 = c
        .get("contest.total")
        .cloned()
        .flatten()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0);
    assert!(total > 0, "{c:?}");
    assert!(std::fs::read_to_string(dir.join("upe-contest.txt"))
        .unwrap()
        .contains("Staff of Tiers"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The real session gives the window your character, the players in view, the chat and the leaderboards, and
/// writes the Java pup's files when a data folder is set.
#[test]
fn the_real_session_feeds_the_pages() {
    let dir = std::env::temp_dir().join(format!("wbp-app-pages-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // something in the recording (no game files here, so it's "Enemy #3548") killed this account once before
    std::fs::write(
        dir.join("deaths.txt"),
        "{\"account\":\"5553575208353792\",\"charId\":1,\"classType\":782,\"at\":1700000000,\"killedBy\":\"Enemy #3548\"}\n",
    )
    .unwrap();
    let (mut e, seen) = engine();
    e.set_data_dir(dir.clone());
    let file = std::fs::File::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../wbp-net/tests/data/play.pcap"
    ))
    .unwrap();
    let mut rec = pcapfile::Reader::new(std::io::BufReader::new(file)).unwrap();
    let link = rec.link_type;
    while let Some(r) = rec.next_record().unwrap() {
        e.frame(link, &r.data, r.ts_us);
    }
    e.finish();
    let seen = seen.lock().unwrap();
    let count = |f: &dyn Fn(&Event) -> bool| seen.iter().filter(|ev| f(ev)).count();
    // a danger warning for it, once per map at most
    let dangers: Vec<_> = seen
        .iter()
        .filter_map(|ev| match ev {
            Event::Danger {
                enemy,
                deaths,
                nearly,
                ..
            } => Some((enemy.clone(), *deaths, *nearly)),
            _ => None,
        })
        .collect();
    let maps = count(&|ev| matches!(ev, Event::Dungeon { .. } | Event::LoadedIn { .. }));
    assert!(
        !dangers.is_empty()
            && dangers
                .iter()
                .all(|d| *d == ("Enemy #3548".to_string(), 1, 0)),
        "danger warnings: {dangers:?}"
    );
    assert!(
        dangers.len() <= maps.max(1) * 2,
        "one per map: {} for {maps}",
        dangers.len()
    );
    let me = count(&|ev| matches!(ev, Event::Me { .. }));
    let players = count(&|ev| matches!(ev, Event::Players { .. }));
    let chat = count(&|ev| matches!(ev, Event::Chat { .. }));
    let fights = count(&|ev| matches!(ev, Event::Fights { .. }));
    let boards: usize = seen
        .iter()
        .filter_map(|ev| match ev {
            Event::Fights { runs, .. } => Some(runs.iter().map(|r| r.boards.len()).sum::<usize>()),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let named: usize = seen
        .iter()
        .filter_map(|ev| match ev {
            Event::Players { players, .. } => Some(players.len()),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let chars = wbp_core::characters::read_chars(&dir.join("character-items.txt"));
    // (recorded: 47 updates of you, up to 63 players in view, 15 chat lines, 3 boards in the Pirate Cave)
    assert!(chat > 0, "chat");
    assert!(fights > 0 && boards > 0, "the Pirate Cave's boards");
    assert!(me > 0, "your character");
    assert!(players > 0 && named > 0, "players in view");
    assert!(!chars.is_empty(), "character-items.txt");
    // the vault visit: the first account's vault is vault.txt, and what's in it (and on you) counts as owned
    assert!(
        seen.iter().any(|e| matches!(e, Event::LegacyOwner(_))),
        "the first account"
    );
    let vault = wbp_app::vault::Store::load(&dir.join("vault.txt"));
    assert_eq!(
        (
            vault.regular.vault.len(),
            wbp_app::vault::count(&vault.regular.vault)
        ),
        (96, 52),
        "vault.txt"
    );
    let owned = wbp_app::collection::read_owned(&dir.join("owned-items.txt"));
    assert!(
        owned.iter().any(|o| o.place == "vault"),
        "owned-items.txt: the vault"
    );
    assert!(
        owned.iter().any(|o| o.place == "character"),
        "owned-items.txt: your character"
    );
    // the game said how many times each character has done each dungeon, and what the character is
    let fame = wbp_app::fame_dungeons::read(&dir.join("fame-dungeons.txt"));
    assert!(
        fame.iter().any(|c| c.from_game()
            && c.game.get("Pirate Cave").is_some_and(|n| *n > 0)
            && !c.label.is_empty()),
        "fame-dungeons.txt: {fame:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Changing the settings while watching keeps the area and character already seen: the bag post names both
/// (starting over used to forget them, and the post said "somewhere~" and "you!").
#[test]
fn new_settings_keep_the_area_and_character() {
    let dir = std::env::temp_dir().join(format!("wbp-app-reconf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut e, seen) = engine();
    let cfg = PostConfig {
        save: Some(dir.clone()),
        kinds: PostConfig::default_kinds(),
        outbox: dir.join("outbox"),
        ..Default::default()
    };
    e.set_posting(cfg.clone());
    e.decoded(1, map("Haunted Cemetery"), 0);
    e.decoded(
        1,
        Packet::CreateSuccess(CreateSuccess {
            object_id: 77,
            char_id: 5,
            text: String::new(),
        }),
        0,
    );
    e.decoded(
        1,
        Packet::Update(Update {
            pos: Pos::default(),
            level_type: 0,
            tiles: vec![],
            new_objects: vec![Object {
                kind: 782,
                status: ObjectStatus {
                    id: 77,
                    pos: Pos::default(),
                    stats: vec![Stat {
                        id: 31,
                        value: StatValue::Text("Sophie".into()),
                        extra: 0,
                    }],
                },
            }],
            drops: vec![],
        }),
        10,
    );
    // new links saved on Settings, mid-dungeon
    e.reconfigure(Some(cfg.clone()), None);
    e.reconfigure(None, None);
    e.reconfigure(Some(cfg), None);
    e.decoded(1, bag(900, BagKind::White, &[0xc06]), 1000);
    e.poll(1000 + COLLECT_MS + 1);
    e.finish();
    let drop = seen
        .lock()
        .unwrap()
        .iter()
        .find_map(|ev| match ev {
            Event::Bag { drop, .. } => Some(drop.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(drop.map_name, "Haunted Cemetery");
    assert_eq!(drop.player_name, "Sophie");
    let post = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|f| f.ok())
        .find(|f| f.file_name().to_string_lossy().ends_with("White.json"))
        .map(|f| std::fs::read_to_string(f.path()).unwrap())
        .expect("the bag was posted once");
    assert!(
        post.contains("Haunted Cemetery") && post.contains("Sophie"),
        "{post}"
    );
    assert!(
        !post.contains("somewhere~") && !post.contains("you!"),
        "{post}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Java 2.34.75: a shiny you put on goes to Biscuit once (not one you were wearing when you loaded in), and so does a
/// guildmate's in view.
#[test]
fn shiny_gear_is_sent_to_biscuit_once() {
    use std::sync::OnceLock;
    use wbp_proto::packets::NewTick;
    let dir = std::env::temp_dir().join(format!("wbp-app-shiny-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let files = Arc::new(OnceLock::new());
    let items = wbp_items::Items::from_xml_dir(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../wbp-upe/tests/data/xml"
    )))
    .unwrap();
    let _ = files.set(wbp_items::GameFiles {
        items,
        sprites: wbp_items::sprites::Sprites::new(std::path::Path::new(""), &[], &[]),
        enchants: Default::default(),
        mods: Default::default(),
        enchant_names: Default::default(),
        texts: 0,
    });
    let mut e = Engine::with_game_files(Arc::new(|_| {}), files);
    // nothing goes out: the posts are kept here
    let sent = Arc::new(Mutex::new(Vec::<String>::new()));
    let keep = sent.clone();
    let send: wbp_post::send::Transport = Arc::new(move |url: &str, _: &str, _: &[u8]| {
        keep.lock().unwrap().push(url.to_string());
        Ok((204, None, String::new()))
    });
    let mut links = std::collections::HashMap::new();
    links.insert(
        "webhook.url".to_string(),
        "https://femcore.gay/pup/post?code=abc".to_string(),
    );
    e.set_posting_with(
        PostConfig {
            save: Some(dir.clone()),
            kinds: PostConfig::default_kinds(),
            links,
            outbox: dir.join("outbox"),
            ..Default::default()
        },
        send,
    );
    let me = |gear: [i32; 4], guild: &str| {
        let mut stats = vec![
            Stat {
                id: wbp_core::players::stat::NAME,
                value: StatValue::Text("Sophie".into()),
                extra: 0,
            },
            Stat {
                id: wbp_core::players::stat::GUILD,
                value: StatValue::Text(guild.into()),
                extra: 0,
            },
        ];
        for (k, g) in gear.iter().enumerate() {
            stats.push(Stat {
                id: 8 + k as u8,
                value: StatValue::Int(*g),
                extra: 0,
            });
        }
        stats
    };
    let tick = |stats: Vec<Stat>| {
        Packet::NewTick(NewTick {
            tick_id: 0,
            tick_time: 0,
            server_real_time_ms: 0,
            server_last_rtt_ms: 0,
            statuses: vec![ObjectStatus {
                id: 77,
                pos: Pos::default(),
                stats,
            }],
        })
    };
    e.decoded(1, map("Nexus"), 0);
    e.decoded(
        1,
        Packet::CreateSuccess(CreateSuccess {
            object_id: 77,
            char_id: 7,
            text: String::new(),
        }),
        0,
    );
    // loaded in wearing the shiny Glow Wand: quiet. A guildmate beside you wears the shiny staff.
    let mut mate = me([0x100b, -1, -1, -1], "Femcore");
    mate[0].value = StatValue::Text("Ann".into());
    e.decoded(
        1,
        Packet::Update(Update {
            pos: Pos::default(),
            level_type: 0,
            tiles: vec![],
            new_objects: vec![
                Object {
                    kind: 0x030e,
                    status: ObjectStatus {
                        id: 77,
                        pos: Pos::default(),
                        stats: me([0x101d, -1, -1, -1], "Femcore"),
                    },
                },
                Object {
                    kind: 0x030e,
                    status: ObjectStatus {
                        id: 78,
                        pos: Pos::default(),
                        stats: mate,
                    },
                },
            ],
            drops: vec![],
        }),
        100,
    );
    // you swap to the shiny staff, then back and forth: sent once
    e.decoded(1, tick(me([0x100b, -1, -1, -1], "Femcore")), 3200);
    e.decoded(1, tick(me([0x101d, -1, -1, -1], "Femcore")), 6400);
    e.decoded(1, tick(me([0x100b, -1, -1, -1], "Femcore")), 9600);
    e.finish();
    let mut urls: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().ends_with(".url.txt"))
        .map(|f| std::fs::read_to_string(f.path()).unwrap())
        .collect();
    urls.sort();
    assert_eq!(urls.len(), 2, "{urls:?}");
    let guildmate = urls.iter().find(|u| u.contains("&seen=1")).unwrap();
    assert!(guildmate.starts_with(
        "https://femcore.gay/pup/post?code=abc&kind=shiny_equips&seen=1&player=Ann&character=-1&class="
    ));
    assert!(guildmate.contains(&format!("&item={}&slot=0&rarity=0&", 0x100b)));
    assert!(guildmate.ends_with("&event=seen-ann-4107"), "{guildmate}");
    let mine = urls.iter().find(|u| !u.contains("&seen=1")).unwrap();
    assert!(mine.contains("&player=Sophie&character=7&"), "{mine}");
    assert!(mine.ends_with("&event=shiny-7-4107"), "{mine}");
    let mut out = sent.lock().unwrap().clone();
    out.sort();
    assert_eq!(out, urls, "both went to Biscuit");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Java's `GuildOnline`: about once a minute while you play, Biscuit hears who you are, where, what the game shows of
/// you and the guildmates beside you; when you stop, that you've gone.
#[test]
fn biscuit_hears_who_is_online() {
    use std::sync::OnceLock;
    use wbp_proto::packets::NewTick;
    let files = Arc::new(OnceLock::new());
    let items = wbp_items::Items::from_xml_dir(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../wbp-upe/tests/data/xml"
    )))
    .unwrap();
    let _ = files.set(wbp_items::GameFiles {
        items,
        sprites: wbp_items::sprites::Sprites::new(std::path::Path::new(""), &[], &[]),
        enchants: Default::default(),
        mods: Default::default(),
        enchant_names: Default::default(),
        texts: 0,
    });
    let mut e = Engine::with_game_files(Arc::new(|_| {}), files);
    let sent = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let keep = sent.clone();
    let send: wbp_post::send::Transport = Arc::new(move |url: &str, _: &str, body: &[u8]| {
        keep.lock()
            .unwrap()
            .push((url.to_string(), String::from_utf8_lossy(body).into_owned()));
        Ok((200, None, String::new()))
    });
    let mut links = std::collections::HashMap::new();
    links.insert(
        "deaths.url".to_string(),
        "https://femcore.gay/pup/post?code=abc&kind=deaths".to_string(),
    );
    let dir = std::env::temp_dir().join(format!("wbp-app-online-{}", std::process::id()));
    e.set_posting_with(
        PostConfig {
            links,
            online: true,
            outbox: dir.join("outbox"),
            ..Default::default()
        },
        send,
    );
    let s = |id: u8, v: StatValue| Stat {
        id,
        value: v,
        extra: 0,
    };
    use wbp_core::players::stat;
    e.decoded(1, map("Realm of the Mad God"), 0);
    e.decoded(
        1,
        Packet::CreateSuccess(CreateSuccess {
            object_id: 77,
            char_id: 7,
            text: String::new(),
        }),
        0,
    );
    let player = |id: i32, stats: Vec<Stat>| Object {
        kind: 0x030e,
        status: ObjectStatus {
            id,
            pos: Pos::default(),
            stats,
        },
    };
    e.decoded(
        1,
        Packet::Update(Update {
            pos: Pos::default(),
            level_type: 0,
            tiles: vec![],
            new_objects: vec![
                player(
                    77,
                    vec![
                        s(stat::NAME, StatValue::Text("Sophie".into())),
                        s(stat::GUILD, StatValue::Text("Femcore".into())),
                        s(stat::STARS, StatValue::Int(75)),
                        s(stat::ACCOUNT_FAME, StatValue::Int(12000)),
                        s(stat::GUILD_RANK, StatValue::Int(40)),
                        s(stat::FAME, StatValue::Int(321)),
                        s(8, StatValue::Int(0x101d)),
                    ],
                ),
                player(
                    78,
                    vec![
                        s(stat::NAME, StatValue::Text("Ann".into())),
                        s(stat::GUILD, StatValue::Text("Femcore".into())),
                    ],
                ),
                player(
                    79,
                    vec![
                        s(stat::NAME, StatValue::Text("Bob".into())),
                        s(stat::GUILD, StatValue::Text("Other".into())),
                    ],
                ),
            ],
            drops: vec![],
        }),
        100,
    );
    let tick = Packet::NewTick(NewTick {
        tick_id: 0,
        tick_time: 0,
        server_real_time_ms: 0,
        server_last_rtt_ms: 0,
        statuses: vec![],
    });
    e.decoded(1, tick.clone(), 200);
    e.poll(300);
    e.poll(30_000); // not yet a minute
    e.poll(61_000); // a minute on, but no tick for 60 s: gone
    e.finish();
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert!(sent
        .iter()
        .all(|(u, _)| u == "https://femcore.gay/pup/online?code=abc"));
    let r: serde_json::Value = serde_json::from_str(&sent[0].1).unwrap();
    let me = &r["me"];
    assert_eq!(me["name"], "Sophie");
    assert_eq!(me["map"], "In the realm");
    assert_eq!(me["fame"], 321);
    assert_eq!(me["stars"], 75);
    assert_eq!(me["afame"], 12000);
    assert_eq!(me["grank"], 40);
    assert_eq!(me["char"], 7);
    assert_eq!(me["gear"], serde_json::json!([0x101d, -1, -1, -1]));
    let seen: Vec<&str> = r["seen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(seen, ["Ann"], "only your guild");
    assert_eq!(sent[1].1, r#"{"me":{"name":"Sophie","offline":true}}"#);
}
