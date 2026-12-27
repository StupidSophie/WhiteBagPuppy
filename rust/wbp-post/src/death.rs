//! Death posts, laid out like Biscuit's graveyard posts: the text, then the character and its gear on a card (the
//! pup's `WhiteBagNotifier.postDeath`). To a Biscuit link they also carry the details its /graveyard keeps.

use wbp_core::enchant::{slots, Rarity as Enchant};
use wbp_items::Items;

use crate::links::url_encode;
use crate::message::{is_biscuit_link, json_str, PostItem};

/// Biscuit's comfort notes (the same ones its graveyard posts use when its AI line isn't available).
pub const COMFORT: [&str; 10] = [
    "*puts head on your lap* It's okay... you'll get 'em next time \u{1F97A}",
    "*lies down next to you and sighs* \u{1F43E}",
    "*brings you your favourite toy* \u{1F9F8} Feel better?",
    "*gentle boop* You did your best \u{1F43D}",
    "*curls up against you and stays very still* \u{1F49B}",
    "*sits beside you quietly* I'm here \u{1F415}",
    "*tiny whine* ...pats? \u{1F43E}",
    "*licks your hand* Rest in pieces, little hero... \u{1F979}",
    "*wags tail very gently* Next run will be better!! \u{1F4AA}",
    "*pushes a stick toward you* Wanna play something else? \u{1F333}",
];

/// For a run with 5000 fame or more.
pub const COMFORT_BIG: [&str; 4] = [
    "*sits very still and salutes* That was a REALLY good run... \u{1F979}",
    "*howls softly* Awoooo... what a legend \u{1F43A}",
    "*puts a flower on the grave* \u{1F33C} What a run...",
    "*lowers head respectfully* So much fame... \u{1F97A}\u{1F49B}",
];

/// Who died and how.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Death {
    pub name: String,
    /// the class's object type, or -1
    pub class_type: i32,
    pub level: i32,
    /// fame before bonuses, or -1 if not known
    pub base_fame: i32,
    /// with bonuses (only for your own deaths), or 0 / -1
    pub total_fame: i32,
    pub killer: String,
    /// "7/8" maxed stats, or ""
    pub stats: String,
    /// "Medusa 120, 95 · ...", or "" (kept for the Graveyard; the post leaves it out since Java 2.34.35)
    pub last_hits: String,
    pub gear: [i32; 4],
    /// how they looked (Java 2.34.54): skin (0 for none), clothing dye, accessory dye, for the picture
    pub look: [i32; 3],
    /// each gear slot's extra item data (rarity)
    pub gear_data: Option<Vec<String>>,
    pub test: bool,
}

/// The comfort note's list: the big one for a run of 5000 fame or more.
pub fn comfort_lines(total_fame: i32) -> &'static [&'static str] {
    if total_fame >= 5000 {
        &COMFORT_BIG
    } else {
        &COMFORT
    }
}

/// The post's message. `now` is in Unix seconds; `comfort` picks the note (the Java picks at random).
pub fn death_json(d: &Death, now: i64, comfort: usize, has_pic: bool) -> String {
    let mut c = String::new();
    if d.test {
        c.push_str("-# A test post: deaths will look like this.\n");
    }
    c.push_str(&format!("**Oh no!!** **{}** died <t:{now}:R>", d.name));
    if !d.killer.is_empty() {
        c.push_str(&format!("\n**Murdered** by: {}", d.killer));
    }
    if d.base_fame >= 0 || d.total_fame > 0 {
        c.push('\n');
        if d.base_fame >= 0 {
            c.push_str(&format!("**Base Fame**: {}", d.base_fame));
        }
        if d.total_fame > 0 {
            c.push_str(&format!(
                "{}**Total Fame**: {}",
                if d.base_fame >= 0 { " " } else { "" },
                d.total_fame
            ));
        }
    }
    if !d.stats.is_empty() {
        c.push_str(&format!("\n**Stats**: {}", d.stats));
    }
    // no "Last hits" line any more (Java 2.34.35): they stay in your own Graveyard (Me > Characters)
    let lines = comfort_lines(d.total_fame);
    c.push_str(&format!("\n-# {}", lines[comfort % lines.len()]));
    format!(
        "{{\"username\":{},\"allowed_mentions\":{{\"parse\":[]}},\"content\":{}{}}}",
        crate::message::json_str(&wbp_core::app_name::get()),
        json_str(&c),
        if has_pic {
            ",\"attachments\":[{\"id\":0,\"filename\":\"death.png\"}]"
        } else {
            ""
        }
    )
}

/// Where the post goes: a Biscuit link gets the death's details (several pups can see the same death: Biscuit posts
/// it once, and keeps what killed them, the fame and the class for /graveyard). `class_name` is the class's name.
pub fn death_target(url: &str, d: &Death, class_name: &str, gear_query: &str) -> String {
    if !is_biscuit_link(url) {
        return url.to_string();
    }
    let mut t = format!(
        "{url}&key={}&name={}",
        url_encode(&d.name.to_lowercase()),
        url_encode(&d.name)
    );
    if !d.killer.is_empty() {
        t += &format!("&killer={}", url_encode(&d.killer));
    }
    if d.base_fame >= 0 {
        t += &format!("&fame={}", d.base_fame);
    }
    if d.total_fame > 0 {
        t += &format!("&total={}", d.total_fame);
    }
    if d.class_type > 0 {
        t += &format!("&cls={}", url_encode(class_name));
    }
    if d.level > 0 {
        t += &format!("&lvl={}", d.level);
    }
    if d.test {
        t += "&test=1";
    }
    t + gear_query
}

/// The gear as the card shows it: each item with the rarity its slot data says (empty slots left out).
pub fn death_items(d: &Death, items: Option<&Items>) -> Vec<PostItem> {
    let mut out = Vec::new();
    for (k, &id) in d.gear.iter().enumerate() {
        if id <= 0 {
            continue;
        }
        let entry = d
            .gear_data
            .as_ref()
            .and_then(|v| v.get(k))
            .map(String::as_str);
        // as the Java: the count of unlocked slots, from their list
        let enchant = match slots(entry) {
            Some(s) if !s.is_empty() && s.len() <= 4 => Enchant::ALL[s.len()],
            _ => Enchant::None,
        };
        let (name, badge, shiny) = match items {
            Some(k) => {
                let i = k.info(id);
                (i.name, i.badge, k.is_shiny(id))
            }
            None => (format!("Item #{id}"), String::new(), false),
        };
        out.push(PostItem {
            id,
            name,
            badge,
            enchant,
            shiny,
        });
    }
    out
}
