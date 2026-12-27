# White Bag Puppy 🐶

A little desktop pup for **Realm of the Mad God**. She barks in your Discord when a white bag drops, and keeps track of your loot, fights, fame and UPE points while you play.

<p align="center"><img src="images/app.png" alt="White Bag Puppy" width="640"></p>

The pup rewritten in Rust, Rust Puppy, lives in its own repo: [RustPuppy](https://github.com/StupidSophie/RustPuppy).

## What she does

- **Bag posts**: pictures and rarity of every white bag (and the other bags you choose), posted to Discord.
- **Loot, fights and fame**: logs of your runs, kills, deaths and badges.
- **UPE contest**: scores your gear and drops live and shows your rank.
- **Recaps and friends leaderboard**: daily or weekly summaries, and a guild leaderboard through the Femcore bot.
- **Updates herself**: a new version downloads in the background and is ready next time you open her.

She only **reads** the game's network traffic, the same way RealmShark and Tomato do. She never touches the game client, never sends anything to the game and never plays for you.

## Get started (Windows)

1. Install **Java** (https://www.java.com/download) and **Npcap** (https://npcap.com/#download). If you use Tomato or RealmShark, you already have both.
2. Download **WhiteBagPuppy.jar** from the [latest release](../../releases/latest) and put it in a plain folder like `C:\WhiteBagPuppy`.
3. Double-click it. In the Femcore Discord, type `/pup link`, then paste the link Biscuit gives you and press **Unlock**. The pup only works with a `/pup link` (from 2.34.80).
4. Press **Start watching**. If you're already in game, change area once so she can sync.

Need more? Every setting has a hint in the app, and [CHANGELOG.md](CHANGELOG.md) lists what changed in each version.

Not affiliated with Deca Games.

## Building, testing and releasing

- `./build-jar.sh` builds `build/WhiteBagPuppy.jar` from this repo (needs a JDK 11 or newer). `lib/puppy-lib.jar`
  holds the Puppy library and its dependencies; the files in `src/main/java` replace their library copies.
- `./run-tests.sh` builds the jar and runs the tests in `src/test/java`. GitHub runs them on every pull request.
- To release: bump `VERSION` in `UpdateCheck.java`, add a `## <version>` section to `CHANGELOG.md`, merge, then publish
  a GitHub release with that tag. GitHub checks the version, builds and tests, and attaches the jar and the exe. With a
  `FEMCORE_TOKEN` secret it also puts the exe on femcore.gay.
