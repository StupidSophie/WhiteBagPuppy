//! Shiny gear sniffing for Biscuit (Java 2.34.75): a shiny item you put on (not what you were already wearing when you
//! loaded in), and shinies guildmates in view are wearing, each sent once.

use std::collections::HashSet;

use crate::enchant;
use crate::players::Thing;

/// How many enchantment slots an item code has (1 to 4), else 0 (Java's `equippedRarity`).
pub fn rarity_of(code: Option<&str>) -> i32 {
    match enchant::slots(code) {
        Some(s) if (1..=4).contains(&s.len()) => s.len() as i32,
        _ => 0,
    }
}

/// The gear slots that now hold a shiny this character hasn't been reported wearing, marking them reported (Java's
/// `newShinySlots`).
pub fn new_shiny_slots(
    before: Option<&[i32; 4]>,
    gear: &[i32; 4],
    char_id: i32,
    reported: &mut HashSet<String>,
    is_shiny: impl Fn(i32) -> bool,
) -> Vec<usize> {
    let mut out = Vec::new();
    for (slot, &item) in gear.iter().enumerate() {
        if item <= 0 || before.is_some_and(|b| b[slot] == item) || !is_shiny(item) {
            continue;
        }
        if reported.insert(format!("{char_id}:{item}")) {
            out.push(slot);
        }
    }
    out
}

/// (item, slot, rarity) for each shiny this player wears that isn't in `sent` yet, marking it sent (Java's
/// `guildShinies`).
pub fn guild_shinies(
    name: &str,
    t: &Thing,
    sent: &mut HashSet<String>,
    is_shiny: impl Fn(i32) -> bool,
) -> Vec<(i32, usize, i32)> {
    let data = t.gear_data().unwrap_or_default();
    let mut out = Vec::new();
    for (slot, &item) in t.gear().iter().enumerate() {
        if item <= 0 || !is_shiny(item) {
            continue;
        }
        if !sent.insert(format!("{}:{item}", name.to_lowercase())) {
            continue;
        }
        out.push((item, slot, rarity_of(data.get(slot).map(String::as_str))));
    }
    out
}

/// Your gear as last seen, for spotting what you put on.
#[derive(Debug, Default)]
pub struct ShinyWatch {
    /// the character the snapshot is of, and its gear
    snapshot: Option<(i32, [i32; 4])>,
    reported: HashSet<String>,
    guild_sent: HashSet<String>,
    /// when guildmates were last looked at
    pub guild_at: Option<i64>,
}

impl ShinyWatch {
    pub fn new() -> ShinyWatch {
        ShinyWatch::default()
    }

    /// Loading in (CreateSuccess): the next look is a quiet baseline, even on the same character.
    pub fn loaded(&mut self) {
        self.snapshot = None;
    }

    /// Your character changed: the slots that now hold a newly put-on shiny. The first look after loading in only
    /// notes what you wear.
    pub fn look(
        &mut self,
        char_id: i32,
        gear: [i32; 4],
        is_shiny: impl Fn(i32) -> bool,
    ) -> Vec<usize> {
        match self.snapshot {
            Some((cid, before)) if cid == char_id => {
                self.snapshot = Some((char_id, gear));
                new_shiny_slots(Some(&before), &gear, char_id, &mut self.reported, is_shiny)
            }
            _ => {
                self.snapshot = Some((char_id, gear));
                for item in gear {
                    if item > 0 && is_shiny(item) {
                        self.reported.insert(format!("{char_id}:{item}")); // already wearing it
                    }
                }
                Vec::new()
            }
        }
    }

    /// A guildmate's shinies not sent yet this session.
    pub fn guildmate(
        &mut self,
        name: &str,
        t: &Thing,
        is_shiny: impl Fn(i32) -> bool,
    ) -> Vec<(i32, usize, i32)> {
        guild_shinies(name, t, &mut self.guild_sent, is_shiny)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHINY: i32 = 0x5000;

    #[test]
    fn only_what_you_put_on_once() {
        let s = |i: i32| i == SHINY;
        let mut w = ShinyWatch::new();
        // already wearing it when you load in: quiet
        assert!(w.look(7, [SHINY, 1, 2, 3], s).is_empty());
        assert!(w.look(7, [5, 1, 2, 3], s).is_empty());
        assert!(
            w.look(7, [SHINY, 1, 2, 3], s).is_empty(),
            "reported once per character"
        );
        // another character putting one on
        w.loaded();
        assert!(w.look(8, [-1, 1, 2, 3], s).is_empty());
        assert_eq!(w.look(8, [-1, 1, SHINY, 3], s), [2]);
        assert!(w.look(8, [-1, 1, SHINY, 3], s).is_empty());
    }
}
