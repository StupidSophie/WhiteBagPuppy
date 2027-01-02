# Changelog

What's new in each version of White Bag Puppy, newest first.
Download the latest from [Releases](../../releases/latest).

## V2

- **Blast skips on hard mode Shatters:** the Archmage (Nox the Wild Shadow) needs two fire and two ice generators sealed. When a generator still open has the wrong element, the party holds fire until it changes. The pup now counts each player's hits on him while he can be hurt during those blast skips: a **BLAST SKIP** column on his board and picture, **Blast skips** (how many, how long) and **Most hits in blast skips** in the Moments, and the same in Copy results and your fight history. Hover a player's number for their share.

- **Death posts say "Killed by":** the line naming what killed a character now reads **Killed** by instead of **Murdered** by.

## V1

- **New version names:** White Bag Puppy now goes by **V1**, **V2** and so on. (Behind the scenes V1 is 3.1, so pups on 2.34.80 still update to it by themselves.)

- **Fight leaderboards show the gear that did the damage:** the DPS boards and fight history now show the items each player did the most damage in during that fight (or the whole run), not what they happened to have on at the end. Swapping to a utility weapon or a different ability after the boss no longer changes what's shown. Fights saved before V1 keep the gear they were saved with.

## 2.34.80

- **The pup now needs a /pup link:** White Bag Puppy is for Femcore members, so it opens to a "Pup link needed" screen until you paste a link from **/pup link** in the Femcore Discord. Biscuit checks the link when the pup opens and every few hours. A link Biscuit has turned off (each new /pup link turns the old one off) locks it again until you paste the new one. If Biscuit can't be reached, a link that worked in the last 3 days keeps working.

- **Every place in Loot stats:** "By place" only showed your top 12 places, and "Drop rates" your top 15. Each now has **Show all … places** under it (and **Show fewer** to go back).

- **Fixed:** Loot stats "By place" listed a place called "Unknown". Those are bags from places the pup didn't see you go into (it was started, or listening again, partway through a dungeon), so it couldn't tell where they dropped. They're now left out of the table, with a note saying how many there are.

- **Fixed badges:**
  - **Long Walk, Marathon Pup and No Sleep Pup** (play 3, 6 or 12 hours in one go) could never be earned. The pup saves your play in 10-minute pieces, and these badges looked at one piece at a time. Now the pieces are joined into one sitting (a break of up to 5 minutes, like switching characters, doesn't end it), so the hours you've already played count.
  - **Court of Oryx** had "Hello", "Treats from" and "Regular" badges, but it's a few seconds' walk-through with nothing to loot. It no longer counts as a dungeon run and its badges are gone.
  - **Oryxmania** badges never counted, because the game calls it "Oryx Mania Sanctuary". Now they match.
  - **Mad God Mayhem** badges are gone.
  - **White Out and Snow Globe Trotter** (white bags in 10 or 25 dungeons) counted the realm and your vault as dungeons. Now only dungeons count.

- **Enchantments in your bags:** hover an item in Loot > Bags to see its enchantments (and empty slots). Bags > History now shows each item's rarity frame and slot dots too, like This session. The pup saves the enchantments with each bag from now on, so bags from before 2.34.80 show their rarity but not which enchantments they had.

- **Rarity filter in Total loot:** pick **Divine**, **Legendary**, **Rare**, **Uncommon** or **No slots** to count only drops of that rarity (so "×3" with Divine means 3 Divine drops). Each tile then shows that rarity's slot dots, and hovering any item shows how many of each rarity you've had.

- **A sound when you load into a dungeon:** turn on "Play a sound when you load into a dungeon" in Dungeon callouts. It plays once you're in (not while the loading screen is still up), and works with the call off too. It has its own volume slider there, from silent up to twice as loud as your other sounds. Pick the sound in Alerts > Sounds ("Loading into a dungeon"), or put dungeon.wav in the sounds folder.

## 2.34.79

- **Fixed:** the dungeon callout could name the wrong server (like USMW2 while you were on USWest4). The pup knows each server by its Nexus's address, but 2.34.78 also used that list for dungeons, and dungeons run on shared machines: one hosted on USMidWest2's machine made it say USMW2. Now only the Nexus is looked up, and the realms and dungeons you go to from it keep its server.

- **Fixed:** the pup never recognised the Nexus when working out your server (the game names it "{s.nexus}", and the pup looked for "Nexus"), so it couldn't tell your server from the Nexus at all.
- **Party joins to another server:** when you come out of a dungeon into a server's Nexus, the pup remembers which server that dungeon's machine belongs to (in server-machines.txt). After that, a party join onto that machine calls its server (like USS3 from the Asia Nexus). Machines that host more than one server's dungeons aren't used, and the call takes the server you came from.
- **Type /server to be sure:** when you type /server in game, the pup reads the game's reply (like "USWest4 Nexus") and uses that server straight away. In a dungeon it copies the call again with the right server, and remembers that dungeon's machine for next time. Alerts > Dungeon callout now says so: after a party join to someone on another server, type /server in the dungeon. Only the game's own reply counts, not chat. The way RealmHound does it.
- 7 more server addresses (some servers have more than one), from RealmHound's list.
- **Fixed:** the game gives dungeons a realm name too, so the pup treated every dungeon like a realm: it never learned dungeon machines, and /server in a dungeon didn't copy the call again. Now only the realm itself counts as a realm.
- With **Save debug files** on, the pup keeps server-debug.txt: one line per area with its game address and the server it chose (only server addresses and area names). Send it to Sophie if a callout names the wrong server.

## 2.34.78

- **Fixed:** the dungeon callout could keep calling the wrong server (like EUW while you were on USEast2). When a realm's name was open on more than one server, the pup guessed the server you came from and remembered that guess for the realm and the Nexus, so one wrong guess stuck to everything after it. It no longer guesses, and starts a fresh list of server addresses (the old server-ips.txt is left alone).
- **The pup knows each server by its address:** it has the game's list of server addresses (from the RotMG-API documentation), so it knows the server as soon as you're in its Nexus, and realms and dungeons you go to from there are on the same server. If a server's address changes, it falls back to what it can work out.
- **Pick your server for the callout:** Alerts > Dungeon callout has **Your server** next to the Server switch. Pick the server you're on and the call uses it; leave it on **Work it out** (the usual choice now) and the pup uses the server it found, or leaves the server out rather than guess.

## 2.34.77

- **Sort your fight history:** Fights > History can now show the newest fights first (like before), your own best DPS (fights you weren't in go last), the longest fights or the biggest groups. Sorted another way, each fight shows its date instead of sitting under a day heading.
- **Star and remove fights:** open a fight and press **Star** to keep it handy (tick **Starred** to see only those), or **Remove** to hide one you don't want, like a fight cut short by a disconnect. Nothing is deleted: tick **Removed** to see them and press **Put back**.
- **Top 10 pictures:** for a fight with more than 10 players, pick **Top 10** next to Copy picture and Save picture for a shorter picture. If you placed lower than 10th, your row is added at the bottom with your real place (like 24th), the Moments still count everyone in the fight, and the picture says how many fought ("Top 10 of 42").

## 2.34.76

- **DPS calculator, much more complete:** it now works out damage the same way as the live DPS tracker, and counts:
  - Exaltation Mastery, in the calculator and the live tracker
  - your weapon's damage and fire-rate enchants
  - weapon procs: poison, stacking bleed, and the extra projectiles some weapons and abilities fire
  - your ability's damage per use (projectiles, lightning, shurikens, traps, Kensei's dash, summons, damage novas and vampire blasts)
  - procs that set off from shooting, using your ability, getting hit or hitting enemies, shown apart from the damage you can count on every time
  - Procs that only apply a status (like slowing or weakening) aren't counted as damage. Nothing is guessed: what the game files don't say isn't added.
  - The live DPS tracker now works out each shot's damage exactly like the game does when your weapon has damage enchants or Exaltation Mastery, so it no longer comes out 1 too high on some shots.
  - Poison procs that grow with DEX, DEF, VIT, SPD or max MP now count (they were left out; only ATT and WIS worked).
  - The damage maths follows RealmHound's (MIT licensed, credited in licenses/RealmHound-LICENSE.md).
- **Share a fight as a picture:** open a fight in Fights > History and press **Copy picture** (paste it straight into Discord) or **Save picture** (a PNG in the pup's pictures folder). It's the whole board, banner to last player, nothing cut off, with the dungeon, date and pup version along the bottom.
- **Guildmates' shinies:** your pup now also notices shiny gear on Femcore guildmates around you and tells Biscuit, so members who don't run the pup get their new shinies posted too. Only people in your own guild count, and only their four equipped items. Biscuit posts each shiny once per player, and skips it if it's already in their shiny collection.
- **Fixed:** shiny gear notes could post twice, and again every time you swapped the item off and back on. Now each shiny is reported once per character.
- **Fixed:** the Vault page could suddenly show an empty vault. While you're in the vault, the game sometimes sends an update that leaves some chests out, and the pup read those chests as empty. Now it keeps what they held until the game sends them again.
- **Fixed:** the dungeon callout could say USE (or another old server) when you were on a different server. The pup remembered which server each dungeon address belonged to, but the game shares dungeon addresses between servers. Now a dungeon always takes the server you came from, and the callout leaves the server out when it isn't sure rather than guessing wrong.
- **Updates now come from femcore.gay:** the pup asks femcore.gay for new versions first, and only installs a download whose checksum matches the one femcore.gay gives, so a broken or swapped file is never installed. If femcore.gay can't be reached it asks GitHub like before.

## 2.34.75

- **New — shiny gear sniffing:** when a Femcore member's pup sees them equip a shiny item, it sends Biscuit a little note with the player, character, item, slot, rarity and time. The first gear snapshot after loading is quiet, so the pup won't bark about shiny gear they were already wearing. Only equipment changes are sent — no chat, drops or general inventory. Biscuit keeps these notes in their own history, separate from your shiny collection history.

## 2.34.74

- **Fixed:** Fame Bonuses could miss dungeons the game had counted, like Cursed Library. When a character has a stat the pup doesn't know yet (the game keeps adding new ones at the end), the pup threw all of the game's counts away and only showed the runs it had seen itself. Now it keeps them, as long as the new stats come after everything it knows.
- **Guarded hover:** hover over a player's guarded damage in a fight (or the Most Guarded Hits moment) to see their guarded hits out of all their hits, and their guarded damage as a share of the boss's HP, like "32 guarded hits out of 512 hits (6.3%)" and "36,413 guarded damage (0.19% of the boss's 19.41m HP)". Fights from before this update don't have the total hits, so they show the rest.
- **Fixed:** Spider Den and Spectral Penitentiary showed each other's counts.
- If the pup still can't read a character's counts, the diary says so once. With Save debug files on, it saves character-stats-debug.txt (just the numbers: completions, kills, shots) to send Sophie.

## 2.34.73

- **Fixed:** the Quests tab still blinked and shifted, mostly in the Glass look. It now builds the list out of sight and only swaps it in when something you'd actually see has changed, so the page never blanks, blinks or nudges sideways while it updates, and you keep your place in it. Me > Characters' About Me view works the same way now.

## 2.34.72

- **Fixed:** the Quests tab flickered and jumped while you played. It rebuilt itself every time anything about your character changed. Now it only redraws when your quests or what you carry change (or once a minute for the "updated" time), and it keeps your place in the list.
- **Fixed:** the page switches (Me, Loot, Fights and the rest) played their boop twice. Since 2.34.66 sounds take turns, so the two boops played one after the other.

## 2.34.71

- **Two new looks, Midnight and Mono:** Settings > Look and sounds > Look now has four choices: Plushie (the usual), Glass, Midnight and Mono. The usual look stays exactly as it was. Midnight and Mono are always dark, whatever the Dark mode switch says.
  - **Midnight:** a clean, pro-tool look. A slim sidebar has the pup's name and version, a search box, each page with its count of new things, and your watching status at the bottom. Home has a strip of today's numbers, an Activity list (drops, Divines, UPE points and runs, with All / White / Divine / UPE filters), and a column with the bags you watch (with switches), your UPE and your cooldowns.
  - **Mono:** black and white with one pink accent. A bar across the top has the pages, your status and a Pause button. Home has big numbers, a quiet Latest list with times down the side, bag pills, the UPE and your cooldowns.
  - Both fit narrow windows: the navigation shrinks to icons and Home stacks its column under the list.
  - Both keep the diary under Home, and every other page takes on the look's colours, flat outlined cards and the clean Outfit font.

- **Fixed:** fight cards on a narrow window. The gear column moves left or steps aside instead of running into the damage, the podium's gear tiles shrink to stay on their steps, and Moments drop under their heading when there's no room beside it.

## 2.34.70

- **Coral Juice Refinery cooldown:** the proc cooldown overlay (the one with the Protective Matrix) now shows your Coral Juice Refinery too. The 15 second countdown starts when you drink from it, and it can be anywhere in your inventory or backpack. Taking a portal doesn't reset it, and the "ready again" sound plays when it's back if you have that on.
- **Each proc item on its own:** under Settings > Proc cooldowns, the Protective Matrix, Amulet of Restoration and Coral Juice Refinery each have their own switch to show them, plus their own proc and ready sounds. Your old sound settings carry over until you change them.
- **Separate sounds:** Alerts > Sounds has a sound for each one (Matrix procs, Matrix ready, amulet procs, amulet ready, refinery ready), and each has its own default sound. You can also use your own files: proc-matrix.wav, proc-amulet.wav, proc-ready-matrix.wav, proc-ready-amulet.wav and proc-ready-refinery.wav.

## 2.34.69

- **Callouts say join:** the dungeon callout now reads like "/p Join USE Snake Pit 25% lb". You can turn it off with "Say Join" in the callout settings.

## 2.34.68

- **The UPE starts on a fresh character:** "Use the character I'm on now" only works on a brand-new character. It has to be level 5 or below, have 50 fame or less, be the newest character the pup has seen on that account, and not wear a UT or ST. If it isn't, the pup says exactly why and your current run stays as it is.
- **Fresh badge:** a run started this way shows "Fresh character at the start: level 1, 0 fame" on the UPE page and in your UPE total posts.

## 2.34.67

- **Fixed:** Fame Bonuses could ignore the game's own dungeon counts. A 2026 game update made the list of character stats bigger, and Neo wormholes, the legacy dungeons, Bilgewater's Grotto, the Ivory Wyvern and Primordial Cavern come after the rest. The pup now reads both the old and new layouts and all of those dungeons, so the counts fill in from the game again.
- **New dungeon:** Primordial Cavern, in the Dungeons page, Fame Bonuses (300 to 6,000 fame) and dungeon callouts ("primordial").
- **Keys show their modifiers:** a dungeon key in a bag shows its grade and modifiers in the log and when you hover over it, for example "Shatters Key (grade B: Weak Boss III, Loot Boost)".
- **A boss's Mark counts:** if the pup misses a dungeon boss dying (lag, or you nexused right after), a Mark of that boss dropping for you still ticks the dungeon in Fame Bonuses.
- **Sturdier rarity reading:** an item's rarity code is read record by record, so a code laid out differently is no longer "unreadable".

Thanks to RealmHound for working out the stats layout, the item code records and the Mark idea.

## 2.34.66

- **Fixed:** the Divine item sound often didn't play. It started at the same moment as the bag's own sound, and Windows could drop one of the two. It now plays just after, like the shiny sound, and the diary says "*gasps* a Divine item!" with its name.
- **Fixed:** Divine items in brown, pink or purple bags made no sound. The pup ignored those bags completely, and Divine is a rarity any gear can roll, ordinary tiered items included. It now quietly looks inside them for a Divine item, an enchant from your enchant alerts, or a shiny, without posting them or adding them to your loot history.
- **Your own drops are ignored:** dropping a Divine (or an enchant you want) from your inventory doesn't set off its sound. The pup sees which item you dropped and skips the bag that appears with just that in it.
- **Rarity codes:** the pup reads them in either Base64 style. If one still can't be read, the diary says so, and with Save debug files on the codes go in enchant-debug.txt.
- **Sounds never step on each other:** the pup's own sounds now play one after another instead of at once, and if Windows is busy for a moment the pup tries again instead of losing the sound. Bag, Divine, shiny and enchant alert sounds all benefit.

## 2.34.65

- **Fixed:** the mini UPE box in Timed mode sometimes only popped up after you left the dungeon. It waited for Biscuit's count to go up, which only happens after she reads the post; now it pops up the moment a drop scores.
- **Fixed:** Auto-hide now pops out for new points too (for your chosen number of seconds), then tucks back to its edge tab. Before, it only opened when your mouse was over it, so a drop never showed.
- **Fixed:** after using Auto-hide, Timed could pop up as just the thin edge tab, or not at all. It's the whole box again.

## 2.34.64

- **New:** a sound for every alert in one place (Alerts > Sounds). Each bag colour, Divine and shiny items, your name in chat, danger and your Matrix or amulet can be the pup's own sound, any of the pup's other sounds, or a .wav you put in the sounds folder. "Pup's own" works like before, so files like gold.wav still play.
- **Enchant alerts by item type:** each enchant now has Any item, Weapons, Abilities, Armor or Rings, like "Loot Bonus III, rings only". The pup tells them apart from the game files, so new classes' items work too. Your enchants are set to Any item, so nothing changes until you pick one.
- **New:** Loot > Total loot. Every item you've had in a bag as a picture with how many, like x58, shinies first with a gold sparkle. Filter by today, this week or month and by bag colour, sort by most or A to Z, and search. Hover an item for when you got it, click it to see those bags. It counts all your logged bags, so it starts full.
- **Search finds settings:** type in the top search (like "callout" or "divine sound") and a Settings group shows where it is. Pick one and the pup goes straight there and gives it a little pink glow.
- **Fixed:** a bag with its sound switched off on Home stayed quiet only with the pup's own squeak; your own sound file for it still played. Now off means off.

## 2.34.63

- **New:** an **Alerts** tab (the bell on the left) with enchant alerts and the dungeon callout. The Divine item sound moved there too (Alerts > Enchant alerts), set the same as before.
- **New:** enchant alerts (Alerts > Enchant alerts). Pick the enchants you care about, like Loot Bonus III or better or any unique enchant, each with its own sound. When a bag drops with one, the pup plays it, tags the bag in gold in your bag list, and can say so in the Discord post.
- **New:** dungeon callout (Alerts > Dungeon callout). When you load into a dungeon, the pup copies a short call like "/p USE snake 25% lb synd" with a random puppy line on the end, for you to paste in game with Ctrl+V. It never types or sends anything itself, and it's off until you turn it on. A small pop-up says it's copied (you can turn that off).
- **Dungeon callout names the modifiers:** "Modifier names" (on to start) adds them as the game shows them, like `/g EUW ddocks 3% lb 25% db Resilient IV, Vigorous I, Frenzied I`. It stays under the 128-letter chat limit: tiers go first if it's long, then it says "+2 more", and the puppy line gets whatever room is left.
- **Realm events, tidier:** instead of a switch for every event, search for the ones you want and they show as little pink chips (the x takes one off). The search knows the pup's realm events and every monster in your game files, so seasonal bosses that come with a game update are there too, and you can add any name you type. Add the usual ones and Clear all are one click.
- **Cuter drop-downs everywhere:** a rounded list with a soft edge, a pink pill on the one you're pointing at, a little heart by the current choice, and the thin pup scrollbar. The enchant box on Enchant alerts is now searchable: type part of a name ("wis", "xp loot") and press Enter or click one.
- **New:** your own sounds in the sound menus. Any .wav (or .aiff/.au) you drop in the sounds folder shows up in the Enchant alerts and Realm events sound menus, named after the file, with a Sounds folder link to open it. No restart needed.
- **New:** realm events (Alerts > Realm events). The pup tells you when it spots an event from what the game shows you: your quest arrow when you arrive in a realm, a boss coming into view, or Oryx announcing it. Pick which events (Commander Calbrik and the UFO are on the list now), the sound, and a pop-up, and see what's been spotted in the realm you're in. No outside feeds.
- **New:** "With everything included" on Me > Characters > This character: each stat's real total with what your gear and exalts add, your weapon's DPS, and HP and MP regen.

## 2.34.62

- **Fixed:** in Bags > History, bags from places with long names (like Advanced Kogbold Steamworks) no longer overlap the next bag.

## 2.34.61

- **Changed:** the Kills page is tidier: your kill counts as four tiles (all time, this session, today, last 7 days), and a striped table with the numbers lined up. Hover a column name to see what it means.
- **Changed:** the DPS and History tabs show each fight as a small card (the boss, how it went, and where you placed) that opens into the full board when clicked, so a run with many enemies or a long history no longer makes one huge page. History groups fights under Today, Yesterday and dates, and the Oryx rune boxes only show when someone used one.
- **Changed:** tidier Loot and Me tabs. Bags' "All time" is now **History** (there was also an "All time" filter right under it), and its character and enemy pickers sit beside the search. Maxed characters no longer show eight boxes that all say MAX (hover the dots for the numbers). Characters and Vault have a small **Forget** link instead of a big button on every card. An empty Chat shows the sleeping pup.
- **Changed:** Chat is easier to read: a little space between messages, quieter times and channel tags (only on All, where they tell channels apart), no colon after names, and guild notices like "Sophie has come online." in soft italics instead of with a stray colon in front.

## 2.34.60

- **New:** on femcore.gay, guild members the pups haven't seen up close show their class's picture instead of a heart.

## 2.34.59

- **Fixed:** skin and pet pictures on femcore.gay player pages often never showed (just hearts), because the pup kept skipping them when a report was full of character pictures. They now go out over the next few minutes.

## 2.34.58

- **New:** femcore.gay's graveyard shows each death with the game's own gravestone for how maxed the character was, from 1/8 to 8/8.

## 2.34.57

- **New:** your femcore.gay player page gets Exaltations, Pets and Skins tabs, filled in by the pup as you play.
- **Fixed:** right after starting, the pup could show you as offline on femcore.gay for a minute while it sent everyone's character pictures. They now go a few at a time.

## 2.34.56

- **New:** player pages on femcore.gay, with your characters, stars, fame, guild rank, skin and dyes, straight from the pup. The pup tells Biscuit your stars, account fame, guild rank, maxed stats, skin and dyes (and what it sees of guildmates). Nothing from RealmEye needed.
- **New:** characters you've played this week show on your page, and ones that die are marked as fallen. Each shows its level, fame, maxed stats and skin; one not played for a week drops off.
- **New:** if Biscuit stops taking your link, the pup pops up to tell you and lets you paste a new one straight away. (Each new /pup link turns the old one off; Home keeps a reminder until it's fixed.)
- **Fixed:** a crash while the pup is saving can no longer wipe your settings and Biscuit link.
- **New:** death messages the pup can't read are saved (with Save debug files on), so it can be fixed. Your account id is blanked out.

## 2.34.55

- **Fixed:** guild death posts for people who didn't die. When someone died at a boss, guildmates standing next to them who nexused or took the portal at the same moment were posted as dead too. A gravestone now counts as one death, the person standing on it.

## 2.34.54

- **Fixed:** item, bag and character pictures across the pup are now as sharp and clean as the Discord posts. The Loot bags list and the bag tiles in Settings had a thick, blocky outline, and pictures everywhere could look uneven or blurry with Windows display scaling (125%, 150%).
- **New:** death posts show the character as they looked: their skin and dyes, not just the plain class. The test death post in Settings uses your current character's look.

## 2.34.53

- **New:** a bigger wardrobe for the pup: 10 fur colours, and 10 colours for its collar and for outfits (bow tie, bandana, scarf, capes, pyjamas, festive jumper, hoodie and tutu; each outfit remembers its own). Find them under Me > Wardrobe. Some are there for everyone; the rest unlock with badges, like the hats. The pup wears them everywhere it shows up.

## 2.34.52

- **Fixed:** the pup uses far less memory while idle. It kept a whole copy of the game's data files in memory after reading item details from them; now it keeps only each item's own part. It also gives unused memory back to Windows sooner, runs Java with lighter settings, keeps a big background.png at your screen's size instead of its full size, and only loads your old DPS boards while the DPS history page is open.
- **New:** Task Manager shows the pup as White Bag Puppy (with its icon) instead of "OpenJDK Platform binary". The pup sets this up by itself: it adds a small launcher to its folder and points your shortcuts at it, so it shows from the next time you open it. Later updates keep the launcher up to date too.
- **Fixed:** running a new White Bag Puppy.exe that brings a newer Java no longer says the pup is still open when it isn't.

## 2.34.51

- **New:** "Call me White Bag Ouppy" in Settings > Look and sounds. The pup goes by White Bag Ouppy in the window and taskbar, the tray icon, Windows notifications, its own pages and the posts it sends to Discord. Untick it to go back to White Bag Puppy.

## 2.34.50

- **New:** proc cooldown timers for Protective Matrix and Amulet of Restoration, with optional proc and ready-again sounds. When you wear a Protective Matrix (regular, Neo or shiny) or an Amulet of Restoration, a small box shows the item's sprite, a dark wedge that drains as the cooldown runs, and the time left; a pink outline means it's ready again. Like the game, the timers reset when you change area or take a portal. Off by default: turn it on in Settings > Proc cooldowns, where you can also pick a full or compact layout and hide ready items. Drag it anywhere, drag its corner to make it bigger or smaller (double-click the corner for normal size); the × turns it off. It can also play a sound when one procs, and another when it's ready again after its cooldown runs out (not when a new area resets it). Both are off by default; use your own with sounds/proc.wav and sounds/proc-ready.wav.
- **Removed for now:** the Events and Realms tabs. Everything from RealmStock and atti.network is off too (realm event, key-pop, realm boss, closing-realm and wormhole pings), and the pup no longer contacts either site. Server names it already learned stay; it won't learn new ones from realm names for now.

## 2.34.49

- **Fixed:** seasonal vault contents no longer trigger repeated announcements when the received snapshot has not changed.
- **Improved:** the sniffer now recovers from large unresolved TCP packet gaps by resetting the affected stream instead of shutting down the entire capture session.

## 2.34.48

- **Improved:** expanded the seasonal Holidays collection and added the verified Halloween UT **Cloak of Eerie Trepidation** to both the holiday tracker and main collection book.

## 2.34.47

- **New:** Mini UPE display modes: keep it visible, show it briefly when points increase, or let it tuck away until hovered.
- **New:** timed display can be set from 1 to 60 seconds, with a gentle fade-out.

## 2.34.46

- **Improved:** cleaned up item and bag renders across Loot History, shared item views and loot recap pages. Items now use the same crisp rendering as posted Loot Bags, without the oversized black pixel outlines.

## 2.34.45

- **New:** Home now has a **Per-session pats only** option under **Show puppy pats**. It displays how many times you've petted Biscuit since opening White Bag Puppy and resets when the app restarts. Your lifetime and guild totals remain saved separately.

## 2.34.44

- **Improved:** redesigned the Mini UPE font colour picker with preset colours, a live preview, custom hex input and a cleaner interface; removed unsupported icons from the colour controls.

## 2.34.43

- **Fixed:** Loot History bag descriptions no longer get cut off; bag names, dates and drop sources have room to display.
- **New: Divine drop sound.** The pup plays a special four-note chime when a Divine item drops, in any bag colour. Turn it on or off in **Bags to sniff for**; it starts enabled and follows your master sound and volume settings. You can use your own sound by placing `divine.wav` in the `sounds` folder.

## 2.34.41

- **Fixed:** TCP packet reassembly no longer checks the newest received packet when deciding whether a queued packet has payload.
- **Fixed:** missing-packet warnings no longer repeat for every packet in a sustained gap; the sniffer now recovers from bounded packet gaps and resets a stream that cannot recover.
- **Improved:** added packet-level TCP reassembly tests for out-of-order segments, ACK-only packets and controlled packet loss.

## 2.34.40

- **Fixed:** pasting a new Biscuit pup link no longer gets overwritten by the previous link when settings are saved.

## 2.34.39

- **Fixed:** online status could use an older Biscuit link when more than one link was configured, causing updates to fail with HTTP 401. It now uses the same Biscuit-link selection as bag posts.

## 2.34.38

- **New: private Biscuit Bag Diary sync.** Redacted Bag Log entries now sync automatically through your personal Biscuit link, grouped by your RotMG character. In-game chat messages and attachments are never sent.


## 2.34.37

- **Changed (UPE):** the Neo Reality Reactor bonus is now 25 points instead of 10, matching Biscuit.

## 2.34.36

- **New:** you can now hide the Chat notification badge in Settings > Look and sounds. Chat notifications still work normally.

## 2.34.35

- **Changed:** death posts no longer list the last hits. They're still in your own Graveyard (Me > Characters).

## 2.34.34

- **Polished:** a bag that drops while the pup doesn't know where you are (it started, or listened again, mid-dungeon)
  shows the place its items come from, like "Secluded Thicket (guessed)", instead of "Somewhere".

## 2.34.33

- **Changed (UPE):** Agents of Oryx items don't count any more, dropped or forged, matching Biscuit.

## 2.34.32

- **Changed (UPE):** forging ST items no longer scores, matching Biscuit. Forged UT items still count as before.

## 2.34.31

- **New:** the pup's cards have soft paw prints all over them. That's bag and UPE posts, death posts, recaps and
  Loot Book shares.

## 2.34.30

- **New:** when your character dies, the pup tells Biscuit what it was wearing, so the UPE leaderboard can show the gear
  for runs that are over. This only works when your deaths go to a Biscuit link.

## 2.34.29

- **New:** the status light at the bottom of the sidebar shows how the pup is doing while it watches. It's amber when
  the pup is reading the game late and red when your PC is nearly out of memory. Point at it for details, or click it
  for the Connection check.

## 2.34.28

- **New:** the Connection check warns when your PC is low on memory, with tips to free some up. It also says if
  you're running the jar on an old Java, where the exe would be faster.
- **New:** the diary says when the pup is running several seconds behind the game, so late bags and sounds have an
  explanation.
- **Changed:** the pup shows whichever game account you're playing, so the account switcher and "I only play one
  account" are gone. Each account still keeps its own badges, collection and logs.
- **Changed:** troubleshooting files (lag, memory and debug reports) are only saved when "Save debug files" is ticked
  on Home. Crash and freeze reports are still saved.

## 2.34.27

- **Fixed:** bag sounds and posts coming minutes late on slower PCs. The sound now plays right away, and the game
  picture and post are made in the background, so the pup never stops reading the game to wait for them.
- **Fixed:** UPE item upgrades (like a tome going Rare) not counting after the pup had been busy for a few seconds.
  It only starts over now when game messages were really missed, not when they were just read late.

## 2.34.26

- **New:** bag posts draw items and bags sharper and cleaner too, like the DPS boards and death posts.
- **Fixed:** bag posts with the wrong colour or place, like a "white bag" of potions "in the Vault". Right after you
  changed area, the old area's last messages got mixed with the new one's; now only the newest area counts.

## 2.34.25

- **New:** death posts and UPE posts draw characters and gear sharper and cleaner, like the DPS boards. Every pixel
  is the same size, with a thin outline in place of the thick black border. Normal bag posts look the same as before.
- **Fixed:** the UPE leaderboard now shows what you're wearing even with "Tell my guild's Biscuit when I'm online" off.
  Your UPE posts through a Biscuit link now include your UPE character's gear.

## 2.34.24

- **New:** characters and gear on DPS boards look sharper and cleaner. Every pixel is the same size, and a thin
  outline replaces the thick black border, so the art is bigger in the same space. They
  were stretched by uneven amounts, and again by Windows' display scaling (125%, 150%), which made them blurry.

## 2.34.23

- **Fixed:** a forged Boundless Vessel now scores as tier 5 for the UPE, as it should, not tier 3.

## 2.34.22

- **Fixed:** pages no longer freeze the pup's window when Windows is slow to open files. Your history is read in the
  background as the pup starts, and every page in the pup's tabs waits for it and then draws from memory (the old page
  stays showing meanwhile). Titles load in the background too, and the Item Book's notes and the boss filter are
  saved in the background.
- **Fixed:** moving to the installed pup now brings all your history with it. The first time it starts, it finds your
  old pup folder and merges its loot, fights, runs, deaths, trades, badges, fame and other logs into the new ones
  (every entry once, in time order; your files from before are kept in backups), plus your current UPE run and any
  backups and sounds. Before, your contest total showed 0 points and no name, and older history stayed behind.
- **Fixed:** changing the app icon now shows on the taskbar and shortcuts for the installed pup (White Bag Puppy.exe),
  including when it's pinned to the taskbar.

## 2.34.21

- **Fixed:** the pup uses about 250 MB less memory. It kept the game's two big sprite sheets fully unpacked the whole
  time it ran, though it only draws small pieces of them; they're now kept compressed and each picture is unpacked
  as needed, with the same pictures pixel for pixel.

## 2.34.20

- **Fixed:** the pup's window no longer goes white and freezes when Windows is slow to open its files. This could
  happen right after updating, while the pup re-reads the game's files, if the pup's folder is in OneDrive or
  antivirus is checking each file. Settings save, item names load and the collection checks run in the background
  now (pages fill in their item names a moment later). If the window ever gets stuck for 15 seconds the pup writes
  freeze-report.txt, and slow moments of 1.5 seconds or more go in lag-report.txt, so we can see why.
- **Fixed:** your UPE run comes with you when you move to the installed pup. If the installed pup has no UPE items
  yet, it finds your old pup folder (Desktop, Downloads, Documents or OneDrive) and brings your run across, plus any
  history files it doesn't have; nothing is overwritten.
- **Fixed:** the pup uses far less memory. It now hands back memory it isn't using (it could sit at well over a
  gigabyte after a busy moment while using about 300 MB), and dyes on DPS boards take about 1 MB instead of about 50.

(2.34.19 was only ever the White Bag Puppy.exe on femcore.gay; everything in it is in 2.34.20.)

## 2.34.18

- **Fixed:** your gear shows on Biscuit's UPE leaderboard when your Biscuit link is only in the UPE box. The pup now
  tells Biscuit what you're wearing through that link too, the same as one in Bag posts; play your UPE character once
  after updating.
- **Fixed:** UPE no longer posts "Upgraded" for items that didn't change rarity. Swapping gear (like tomes) could make
  the item leaving a slot look upgraded, especially after the pup lost the game for a moment and started listening
  again, as could swapping two copies of the same item. An upgrade now has to hold for a couple of seconds on the same
  item in the same slot, and the pup starts its slot picture over after any gap in the packets.

## 2.34.17

- **New:** players on DPS boards wear their dyes, in the podium, the table and the Moments badges. Colour dyes and
  cloth patterns both show, the way the game draws them, and hovering over a character names their dyes. Fights
  saved before this version stay undyed.

## 2.34.16

- **Polished:** DPS boards only show the keys that matter there: the incantation on Oryx 1, the incantation and
  runes on Oryx 2, the runes on Oryx 3.
- **Polished:** the "Who opened the way" and "Moments" strips wrap onto a new line in narrow windows.
- **Polished:** "Copy results" includes the Moments (most guarded hits, least and most damage taken).

## 2.34.15

- **Fixed:** DPS boards no longer tag people as "left" for heading out after the boss died. Only leaving during the
  fight counts now.

## 2.34.14

- **New:** DPS boards have a fresh look: a banner with the boss and your place, a podium where the top three stand on
  gold, silver and bronze steps with their gear, and rounded rows with each player's damage shaded in behind them.
- **New:** Oryx boards show who used the incantation and each rune, and every board lists moments like most guarded
  hits, least damage taken and most damage taken. Also in Fight History, in light and dark mode.
- **New:** players on DPS boards show the skin they're wearing (podium, rows and the Moments badges).
- **New:** items on DPS boards show their enchant rarity: a tile tinted green, blue, purple or gold, with one to four
  small gems for uncommon, rare, legendary or divine.
- **New:** the Log tab is also saved to `pup-log.txt` next to the pup, for the last three days, so you can check what
  happened after the pup was closed. Links, codes and Discord ids are hidden in it, like in "Copy debug info".

## 2.34.13

- **Fixed (UPE):** the pup's points now match Biscuit's. When Biscuit counts a different total for your run (items
  added or removed by hand, scoring fixes, missed drops), the pup switches to Biscuit's total and says so in its log.

## 2.34.12

- **Fixed:** the pup no longer goes deaf for hours after a Wi-Fi change, a VPN or your PC sleeping. If the game is
  running but the pup hasn't heard from it for 90 seconds, it starts listening again and says so in its log.

## 2.34.11

- **Fixed (UPE):** every ST set token is logged now, whatever class it's for. Until now the pup only logged tokens
  for your UPE character's own class and skipped the rest without a word, so a Resurrected Huntress Set Token on a
  Wizard (most tokens, really) never showed up. They're still 0 points: a 🔷 line on your UPE post, and Biscuit
  lists them under "ST set tokens".
- **Fixed:** the pup could stop seeing the game for hours without noticing. It listens on every network adapter at
  the start, then sticks to the one the game uses; if that one went quiet (Wi-Fi switched, a VPN turned on or off,
  the PC woke from sleep) it kept listening to nothing, so bags and shinies were missed while the overlay still  showed the last place it saw you (like "Vault · 18:12:02"). Now, when the game is running but the pup hasn't heard
  from it for 90 seconds, it starts listening on all your adapters again and says so in the log.

## 2.34.10

- **New:** your worn gear's rarity (uncommon, rare, legendary, divine) is sent to Biscuit, so the UPE leaderboard picture can show a green, blue, purple or gold border on each item.

## 2.34.9

- **Fixed:** Esben's Shaman Attire now scores as a tier 5 UT (15 points, like Esben's Wedding Ring), not tier 3 (7 points). RealmEye dismantles it for 15/40, which is the tier 5 value.

## 2.34.8

- Fixed (UPE): Neo gear counts as its own item. RealmEye lists 12 Neo weapons as reskins of the same item as their
  non-Neo versions (the Neo Warlord Wand and the Warlord Wand are both "reskins of the Crystal Wand"), so a Neo
  Warlord Wand on a run that already had a Warlord Wand only added the modification difference (+4) instead of its
  whole points (23 for a divine one). Same fix in Biscuit 2026.12.06-2, which scores everyone's runs again.

## 2.34.7

- **Your gear on /online and /upe leaderboard.** With "Tell my guild's Biscuit when I'm online" ticked, the pup's
  online updates now include the four items you're wearing (weapon, ability, armor, ring) and which character it is.
  Biscuit shows them as pictures: on /online next to your class, and on /upe leaderboard for your UPE character
  (the last gear it saw on that character). Needs Biscuit 2026.12.06-1.

## 2.34.6

- Fixed: ST set tokens weren't being logged for the UPE. The game calls them "... Set Token" ("Killbilly Warrior Set
  Token"), and the pup was only looking for "... Set Shard". It now takes both, still only the ones your character's
  class can use, for 0 points.

## 2.34.5

- **UPE: quest chests are logged, for 0 points.** The Quest Chest a boss drops with the Generous modifier (and any
  other "... Quest Chest") goes in your UPE post as a 🎁 line, like blueprints and ST shards. Biscuit keeps them on
  your run under "Quest chests" in /upe player; they never add points. Needs Biscuit 2026.12.05-1.
- 2.34.2 to 2.34.4 (below) are in this release too: the tray pop-up off by default, one pup at a time, and the Item
  finder's search box keeping your typing.

## 2.34.4

- Fixed: typing in the Item finder's search box could lose letters while the items loaded (each letter rebuilt the
  whole page, box and all). Now only the items refresh, a moment after you stop typing.

## 2.34.3

- **Only one pup at a time.** Opening White Bag Puppy while it's already running (in the tray, minimised or behind
  other windows) brings that pup to the front instead of starting a second copy. A copy started by Windows at
  sign-in just closes if one is already running. (The pups find each other on a local port, this computer only.)

## 2.34.2

- The white bag pop-up from the tray is now off unless you tick it (Settings > When I close the window).
- The Item finder fits more on screen: its filters share one row when there's room, and the tiles are a little
  smaller, so short lists (like the 7 ST bows) show whole without scrolling in a smaller window.

## 2.34.1

- Fixed: the Item finder's grid could cut off its last row (the grid's height was worked out before it knew how much
  room it really had). Also, in a narrow window, an item's name could disappear from its details.

## 2.34.0

- **New: Loot > Item finder.** Every UT and ST item by what it is. Category is a nested menu: Weapon, Ability and
  Armor each open their kinds (Bow, Dagger, Staff, Katana..., Tome, Quiver, Helm..., Robe, Leather armor, Heavy armor),
  and Ring is one list, each with how many items it has. Next to it are UT/ST, a Class picker and a search box (items
  or dungeons). Click an item for its picture, who can wear it, every dungeon it drops in (with your runs and dry
  streak there), your own finds, and buttons to open it on RealmEye or in the Collection. Where items drop comes from
  the Collection's list; what each item is comes from the game files.
- **New: the system tray.** Closing the window can keep the pup watching from the tray by the clock. The first time,
  it asks (and can remember); Settings > When I close the window picks Keep it in the tray, Quit the pup, or Ask me.
  Double-click the tray icon to open the pup; right-click it for Open, Pause or Start watching, Mute barks, Show the
  overlay and Quit. While it's in the tray, white bags pop up as a Windows notification (can be turned off).
  Also new: Start in the tray, and Start with Windows (a shortcut in your Startup folder that opens the pup in the
  tray, watching).

## 2.33.4

- **UPE: undid 2.33.3's Neo reactor points.** Back to how it was before: Neo Reality Reactor is +10 extra (25 with
  its tier), and Neo Entropy Reactor and the other Neo rings and cores score nothing.
- **UPE: Locked Reactor, Loaded Core and Entropy Reactor score nothing**, like the Alien Cores. The same as Biscuit
  (2026.12.04-3).

## 2.33.3

- **UPE: the Neo reactors are worth their whole forging chain**, each item in it at its own points, so you don't have to
  farm alien gear separately for them:
  - Neo Entropy Reactor **130** (itself 15 + Neo Loaded Core 15 + 4 Neo Alien Cores 60 + the 4 Alien Cores in them 40).
  - Neo Reality Reactor **235** (itself 15 + the Neo Entropy Reactor's other 115 + Entropy Reactor 15 + Loaded Core 15
    + 4 Alien Cores 40 + Locked Reactor 10 + 10 for the final craft). If its Neo Entropy Reactor already counted on the
    run, it adds the difference (105), so the run still ends on 235.
  - Everything in between scores nothing: Alien Cores, Neo Alien Cores, Locked Reactor, Loaded Core, Entropy Reactor and
    Neo Loaded Core.
  - The same as Biscuit (2026.12.04-1).

## 2.33.2

- Fixed: the Collection could show an item with its golden shiny picture (Damnation did). Shinies use the same name
  as the normal item in the game files, so the pup now checks the item's own labels and in-game name to tell them
  apart, and prefers the item whose game name matches exactly.

## 2.33.1

- **New: Settings > Something not working?** with two buttons:
  - **Connection check** tests, without posting anything: whether Biscuit answers and still knows your /pup link
    (and whose it is, and which channels your bags, guild deaths and UPE posts go to), the friends leaderboard,
    your online status, posts stuck waiting, Npcap and whether the pup can see the game (with the usual "why not"
    checks if it can't), updates, and whether the pup can save in its folder. Each line says what to do about it.
  - **Copy debug info** copies a summary to paste to Sophie (also saved as debug-info.txt): version, Windows and
    Java, Npcap, what's connected, the last connection check, your settings, the end of any crash report and the
    last 80 log lines. Links, link codes, keys, Discord ids, email addresses and your Windows user name are hidden.
- Needs Biscuit 2026.12.03-5 or newer for the full Biscuit line (older Biscuits just say they're answering).

## 2.33.0

- **New: the Glass look** (Settings > Look and sounds > "Glass look"). Frosted see-through cards over a soft pink,
  lilac and peach glow, the modern Outfit font, pink-to-lilac buttons and switches, and a floating sidebar where the
  page you're on lifts off as a white tile. Works in light and dark mode; switching restarts the pup, and the Plushie
  look stays the default. In the Glass look the colour is always rose pink (the accent colour applies to Plushie).
  The Outfit font is bundled under the SIL Open Font License (fonts/Outfit-OFL.txt).

## 2.32.17

- **Friends leaderboard and /online are on for everyone.** This update ticks "Join the friends leaderboard" and "Tell my
  guild's Biscuit when I'm online" once, so everyone shows up on femcore.gay and in `/online`. If yours was off, the
  diary says it was turned on; you can untick either on Settings and it stays off.

## 2.32.16

- **Fewer false VPN warnings.** The "I can't see the game" check only names a VPN or booster when a program's name
  starts with it (a word inside some other program's name no longer counts), says which program it saw so you can find
  it in Task Manager, and says to ignore it if that VPN isn't connected (a VPN's background service often runs even
  when it's off).

## 2.32.15

- **Fixed:** reading new game files (after a game update, or with **Re-read game files**) failed with
  "couldn't read the new game files (NullPointerException … AssetExtractor.pane is null)". The reader tried to update a
  progress window that the pup doesn't open. New items, names and pictures load again.

## 2.32.14

- **The UPE tab shows Biscuit's score.** Your score, the item list, the best item and "Post my contest total" now use
  Biscuit's count for your run (the same as the guild's UPE scoreboard, items added by hand and bonuses included)
  as soon as Biscuit has it. If your pup counted something different, the score tile says so. Without a Biscuit link,
  or before Biscuit has your run, it shows the pup's own count like before. It checks again about 10 seconds after
  each UPE post.

## 2.32.13

- **Recaps just use your Biscuit link.** The separate "Recap webhook URL" box is gone: recaps and the friends
  leaderboard go through the /pup link in Settings > Bag posts, and an old recap link left in the settings file no longer
  gets in its way.

## 2.32.12

- **Fixed:** a /pup link pasted without its `https://` (like `femcore.gay/pup/post?code=...`, which Discord sometimes
  copies) wasn't recognised, so UPE posts and the guild rank ("Asking Biscuit..." forever) didn't reach Biscuit. The
  pup now adds the `https://` itself, and fixes links already saved that way when it starts.

## 2.32.11

- **Alien Cores don't count for the UPE.** Alien Core: Power, Warp, Corrosion and Dark Matter from Neo Forax score 0,
  like the Neo rings and cores.

## 2.32.10

- **Fixed:** the UPE tab's **"Undo: go back to …"** button only appeared after restarting the pup. It now shows up as
  soon as you press "Use the character I'm on now" (and goes away once you've gone back).

## 2.32.9

- **ST shards for the UPE:** every time an ST set shard drops that your UPE character can use (a "Killbilly Warrior Set
  Shard" on a Warrior, say), it's logged like a blueprint: a line on the UPE post and in the diary, 0 points. Biscuit
  lists them on your UPE card under "ST shards". Shards for another class are left out; a shard that doesn't name a
  class is always logged.

## 2.32.8

- **More dungeons without a dry streak:** the Forest Maze, Spider Den, Forbidden Jungle and The Hive don't drop white  bags either, so like the Pirate Cave they no longer get a dry streak or count toward your overall one.

## 2.32.7

- **No dry streak for the Pirate Cave.** It never drops a white bag, so it no longer shows a "runs without a white"
  streak, and its runs don't count toward your overall one. To leave out other dungeons too, add
  `dryStreak.skip=Dungeon one, Dungeon two` to `whitebag-notifier.properties`.

## 2.32.6

- **Forged rarities, properly this time:** the pup now finds the forged item where it actually landed (the slot that
  holds the new copy) instead of trusting the slot number in the game's Forge result, which could point somewhere else.
  A legendary Predator Bow forged at the Forge now scores its legendary points.

## 2.32.5

- **Forged rarities:** after a Forge craft, the pup now keeps checking for the new item's modification for up to about
  8 seconds (it used to look once, after 1.5 s). A forged UT/ST that rolls uncommon, rare, legendary or divine gets
  those UPE points in the same post instead of being counted with no modification.

## 2.32.4

- **Your /pup link comes first.** If a /pup link is saved anywhere (bags, deaths, badges or UPE), bag posts, guild
  deaths, badges, UPE posts and shared collections all go through it, so they show your Discord name and picture, even
  if an old webhook is still saved in another box. Plain webhooks are only used when there's no /pup link.
- Anyone who said "Don't ask again" about the /pup link before (and still only has a webhook) is asked one more time.

## 2.32.3

- **Fixed:** the UPE tab's contest webhook box now takes your **/pup link** too (it used to say "That doesn't look like a
  Discord webhook URL"). Your UPE posts go to your own UPE channel through Biscuit. Leaving the box empty still uses the
  link from Settings > Bag posts, and **Test** works either way.

## 2.32.2

- **New:** the UPE tab now tells you when Biscuit has started a new UPE season and your contest character was picked before it (so its posts wouldn't count), or when no season is running. Needs your Biscuit link and the newest Biscuit.

## 2.32.1

- **Fixed:** with a background picture, bits of the last page you looked at stayed stuck around the sidebar.
- **Fixed:** some pop-up boxes (like the Biscuit link one) showed their formatting as raw text.
- **UPE: more reskins score 0.** The Oryxmas Ice Weapon subtypes (Frostbite Blades, Longbow of the Great Glacier,
  Snowblind Spellblade, The North Star, Lament of the Frozen Prisoner, Aurora Tachi) and the Sigil of the Reindeer are
  reskins of tiered gear, so they don't count (the six untiered Oryxmas weapons still do).

## 2.32.0

- **Plushie look.** The pup went soft and squishy: lavender, mint and peach on a lilac page, with round Fredoka
  headings.
  - **A slim pillow sidebar** with icons above their names (a gift for Loot, a puppy for Me, a bone for Settings), a
    lavender button for the page you're on, and an **Awake / Asleep collar** at the bottom (point at it for the server
    and character). On a narrow window it goes icons only.
  - **Home says hello:** "Good morning, Sophie" (your character's name) over **Who's a good pup?**. The bags and the pup's cards have
    floppy ears, the bag tiles sit like food bowls with a peach "+" for boosted bags, and each bag's sound toggle says
    **Woof** or **Shh**. Today's numbers are big pastel tiles (pink, peach, mint).
  - **Squishy buttons** on a darker ledge that press down, **mint switches** with a tiny paw, round chips, and the page
    switch along the top as separate pills. Section headings have little coloured icons, and the number tiles on UPE
    and Vault are pastel too.
  - Dark mode, pop-up boxes and the accent colour on Settings follow the new look.
- **Your character's skin.** Me > Characters shows each character in the skin they're wearing (when the game files have
  its picture), not just their class. It's picked up the next time you play that character.

## 2.31.0

- **A fresh new look.** The pup has had a makeover: softer and cleaner, still cute.
  - **Pages down the left.** The folder tabs are now a sidebar with Home, Loot, Fights, Me, Chat and UPE (with a
    count of what's new on each), Settings at the bottom, and a little card saying what the pup is doing, on which
    server and where. Each page's title and its sub-pages sit along the top, with the search box.
  - **Rounded cards, pill buttons and on/off switches** everywhere, in the bundled Nunito font. Tick boxes are switches
    now, and the drop-down boxes match.
  - **Home in cards:** the bags to watch (with a small Sound toggle under each), the pup with Start watching and the
    everyday switches (Dark mode is one of them now), today's numbers, and the diary. On a narrow window the pup's card
    moves under the bags.
  - **Settings in sections:** one card per section, with a list down the side that jumps to each. The old Backups
    section is split into Backups, Updates, Overlay, and Look and sounds.
  - **The DPS board** has smooth bars and your own row highlighted. **UPE** opens with your score, items scored and
    best item.
  - **The overlay** is a dark card that reads over any game background, with a pink LIVE tag while watching and the
    numbers lined up on the right.
  - **Search as you type:** the search box shows matching items and nearby players in a drop-down; click one to jump to
    it (Enter still searches everything).
  - **First-time setup:** a new install walks through Npcap, your Biscuit link, which bags to watch and starting. You
    can skip any step, and it doesn't show again once it's done or you already have a link saved.
  - **Small windows work:** on a narrow window the sidebar becomes icons only (names show when you point at them),
    on a short one it shrinks its buttons and drops the status card instead of overlapping, the search box shrinks or
    steps aside so the page's switch always shows, the bags grid and chips wrap, and Settings' cards take the whole
    width with their rows wrapping instead of being cut off.
  - **Cuter pop-up boxes:** questions and warnings are rounded cards with the pup (happy, curious, or sad for a
    warning), a bold title and pill buttons, the main one pink. Enter picks it, Esc cancels, and you can drag the box.
  - Dark mode, accent colours and background pictures all still work with the new look.
- **Your guild rank on the UPE page.** With a Biscuit link, the UPE page shows where your contest character stands on
  the guild's UPE leaderboard (e.g. "#2 of 14 · 30 behind Moonpie"), straight from Biscuit, updated every two minutes.
- **Your Biscuit link posts your UPE points too.** With no contest webhook on the UPE page, UPE posts (points,
  forges, upgrades, totals and RIP) go through your Biscuit link, and Biscuit puts them in your own UPE channel, where
  the leaderboard counts them. A contest webhook you've saved still wins.
- **UPE points match Biscuit's.** The pup now scores with the same rules as the guild leaderboard: an ST from the
  Shatters is 12 (was 9); a white bag from Oryx's Sanctuary or Moonlight Village +3 (was +1), Umi or the Shatters +5
  (was +2); Neo Reality Reactor +10, Neo Laser Rifle +5 and every other Neo weapon and armor +3 (Neo rings and cores
  don't count); a Forge craft is 5 with Concentrated Soul Fire and nothing without (was 2 and 1). The rules on the UPE
  page say so, and always show the points as they're set. Items already scored keep the points they got; Biscuit's
  leaderboard counts every item with the new rules.
- **Forget accounts and characters.** Settings > Accounts lists every game account the pup has seen on this computer,
  with how many characters it has saved, and a Forget button that takes its name and characters off the pup (its old
  bags and runs stay; the account you're playing on can't be forgotten). Characters on the Vault page have a Forget
  button too, like the ones on Characters.
- **Characters, reworked.** Each character is a card with its picture, level, class and fame, how many stats are maxed,
  a stat grid (maxed stats in green), and its gear and inventory, two across on a wide window. The Graveyard matches.
- **Vault, reworked, with Regular and Seasonal.** Seasonal characters have a vault of their own, so the pup now keeps
  both (whichever you walk into) instead of the last one you saw. A switch at the top picks Regular or Seasonal; each
  shows its vault, potion storage, gift chest and characters, with number tiles and the stat potions at a glance.
  Search and the item-type filters stay on the side you picked. (The vault you saw before updating counts as regular
  until you visit again.)

## 2.30.59

- **Danger warnings are quiet unless you want the sound.** When something that killed you before shows up, the
  diary still says so and the overlay still flashes red, but the warning sound only plays if you tick "Play a
  warning sound with danger warnings" (Home settings, under Danger warnings).

## 2.30.58

- **Your Biscuit link is your recap link too.** If you've done /pup link, you don't need the separate bot recap
  link any more: with the recap box empty, recaps go to Biscuit through your Biscuit link, and the friends
  leaderboard (and white bags adding up) works with just the Biscuit link. A recap link you've saved still wins.

## 2.30.57

- **Missing item pictures on femcore.gay.** The website draws items from RealmShark's sprite sheet, which lacks some
  items (or has an empty spot for them). With a Biscuit link, the pup now asks the bot which pictures it's missing
  (just item numbers) every half hour and sends the game's own picture for each, so they fill in by themselves.
- **Gear on the DPS board is centred.** Each item now sits in the middle of its box (trimmed of the empty edges
  most game pictures have) instead of drifting right and down.

## 2.30.56

- **Posts held for Biscuit go to femcore.gay.** Bags, badges and deaths the pup was holding while Biscuit was down
  (in the outbox folder) were still addressed to the old Railway address, so they'd never go through; they go to
  femcore.gay now. Loot Puppy's Biscuit link moves there too.

## 2.30.55

- **Shiny white bags on femcore.gay/whites.** A shiny UT or ST now counts as the item that made a bag white (the game
  labels shinies differently, so they were missed), for your older bags too. Biscuit shows them with a Shiny tag and
  their shiny picture.

## 2.30.54

- **Seasonal white bags on femcore.gay/whites.** When a bag drops, the pup now notes whether the character that looted
  it is seasonal (in loot-log.txt), and tells Biscuit which of your white bags were seasonal. Bags from before this
  version are worked out from the character the pup last saw. The white bag page shows a 🍃 on seasonal drops, and a
  season card with a countdown to the end of the season and each member's seasonal white bags.

## 2.30.53

- **The right item on femcore.gay/whites.** White bags can hold potions too, so the white bag page sometimes showed a
  potion. The pup now tells Biscuit which UT or ST item made each bag white, and its rarity, so the page shows that.

## 2.30.52

- **Biscuit moved to femcore.gay.** The pup changes your saved Biscuit links (bags, badges, guild deaths, recaps and the
  friends leaderboard) from the old Railway address to https://femcore.gay by itself when it starts, keeping your code,
  so there's nothing to paste again.

## 2.30.51

- **White bags add up across computers.** The friends leaderboard (and femcore.gay) now counts your white bags from
  every PC you play on: each pup tells the bot which bags it has seen (when each dropped and its first item, nothing
  else), and the bot keeps them all, counting each bag once. A fresh install or a restored backup no longer resets
  your count.

## 2.30.50
- Who's online also counts guildmates who only walked past you between updates (a busy Nexus, someone running by in a realm), not just the ones in view at that moment.

## 2.30.49
- Which server you're on: the pup works it out from the realm names on atti.network (after a realm or two on a new server) and remembers it in server-ips.txt, then says it in the diary. It goes to Biscuit with who's online, for guildmates near you too, so /online and /offline show the server.

## 2.30.48
- Who's online: with a Biscuit link, the pup tells Biscuit about once a minute that you're playing (name, class, where you are and your party), and which guildmates it can see near you. Type /online in Discord to see who's on, and /online player:name for when someone was last seen. Ticked from the start; untick "Tell my guild's Biscuit when I'm online" in Settings > Guild deaths to stop. (The game's guild list comes from Deca's website, which the pup can't read, so people only show up when they or a guildmate near them has the pup.)

## 2.30.47- "Join the friends leaderboard" is now ticked from the start. It only sends anything once there's a bot recap link; untick it to stay off the board.

## 2.30.46
- "Post guildmates' deaths" and "Post my own deaths" (Settings > Guild deaths) are now ticked from the start, and get ticked once when you update to this version. Untick them if you don't want them.

## 2.30.45
- Fixed: the Discord status could drop with "Lost Discord (StringIndexOutOfBoundsException)" when writing its debug file.
- Fixed: guild deaths away from you weren't posted. The game's death message wasn't being read, so only deaths next to you (from the gravestone) were caught. Now it posts every guild death the game tells you about, wherever it happened, with what killed them. A death message the pup can't read is now mentioned in the diary.
- Last hits: when one of your characters dies, the pup lists the last few hits before it ("Abyssal Kraken 140, 140 · Hadopelagic Jellyfish 85"), so you can see what really killed you. They're in the death post, the diary and Me > Characters > All characters > Graveyard.
- With a Biscuit link, a death posted without a picture (seen only from the game's death message) gets the character's card added when another pup that saw them sends it. Biscuit also keeps the deaths for /graveyard: the week's top killers, who died most and the biggest fame lost, with a summary every Sunday evening.
- The Discord status no longer writes discord-status-debug.txt.
- Guild deaths (Settings > Guild deaths): when someone in your guild dies, the pup posts it to Discord straight away, from the game's own death message (the gravestone notice at the top left: "Name died at level 20, killed by Inferno"), so it works wherever they are. If they were near you, the post also has their class, fame and gear (with enchantments) as a picture; if the game's message doesn't come, a gravestone appearing where a guildmate stood is used instead. It also goes in the diary. Leave the webhook empty to use the bag webhook; with a Biscuit link, Biscuit posts it in its death channel (or the one set with /pup channel Guild deaths), and only once when several pups see the same death. Can be switched off. The first death messages are saved in death-notices-debug.txt. Death posts look like Biscuit's graveyard posts: "Oh no!! Name died", Murdered by, Base and Total Fame, Stats (for your own), a comfort note, and the same pink card as bag posts: the character's picture first, then its gear in the bag-post item slots (tier, enchantment tags and glow).
- "Post my own deaths (with what killed me)" (Settings > Guild deaths, off at first): when one of your characters dies, it's posted to the same place with what killed you, your base and total fame, how many stats were maxed, and your character and gear.

## 2.30.44
- Discord status: discord-status-debug.txt also records the first few status updates and Discord's answers, to find out why a status that's sent doesn't show.

## 2.30.43
- Discord status: fixed connecting to Discord (the pup asked for the Discord pipe by a name Java changes into a network path). It also follows whichever of your accounts is playing, says in the diary when its status changes, and writes discord-status-debug.txt to help if it still doesn't work.

## 2.30.42
- Discord status (Settings > Discord status): shows "Playing White Bag Puppy" on your Discord profile while you're in the game, with your name, class and fame, the dungeon you're in, how long you've been there, and your party's name with how full it is (e.g. "2 of 8"). Each part can be switched off. It talks to the Discord app on your PC directly (no login or token), and goes away when you close the game. Just tick "Show my status on Discord".

## 2.30.41
- New: White Bag Puppy.exe, for people who have trouble with OneDrive, zip files or Java. Download it and open it: it installs the pup with its own Java into your AppData folder (away from OneDrive and Windows' folder protection), makes White Bag Puppy shortcuts on the Desktop and in the Start menu, and starts it. No Java install needed. To bring your settings and history along, put the exe in your old White Bag Puppy folder and open it from there the first time. Open a newer exe later to update (the pup also still updates itself).
- White Bag Puppy.exe checks for Npcap (which can't be included: its licence doesn't allow it). If it's missing, or installed without "WinPcap API-compatible mode", it says so and offers to open the Npcap download page.
- "Open White Bag Puppy when Windows starts" now uses the Java the pup is running on, so it works without Java installed.

## 2.30.40
- Loot History: filter bags by the character that looted them and the enemy that dropped them (two new drop-downs), and search finds enemies too. Each bag now says which enemy dropped it and which class looted it. These are saved for bags from this version on, so older bags don't have them.
- Fights > History (new): every DPS leaderboard is saved in full from now on, with everyone's class, gear, enchantments and who died or left. Search by boss, dungeon or player, pick bosses, minibosses or others and a time, and tick "I was in it", "Someone died" or "Only kills". Shows the newest 20 matches.
- Collection: a "recent finds" list at the top with the items you looted for the first time most recently, the date you first found each one and where.

## 2.30.39
- Fixed: in Loot History, a bag with lots of items was cut off when the window was too narrow (you had to resize to see it). The items now move under the bag's name and the row grows to fit them.

## 2.30.38
- Fixed: the tier tag (T13, UT...) and enchantment dots on item boxes were drawn under the item picture, so big pictures hid them. They're on top now (everywhere item boxes show: Players, About me, trades...).
- Fixed: Chat > Players said "Players in {s.nexus}" instead of "Players in Nexus" (and the same for other places with a code name).

## 2.30.37
- Fights > DPS: players' items show their enchantments. Each item's frame is coloured by its enchantment rarity (green uncommon, blue rare, purple legendary, gold divine); hover an item to see its enchantments, or click it to keep them open.

## 2.30.36
- Fights > DPS: each player's class picture is shown before their name (hover it for the class).

## 2.30.35
- Fights > DPS: every player on a leaderboard now has their weapon, ability, armour and ring under their name (hover an item for its name), and a "died" or "left" tag if they died or left the map during that fight ("died" for you too). Copy results includes both.
- Chat > Players: a new "left or died" list. When someone near you disappears, the pup works out why: "died" if a gravestone appeared where they stood, "left" if not (nexused, went to the vault or logged off; it says "probably nexused" when they were under 50% HP). Each one shows the gear they had on. People who teleport or walk out of view don't count, and neither does everyone vanishing at once when you teleport away. When it's someone in your party, it also goes in the pup diary.

## 2.30.34
- Events tab: when RealmStock is down, the pup now gets realm events from atti.network's Encounters list instead (atti.network/encounters), so pings and the diary keep working. Pick the source in the Events tab: "RealmStock, atti if it's down" (the default), "Only RealmStock" or "Only atti.network". atti has realm events and closing realms but no key pops. The header says which site the list came from, and an event seen on both sites only pings once.
- Fixed: 2.30.32 and 2.30.33 were missing the files built into the app (the fonts, the Collection's item list, the fame bonus list, the reskin list and RealmStock's event names), so those parts showed empty or in the wrong font. They're back.

## 2.30.33
- Fixed: the Shatters puzzle badges (Puzzle Solved, Big Brain, Puzzle Master) never ticked. The puzzle room's setup and "locked" objects sit on top of the towers, and the pup counted them as towers, so it never read the board. It now only reads the on/off towers, and counts a shot once even when its flips arrive over a few packets.
- Fixed: Secluded Thicket was treated like the nexus (not a dungeon), so its runs weren't logged and its badges couldn't unlock. Bags you've already looted there count straight away; runs count from now on.

## 2.30.32
- Took out the season and battle pass timers, the exalts-by-class table and the Collection sorting from 2.30.31. Exalts and the Collection are back to how they were in 2.30.30. The dungeon mods stay.

## 2.30.31
- Dungeon mods: when you enter a dungeon with modifiers, the diary says what they are and the loot, XP and dust bonus each one gives, plus the total. A new "Dungeon mods" chip in the widget bar shows the loot bonus (hover it for every mod), and the overlay has a "Dungeon mods" row (right-click the overlay > Rows). The bonuses come from the game's own files, so they stay right after patches.
- Season and battle pass timers: right-click the widget bar > Season dates... and type when the season started and ends. The bar then counts down to the end of the season and the battle pass (the battle pass end is guessed if you leave it empty: halfway through the season, on a Tuesday). The game only gives these dates through its login API, which the pup doesn't use, so you type them once a season. There's also a "Login calendar ends" chip (off at first: right-click the bar to turn it on).
- Me > About me: "exalts by class" is now a RealmEye-style table with every class down the side and a coloured square per stat, your total for each class and for the whole account. Hover a square for how many potions it still needs, or a class for its next level.
- Collection: sort dungeons by Most runs, Closest to done (the ones you're nearly finished go first) or A-Z. The top says how many dungeons you've completed, and a dungeon 1 or 2 items from done says so.

## 2.30.30
- UPE Undo: if "Use the character I'm on now" was pressed several times, one Undo joins all of that character's runs back together. Pressing Undo more than once no longer takes points off twice.
- A run that was put back is checked again when the pup opens, and its total fixed if 2.30.28 got it wrong.

## 2.30.29
- UPE: Wandering Souls Spell (and its shiny) counts as tier 3 (7 points): it dismantles for 15/30. The game labels it tier 4.

## 2.30.28
- UPE Undo also works after you've already scored on the new run, if it's the same character: the new drops join the old run, and anything the old run already had only adds what's new (a better rarity, a first shiny).

## 2.30.27
- UPE: picked a new character by mistake? The UPE tab now has "Undo: go back to <your last run>", which puts the last run back with its points and items (while the new run has nothing scored yet).

## 2.30.26
- Fixed: the version at the top of the window (and in a few other places) still said 2.30.21 since 2.30.22. Everything says the real version again.

## 2.30.25
- New on Home: "Open White Bag Puppy when Windows starts". It puts a small script in your Windows Startup folder (no console window); untick it to remove it. Tick "Start watching when the app opens" too and the pup is ready by itself.

## 2.30.24
- UPE: if contest mode is on but no UPE character is picked (after a RIP, say), a UT/ST drop now gets a diary line saying it wasn't counted and how to fix it, instead of nothing.

## 2.30.23
- Fame Bonuses updates straight away: when a dungeon gets ticked (you finish it, or the game sends your completions as you load in) and when you switch characters, without having to change tabs.

## 2.30.22
- UPE: Elder Heartwood Staff (and its shiny) counts as tier 4 (10 points): it dismantles for 30/40. The game labels it tier 3.

## 2.30.21
- Biscuit links: if Biscuit is restarting when a bag or badge goes out, the pup keeps it (in the "outbox" folder, even if you close the pup) and sends it as soon as Biscuit is back. Kept for up to two days.
- UPE: old runs are corrected for the reskin rule once: a reskin saved separately from its original, or a reskin of tiered gear, has its extra points taken off, so your total matches Biscuit's.
- Alien invasions: the pup spots wormhole generators in the realm you're in by itself (the ones that come into view) and says which kinds in the diary; the Realms tab shows them too. With wormhole pings on, ticked kinds play a sound.

## 2.30.20
- UPE: forge blueprints that drop on your UPE character are logged (0 points): a line in the contest post ("Divinity Blueprint: blueprint, logged") and in the diary. A bag with only a blueprint still gets a contest post, so Biscuit can list it.

## 2.30.19
- UPE: a reskin counts as its original item (from RealmEye's "Reskin of" lines): Ice Crown and The Forgotten Crown, Stygian Torch and The Phylactery, Ring of Decades and The Forgotten Ring... Getting both scores once; a better rarity or a shiny adds the difference, like another copy.
- UPE: reskins of tiered gear (Cupid's Bow, Legion Elite, the Oryxmas and Halloween T6/T11 reskins...) score 0, like the tiered original.
- Old runs keep the points they already have here; Biscuit's scoreboard applies the new rule to everything.

## 2.30.18
- If you haven't set up a Biscuit link yet, the pup asks when it opens: type /pup link in the Femcore Discord, then press "Paste my link" (it fills in the link from your clipboard, saves it and sends a test post). "Later" asks again next time, "Don't ask again" stops it.

## 2.30.17
- Biscuit links: type /pup link in the Femcore Discord and paste the link Biscuit gives you where the webhook goes (Home > Settings). Biscuit then posts your bags and badges in the right channels, with your Discord name and picture. No webhooks to hand out or mix up. Discord webhooks still work as before.
- The UPE contest webhook stays a normal Discord webhook.

## 2.30.16
- Realms tab: What to watch lists every realm event from the start (the same list as the Events tab, like Bloodroot Heart), not only ones atti.network has shown so far. Realm events that aren't bosses (altars, nests...) count too, in Latest and the Events column.

## 2.30.15
- Realms tab works like the Events tab: a Latest list of realm bosses, invasion wormholes and realms about to close as they show up (only what you're watching, or everything), and What to watch with tick boxes for each wormhole kind, closing realms and every realm boss seen so far (with search and Tick all / Untick all).
- Pings (a sound if you like, and a diary line) for anything ticked that shows up in your region. Wormholes and closing realms start ticked, bosses unticked.

## 2.30.14
- Realms tab: when a region has nothing, it says atti.network isn't tracking realms there right now and lists the servers it does have.

## 2.30.13
- Realms tab updates live: it checks atti.network every 10 seconds while the tab is open (30 with it closed and wormhole pings on), and the "Updated 5s ago" counts up every second.

## 2.30.12
- Realms tab: no extra X-Client header (atti knows it's the pup).

## 2.30.11
- Realms tab: asks atti.network for invasions and bosses the way Chrome does on their Aliens page, as atti asked, so their site lets the pup in. It still says it's White Bag Puppy in its own X-Client header.

## 2.30.10
- Realms tab: alien invasions on every server, with the wormholes each realm has open (Forax ×5, Katalund ×2...) and the wave progress when atti.network knows it, plus a Bosses column with each realm's bosses and their HP. From atti.network, with atti's permission.
- New "Ping me when wormholes open": a sound and a diary line when an invasion's wormholes show up in a realm (in the region you picked). It keeps checking every 30 seconds while it's on.

## 2.30.9
- New Realms tab (next to Events): every open realm on every server, the ones closest to closing first, with players and how full it is, from atti.network's public realm tracker. Pick a region, and any events it lists show at the top. It only checks (every 30 seconds) while the tab is open.

## 2.30.8
- UPE: UTs the game gives no tier now use their RealmEye Dismantling Value. Tier 5 (15 points): Overclocking Amulet, Kogbold Cower Shield, Laser Pointer, Scepter of Rust, Solar Flare Igniter, Steam Pipe, Beekeeper's Flamethrower, Swarmlord's Sigil, Crystalline Sigil, Crystallized Worm Spellblade, Sinister Syringes, Icebreaker Maul, Rusted Mechanism. Tier 4 (10): Draconic Insignia, Adamantine Helm, Spirit's Bane, Morning Square, Sunken Fire Opal Ring, Sweetener Ring, Seismic Flail, Shard Launcher. Tier 3 (7): Occult Bow, Silken Sigil, Spider Silk Bow. Tier 1 (1): Sigil of the Rubber Duck. The rest keep the flat 7.
- Fixed: a no-tier UT scored by 2.30.7 could get its 7 points added a second time when the pup restarted.

## 2.30.7
- UPE: UT items the game gives no dismantling tier (about 60 drops, like Overclocking Amulet, Crystalline Sigil, Swarmlord's Sigil, Tectonus and Conqueror's Crown) now score a flat 7 like ST items, instead of 0. Runs that already have them get the missing points when the pup starts.
- UPE: Hawkmaster Sigil counts as Agents of Oryx (tier 4, 10 points).
- UPE: tier fixes also match items whose game name is a code (like "AoO Sigil"), by the name the game shows.
- The "can't see the game" check no longer lists the game's web connections (port 443) as if they could be the game server.

## 2.30.6
- UPE: Ring of Decades and The Forgotten Ring (and their shinies) count as dismantling tier 5 (15 points). The game labels them tier 4, which gave them only 10. Runs that already have them get the missing points when the pup starts.

## 2.30.5
- UPE: Amulet of Restoration (and its shiny) counts as dismantling tier 5 (15 points). The game labels it tier 2, which gave it only 5. Runs that already have it get the missing points when the pup starts.

## 2.30.4
- Can't see the game? If nothing from the game comes through 45 seconds after you press Start watching, the pup checks why and tells you in the diary: whether the game is running, which server and port it's connected to, and whether a VPN or game booster (ExitLag, NoPing, WARP and others) is hiding its traffic. It only reads Windows' list of programs and connections.

## 2.30.3
- Danger warnings only fire for monsters now: a pet (or anything else) named after a boss that's hurt you no longer sets them off ("Killer Bee Queen is here" in the Ice Citadel).

## 2.30.2
- UPE contest: forging tiered gear (a T6 ring, say) no longer scores a point: only UT and ST forges count.

## 2.30.1
- UPE tab: "Add a game picture to my RIP post" switches the RIP picture on or off.

## 2.30.0
- UPE tab: Mini UPE window, a small always-on-top box with your contest total and the last item that scored. Drag it anywhere; it remembers where.
- UPE tab: item check. Type an item's name to see what it would score on your character: new, what a better copy would add, or that your class can't wear it, plus what forging it is worth.
- UPE contest: the RIP post includes a picture of the game the moment your contest character died. Turn it on or off with "Add a game picture to my RIP post" on the UPE tab.

## 2.29.4
- The settings file is read correctly even if Notepad saved it with a byte-order mark or as "Unicode", and yes/no settings ignore extra spaces and capitals.

## 2.29.3
- UPE contest: a shiny's modification counts again, with the shiny's +4 on top (a shiny divine is 5 + 4 = 9).
- Beehemoth Armor shows its colour (Yellow, Red, Blue, Green Beehemoth Armor) and each colour is its own item. In the UPE contest each scores as tier 2 (5), matching what it dismantles into; the game labels them tier 3.- UPE contest: upgrading an item you already scored to a better rarity now adds the difference automatically (uncommon to divine = +4), and posts it to the contest channel. Only the same item going up where it sits counts: a better copy arriving by trade doesn't.

## 2.29.2
- UPE contest: every Agents of Oryx item (weapons, abilities, armors and rings, UT or ST) score as tier 4 (10); ST ones no longer get the flat 7, matching what it dismantles into. Any ST item in contest.tiers now scores its tier instead of the flat 7 (at least 9 in the Shatters). Ones already scored are recounted when the pup starts.

## 2.29.1
- UPE contest: a forged item's modification counts now (forged items can roll one): a rare Demon Lord's Skull forged on a Necromancer is 1 + 10 + 2 = 13. A better modification forged later adds the difference.

## 2.29.0
- UPE contest: a UT or ST item you forge now scores like one that dropped (its tier, once per item, no place bonus), on top of the craft's 1 point (2 with Concentrated Soul Fire). Only items your class can wear count.

## 2.28.9
- UPE contest: items already scored with the old tier (Esben's Wedding Ring, Skullish Remains of Esben) are recounted when the pup starts: the missing points are added to your total once, and the diary says how many.

## 2.28.8
- UPE contest: Esben's Wedding Ring and Skullish Remains of Esben now score as tier 5 (15), matching what they dismantle into; the game labels them tier 3. More fixes can go in contest.tiers in the settings, like "Some Item=4; Other Item=5".
- UPE contest: drops on your contest character always count now, even when the pup thinks you're on "not your usual account" (after a name change, say).

## 2.28.7
- If the pup crashes while starting, it now shows a pop-up saying what went wrong (with a tip, like moving it out of a protected OneDrive or Desktop folder) and saves the details to crash-report.txt, instead of the window flashing and vanishing.
- If Windows starts the pup from a different folder (a shortcut, say), it restarts itself from its own folder so your settings and logs are found.

## 2.28.6
- UPE contest: every item you forge now scores, not just Concentrated Soul Fire crafts. A plain Forge craft is worth 1 (contest.points.forgeCraft), a Soul Fire craft 2, once per item and only if your class can wear it. Forging it again with Soul Fire adds +1. Dismantling doesn't count.

## 2.28.5
- A death message that can't be fully read (if the game changes its shape) is still passed on, so the UPE contest and the graveyard still see the death. The diary says when this happens.

## 2.28.4
- UPE contest: a death now ends the run even when the pup thinks you're on "not your usual account" (after a name change, say). Those account checks were quietly throwing the death away.
- The diary now says something for every death it sees: a RIP for your UPE character, or why the run keeps going.

## 2.28.3
- UPE contest: a shiny is +4 for being shiny, and its own modification no longer counts (a shiny legendary is +4, not +7). Normal copies still score their modification, and a better one later adds the difference.

## 2.28.2
- UPE contest: an item's best rarity and the shiny now count separately. A shiny copy adds its +4 the first time even if an earlier copy had a better rarity (divine, then a rare shiny = +4), and a shiny that's also a better rarity adds both.
- Runs scored the old way are fixed when the app starts: the missing points are added to your total (once) and the diary says how many.

## 2.28.1
- UPE contest: when your contest character dies, the run now always ends and the RIP total is posted, even if the game's death message carries a different character number.
- Backup: if your contest character's HP hits 0, the run ends and posts too (in case the death message is missed).

## 2.28.0

- UPE: new **Contest only** switch on the UPE tab. While it's on and you have a contest character, your normal bag posts to Discord take a break, so only the contest posts go out. The diary, sounds and bag log keep going. It turns itself off in effect when the contest character dies (normal posts come back).

## 2.27.2

- UPE: the **modification and shiny bonuses now add together** instead of only the bigger one counting. A shiny divine is +9 (divine 5 + shiny 4), a shiny legendary +7. Upgrades still add just the difference (a legendary Doom Bow, then a shiny legendary one, adds +4).

## 2.27.1

- UPE: **Neo Laser Rifle is +1** on top of its other points (first copy only), next to Neo Reality Reactor's +2.

## 2.27.0

- UPE: **Neo Reality Reactor is +2** on top of its other points (first copy only). Other items can get their own bonus with contest.points.itemBonus in the settings (like "Neo Reality Reactor=2; Some Item=1").
- UPE: **Forge crafts with Concentrated Soul Fire are worth 2 points**, if your class can wear the item (once per item). The pup sees the craft at the Forge, posts it to the contest channel and writes it in the diary.

## 2.26.0

- UPE: **only items your class can equip count**. A Shield of Ogmur on an Archer, or a bow on a Wizard, scores 0 ("can't be equipped by a Wizard (0)") and isn't marked as found, so it isn't posted. Rings count for everyone. The class's weapon, ability and armor slots come from the game files.

## 2.25.2

- UPE: **ST items are a flat 7 points** instead of their tier, and **9 from the Shatters** (that already includes the Shatters bonus, so it isn't added again). Modification or shiny bonuses still go on top, and Oryx's Sanctuary / Moonlight Village / Umi bonuses still apply to STs from those white bags.

## 2.25.1

- UPE: shiny items are now **+4** (was +5). The bigger-bonus rule still applies, so a divine (+5) now beats a shiny, and a divine copy after the shiny adds +1.

## 2.25.0

- **UPE points rework**: a new UT or ST from a **white bag** gets extra points for where it dropped:
  - Oryx's Sanctuary +1
  - Moonlight Village +1, or +2 if it's from Umi (the boss that died just before the bag)
  - The Shatters +2
  The bonus is on top of the tier and modification/shiny points, for the first copy of an item only (not repeats or upgrades). Bag posts show it, like "Doom Bow: tier 3 (7) + white from Oryx's Sanctuary (1) = 8".

## 2.24.6

- Fixed: the pup seeing your game (bags, posts, your character) but not linking it to your account, so Badges said "Start watching and load into the game once". If it can't spot your account in the game's messages after a short while of playing, it now uses the account it already has saved (when there's only one), and says so in the diary.
- New button on Me > Badges when it's empty: **Still empty? Write what the pup sees to the diary**. It writes a line about your accounts and game connections (no names or IDs, just short codes) to help find the cause.

## 2.24.5

- Fixed: the pup not recognising your account ("Start watching and load into the game once" on Badges, empty pages) when the game doesn't send your account ID with your character. It now also looks for it in later updates, and if the game still doesn't send it, it uses the account it already has saved (when there's just one, or with "I only play one account" on). The diary says when this happens.

## 2.24.4

- Fixed: **Me > Badges showing 0** (and other pages looking empty) when the pup opened straight onto them. Since 2.24.0 the pup reopens on the page you were last on, which drew before the game said whose account it is, and it didn't redraw after. Now every page draws again as soon as your account is recognised. No badges were ever lost.

## 2.24.3

- Fixed: badges missing after a name change. When an account has few badges but the pup has more saved under another account ID, **Me > Badges** now says so and has a **Move ...'s badges and stats here** button. It moves them straight onto the account you're looking at, and the badges show up right away (close and reopen the pup so bags and stats catch up too). A backup is made first.
- The Settings > Accounts tool now picks the account with the fewest badges as the one to move into when you're not in game.

## 2.24.2

- Fixed: **Find missing badges and data** said "load in first" unless the pup was watching your character right then. Now it works any time: pick the old data (the one with your badges) and the account to move it into. It suggests the account with the most badges and the newest account, so usually it's just OK.

## 2.24.1

- New **Home > Settings > Accounts > Find missing badges and data...**: if your badges, bags or stats look empty (after a name change, say), the pup may be seeing your account under a new account ID. This lists the older account data it has (with its name, badges, bags and when it was last seen) and moves the one you pick into the account you're playing. A backup is made first. Close and reopen the pup afterwards.

## 2.24.0

- **Fewer tabs**: 6 top tabs instead of 8, and about 22 pages instead of 37. Nothing was removed, things just moved:
  - **Home**: Watch (bags, start, diary) and Settings (all the webhooks, backups, updates, overlay, sounds and looks; the old Webhooks tab).
  - **Loot**: Bags (This session / All time), Stats, Collection (Items / Shinies / Dungeons / Holidays / Quest Chests).
  - **Fights**: DPS, Boss Kills, DPS Calc, Puzzle.
  - **Me**: Characters (This character / All characters, with the Graveyard and Close calls), Quests, Fame (Fame / Fame Bonuses), Vault, Badges (Badges / Titles / Wardrobe).
  - **Chat**: Chat, Trades, Players, Events.
  - **UPE**: the UPE contest has its own tab.
- The pup reopens on the tab and pages you were last on.
- **Search** (top right): type an item, dungeon or player and press Enter. It opens the bags you've had with it, the collection, or the player.
- The Chat tab's count only goes up for whispers, guild and party messages, not every message in public chat.

## 2.23.0

- **UPE contest** (Loot > UPE Contest): the same contest scoring as Loot Puppy. Tick Contest mode and press "Use the character I'm on now" while you're on your UPE character. Only UT and ST items count, for that character, from the moment they drop in your bag, until it dies.
  - Points: dismantling tier 5 = 15, 4 = 10, 3 = 7, 2 = 5, 1 = 1, no tier = 0, plus the bigger of the modification (uncommon +1, rare +2, legendary +3, divine +5) or shiny (+5).
  - Each item counts once. A later copy with a bigger bonus adds the difference (rare to legendary is +1). The shiny and normal version are the same item.
  - Each bag counts once, even if you reconnect into the same dungeon.
  - Put in a contest channel webhook to post each scoring drop there with its points and your total. Your normal bag posts keep going to your usual webhook.
  - When the character dies a "RIP" post goes up with the final total and best drops. "Post my contest total" posts it any time.
  - The page lists this run's items and points. Every scored drop is saved in upe-contest.txt.

## 2.22.1

- Fixed: the overlay's loot boost timer kept counting down in the Nexus. Like in game, the loot drop and loot tier boosts now pause in safe places (the Nexus, your vault, pet yard, guild hall, quest room...) and carry on when you leave. While paused the overlay says "(paused here)".

## 2.22.0

- **Close calls** (Me > Characters > Close calls): when your HP drops to 20% or less and you live, by healing back up or getting out to the Nexus, the puppy notes how low you got, what hit you last, where and when. The diary says "*phew* close call! Down to 9% HP from Septavius the Ghost God in Undead Lair".
- **Smarter danger warnings**: enemies that nearly killed you count too, not just the ones that killed you ("Careful: Septavius the Ghost God (killed you once, nearly killed you 2×)").
- **New item alert**: after a game update, the diary lists the new items it added (with UT/ST and ✨ for shinies), and every update's full list is saved in new-items.txt.
- **Shiny merge list**: the diary says which shinies the game files list more than once (and so were merged into one entry in the Collection), with their dungeons. Only shown when that list changes.

## 2.21.2

- Fixed: shiny items showing up twice in Loot > Collection > Shiny items (and Dungeons). The game files list some shinies more than once under different item numbers, or as "Shiny Coral Bow" as well as "Coral Bow Shiny". Each shiny is now one entry, and finding either copy ticks it off.
- Loot > Shinies counts "Different shinies" by name too, so the same shiny isn't counted twice.

## 2.21.1

- Fixed: new items from a game update showing as a **?** and "Item #44495". The puppy only read the game's files when it started, and only if you pressed Extract. Now it:
  - reads the new game files by itself when the game has updated (no more Extract/Ignore box, unless it can't find the game),
  - checks every 5 minutes while it's open, and straight away when an item it doesn't know turns up,
  - loads the new pictures without a restart, and redraws every page so the names and pictures appear.
- New **Re-read game files** button on Home (next to Check for updates), for doing it by hand.

## 2.21.0

- **Danger warnings**: when something that has killed one of your characters before (from the Graveyard) shows up, the puppy plays a warning sound, writes it in the diary, and the overlay flashes red with "Careful: Septavius the Ghost God (killed you 2×)" under the title. Once per enemy each time you enter a map. Turn it off on Home. Put your own sound in the sounds folder as danger.wav.
- **Shiny counter** (Loot > Shinies): every shiny that's dropped for you, how many different ones, this week and month, how often (1 in every N bags), the last one, where they dropped most, and the full list with dates.
- A sparkle sound when a shiny drops (after the bag's own sound), a gold flash on the overlay, and a "SHINY!" line in the diary. The sound can be turned off on Home; use shiny.wav for your own.
- New overlay row **Shinies**: "12 found · last: Doom Bow Shiny, 3d ago".
- The overlay's flash is now pink for a white bag, gold for a shiny and red for danger.

## 2.20.0

- **Graveyard** (Me > Characters > Graveyard): every character that dies while the puppy is watching, with what killed it, the dungeon it died in, when, its level and maxed stats, its fame (base, total and the death bonuses the game gave) and the gear and inventory it lost.
- Shows how many deaths and how much fame in total, and who has killed you the most.
- A character that dies now comes off the Characters list by itself (no more pressing Forget). Forget is still there for characters you delete.
- The diary gets a line when a character dies.
- Saved in deaths.txt next to the app. "Remove from graveyard" takes one off the list.

## 2.19.0

- **Where to farm it**: every Tinker quest now lists, for each item you still need, the dungeons it drops in (from the loot book) and where it's actually dropped for you before (from your loot history).
- **Daily reset countdown**: Me > Tinker Quests shows how long until the daily quests reset (midnight UTC, shown in your own time), and turns red once the reset has passed so you know to visit the Tinkerer for the new ones.
- Quests with their own end date (like event quests) show "Ends in 2d 4h".
- The mini overlay's Tinker quests row has a new "Daily reset" line with the countdown.

## 2.18.3

- Fixed: daily Tinker quests really are at the top now. Real quests don't have "Daily" in their names, so the puppy now sorts them the way the Tinkerer does (by the quest's category and whether it gives a Quest Chest): Daily Quest Chests, Daily Misc, Weekly, Permanent Account Rewards (like Celestial Stones), Exchange, Skin Exchange, then Other.
- The same order is used for pinned quests on the mini overlay.
