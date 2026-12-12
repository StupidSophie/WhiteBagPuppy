//! An item's name and badge (UT, ST, T12, Potion...), as White Bag Puppy's `ItemInfo.of`.

use crate::xml::Object;

/// The badge's colour group (the Java's `ItemInfo.Rarity` colours).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rarity {
    Ut,
    St,
    Tiered,
    Legendary,
    None,
}

impl Rarity {
    /// The pastel colour the pup draws the badge in (0xRRGGBB).
    pub fn rgb(self) -> u32 {
        match self {
            Rarity::Ut => 0xB98CFF,
            Rarity::St => 0xFFAA5C,
            Rarity::Tiered => 0x7DB7FF,
            Rarity::Legendary => 0xFFC94D,
            Rarity::None => 0xC9BBC3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    pub id: i32,
    pub name: String,
    /// "UT", "ST", "T12", "Legendary", "Potion", "Shard"...; empty when the item has none.
    pub badge: String,
    pub rarity: Rarity,
    /// The game files don't know this id (maybe the game has updated since they were read).
    pub unknown: bool,
}

/// Items the game gives the same name to, but that are different items: each gets its own name.
const OWN_NAMES: [(i32, &str); 4] = [
    (0x10D4, "Yellow Beehemoth Armor"),
    (0x10D5, "Red Beehemoth Armor"),
    (0x10D6, "Blue Beehemoth Armor"),
    (0x449D, "Green Beehemoth Armor"),
];

const POTION_WORDS: [&str; 11] = [
    "potion", "elixir", "tincture", "effusion", "draught", "brew", "tonic", "philter", "philtre",
    "vial", "flask",
];

/// Treats the game marks as drinkable that aren't potions ("pie" only as a whole word's end).
const TREAT_WORDS: [&str; 32] = [
    "candy",
    "treat",
    "cookie",
    "cake",
    "sweet",
    "choc",
    "corn",
    "lollipop",
    "gum",
    "cocoa",
    "biscuit",
    "pudding",
    "toffee",
    "fudge",
    "caramel",
    "taffy",
    "marshmallow",
    "jelly",
    "bonbon",
    "snack",
    "food",
    "feast",
    "meal",
    "soup",
    "cider",
    "nog",
    "cheese",
    "bread",
    "fruit",
    "apple",
    "pumpkin",
    "pie",
];

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_treat(lower: &str) -> bool {
    TREAT_WORDS.iter().any(|w| {
        if *w != "pie" {
            return lower.contains(w);
        }
        // Java's `pie\b`: "pie" not followed by a word character
        lower
            .match_indices("pie")
            .any(|(at, _)| !lower[at + 3..].chars().next().is_some_and(word_char))
    })
}

/// A potion: by its name, or marked drinkable in the game files (but not a treat).
pub fn is_potion(name: &str, x: Option<&Object>) -> bool {
    let n = name.to_lowercase();
    if POTION_WORDS.iter().any(|w| n.contains(w)) {
        return true;
    }
    x.is_some_and(|x| x.potion) && !is_treat(&n)
}

/// Something you use up rather than wear: the consumable slot, or marked drinkable or consumable.
pub fn is_consumable(x: Option<&Object>) -> bool {
    x.is_some_and(|x| x.slot() == 10 || x.consumable || x.potion)
}

/// A short "what is it" badge for items with no tier: potions, shards, eggs and so on.
pub fn kind(name: &str, x: Option<&Object>) -> &'static str {
    let n = name.to_lowercase();
    if is_potion(name, x) {
        "Potion"
    } else if n.contains("shard") {
        "Shard"
    } else if n.contains("egg") {
        "Egg"
    } else if n.ends_with(" key") || n.contains(" key ") {
        "Key"
    } else if n.contains("skin") {
        "Skin"
    } else if ["cloth", "essence", "fragment", "token"]
        .iter()
        .any(|w| n.contains(w))
    {
        "Material"
    } else if n.contains("rune") {
        "Rune"
    } else if x.is_some_and(|x| x.consumable) {
        "Misc"
    } else {
        ""
    }
}

/// First letter upper case, the rest lower ("LEGENDARY" -> "Legendary").
fn title(s: &str) -> String {
    let t = s.trim();
    let mut c = t.chars();
    match c.next() {
        Some(f) => f
            .to_uppercase()
            .chain(c.as_str().to_lowercase().chars())
            .collect(),
        None => String::new(),
    }
}

/// A text key in braces, such as "{textiles.Small_Exalted_Oryx_Cloth}".
fn is_key(n: &str) -> bool {
    let t = n.trim();
    t.starts_with('{') && t.ends_with('}')
}

fn java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r')
}

/// "{textiles.Small_Exalted_Oryx_Cloth}" becomes "Small Exalted Oryx Cloth".
pub fn tidy(key: &str) -> String {
    let mut t = key.trim();
    if t.starts_with('{') && t.ends_with('}') && t.len() >= 2 {
        t = &t[1..t.len() - 1];
    }
    if let Some(dot) = t.rfind('.') {
        if dot < t.len() - 1 {
            t = &t[dot + 1..];
        }
    }
    let t = t.replace('_', " ");
    t.split(java_space)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The badge from a list of labels: Legendary/Mythic/Divine, then ST, then UT, then the highest tier.
pub fn from_labels(labels: &str) -> (String, Rarity) {
    let mut best_tier: i32 = -1;
    let (mut ut, mut st) = (false, false);
    let mut special: Option<String> = None;
    for raw in labels.split(|c: char| c == ',' || c == ';' || java_space(c)) {
        let l = raw.trim().to_uppercase();
        if l.is_empty() {
            continue;
        }
        if l == "UT" {
            ut = true;
        } else if l == "ST" {
            st = true;
        } else if let Some(n) = l
            .strip_prefix('T')
            .filter(|d| (1..=2).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()))
        {
            best_tier = best_tier.max(n.parse().unwrap());
        } else if l == "LEGENDARY" || l == "MYTHIC" || l == "DIVINE" {
            special = Some(l);
        }
    }
    if let Some(s) = special {
        (title(&s), Rarity::Legendary)
    } else if st {
        ("ST".into(), Rarity::St)
    } else if ut {
        ("UT".into(), Rarity::Ut)
    } else if best_tier >= 0 {
        (format!("T{best_tier}"), Rarity::Tiered)
    } else {
        (String::new(), Rarity::None)
    }
}

/// The name and badge for an item id, given the game's object for it (if the game files have one).
pub fn item_info(id: i32, obj: Option<&Object>) -> ItemInfo {
    // the name the game shows, else its internal name
    let mut name = obj.map(|o| {
        if o.display.is_empty() {
            o.id_name.clone()
        } else {
            o.display.clone()
        }
    });
    if let (Some(n), Some(o)) = (&name, obj) {
        if is_key(n) {
            // some items only have a text key: try their other names first
            let alt = [&o.display, &o.id_name]
                .into_iter()
                .find(|a| !a.trim().is_empty() && !is_key(a));
            name = Some(match alt {
                Some(a) => a.trim().to_string(),
                None => tidy(n),
            });
        }
    }
    if obj.is_none() && id == -1 {
        // an empty slot: the Java library's placeholder name for it
        name = Some("Unloaded".into());
    }
    let mut unknown = false;
    let mut name = match name {
        Some(n) if !n.is_empty() => n,
        _ => {
            unknown = obj.is_none();
            format!("Item #{id}")
        }
    };
    if let Some((_, own)) = OWN_NAMES.iter().find(|(k, _)| *k == id) {
        name = own.to_string();
    }
    let labels = obj.map(|o| o.labels.as_str()).unwrap_or("");
    let x = obj.filter(|o| o.is_item());
    let made = |badge: String, rarity: Rarity, name: String| ItemInfo {
        id,
        name,
        badge,
        rarity,
        unknown,
    };
    // potions have a "tier" in the game files, but it isn't an item tier; and things you eat or drink aren't UT
    // or ST gear even if the game labels them so
    if is_potion(&name, x) {
        return made("Potion".into(), Rarity::None, name);
    }
    if is_consumable(x) {
        let k = kind(&name, x);
        let badge = if k.is_empty() || k == "Misc" {
            "Consumable"
        } else {
            k
        };
        return made(badge.into(), Rarity::None, name);
    }
    let (badge, rarity) = from_labels(labels);
    if !badge.is_empty() {
        return made(badge, rarity, name);
    }
    if let Some(x) = x {
        let mut more = format!("{labels},{}", x.labels);
        if (1..=2).contains(&x.tier.len()) && x.tier.bytes().all(|b| b.is_ascii_digit()) {
            more += &format!(",T{}", x.tier);
        } else if !x.tier.is_empty() {
            more += &format!(",{}", x.tier);
        }
        if !x.rarity.is_empty() {
            more += &format!(",{}", x.rarity);
        }
        let (badge, rarity) = from_labels(&more);
        if !badge.is_empty() {
            return made(badge, rarity, name);
        }
        if !x.rarity.is_empty() {
            return made(title(&x.rarity), Rarity::Tiered, name);
        }
    }
    let k = kind(&name, x);
    made(k.into(), Rarity::None, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(from_labels("UT, SKULL"), ("UT".into(), Rarity::Ut));
        assert_eq!(from_labels("T12;T5"), ("T12".into(), Rarity::Tiered));
        assert_eq!(from_labels("ut st"), ("ST".into(), Rarity::St));
        assert_eq!(
            from_labels("UT,mythic"),
            ("Mythic".into(), Rarity::Legendary)
        );
        assert_eq!(from_labels("T123,TX,T"), (String::new(), Rarity::None));
    }

    #[test]
    fn words() {
        assert!(is_treat("pumpkin pie"));
        assert!(is_treat("pie"));
        assert!(!is_treat("piercing"));
        assert_eq!(
            tidy("{textiles.Small_Exalted_Oryx_Cloth}"),
            "Small Exalted Oryx Cloth"
        );
        assert_eq!(tidy("{a.b.}"), "a.b.");
        assert_eq!(title("LEGENDARY"), "Legendary");
    }
}
