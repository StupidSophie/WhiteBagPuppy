# White Bag Puppy in Rust

The pup is being rewritten in Rust to make it faster, smaller and lighter on memory. This is the first part: the
game-traffic core, and a small program that uses it to log bags.

| Crate | What it does |
|---|---|
| `wbp-proto` | The game's RC4 cipher, packet framing, finding the cipher position when joining a connection part way through (from its tick packets), and readers for all 34 packets the pup uses: UPDATE, NEWTICK, MAPINFO, CREATE_SUCCESS, chat, notifications, deaths, damage, trades, the vault, the forge, reward chests, quests, parties, shots, and the client's HELLO and MOVE. |
| `wbp-net` | Capture through Npcap (Windows) or libpcap, loaded when the program starts. Ethernet, loopback and Linux captures down to TCP, TCP put back in order, and one tracker per game connection. Also reads and writes pcap recordings, with the login blanked. |
| `wbp-items` | Item names and badges (UT, ST, T12, Potion...) and sprites from the game's own `resources.assets`: reads its XML text assets and sprite sheets straight out of the Unity file, names each item by the pup's `ItemInfo` rules, and cuts a sprite by reading only its rows. Nothing is written to disk. |
| `wbp-core` | The pup's game logic: loot bags (each held 900 ms while its items arrive, a full bag and its overflow as one post, the bag colours to post), item rarity from enchantment data, UPE upgrades (held 2.5 s before they count, swaps and different copies ignored, starting over after a gap), deaths (yours, and the game's notices for guildmates) and which account each game connection belongs to. Time is passed in, so a session replays exactly. |
| `wbp-upe` | The UPE contest: one character's run, scoring UT and ST drops (dismantling tier, modification, shiny, dungeon and Neo bonuses, reskins, class checks), Forge crafts and upgrades, in the same run file as the Java pup (`upe-contest.txt`), repairs of older runs included; and what a run does with each bag, craft, upgrade and death. |
| `wbp-post` | Posts: the message for a loot bag (Discord's webhook format, which Biscuit takes too), the link rules (Biscuit links, `&kind=`, Biscuit's moves), the pictures (the items' card, the bag and its icon, with sprites from the game files), and sending: one retry, Discord's "slow down", and an outbox for when Biscuit is restarting. |
| `wbp-app` | The engine the window and the logger share: captured frames in, what happened out as events (areas, characters, bags with their items, upgrades, deaths, the UPE), with posting on its own thread and the game files read in the background. |
| `wbp-gui` | The window (`white-bag-puppy`), in egui with the Java pup's Plushie look: Nunito and Fredoka from the pup's jar, the colours from `Pixel.java` (dark mode and the five main colours too), the sidebar, the pixel pup (in the month's hat), and the pages: Home (the bags to sniff for, the pup's card, the diary), Loot, UPE and Settings. |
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

`white-bag-puppy` opens the window. It shares `whitebag-notifier.properties` with the Java pup (the folder it's
started in, or `--settings <file>`), so the bags you sniff for, the rarity filter, the links, dark mode, the main
colour, "Start watching when the app opens" and the last page all carry over both ways. It reads the UPE run from the
same settings and `upe-contest.txt`, and runs the contest itself once **Post from this pup** is on: the UPE page has
contest mode, "Contest only", the UPE link, "Use the character I'm on now" (asking first before it resets a run with
points) and "Post my contest total". The engine keeps the contest's settings in the window's shared settings (it
reports the `contest.*` keys it changes, and the window saves them), so the window is the only one writing the file.

Bags, deaths and UPE posts find their way as the Java's `postUrl`: the `/pup` link in any box (bags, deaths, badges,
UPE) wins, with `&kind=` naming Biscuit's channel (bags go to your loot channels), unless `biscuit.preferWebhooks`
is on. It doesn't post until **Post from this pup** is on (Settings; `rust.posting=true`), so it and the Java pup don't both
post the same bags while both are around. Changing where or what it posts restarts watching, as the engine takes its
posting settings when it starts.

```
cargo run --release -p wbp-gui                                   # the window (Npcap on Windows; run as administrator)
cargo run --release -p wbp-gui -- --replay play.pcap             # show a recording instead
cargo run --release -p wbp-gui -- --page loot --screenshot a.png # a picture of a page once it has settled, then close
```

Fights, Me and Chat sit in the sidebar in the Java's order. **Fights** has the DPS boards of each run (a banner with
the team's numbers, a podium for the top three with their gear, every player's damage, share, DPS and damage taken,
Oryx 3's guarded hits, who used the incantation and runes), History (`fights-log.txt`, searchable, each fight opens
into its board) and Boss Kills (`dps-log.txt`). **Me** has This character (stats against the class's caps, gear,
inventory) and All characters (`character-items.txt`, and the Graveyard from `deaths.txt`). **Chat** has the chat
(filtered and searchable) and Players (your party, who left or died near you, everyone in view with their gear).
Settings has the Java pup's built-in backgrounds (Plain, Paw prints, Hearts, Stars, Clouds, Gingham, Confetti,
Sunset and Glow, in the app's own colours so they follow dark mode), saved as `background.preset`. Your own picture is
`background.png` beside the settings (PNG, JPEG, BMP or GIF), behind the whole window with the cards see-through over it
(`background.fit`, `background.position`, `card.opacity`, all on Settings). The app icon is picked there too (`app.icon`: the Java's twelve, the badge
ones opening with their badges from `badges.txt`), and changes the window's and taskbar's icon at once;
`white-bag-puppy.exe` itself carries the installer's pup (`installer/pup.ico`). Those files are written beside the settings in the Java pup's formats, so both pups share them. Not ported yet:
Boss Kills' realm-event merging, Close calls and the last hits before a death.

`wbp-core` holds their logic: `dps` (the Java's `DpsTracker`: your damage rolled shot by shot with the map's dice,
checked against the Java's own `Rng`), `roster` (`PlayersTracker`), `chat` (`ChatLog`), `characters` and
`fightlog` (the files), with scenario tests in `tests/dps.rs` and `tests/roster.rs`. Weapons' projectiles come from
the game files (`wbp-items`).

`--screenshot` runs fine headless (`xvfb-run`), which is how the look was checked against the Java pup's.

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
`white-bag-puppy.exe` (the `wbp-sniff-windows` and `white-bag-puppy-windows` artifacts).

## What's next

1. The rest of the Java's pages (Loot's stats and collection, Me's quests, fame, vault and badges, Chat's trades, events
   and realms), with recaps.
2. The UPE page's mini window, undo and test post.
3. The pup's sounds, the tray, and starting with Windows.
