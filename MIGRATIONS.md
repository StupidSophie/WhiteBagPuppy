# One-time update code

Code that runs once, when someone updates past a version, to carry their settings or data forward. Each can be
removed once nobody is still on a version from before it: femcore.gay/status shows the pup versions reporting to the
leaderboard in the last week. Until then, someone updating straight from an old version still needs it.

| Added in | Released | What it does | Where | Remove when everyone is on |
|---|---|---|---|---|
| 2.30.46 | Nov 2026 | Ticks "Post guildmates' deaths" and "Post my own deaths" once for everyone (`deaths.defaults46`) | `WhiteBagNotifier` death settings | 2.30.46 or newer |
| 2.32.4 | 1 Dec 2026 | Asks once more about the Biscuit link if "Don't ask again" was pressed before it existed | `WhiteBagNotifier` link prompt | 2.32.4 or newer |
| 2.32.17 | 3 Dec 2026 | Turns on "Join the friends leaderboard" and "Tell my guild's Biscuit when I'm online" once (`sharing.ticked.2_32_17`) | `WhiteBagNotifier.tickSharingOnce` | 2.32.17 or newer |
| 2.33.x | Dec 2026 | Rewrites saved Biscuit links from femcore-production.up.railway.app to femcore.gay (also Loot Puppy and the outbox) | `WhiteBagNotifier.BISCUIT_MOVED`, `movedBiscuit` | the move's version or newer, and no posts left in old outboxes |
| 2.34.2x | Dec 2026 | The exe's first run copies and merges data from the old jar folder (`OldPupData`, `merged-old-pups.txt`) | `OldPupData` | keep while people still move from the jar to the exe |

`accounts.legacyOwner` is not update code: it decides which account owns log lines saved before accounts were tracked,
so it stays.
