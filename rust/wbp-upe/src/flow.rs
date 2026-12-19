//! What the pup does with a bag, a Forge craft or an upgrade during a UPE run (the contest parts of the pup's
//! `WhiteBagNotifier` and `Account`): the diary lines, and the post for Biscuit's UPE channel. Sending is the app's.

use wbp_core::bags::BagDrop;
use wbp_core::enchant::Rarity as Enchant;
use wbp_core::players::Thing;
use wbp_items::Items;

use crate::contest::{blueprint_lines, chest_lines, json_str, lines, shard_lines, Contest, It};

/// What came of something for the UPE: lines for the diary, and a post (if it scored and there's somewhere to post).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    pub log: Vec<String>,
    /// For a bag: the post's bold note and its lines under it.
    pub bag_post: Option<(String, String)>,
    /// For a craft or upgrade: the post's JSON.
    pub json: Option<String>,
}

/// A bag dropped. `playing`: the character you're on; `class_type`: its class; `boss`: what died just before.
pub fn bag(
    c: &mut Contest,
    drop: &BagDrop,
    boss: Option<&str>,
    class_type: i32,
    playing: i32,
    names: &[String],
) -> Outcome {
    let mut out = Outcome::default();
    if !c.on() {
        return out;
    }
    if c.char_id() < 0 {
        // contest mode is on but no character is picked (after a RIP, say): say so instead of staying quiet
        let ut: Vec<String> = drop
            .items()
            .into_iter()
            .map(|(id, e)| It::of(c.items(), id, e))
            .filter(|it| c.counts(it))
            .map(|it| it.name)
            .collect();
        if !ut.is_empty() {
            out.log.push(format!(
                "*tilts head* UPE: {} dropped, but no UPE character is picked, so it wasn't counted. Press \"Use the character I'm on now\" on the UPE tab (then add this one with /upe add in Biscuit).",
                ut.join(", ")
            ));
        }
        return out;
    }
    let scores = c.score(drop, boss, class_type);
    let (bps, shards, chests) = (c.blueprints(drop), c.shards(drop), c.chests(drop));
    if scores.is_empty() && bps.is_empty() && shards.is_empty() && chests.is_empty() {
        return out; // nothing for the UPE
    }
    if playing != c.char_id() {
        out.log.push(format!(
            "*sniffs* {} bag with {}, but you're not on your UPE character, so it doesn't count.",
            drop.kind.name(),
            names.join(", ")
        ));
        return out;
    }
    if c.already_counted(drop) {
        return out;
    }
    let sum: i32 = scores.iter().map(|s| s.points).sum();
    c.add(&scores, drop);
    if !bps.is_empty() {
        out.log.push(format!(
            "*sniffs* UPE: logged {} (blueprints are 0 points).",
            bps.join(", ")
        ));
    }
    if !shards.is_empty() {
        out.log.push(format!(
            "*sniffs* UPE: logged {} (ST set tokens are 0 points).",
            shards.join(", ")
        ));
    }
    if !chests.is_empty() {
        out.log.push(format!(
            "*sniffs* UPE: logged {} (quest chests are 0 points).",
            chests.join(", ")
        ));
    }
    if sum == 0 && bps.is_empty() && shards.is_empty() && chests.is_empty() {
        out.log.push(format!(
            "*sniffs* UPE, no points: {}. Total: {}.",
            lines(&scores).replace('\n', "; "),
            c.total()
        ));
        return out;
    }
    let mut why = lines(&scores);
    for extra in [
        blueprint_lines(&bps),
        shard_lines(&shards),
        chest_lines(&chests),
    ] {
        if !extra.is_empty() {
            why = if why.is_empty() {
                extra
            } else {
                format!("{why}\n{extra}")
            };
        }
    }
    if sum > 0 {
        out.log.push(format!(
            "*BARK!* UPE +{sum} points: {}. Total: {}.",
            lines(&scores).replace('\n', "; "),
            c.total()
        ));
    }
    out.bag_post = Some((c.bag_note(sum), why));
    out
}

/// A Forge craft finished (`item` with the rarity it rolled).
pub fn craft(
    c: &mut Contest,
    item: &It,
    class_type: i32,
    playing: i32,
    soul_fire: bool,
) -> Outcome {
    let mut out = Outcome::default();
    if !c.on() || c.char_id() < 0 || playing != c.char_id() {
        return out;
    }
    let before = c.total();
    let Some(line) = c.craft(item, class_type, soul_fire) else {
        return out;
    };
    let got = c.total() - before;
    out.log.push(format!(
        "{}{line}. Total: {}.",
        if got > 0 {
            format!("*BARK!* UPE +{got} points: ")
        } else {
            "*sniffs* UPE, no points: ".into()
        },
        c.total()
    ));
    if got > 0 {
        let title = if soul_fire {
            "Forged with Concentrated Soul Fire"
        } else {
            "Forged at the Forge"
        };
        out.json = Some(note_json(
            title,
            &format!("**{}**\n{line}", c.bag_note(got)),
            0xE8742E,
        ));
    }
    out
}

/// An item you're carrying went up in rarity.
pub fn upgrade(c: &mut Contest, item: &It, class_type: i32, playing: i32, to: Enchant) -> Outcome {
    let mut out = Outcome::default();
    if !c.on() || c.char_id() < 0 || playing != c.char_id() {
        return out;
    }
    let before = c.total();
    let Some(line) = c.upgrade(item, class_type, to) else {
        return out;
    };
    let got = c.total() - before;
    out.log.push(format!(
        "*BARK!* UPE +{got} points: {line}. Total: {}.",
        c.total()
    ));
    if got > 0 {
        out.json = Some(note_json(
            "Upgraded an item",
            &format!("**{}**\n{line}", c.bag_note(got)),
            0xB98CFF,
        ));
    }
    out
}

/// A character died: if it's the UPE character, the run is over (the summary post is then the app's to send).
pub fn died(
    c: &mut Contest,
    char_id: i32,
    playing: i32,
    killed_by: &str,
    prefix: &str,
) -> (Vec<String>, bool) {
    let mut log = Vec::new();
    if !c.on() {
        return (log, false);
    }
    if c.char_id() < 0 {
        if !killed_by.is_empty() || char_id >= 0 {
            log.push(format!("{prefix}*sniff* saw a death (character #{char_id}), but there's no UPE contest character picked right now."));
        }
        return (log, false);
    }
    if char_id != c.char_id() && playing != c.char_id() {
        log.push(format!(
            "{prefix}*sniff* a character died (#{char_id}{}), but your UPE character is {}, so the run keeps going. If that was your UPE character, press Post my contest total, then pick your new one.",
            if playing >= 0 && playing != char_id { format!(", playing #{playing}") } else { String::new() },
            c.who()
        ));
        return (log, false);
    }
    log.push(format!(
        "*sad whimper* your UPE character died{}. Final total: {} points.",
        if killed_by.is_empty() {
            String::new()
        } else {
            format!(" to {killed_by}")
        },
        c.total()
    ));
    c.died(killed_by);
    (log, true)
}

fn note_json(title: &str, description: &str, color: u32) -> String {
    format!(
        "{{\"username\":{},\"embeds\":[{{\"title\":{},\"description\":{},\"color\":{color}}}]}}",
        json_str(&wbp_core::app_name::get()),
        json_str(title),
        json_str(description)
    )
}

// ------------------------------------------------------------------------------------------------ the Forge

/// Your slots in the order the character's extra data lists them: equipment and inventory (stats 8-19), then the
/// backpack (131-146).
pub const SLOT_STATS: [u8; 28] = [
    8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140,
    141, 142, 143, 144, 145, 146,
];

/// The item in each of your slots (-1 when empty or unknown).
pub fn slot_items(ch: &Thing) -> Vec<i32> {
    SLOT_STATS
        .iter()
        .map(|s| ch.int(*s).unwrap_or(-1))
        .collect()
}

/// True if a Forge request offers up a Concentrated Soul Fire.
pub fn uses_soul_fire(items: &Items, offered: &[i32]) -> bool {
    offered.iter().filter(|&&t| t > 0).any(|&t| {
        items
            .info(t)
            .name
            .to_lowercase()
            .contains("concentrated soul fire")
    })
}

/// The item a craft made: the one asked for, or -1 for dismantling (nothing asked for). If the result has exactly
/// one other item, that one.
pub fn forged_item(items: &Items, wants: i32, results: &[(i32, i32)]) -> i32 {
    if wants <= 0 {
        return -1;
    }
    let mut only = -1;
    let mut n = 0;
    for &(_, t) in results {
        if t <= 0 {
            continue;
        }
        if t == wants {
            return wants;
        }
        only = t;
        n += 1;
    }
    if n == 1 && !items.info(only).name.starts_with("item#") {
        return only;
    }
    wants
}

/// The slot a craft put its item in, or -1 (from (slot, item) results).
pub fn forged_slot(item: i32, results: &[(i32, i32)]) -> i32 {
    results
        .iter()
        .find(|(_, t)| *t == item)
        .map_or(-1, |(s, _)| *s)
}

/// The rarity of a slot's item, from the character's extra data.
pub fn enchant_in(unique: &str, slot: i32) -> Enchant {
    if slot < 0 {
        return Enchant::None;
    }
    unique
        .split(',')
        .nth(slot as usize)
        .map_or(Enchant::None, Enchant::of)
}

/// The rarity of the item you just forged: the slots that hold it now but didn't before (the new copy), then the
/// slot the game named, then any slot holding it, taking the best.
pub fn forged_enchant(
    item: i32,
    before: Option<&[i32]>,
    ch: Option<&Thing>,
    hint_slot: i32,
) -> Enchant {
    let Some(ch) = ch else { return Enchant::None };
    let unique = ch.text(wbp_core::players::stat::UNIQUE_DATA);
    let now = slot_items(ch);
    let mut best = Enchant::None;
    let mut found_new = false;
    for (i, &t) in now.iter().enumerate() {
        if t != item || before.is_some_and(|b| b.get(i) == Some(&item)) {
            continue;
        }
        found_new = true;
        best = best.max(enchant_in(unique, i as i32));
    }
    if found_new && best != Enchant::None {
        return best;
    }
    let hinted = enchant_in(unique, hint_slot);
    if hinted != Enchant::None
        && hint_slot >= 0
        && (hint_slot as usize) < now.len()
        && now[hint_slot as usize] == item
    {
        return hinted;
    }
    if !found_new {
        // couldn't tell which copy is new: any copy you hold
        for (i, &t) in now.iter().enumerate() {
            if t == item {
                best = best.max(enchant_in(unique, i as i32));
            }
        }
    }
    best
}
