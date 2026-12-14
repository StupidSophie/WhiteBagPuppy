# Changelog

What's new in each version of White Bag Puppy, newest first.
Download the latest from [Releases](../../releases/latest).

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

- **New:** when your character dies, the pup tells Biscuit what it was wearing, so the UPE leaderboard can show the
  gear for runs that are over. This only works when your deaths go to a Biscuit link.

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

- **New:** death posts and UPE posts draw characters and gear sharper and cleaner, like the DPS boards. Every pixel is the same size, with a thin outline in place of the thick black border. Normal bag posts look the same as before.
- **Fixed:** the UPE leaderboard now shows what you're wearing even with "Tell my guild's Biscuit when I'm online" off. Your UPE posts through a Biscuit link now include your UPE character's gear.

## 2.34.24

- **New:** characters and gear on DPS boards look sharper and cleaner. Every pixel is the same size, and a thin outline replaces the thick black border, so the art is bigger in the same space. They were stretched by uneven amounts, and again by Windows' display scaling (125%, 150%), which made them blurry.
