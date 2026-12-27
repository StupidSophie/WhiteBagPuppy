# Rust Puppy

White Bag Puppy rewritten in Rust: the same pup (it watches Realm of the Mad God's traffic, posts your bags, runs the
UPE contest and keeps your logs), faster to start, smaller and lighter on memory. It shares its settings and every
log file with the Java pup, so you can switch between them, or run both (only one posts: see below).

| Crate | What it does |
|---|---|
| `wbp-proto` | The game's RC4 cipher, packet framing, finding the cipher position when joining a connection part way through (from its tick packets), and readers for all 34 packets the pup uses: UPDATE, NEWTICK, MAPINFO, CREATE_SUCCESS, chat, notifications, deaths, damage, trades, the vault, the forge, reward chests, quests, parties, shots, and the client's HELLO and MOVE. |
| `wbp-net` | Capture through Npcap (Windows) or libpcap, loaded when the program starts. Ethernet, loopback and Linux captures down to TCP, TCP put back in order, and one tracker per game connection. Also reads and writes pcap recordings, with the login blanked. |
| `wbp-items` | Item names and badges (UT, ST, T12, Potion...) and sprites from the game's own `resources.assets`: reads its XML text assets and sprite sheets straight out of the Unity file, names each item by the pup's `ItemInfo` rules, and cuts a sprite by reading only its rows. Nothing is written to disk. |
| `wbp-core` | The pup's game logic: loot bags (each held 900 ms while its items arrive, a full bag and its overflow as one post, the bag colours to post), item rarity from enchantment data, UPE upgrades (held 2.5 s before they count, swaps and different copies ignored, starting over after a gap), deaths (yours, and the game's notices for guildmates) and which account each game connection belongs to. Time is passed in, so a session replays exactly. |
| `wbp-upe` | The UPE contest: one character's run, scoring UT and ST drops (dismantling tier, modification, shiny, dungeon and Neo bonuses, reskins, class checks), Forge crafts and upgrades, in the same run file as the Java pup (`upe-contest.txt`), repairs of older runs included; and what a run does with each bag, craft, upgrade and death. |
| `wbp-post` | Posts: the message for a loot bag (Discord's webhook format, which Biscuit takes too), the link rules (Biscuit links, `&kind=`, Biscuit's moves), the pictures (the items' card, the bag and its icon, with sprites from the game files), and sending: one retry, Discord's "slow down", and an outbox for when Biscuit is restarting. |
| `wbp-app` | The engine the window and the logger share: captured frames in, what happened out as events (areas, characters, bags with their items, upgrades, deaths, the UPE), with posting on its own thread and the game files read in the background. |
| `wbp-gui` | Rust Puppy's window (`rust-puppy`), in egui with the Java pup's looks (Plushie, Midnight, Mono, Glass; dark mode and the main colours), every page, the overlays, the tray and the updater. |
| `wbp-sniff` | Logs the area you enter, your character, every loot bag with its items by name and rarity, UPE upgrades and deaths, for each game account. It can also record a session or replay one. |

## The Java version is the reference

`wbp-proto/tests/java_parity.rs` makes 20,000 packets of the first four types and 40,000 of the other 29: well-formed,
cut short, with random bytes changed, with lists of impossible lengths, and with every stat number 0–255. It reads
them with both this code and the pup's own Java parser (`parity/Parity.java`, built against
`build/WhiteBagPuppy.jar`) and checks that every field matches, by its Java name, including which packets both
refuse and how many bytes each used. It also compares the first 100,000 bytes of both RC4 keystreams. Text is read
the way Java reads it, broken UTF-8 included (checked on a million random byte strings).

One packet reads differently on purpose: CLAIM_REWARDS_INFO_PROMPT, whose layout the game has changed. The Java
library reads the old one and fails on every real prompt (the pup only logs them); this reads the current one, checked
on the prompts in the real session.

The code is ported from RealmShark (MIT, <https://github.com/X-com/RealmShark>), which the Puppy library builds on.
The library uses the same keys and the same numbers for all 166 packet types.

## The game logic matches the Java

`wbp-core/tests/java_tests.rs` is the pup's own Java tests for bags and UPE upgrades (`AllTests.java`), ported with the
same game messages and checks. `wbp-core/tests/java_parity.rs` feeds the same made-up inputs to this code and to the
pup's Java (`parity/CoreParity.java`): 20,000 enchantment entries (broken Base64 included), 5,000 map and player
names, 6,000 death notices (text and the game's JSON) and a 6,000-step script of slot and rarity changes for the
upgrade watcher. The bag tracker's Java runs on timers, so its rules are checked as scenarios
(`wbp-core/tests/bags.rs`), as are more router cases (`wbp-core/tests/router.rs`).

## The UPE contest matches the Java

`wbp-upe/tests/java_parity.rs` runs the same script through this code and the pup's `Contest`
(`parity/ContestParity.java`): 30 runs of bags, crafts, upgrades, restarts, deaths and summaries (2,096 steps), and
40 run files in older pups' formats loaded and repaired, compared step by step with the run file itself. One
difference on purpose: a run file whose oldest 7-field lines are owed points stops loading in the Java; this loads
it and makes them up. `wbp-upe/tests/flow.rs` covers the diary lines, the UPE posts and finding what the Forge made.

## Posts match the Java

`wbp-post/tests/java_parity.rs` makes the same posts with this code and with the pup's `DiscordWebhook`
(`parity/PostParity.java`) and compares them byte for byte: 3,000 bag posts (every colour, overflow, rarities,
shinies, mentions, notes, odd names), 4,000 links, the error hints and the upload bodies. `wbp-post/tests/cards.rs`
draws pictures with both: sprites made the game's way match pixel for pixel, and whole cards are the same size and
differ only along anti-aliased edges (under 1% of pixels; side-by-side pictures are kept in the build's temporary
folder). Sending is tested with a scripted network for every path the Java's `post` takes, and once over real HTTP.

## Items match the Java

`wbp-items/tests/java_parity.rs` names every item in `wbp-items/tests/data/xml` with both this code and the pup's
`ItemInfo.of` (`parity/ItemParity.java`) and compares name, badge and colour. The fixture covers tiers in labels
and only in the XML, UT/ST/Legendary, potions, treats, keys, shards, materials, text keys as names, the Beehemoth
armours and unknown ids. With `WBP_GAME_XML` set to the Java pup's `assets/xml`, it compares every item in the game.

`wbp-sniff --items list.txt --compare-xml <pup folder>/assets/xml` checks on a real PC that the Unity reader gives
the same XML files as the Java extracted, and the same item list.

## And the rest

Also compared with the Java's own output: the collection book (`LootBook`), badges (all 675, counted from made-up
logs), dry streaks, recaps (46 daily and weekly posts) and the friends leaderboard's numbers, the dungeon
completions read from characters' stats (`RealmCharacterStats`, 67 strings), the pixel pup's 259 outfits, the
looks' colours, and Copy debug info's hiding of links and ids.

## Recordings are safe to share

The first packet of every game connection (HELLO) carries the account's login token. `--record` holds a new
connection's frames back until its HELLO is complete, blanks the text of its long fields (token, hash, keys) to `x`,
keeping every length so the packet still reads and the stream and cipher still line up, and replaces the PC's IP and
hardware addresses. Recordings made
before this can be cleaned with `--scrub`.

## A real session

`wbp-net/tests/real_session.rs` replays a real recording (`wbp-net/tests/data/play.pcap`, made with
`wbp-sniff --record` on Windows): 8 connections through the vault, nexus, realm and a Pirate Cave, 4,371 packets.
It checks every area and character, that the cipher is found on a connection that was already open, and that every
packet the pup reads, in both directions (17 types in this session), decodes and uses all its bytes. The login fields of each HELLO are blanked in the file, with the same lengths.

## Settings are the Java pup's

`wbp-app` reads and writes `whitebag-notifier.properties` the way the Java pup does (`java.util.Properties`, as
Java 25 writes it), keeping every key, so either pup opens the other's settings. `wbp-app/tests/settings.rs` reads
3,000 made-up files (comments, continued lines, every separator, escapes good and broken, Latin-1, and UTF-8 and
UTF-16 with a byte-order mark, as Notepad saves them) with both this code and Java (`parity/PropsParity.java`), and
writes 1,500 sets of settings with both, byte for byte apart from the date line. One difference: half of a character
escaped in two parts (`\uD83D` alone) reads as U+FFFD, as Rust's text can't hold half a character. The UPE's
`upe.properties` is written the same way.

## The window

`rust-puppy` opens the window. It shares `whitebag-notifier.properties` with the Java pup (the folder it's started
in, or `--settings <file>`), and writes every file beside it in the Java pup's formats, so either pup reads the
other's.

```
cargo run --release -p wbp-gui                                   # the window (Npcap on Windows; run as administrator)
cargo run --release -p wbp-gui -- --replay play.pcap             # show a recording instead
cargo run --release -p wbp-gui -- --page loot --screenshot a.png # a picture of a page once it has settled, then close
cargo run --release -p wbp-gui -- --startup                      # straight to the tray, watching (Start with Windows)
```

- **Home:** the bags to sniff for and their sounds, the pup's card (start watching, the mini overlay), the diary.
  A fresh install opens on the first-time setup (Npcap, the Biscuit link, bags, start).
- **Loot:** this session's bags and History, Stats (colours, dry streaks, drop rates, best drops), the Collection
  (items, shinies, dungeons, holidays, quest chests; shareable to Discord), the Item finder and Total loot.
- **Fights:** DPS boards per run, History, Boss Kills, the DPS calculator and the Shatters puzzle solver.
- **Me:** Characters (this one and all, the graveyard), the Tinkerer's quests, Fame and Fame Bonuses (dungeon
  completions read from the game), the Vault, and Badges, Titles and the Wardrobe.
- **Chat:** the chat, trades and players. **Alerts:** enchant alerts, the dungeon callout, realm events.
  **UPE:** the contest.
- **Settings:** Discord links, the look, proc cooldowns, recaps and the friends leaderboard, This app (updates,
  closing to the tray, Start with Windows, backups) and Something not working? (the Connection check and Copy debug
  info).
- **Overlays:** the proc cooldowns and the mini overlay (run timer, live DPS, last white, dry streak, fame per hour,
  quests, next badge), each its own always-on-top window.

### With the Java pup

Both pups can run at once. Only the one with **Post from this pup** on (`rust.posting=true` for this one) posts,
and only that one writes the logs that count things (loot, runs, fights, fame, play time, trades, badges, quest
chests, dungeon completions), sends recaps and the leaderboard, and unlocks badges, so nothing is posted or counted
twice. Files that only keep the latest state (characters, the vault, names, owned items) are written by both.

### Updates and releases

Rust Puppy checks GitHub a minute after it opens and every 6 hours for a release tagged `rust-<version>` with
`rust-puppy.exe` on it, newer than its own (`wbp-gui`'s Cargo version). **Update now** (Settings > This app) backs up,
downloads, checks the SHA-256 GitHub lists, swaps the exe and reopens. Releases are made by hand with the
`rust-release` workflow (it checks the version, tests, builds and publishes a pre-release that's never "latest", so the
Java pup's own check doesn't see it).

`--screenshot` runs fine headless (`xvfb-run`), which is how the looks were checked against the Java pup's.

## Changes from the Java version

- **TCP:** sequence numbers wrap at 2^32 (the Java stalled there). A resent segment that overlaps data already
  read is trimmed instead of stalling the stream. A lost segment is skipped after a while, and the cipher is found
  again.
- **Cipher search:** the search for the cipher position makes one pass over the keystream, instead of copying the
  cipher state twice at every position.
- **Errors:** a broken packet is an error the caller handles, not an exception.
- **Settings:** written to a new file first and then put in place, so a pup closed mid-write doesn't leave half a file;
  the date line at the top is in UTC.

## Running it

```
cd rust
cargo test --release                                     # everything (the Java comparison needs ../build/WhiteBagPuppy.jar)
cargo run --release -p wbp-sniff                         # watch live (Npcap on Windows; run as administrator)
cargo run --release -p wbp-sniff -- --record play.pcap   # watch and keep a recording
cargo run --release -p wbp-sniff -- --replay play.pcap   # read a recording
cargo run --release -p wbp-sniff -- --scrub old.pcap new.pcap   # blank the login in an older recording
cargo run --release -p wbp-sniff -- --items items.txt   # read the game's items (--game <path> if not found)
cargo run --release -p wbp-sniff -- --sprites <pup folder>   # check sprites against the Java pup's assets
cargo run --release -p wbp-sniff -- --webhook <link>    # post white bags (--bags red,... or all; --mention <id>)
cargo run --release -p wbp-sniff -- --save-posts posts  # save each bag's post to a folder instead
cargo run --release -p wbp-sniff -- --upe-pick --webhook <link>   # a UPE run on the character you're on
```

`wbp-sniff` prints the engine's events (`wbp-app`): notes about connections, the game files and posting to stderr,
the game to stdout. `wbp-app/tests/engine.rs` checks the events from the real session and from made-up bags, deaths
and posts.

GitHub Actions runs the tests on Linux and Windows, and builds `wbp-sniff.exe` and the window's
`rust-puppy.exe` (the `wbp-sniff-windows` and `rust-puppy-windows` artifacts).

## Not ported yet

- The mini overlay's Shinies, Loot boosts, Dust and Guild pats rows, and its flash when a white bag drops.
- Boss Kills' realm-event merging, and Close calls (the last hits before a death).
- The Connection check's PC memory line, and moving badges from one account to another.
