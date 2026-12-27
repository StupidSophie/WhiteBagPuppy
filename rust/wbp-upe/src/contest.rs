//! A UPE contest: one character (until it dies), only UT and ST items count, scored by how much they dismantle for
//! plus their modification and shiny bonuses. Points count when an item drops in your bag. Port of the pup's
//! `Contest`, sharing its run file (`upe-contest.txt`), so a run can carry on between the Java and Rust pups.
//!
//! Default points (the contest sheet, as Biscuit's upe_contest.py): dismantling tier 5 = 15, 4 = 10, 3 = 7, 2 = 5,
//! 1 = 1, a UT with no tier 7; then uncommon +1, rare +2, legendary +3, divine +5, shiny +4. ST items are a flat 7
//! instead of their tier (12 from the Shatters). A white bag from Oryx's Sanctuary or Moonlight Village +3, Umi or
//! the Shatters +5. Neo Reality Reactor +25, Neo Laser Rifle +5, other Neo weapons and armor +3; Neo rings and cores
//! don't count. A Forge craft is 5 with Concentrated Soul Fire, 0 without (plus the item's own points the first
//! time). All of them can be changed in the settings (`contest.points.*`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use regex::Regex;
use wbp_core::bags::{BagDrop, BagKind};
use wbp_core::enchant::Rarity as Enchant;
use wbp_items::Items;

/// Items whose dismantling tier isn't what the game's label says.
pub const TIER_FIXES: &str = "Boundless Vessel=5; Esben's Shaman Attire=5; Esben's Wedding Ring=5; Skullish Remains of Esben=5; Amulet of Restoration=5; Ring of Decades=5; The Forgotten Ring=5; \
Yellow Beehemoth Armor=2; Red Beehemoth Armor=2; Blue Beehemoth Armor=2; Green Beehemoth Armor=2; \
Elder Heartwood Staff=4; Wandering Souls Spell=3\
; Overclocking Amulet=5; Kogbold Cower Shield=5; Laser Pointer=5; Scepter of Rust=5; Solar Flare Igniter=5; Steam Pipe=5; Beekeeper's Flamethrower=5; Swarmlord's Sigil=5; Crystalline Sigil=5; Crystallized Worm Spellblade=5; Sinister Syringes=5; Icebreaker Maul=5; Rusted Mechanism=5; Draconic Insignia=4; Adamantine Helm=4; Spirit's Bane=4; Morning Square=4; Sunken Fire Opal Ring=4; Sweetener Ring=4; Seismic Flail=4; Shard Launcher=4; Occult Bow=3; Silken Sigil=3; Spider Silk Bow=3; Sigil of the Rubber Duck=1";

/// Agents of Oryx (the game's AOO label, without the Legion Elite gear, which still counts): nothing for the UPE,
/// dropped or forged (Java 2.34.33, December 2026). Same list as Biscuit's AGENTS_OF_ORYX.
pub const AGENTS_OF_ORYX: [&str; 32] = [
    "Aegis Armor",
    "Amaterasu",
    "Autarch Amulet",
    "Blacklight Artifice",
    "Blade of the Assailant",
    "Blitz Sheath",
    "Bounty Hunter's Dagger",
    "Brutal Buckler",
    "Chief's War Horn",
    "Cloak of the Darkened Sun",
    "Cursed Spire Spell",
    "Demon Lord's Skull",
    "Hawkmaster Sigil",
    "Helm of Exalted Might",
    "Henchman's Claymore",
    "Judge's Robe",
    "Mad Javelin",
    "Mayhem Medallion",
    "Mechanical Mace",
    "Nightmatter Circlet",
    "Oppressor's Staff",
    "Orb of Conquest",
    "Predator Bow",
    "Prism of Shattered Light",
    "Rage Claws",
    "Ring of Wrath",
    "Seal of the Battle God",
    "Siege Scepter",
    "Squadron Sheathing",
    "Tome of the Tarnished Gods",
    "Tyrant's Toxin",
    "Tyrant's Wand",
];

/// Marks a line that makes up points the old counting missed.
pub const FIX: &str = "fix: points the old counting missed";
/// Marks a line that takes off points a reskin got before it counted as its original (or for tiered gear).
pub const RESKIN_FIX: &str = "fix: reskins count as their original";
/// Marks a line of points only, already taken off the total.
pub const MERGE_FIX: &str = "fix: run put back after a reset (drops it already had)";

/// The pup's settings (the `contest.*` keys among them), as text.
pub type Props = BTreeMap<String, String>;

/// An item as the contest sees it: the pup's `ItemInfo` (name and badge) with the rarity this copy rolled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct It {
    pub id: i32,
    pub name: String,
    /// "UT", "ST", "T12"... ("rarity" in the Java)
    pub badge: String,
    pub enchant: Enchant,
}

impl It {
    pub fn of(items: &Items, id: i32, enchant: Enchant) -> It {
        let i = items.info(id);
        It {
            id,
            name: i.name,
            badge: i.badge,
            enchant,
        }
    }
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).unwrap())
}

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// The key an item counts under: "Doom Bow Shiny" and "Doom Bow" are one item (the shiny is just a bigger bonus).
pub fn item_key(name: &str) -> String {
    static SHINY: OnceLock<Regex> = OnceLock::new();
    static SPACE: OnceLock<Regex> = OnceLock::new();
    let s = name.replace('\u{2019}', "'");
    // Java's \b is ASCII words (JDK 19 on), and its (?i) ASCII letters
    let s = re(&SHINY, r"\([ \t\n\x0B\x0C\r]*[sS][hH][iI][nN][yY][ \t\n\x0B\x0C\r]*\)|(?-u:\b)[sS][hH][iI][nN][yY](?-u:\b)").replace_all(&s, " ");
    let s = re(&SPACE, r"[ \t\n\x0B\x0C\r]+").replace_all(&s, " ");
    java_trim(&s).to_lowercase()
}

/// "The Shatters" -> "shatters", "Oryx's Sanctuary" -> "oryxs sanctuary".
fn norm(s: &str) -> String {
    let lower = s.to_lowercase();
    let kept: String = lower
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == ' ')
        .collect();
    let n = kept
        .split(' ')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    n.strip_prefix("the ").map(String::from).unwrap_or(n)
}

/// Java's `Integer.parseInt(s.trim())`, -1 if it isn't one.
fn parse_int(s: &str) -> i32 {
    java_trim(s).parse().unwrap_or(-1)
}

/// Java's `Integer.parseInt(s)` (no trimming; an optional sign, then digits): None where Java would throw.
fn strict_int(s: &str) -> Option<i32> {
    s.parse().ok()
}

/// "tier 4 (10)", "no tier (7)".
pub fn tier_text(tier: i32, base: i32) -> String {
    format!(
        "{} ({base})",
        if tier > 0 {
            format!("tier {tier}")
        } else {
            "no tier".into()
        }
    )
}

/// True for Umi (Kitsune Umi, Umi Goddess of Revelry...), whose white bags in Moonlight Village are worth more.
pub fn is_umi(boss: Option<&str>) -> bool {
    static UMI: OnceLock<Regex> = OnceLock::new();
    boss.is_some_and(|b| {
        re(&UMI, r"(?-u:\b)umi(?-u:\b)").is_match(&b.to_lowercase()) && !b.contains(['\n', '\r'])
    })
}

// ------------------------------------------------------------------------------------------------ reskins and classes

/// A reskin's original (by key) and whether that original is tiered gear (then the reskin doesn't count).
#[derive(Debug, Clone)]
struct Reskin {
    base: String,
    tiered: bool,
}

/// reskins.txt in the pup: "reskin|tier of the original|original", from RealmEye's "Reskin of" lines.
fn reskins() -> &'static HashMap<String, Reskin> {
    static R: OnceLock<HashMap<String, Reskin>> = OnceLock::new();
    R.get_or_init(|| {
        let mut r = HashMap::new();
        for l in include_str!("../../../src/main/resources/whitebag/reskins.txt").lines() {
            let f: Vec<&str> = l.split('|').collect();
            if l.starts_with('#') || f.len() < 3 {
                continue;
            }
            // Neo gear is an upgrade with its own stats: its own item for the UPE (2.34.8)
            if java_trim(f[0]).to_lowercase().starts_with("neo ") {
                continue;
            }
            let tier = java_trim(f[1]);
            r.insert(
                item_key(f[0]),
                Reskin {
                    base: item_key(f[2]),
                    tiered: tier != "UT" && tier != "ST",
                },
            );
        }
        r
    })
}

/// A class's 4 equipment slot types (weapon, ability, armor, ring), from its `<SlotTypes>` (the pup's `ClassMax`).
pub fn class_slots(items: &Items, class_type: i32) -> Option<[i32; 4]> {
    let o = items.object(class_type).filter(|o| o.class == "Player")?;
    let parts: Vec<&str> = o.slot_types.as_deref()?.split(',').collect();
    if parts.len() < 4 {
        return None;
    }
    let mut s = [0; 4];
    for k in 0..4 {
        s[k] = java_trim(parts[k]).parse().ok()?;
    }
    Some(s)
}

/// True if a class can wear an item of this slot type (true when either isn't known).
pub fn class_can_equip(items: &Items, class_type: i32, slot_type: i32) -> bool {
    match class_slots(items, class_type) {
        Some(s) if slot_type > 0 => s.contains(&slot_type),
        _ => true,
    }
}

/// A class's name (the pup's `AboutMe.objectName`): the name the game shows, else its internal name; "" if unknown.
pub fn object_name(items: &Items, t: i32) -> String {
    if t < 0 {
        return String::new();
    }
    items
        .object(t)
        .map(|o| {
            if o.display.is_empty() {
                o.id_name.clone()
            } else {
                o.display.clone()
            }
        })
        .unwrap_or_default()
}

// ------------------------------------------------------------------------------------------------ scores

/// One scored item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Score {
    pub item: It,
    /// the dismantling tier, -1 for an ST
    pub tier: i32,
    pub base: i32,
    pub bonus: i32,
    pub bonus_why: String,
    /// What it adds to the total: everything the first time, the bonus going up for an upgrade, else 0.
    pub points: i32,
    /// 0 first of this item, 1 upgrade (better modification or shiny), 2 had it already, 3 your class can't use it.
    pub kind: i32,
    pub old_bonus: i32,
    pub old_why: String,
    /// The item's best modification so far and whether a shiny copy has dropped, after this drop.
    pub modifier: i32,
    pub mod_name: String,
    pub shiny: bool,
    /// What this upgrade added ("rare to legendary", "first shiny").
    pub up_why: String,
    /// Extra points for a white bag from certain dungeons, and where.
    pub place: i32,
    pub place_why: String,
    /// Extra points for this particular item.
    pub extra: i32,
}

impl Score {
    #[allow(clippy::too_many_arguments)]
    fn new(
        item: It,
        tier: i32,
        base: i32,
        bonus: i32,
        bonus_why: String,
        kind: i32,
        old_bonus: i32,
        old_why: String,
    ) -> Score {
        let points = match kind {
            0 => base + bonus,
            1 => bonus - old_bonus,
            _ => 0,
        };
        Score {
            item,
            tier,
            base,
            bonus,
            bonus_why,
            points,
            kind,
            old_bonus,
            old_why,
            modifier: 0,
            mod_name: String::new(),
            shiny: false,
            up_why: String::new(),
            place: 0,
            place_why: String::new(),
            extra: 0,
        }
    }

    /// "Doom Bow: tier 3 (7) + legendary (3) = 10", "Doom Bow: upgrade, rare to legendary (+1)", "Doom Bow: already
    /// counted (0)".
    pub fn line(&self) -> String {
        let n = &self.item.name;
        match self.kind {
            1 => {
                let what = if self.up_why.is_empty() {
                    format!(
                        "{} to {}",
                        if self.old_why.is_empty() {
                            "no bonus"
                        } else {
                            &self.old_why
                        },
                        self.bonus_why
                    )
                } else {
                    self.up_why.clone()
                };
                format!("{n}: upgrade, {what} (+{})", self.points)
            }
            2 => format!("{n}: already counted (0)"),
            3 => format!(
                "{n}: can't be equipped by {} (0)",
                if self.old_why.is_empty() {
                    "your class".to_string()
                } else {
                    format!("a {}", self.old_why)
                }
            ),
            _ => {
                let mut s = format!(
                    "{n}: {}",
                    if self.tier == -1 {
                        format!("ST ({})", self.base)
                    } else if self.tier > 0 {
                        format!("tier {} ({})", self.tier, self.base)
                    } else {
                        format!("no tier ({})", self.base)
                    }
                );
                if self.bonus > 0 {
                    s += &format!(" + {} ({})", self.bonus_why, self.bonus);
                }
                if self.place > 0 {
                    s += &format!(" + white from {} ({})", self.place_why, self.place);
                }
                if self.extra > 0 {
                    s += &format!(" + item bonus ({})", self.extra);
                }
                s + &format!(" = {}", self.points)
            }
        }
    }
}

/// Each scored item's line, one per line, for a bag post.
pub fn lines(scores: &[Score]) -> String {
    scores
        .iter()
        .map(Score::line)
        .collect::<Vec<_>>()
        .join("\n")
}

/// One item's best so far this run: its best modification and whether a shiny copy has dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Have {
    pub modifier: i32,
    pub mod_name: String,
    pub shiny: bool,
}

impl Have {
    pub fn bonus(&self, shiny_pts: i32) -> i32 {
        self.modifier + if self.shiny { shiny_pts } else { 0 }
    }

    pub fn why(&self) -> String {
        if self.mod_name.is_empty() {
            if self.shiny {
                "shiny".into()
            } else {
                String::new()
            }
        } else if self.shiny {
            format!("{} + shiny", self.mod_name)
        } else {
            self.mod_name.clone()
        }
    }
}

/// The time now, in Unix seconds.
fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Java's `Date.toString()` for the run's header line ("Sat Dec 12 21:34:05 UTC 2026"), in UTC.
fn java_date(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // civil from days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    let wd = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize];
    let mn = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][(m - 1) as usize];
    format!(
        "{wd} {mn} {d:02} {:02}:{:02}:{:02} UTC {y}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The last item that scored on this run, "Doom Bow +120" ("" if none), from the run file's lines by the same rules
/// the contest reads them at start (its `last_loaded`), without writing anything: for the mini UPE box when another
/// pup keeps the count. `tiered`: whether an item id is a reskin of tiered gear (those rows don't count any more).
pub fn last_of(lines: &[String], tiered: &dyn Fn(i32) -> bool) -> String {
    let mut last = String::new();
    for l in lines {
        if l.starts_with("==") {
            last.clear();
            continue;
        }
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 7 {
            continue;
        }
        let saved_forged = if f.len() >= 9 && !f[8].is_empty() {
            f[8].starts_with("forged:")
        } else {
            item_key(f[2]).starts_with("forged:")
        };
        let why = if f.len() >= 10 { f[9] } else { "" };
        if why == MERGE_FIX {
            continue;
        }
        let fix = why == FIX || why.starts_with("fix: ");
        if why == RESKIN_FIX || fix {
            if strict_int(f[5]).is_none() {
                break;
            }
            continue;
        }
        let row_id = parse_int(f[1]);
        if row_id > 0 && tiered(row_id) {
            continue; // doesn't count any more
        }
        if saved_forged {
            if f.len() >= 12 && strict_int(f[10]).is_none() {
                break;
            }
            continue;
        }
        let (Some(_), Some(pts)) = (strict_int(f[4]), strict_int(f[5])) else {
            break;
        };
        if pts > 0 {
            last = format!("{} +{pts}", f[2].replace(" (forged)", ""));
        }
    }
    last
}

/// This run's best items from the run file's lines (name, points, why), most points first: the lines after the last
/// "==" (a new run), each item once with its points added up.
pub fn best_of(lines: &[String]) -> Vec<[String; 3]> {
    let mut by: Vec<(String, [String; 3])> = Vec::new();
    for l in lines {
        if l.starts_with("==") {
            by.clear();
            continue;
        }
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 7 {
            continue;
        }
        let key = if f.len() >= 9 && !f[8].is_empty() {
            f[8].to_string()
        } else {
            item_key(f[2])
        };
        let Some(pts) = strict_int(f[5]) else { break };
        match by.iter_mut().find(|(k, _)| *k == key) {
            None => by.push((key, [f[2].to_string(), pts.to_string(), f[6].to_string()])),
            Some((_, b)) => {
                b[1] = (strict_int(&b[1]).unwrap_or(0) + pts).to_string();
                if pts > 0 {
                    b[0] = f[2].to_string(); // the upgraded copy's name (the shiny, say)
                }
            }
        }
    }
    let mut out: Vec<[String; 3]> = by.into_iter().map(|(_, b)| b).collect();
    out.sort_by_key(|b| -strict_int(&b[1]).unwrap_or(0));
    out
}

/// The contest: its settings, its run file and this run's items.
pub struct Contest {
    /// The pup's settings, which keep the contest's character and total (`contest.*`).
    pub p: Props,
    file: PathBuf,
    items: Arc<Items>,
    tier_fixes: HashMap<String, i32>,
    have: Option<HashMap<String, Have>>,
    counted: Option<HashSet<String>>,
    display_keys: Option<HashMap<String, String>>,
    /// The last item that scored this run ("Vigor +22").
    pub last: String,
    /// Points made up when the run was loaded (0 if none).
    pub fixed_points: i32,
    /// Points taken off for reskins when the run was loaded (0 if none).
    pub reskin_points: i32,
    total_changed_at: i64,
}

impl Contest {
    /// The contest for these settings, keeping its run in `file` (upe-contest.txt for White Bag Puppy).
    pub fn new(settings: Props, file: &Path, items: Arc<Items>) -> Contest {
        let mut c = Contest {
            p: settings,
            file: file.to_path_buf(),
            items,
            tier_fixes: HashMap::new(),
            have: None,
            counted: None,
            display_keys: None,
            last: String::new(),
            fixed_points: 0,
            reskin_points: 0,
            total_changed_at: 0,
        };
        c.load_tier_fixes();
        c
    }

    /// The game files the contest reads its items from.
    pub fn items(&self) -> &Items {
        &self.items
    }

    /// The built-in tier fixes plus `contest.tiers` from the settings ("Esben's Wedding Ring=5; Some Item=4").
    pub fn load_tier_fixes(&mut self) {
        let extra = self.p.get("contest.tiers").cloned().unwrap_or_default();
        let mut m = HashMap::new();
        for part in format!("{TIER_FIXES};{extra}").split(';') {
            let Some(eq) = part.rfind('=') else { continue };
            if eq == 0 {
                continue;
            }
            if let Some(t) = strict_int(java_trim(&part[eq + 1..])) {
                m.insert(item_key(java_trim(&part[..eq])), t.clamp(0, 5));
            }
        }
        self.tier_fixes = m;
    }

    fn num(&self, key: &str, fallback: i32) -> i32 {
        match self.p.get(key) {
            Some(v) => strict_int(java_trim(v)).unwrap_or(fallback),
            None => fallback,
        }
    }

    fn display(&self, id: i32) -> Option<String> {
        self.items
            .object(id)
            .filter(|o| o.is_item() && !o.display.is_empty())
            .map(|o| o.display.clone())
    }

    /// The item's fixed dismantling tier, by its name or the name the game shows.
    pub fn fix_for(&self, id: i32, name: Option<&str>) -> Option<i32> {
        let fix = name.and_then(|n| self.tier_fixes.get(&item_key(n)).copied());
        if fix.is_none() && id > 0 {
            if let Some(d) = self.display(id) {
                return self.tier_fixes.get(&item_key(&d)).copied();
            }
        }
        fix
    }

    pub fn tier_points(&self, tier: i32) -> i32 {
        match tier {
            5 => self.num("contest.points.tier5", 15),
            4 => self.num("contest.points.tier4", 10),
            3 => self.num("contest.points.tier3", 7),
            2 => self.num("contest.points.tier2", 5),
            1 => self.num("contest.points.tier1", 1),
            _ => self.num("contest.points.noTier", 0),
        }
    }

    /// A UT's base points: its tier's, or the flat 7 when the game gives it no tier.
    pub fn ut_points(&self, tier: i32) -> i32 {
        if tier > 0 {
            self.tier_points(tier)
        } else {
            self.num("contest.points.utNoTier", 7)
        }
    }

    /// An ST item's points: its fixed tier if it has one (at least the Shatters' 12 there), else a flat 7 (12 in the
    /// Shatters).
    pub fn st_points(&self, id: i32, name: &str, shatters: bool) -> i32 {
        let flat = if shatters {
            self.num("contest.points.stShatters", 12)
        } else {
            self.num("contest.points.st", 7)
        };
        match self.fix_for(id, Some(name)) {
            None => flat,
            Some(f) => self.tier_points(f).max(if shatters { flat } else { 0 }),
        }
    }

    pub fn bonus(&self, e: Enchant) -> i32 {
        match e {
            Enchant::Uncommon => self.num("contest.points.uncommon", 1),
            Enchant::Rare => self.num("contest.points.rare", 2),
            Enchant::Legendary => self.num("contest.points.legendary", 3),
            Enchant::Divine => self.num("contest.points.divine", 5),
            Enchant::None => 0,
        }
    }

    pub fn shiny_bonus(&self) -> i32 {
        self.num("contest.points.shiny", 4)
    }

    /// White bag bonuses by dungeon ("Oryx's Sanctuary=3; Moonlight Village=3; The Shatters=5"): {dungeon, points}.
    pub fn place_bonus(&self, map: &str) -> Option<(String, i32)> {
        let m = norm(map);
        if m.is_empty() {
            return None;
        }
        let list = self
            .p
            .get("contest.points.whiteFrom")
            .cloned()
            .unwrap_or_else(|| "Oryx's Sanctuary=3; Moonlight Village=3; The Shatters=5".into());
        for part in list.split(';') {
            let kv: Vec<&str> = part.split('=').collect();
            if kv.len() != 2 {
                continue;
            }
            let place = java_trim(kv[0]);
            if place.is_empty() || !m.contains(&norm(place)) {
                continue;
            }
            if let Some(v) = strict_int(java_trim(kv[1])) {
                return Some((place.to_string(), v));
            }
        }
        None
    }

    /// A place's white bag points (for the rules text), or the default.
    pub fn place_points(&self, place: &str, fallback: i32) -> i32 {
        self.place_bonus(place).map_or(fallback, |p| p.1)
    }

    /// Extra points for a named item ("Neo Reality Reactor=25; Neo Laser Rifle=5").
    pub fn item_bonus_named(&self, name: &str) -> i32 {
        let key = item_key(name);
        let list = self
            .p
            .get("contest.points.itemBonus")
            .cloned()
            .unwrap_or_else(|| "Neo Reality Reactor=25; Neo Laser Rifle=5".into());
        for part in list.split(';') {
            let kv: Vec<&str> = part.split('=').collect();
            if kv.len() != 2 || java_trim(kv[0]).is_empty() || item_key(java_trim(kv[0])) != key {
                continue;
            }
            if let Some(v) = strict_int(java_trim(kv[1])) {
                return v;
            }
        }
        0
    }

    /// Extra points for this item: by name, or every other Neo weapon and armor (not rings and cores).
    pub fn item_bonus(&self, id: i32, name: &str) -> i32 {
        let named = self.item_bonus_named(name);
        if named > 0 {
            return named;
        }
        if name.to_lowercase().starts_with("neo ") && !self.neo_ring_or_core(id) {
            return self.num("contest.points.neoGear", 3);
        }
        0
    }

    /// A Neo ring or core (the ring slot).
    pub fn neo_ring_or_core(&self, id: i32) -> bool {
        self.items
            .object(id)
            .is_some_and(|o| o.is_item() && o.slot() == 9)
    }

    /// The dismantling tier the game files give (POWERTIER_S = 5 ... D = 1, SS = 5), 0 if none.
    pub fn game_tier(&self, id: i32) -> i32 {
        let labels = self
            .items
            .object(id)
            .map(|o| o.labels.clone())
            .unwrap_or_default();
        for l in labels.split(',') {
            match java_trim(l) {
                "POWERTIER_SS" | "POWERTIER_S" => return 5,
                "POWERTIER_A" => return 4,
                "POWERTIER_B" => return 3,
                "POWERTIER_C" => return 2,
                "POWERTIER_D" => return 1,
                _ => {}
            }
        }
        0
    }

    /// The item's dismantling tier (5 best ... 1), or 0 if it has none.
    pub fn tier(&self, id: i32) -> i32 {
        let name = self.items.info(id).name;
        self.fix_for(id, Some(&name))
            .unwrap_or_else(|| self.game_tier(id))
    }

    fn no_tier_ut(&self, id: i32) -> bool {
        id > 0 && self.items.info(id).badge == "UT" && self.game_tier(id) == 0
    }

    /// True if a class can equip the item (its slot type is one of the class's 4).
    pub fn can_equip(&self, class_type: i32, id: i32) -> bool {
        match self.items.object(id).filter(|o| o.is_item()) {
            None => true,
            Some(o) => class_can_equip(&self.items, class_type, o.slot()),
        }
    }

    fn reskin_of(&self, it: &It) -> Option<&'static Reskin> {
        let r = reskins();
        r.get(&item_key(&it.name))
            .or_else(|| self.display(it.id).and_then(|d| r.get(&item_key(&d))))
    }

    /// A reskin of tiered gear (a T11 sword with a new look): the original wouldn't count, so it doesn't either.
    /// The run file's last scored item by this contest's rules (`last_of`).
    pub fn last_in_file(&self, lines: &[String]) -> String {
        last_of(lines, &|id| {
            self.tiered_reskin(&It::of(&self.items, id, Enchant::None))
        })
    }

    pub fn tiered_reskin(&self, it: &It) -> bool {
        self.reskin_of(it).is_some_and(|x| x.tiered)
    }

    /// The name the game shows -> the key that item's drops are scored under.
    fn display_keys(&mut self) -> &HashMap<String, String> {
        if self.display_keys.as_ref().is_none_or(|m| m.is_empty()) {
            let mut m = HashMap::new();
            for id in self.items.item_ids() {
                let name = self.items.info(id).name;
                let shown = self.display(id).unwrap_or_else(|| name.clone());
                m.entry(item_key(&shown)).or_insert_with(|| item_key(&name));
            }
            self.display_keys = Some(m);
        }
        self.display_keys.as_ref().unwrap()
    }

    /// What an item counts as for points: a reskin of a UT/ST item counts as that item.
    pub fn score_key(&mut self, it: &It) -> String {
        match self.reskin_of(it) {
            None => item_key(&it.name),
            Some(x) if x.tiered => item_key(&it.name),
            Some(x) => {
                let base = x.base.clone();
                self.display_keys().get(&base).cloned().unwrap_or(base)
            }
        }
    }

    /// True for UT and ST items, the only ones a UPE counts (not Neo rings and cores, Alien Cores or reactor parts).
    pub fn counts(&self, it: &It) -> bool {
        let lower = it.name.to_lowercase();
        (it.badge == "UT" || it.badge == "ST")
            && !self.tiered_reskin(it)
            && !(lower.starts_with("neo ")
                && item_key(&it.name) != "neo reality reactor"
                && self.neo_ring_or_core(it.id))
            && !lower.starts_with("alien core")
            && !["locked reactor", "loaded core", "entropy reactor"]
                .contains(&item_key(&it.name).as_str())
            && !AGENTS_OF_ORYX
                .iter()
                .any(|n| item_key(n) == item_key(&it.name)) // nor the Agents of Oryx (Java 2.34.33)
    }

    // -------------------------------------------------------------------------------------------- the run

    pub fn on(&self) -> bool {
        self.p.get("contest.on").map(String::as_str) == Some("true")
    }

    /// The character the contest is for, or -1 when none is picked (or it died).
    pub fn char_id(&self) -> i32 {
        self.num("contest.charId", -1)
    }

    pub fn char_name(&self) -> String {
        self.p.get("contest.name").cloned().unwrap_or_default()
    }

    /// "Wizard Sophie #7"
    pub fn who(&self) -> String {
        let name = self.char_name();
        let cls = self.p.get("contest.class").cloned().unwrap_or_default();
        format!(
            "{}{} #{}",
            if cls.is_empty() { "character" } else { &cls },
            if name.is_empty() {
                String::new()
            } else {
                format!(" {name}")
            },
            self.char_id()
        )
    }

    pub fn total(&self) -> i32 {
        self.num("contest.total", 0)
    }

    fn set_total(&mut self, v: i32) {
        self.p.insert("contest.total".into(), v.to_string());
        self.total_changed_at = now_ms();
    }

    /// Takes Biscuit's total for this run when it differs, but not within 45 s of the pup changing its own. Returns
    /// the old total, or -1 if nothing changed.
    pub fn match_biscuit(&mut self, biscuit_total: i32) -> i32 {
        if biscuit_total < 0 || now_ms() - self.total_changed_at < 45_000 {
            return -1;
        }
        let old = self.total();
        if old == biscuit_total {
            return -1;
        }
        self.p
            .insert("contest.total".into(), biscuit_total.to_string());
        old
    }

    pub fn items_counted(&self) -> i32 {
        self.num("contest.items", 0)
    }

    /// How the character looked when its run started ("level 1, 0 fame"), or "" for runs from before this check
    /// (Java 2.34.68).
    pub fn fresh(&self) -> String {
        self.p
            .get("contest.fresh")
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }

    /// Like `pick`, saving how fresh the character was.
    pub fn pick_fresh(&mut self, account: &str, char_id: i32, name: &str, cls: &str, fresh: &str) {
        self.pick(account, char_id, name, cls);
        if !fresh.is_empty() {
            self.p.insert("contest.fresh".into(), fresh.into());
        }
    }

    /// Picks the contest character: a new run.
    pub fn pick(&mut self, account: &str, char_id: i32, name: &str, cls: &str) {
        self.p.insert("contest.account".into(), account.into());
        self.p.insert("contest.charId".into(), char_id.to_string());
        self.p.insert("contest.name".into(), name.into());
        self.p.insert("contest.class".into(), cls.into());
        self.p
            .insert("contest.started".into(), now_secs().to_string());
        self.set_total(0);
        self.p.insert("contest.items".into(), "0".into());
        self.p.remove("contest.diedTo");
        self.p.remove("contest.fresh");
        self.have = Some(HashMap::new());
        self.last.clear();
        let header = format!("== {} started {} ==", self.who(), java_date(now_secs()));
        self.write(&[header]);
    }

    /// The character died: the run is over.
    pub fn died(&mut self, killed_by: &str) {
        self.p.insert("contest.diedTo".into(), killed_by.into());
        self.p.insert("contest.charId".into(), "-1".into());
    }

    fn write(&self, lines: &[String]) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file)
        {
            for l in lines {
                let _ = writeln!(f, "{l}");
            }
        }
    }

    fn read_lines(&self) -> Vec<String> {
        std::fs::read(&self.file)
            .map(|b| {
                String::from_utf8_lossy(&b)
                    .lines()
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// This run's items so far, read from the run file (making up what older versions missed, once).
    fn have(&mut self) -> &mut HashMap<String, Have> {
        if self.have.is_none() {
            self.load_have();
        }
        self.have.as_mut().unwrap()
    }

    /// Loads this run (making up any points the old counting missed) and gives those points.
    pub fn load_fix(&mut self) -> i32 {
        self.have();
        std::mem::take(&mut self.fixed_points)
    }

    /// Loads this run and gives the points taken off for reskins.
    pub fn load_reskin_fix(&mut self) -> i32 {
        self.have();
        std::mem::take(&mut self.reskin_points)
    }

    fn load_have(&mut self) {
        let mut have: HashMap<String, Have> = HashMap::new();
        let mut last_loaded = String::new();
        // key -> {points missed, points already fixed}
        let mut missed: HashMap<String, [i32; 2]> = HashMap::new();
        let mut last_row: HashMap<String, Vec<String>> = HashMap::new();
        let mut group: HashMap<String, Vec<[i32; 3]>> = HashMap::new();
        let mut group_keys: HashMap<String, Vec<String>> = HashMap::new();
        let mut tiered_over: HashMap<String, i32> = HashMap::new();
        let mut reskin_fixed: HashMap<String, i32> = HashMap::new();
        let mut reskin_row: HashMap<String, Vec<String>> = HashMap::new();
        let shiny_pts = self.shiny_bonus();
        let lines = self.read_lines();
        // as the Java: a line it can't read (a broken number) ends the reading there, keeping what came before
        'read: for l in &lines {
            if l.starts_with("==") {
                last_loaded.clear();
                have.clear();
                missed.clear();
                last_row.clear();
                group.clear();
                group_keys.clear();
                tiered_over.clear();
                reskin_fixed.clear();
                reskin_row.clear();
                continue;
            }
            let f: Vec<String> = l.split('|').map(String::from).collect();
            if f.len() < 7 {
                continue;
            }
            let saved = if f.len() >= 9 && !f[8].is_empty() {
                f[8].clone()
            } else {
                item_key(&f[2])
            };
            let why = if f.len() >= 10 {
                f[9].clone()
            } else {
                String::new()
            };
            if why == MERGE_FIX {
                continue;
            }
            if why == RESKIN_FIX {
                let Some(v) = strict_int(&f[5]) else {
                    break 'read;
                };
                *reskin_fixed.entry(saved).or_default() += v;
                continue;
            }
            // a reskin counts as its original: file its old rows under the original's key
            let mut key = saved.clone();
            let row_id = parse_int(&f[1]);
            if row_id > 0 && why != FIX && !why.starts_with("fix: ") {
                let row_item = It::of(&self.items, row_id, Enchant::None);
                let craft = saved.starts_with("forged:");
                if self.tiered_reskin(&row_item) {
                    let k = format!(
                        "{}{}",
                        if craft { "forged:" } else { "" },
                        item_key(&row_item.name)
                    );
                    *tiered_over.entry(k.clone()).or_default() += parse_int(&f[5]);
                    reskin_row.insert(k, f.clone());
                    continue; // doesn't count any more
                }
                key = format!(
                    "{}{}",
                    if craft { "forged:" } else { "" },
                    self.score_key(&row_item)
                );
            }
            if why == FIX || why.starts_with("fix: ") {
                let Some(v) = strict_int(&f[5]) else {
                    break 'read;
                };
                missed.entry(key).or_default()[1] += v;
                continue;
            }
            if key.starts_with("forged:") {
                group
                    .entry(key.clone())
                    .or_default()
                    .push([parse_int(&f[5]), 0, 0]);
                let gk = group_keys.entry(key.clone()).or_default();
                if !gk.contains(&saved) {
                    gk.push(saved.clone());
                }
                reskin_row.insert(key.clone(), f.clone());
                let w = if f.len() >= 12 {
                    let Some(v) = strict_int(&f[10]) else {
                        break 'read;
                    };
                    v
                } else {
                    2 // older lines were all Soul Fire crafts, worth 2 back then
                };
                let fh = have.entry(key).or_default();
                if w > fh.modifier {
                    fh.modifier = w;
                    fh.mod_name = why;
                }
                continue;
            }
            let (Some(bonus), Some(pts)) = (strict_int(&f[4]), strict_int(&f[5])) else {
                break 'read;
            };
            if pts > 0 {
                last_loaded = format!("{} +{pts}", f[2].replace(" (forged)", ""));
            }
            let (shiny, modifier, mod_name);
            if f.len() >= 12 {
                let Some(m) = strict_int(&f[10]) else {
                    break 'read;
                };
                modifier = m;
                shiny = f[11] == "1";
                mod_name = java_trim(&why.replace(" + shiny", "").replace("shiny", "")).to_string();
            } else {
                // old line: "legendary + shiny", "shiny", "rare" in the why
                shiny = why.contains("shiny");
                modifier = if shiny {
                    (bonus - shiny_pts).max(0)
                } else {
                    bonus
                };
                mod_name = java_trim(&why.replace(" + shiny", "").replace("shiny", "")).to_string();
            }
            group
                .entry(key.clone())
                .or_default()
                .push([pts, modifier, shiny as i32]);
            let gk = group_keys.entry(key.clone()).or_default();
            if !gk.contains(&saved) {
                gk.push(saved.clone());
            }
            reskin_row.insert(key.clone(), f.clone());
            let before = have.get(&key).cloned();
            let h = have.entry(key.clone()).or_default();
            if modifier > h.modifier {
                h.modifier = modifier;
                h.mod_name = mod_name;
            }
            h.shiny |= shiny;
            let h = h.clone();
            if let (Some(b), true) = (&before, f.len() < 12) {
                let should = h.bonus(shiny_pts) - b.bonus(shiny_pts);
                if should > pts {
                    missed.entry(key.clone()).or_default()[0] += should - pts;
                }
            }
            // the first copy was scored with a dismantling tier that's since been fixed (Esben's Wedding Ring...)
            if before.is_none() && !(f.len() >= 9 && f[8].starts_with("forged:")) {
                let fixed = self.fix_for(parse_int(&f[1]), Some(&f[2].replace(" (forged)", "")));
                let was = parse_int(&f[3]);
                // a UT with no tier: 2.30.7 on scores it 7, before that 0 (its points without the rarity show which)
                let was_pts = if was == 0 && self.no_tier_ut(parse_int(&f[1])) {
                    if pts - bonus >= self.ut_points(0) {
                        self.ut_points(0)
                    } else {
                        0
                    }
                } else {
                    self.tier_points(was.max(0))
                };
                if let (Some(fx), true) = (fixed, was >= 0) {
                    if fx > was && self.tier_points(fx) > was_pts {
                        missed.entry(key.clone()).or_default()[0] += self.tier_points(fx) - was_pts;
                    }
                } else if fixed.is_none()
                    && was == 0
                    && self.no_tier_ut(parse_int(&f[1]))
                    && was_pts == 0
                {
                    missed.entry(key.clone()).or_default()[0] += self.ut_points(0);
                // from when those scored 0
                } else if let (Some(fx), "-1") = (fixed, java_trim(&f[3])) {
                    // an ST item scored at the flat 7 (9 in the Shatters)
                    let shatters = norm(&f[6]).contains("shatters");
                    let st_was = if shatters { 9 } else { 7 };
                    let now = self.tier_points(fx).max(if shatters { st_was } else { 0 });
                    if now > st_was {
                        missed.entry(key.clone()).or_default()[0] += now - st_was;
                    }
                }
            }
            last_row.insert(key, f);
        }
        if self.last.is_empty() {
            self.last = last_loaded;
        }
        // add anything the old way of counting missed (once)
        let now = now_secs();
        let mut fixes = Vec::new();
        let mut add = 0;
        for (k, v) in &missed {
            let owe = v[0] - v[1];
            let Some(f) = last_row.get(k) else { continue };
            if owe <= 0 {
                continue;
            }
            let h = &have[k];
            add += owe;
            // the oldest lines have no bag key (7 fields): the Java stops loading the run there; this treats it as empty
            let f: Vec<&str> = (0..8)
                .map(|i| f.get(i).map(String::as_str).unwrap_or(""))
                .collect();
            fixes.push(format!(
                "{now}|{}|{}|{}|{}|{owe}|{}|{}|{k}|{FIX}|{}|{}",
                f[1],
                f[2],
                f[3],
                h.bonus(shiny_pts),
                f[6],
                f[7],
                h.modifier,
                h.shiny as i32
            ));
        }
        if add > 0 {
            let t = self.total() + add;
            self.set_total(t);
            self.write(&fixes);
            self.fixed_points = add;
        }
        // reskins: an item and its reskin saved separately only count once; reskins of tiered gear don't count
        let mut over = tiered_over.clone();
        for (k, rows) in &group {
            if group_keys.get(k).is_none_or(|g| g.len() < 2) {
                continue; // never split between an item and its reskin
            }
            let sum: i32 = rows.iter().map(|r| r[0]).sum();
            let ideal = if k.starts_with("forged:") {
                rows.iter().map(|r| r[0]).max().unwrap_or(0).max(0) // the craft counts once
            } else {
                let first = Have {
                    modifier: rows[0][1],
                    shiny: rows[0][2] == 1,
                    ..Default::default()
                };
                let all = Have {
                    modifier: rows.iter().map(|r| r[1]).max().unwrap_or(0).max(0),
                    shiny: rows.iter().any(|r| r[2] == 1),
                    ..Default::default()
                };
                rows[0][0] + (all.bonus(shiny_pts) - first.bonus(shiny_pts)).max(0)
            };
            if sum > ideal {
                *over.entry(k.clone()).or_default() += sum - ideal;
            }
        }
        let mut take_rows = Vec::new();
        let mut take = 0;
        for (k, v) in &over {
            let owe = v + reskin_fixed.get(k).copied().unwrap_or(0); // fixes already written are negative
            let Some(f) = reskin_row.get(k) else { continue };
            if owe <= 0 {
                continue;
            }
            take += owe;
            let f: Vec<&str> = (0..8)
                .map(|i| f.get(i).map(String::as_str).unwrap_or(""))
                .collect();
            take_rows.push(format!(
                "{now}|{}|{}|{}|0|{}|{}|{}|{k}|{RESKIN_FIX}|0|0",
                f[1], f[2], f[3], -owe, f[6], f[7]
            ));
        }
        if take > 0 {
            let t = (self.total() - take).max(0);
            self.set_total(t);
            self.write(&take_rows);
            self.reskin_points = take;
        }
        self.have = Some(have);
    }

    // -------------------------------------------------------------------------------------------- scoring

    /// Scores the UT/ST items in a bag: each item counts once per run, a better modification later adds the
    /// difference, and the first shiny copy adds the shiny bonus. `boss`: the boss that died just before the bag;
    /// `class_type`: the class you're playing (items it can't equip score nothing; -1: don't check).
    pub fn score(&mut self, drop: &BagDrop, boss: Option<&str>, class_type: i32) -> Vec<Score> {
        let mut seen: HashMap<String, Have> = self.have().clone(); // copies in the same bag count against each other too
        let mut white = matches!(drop.kind, BagKind::White | BagKind::BoostedWhite);
        let (mut place_bonus, mut place_name) = (0, String::new());
        if white {
            if let Some((place, pts)) = self.place_bonus(&drop.map_name) {
                place_name = place;
                place_bonus = pts;
                // Moonlight Village: a white from Umi is worth more than one from the other bosses
                if norm(&place_name).contains("moonlight") && is_umi(boss) {
                    place_name = "Umi".into();
                    place_bonus = self.num("contest.points.whiteFromUmi", 5);
                }
            }
            white = place_bonus > 0;
        }
        let shiny_pts = self.shiny_bonus();
        let mut out = Vec::new();
        for (id, enchant) in drop.items() {
            let it = It::of(&self.items, id, enchant);
            if !self.counts(&it) {
                continue;
            }
            if class_type > 0 && !self.can_equip(class_type, it.id) {
                let cls = object_name(&self.items, class_type);
                out.push(Score::new(it, 0, 0, 0, String::new(), 3, 0, cls));
                continue;
            }
            let mut t = self.tier(it.id);
            let mut base = self.ut_points(t);
            // ST items: a flat 7 (12 in the Shatters, which already counts its white bag bonus)
            let st = it.badge == "ST";
            let st_shatters = st && norm(&drop.map_name).contains("shatters");
            if st {
                t = -1;
                base = self.st_points(it.id, &it.name, st_shatters);
            }
            let is_shiny = self.items.is_shiny(it.id);
            let m = self.bonus(it.enchant);
            let mod_name = if m > 0 {
                it.enchant.label().to_lowercase()
            } else {
                String::new()
            };
            let key = self.score_key(&it);
            let old = seen.get(&key).cloned();
            let mut now = old.clone().unwrap_or_default();
            if m > now.modifier {
                now.modifier = m;
                now.mod_name = mod_name.clone();
            }
            now.shiny |= is_shiny;
            let mut bonus = now.bonus(shiny_pts);
            let old_bonus = old.as_ref().map_or(0, |o| o.bonus(shiny_pts));
            let why = match &old {
                None => {
                    if m + if is_shiny { shiny_pts } else { 0 } == 0 {
                        String::new()
                    } else if is_shiny {
                        if mod_name.is_empty() {
                            "shiny".into()
                        } else {
                            format!("{mod_name} + shiny")
                        }
                    } else {
                        mod_name.clone()
                    }
                }
                Some(_) => now.why(),
            };
            if old.is_none() {
                bonus = m + if is_shiny { shiny_pts } else { 0 };
            }
            let kind = match &old {
                None => 0,
                Some(_) if bonus > old_bonus => 1,
                Some(_) => 2,
            };
            let old_why = old.as_ref().map(Have::why).unwrap_or_default();
            let mut sc = Score::new(it.clone(), t, base, bonus, why, kind, old_bonus, old_why);
            sc.modifier = now.modifier;
            sc.mod_name = now.mod_name.clone();
            sc.shiny = now.shiny;
            if let (1, Some(o)) = (kind, &old) {
                let better = o.modifier < now.modifier;
                let new_shiny = !o.shiny && now.shiny;
                let m = if better {
                    format!(
                        "{} to {}",
                        if o.mod_name.is_empty() {
                            "no modification"
                        } else {
                            &o.mod_name
                        },
                        now.mod_name
                    )
                } else {
                    String::new()
                };
                sc.up_why = if new_shiny {
                    if m.is_empty() {
                        "first shiny".into()
                    } else {
                        format!("{m} + first shiny")
                    }
                } else {
                    m
                };
            }
            if kind == 0 && white && !st_shatters {
                sc.place = place_bonus;
                sc.place_why = place_name.clone();
                sc.points += place_bonus;
            }
            let extra = self.item_bonus(it.id, &it.name);
            if kind == 0 && extra > 0 {
                sc.extra = extra;
                sc.points += extra;
            }
            out.push(sc);
            if kind != 2 {
                seen.insert(key, now);
            }
        }
        out
    }

    /// A bag's key in the run file (map, its object id, its items).
    fn bag_key(drop: &BagDrop) -> String {
        let mut s = format!("{}#{}#", drop.map_name.replace('|', "/"), drop.object_id);
        for (id, _) in drop.items() {
            s += &format!("{id},");
        }
        s
    }

    /// True if this bag has been counted already (in the last 3 hours).
    pub fn already_counted(&mut self, drop: &BagDrop) -> bool {
        if self.counted.is_none() {
            let since = now_secs() - 3 * 3600;
            let mut c = HashSet::new();
            for l in self.read_lines() {
                let f: Vec<&str> = l.split('|').collect();
                if f.len() < 8 {
                    continue;
                }
                // as the Java: a first field that isn't a number stops the reading
                match f[0].parse::<i64>() {
                    Ok(t) if t >= since => {
                        c.insert(f[7].to_string());
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            self.counted = Some(c);
        }
        self.counted
            .as_ref()
            .unwrap()
            .contains(&Contest::bag_key(drop))
    }

    /// Adds a bag's scores to the total, and writes them down.
    pub fn add(&mut self, scores: &[Score], drop: &BagDrop) {
        let key = Contest::bag_key(drop);
        self.already_counted(drop);
        self.counted.as_mut().unwrap().insert(key.clone());
        let now = now_secs();
        let (mut sum, mut fresh) = (0, 0);
        let mut rows = Vec::new();
        for s in scores {
            if s.kind == 3 {
                continue;
            }
            sum += s.points;
            if s.kind == 0 {
                fresh += 1;
            }
            let ik = self.score_key(&s.item);
            let h = self.have().entry(ik.clone()).or_default();
            if s.modifier > h.modifier {
                h.modifier = s.modifier;
                h.mod_name = s.mod_name.clone();
            }
            h.shiny |= s.shiny;
            let (hm, hs) = (h.modifier, h.shiny);
            rows.push(format!(
                "{now}|{}|{}|{}|{}|{}|{}|{key}|{}|{}|{hm}|{}",
                s.item.id,
                s.item.name.replace('|', "/"),
                s.tier,
                s.bonus,
                s.points,
                drop.map_name.replace('|', "/"),
                ik.replace('|', "/"),
                s.bonus_why,
                hs as i32
            ));
        }
        let t = self.total() + sum;
        self.set_total(t);
        let n = self.items_counted() + fresh;
        self.p.insert("contest.items".into(), n.to_string());
        self.write(&rows);
        for s in scores {
            if s.kind != 3 && s.points > 0 {
                self.last = format!("{} +{}", s.item.name, s.points);
            }
        }
    }

    /// A Forge craft: worth `soulFireCraft` (5) with Concentrated Soul Fire or `forgeCraft` (0) without, once per item
    /// (a Soul Fire craft after a plain one adds the difference), and the item's own points the first time. Gives the
    /// diary line, with the points added to the total; none for an item the UPE doesn't count.
    pub fn craft(&mut self, item: &It, class_type: i32, soul_fire: bool) -> Option<String> {
        let how = if soul_fire {
            "forged with Concentrated Soul Fire"
        } else {
            "forged"
        };
        if !self.counts(item) {
            return None; // the UPE is UT and ST only
        }
        // forging an ST doesn't count (Java 2.34.32, December 2026): no points for the item or the Soul Fire, and it
        // isn't noted as had, so the same ST dropping later still scores
        if item.badge == "ST" {
            return Some(format!(
                "{}: {how}, but forging an ST doesn't count for the UPE (0)",
                item.name
            ));
        }
        if class_type > 0 && !self.can_equip(class_type, item.id) {
            let cls = object_name(&self.items, class_type);
            return Some(format!(
                "{}: {how}, but can't be equipped by {} (0)",
                item.name,
                if cls.is_empty() {
                    "your class".to_string()
                } else {
                    format!("a {cls}")
                }
            ));
        }
        let at = now_secs();
        let mut rows = Vec::new();
        let mut parts = Vec::new();
        let mut pts = 0;
        let mut new_item = false;
        let shiny_pts = self.shiny_bonus();
        // the craft itself: once per item
        let sk = self.score_key(item);
        let key = format!("forged:{sk}");
        let worth = if soul_fire {
            self.num("contest.points.soulFireCraft", 5)
        } else {
            self.num("contest.points.forgeCraft", 0)
        };
        let h = self.have().get(&key).cloned();
        let had = h.as_ref().map_or(0, |h| h.modifier);
        if worth > had {
            self.have().insert(
                key.clone(),
                Have {
                    modifier: worth,
                    mod_name: how.into(),
                    shiny: false,
                },
            );
            pts += worth - had;
            new_item |= h.is_none();
            parts.push(format!(
                "{how}{} ({})",
                if h.is_none() {
                    ""
                } else {
                    ", up from a plain craft"
                },
                worth - had
            ));
            rows.push(format!(
                "{at}|{}|{} (forged)|0|{worth}|{}|The Forge|forge#{}#{at}|{key}|{how}|{worth}|0",
                item.id,
                item.name.replace('|', "/"),
                worth - had,
                item.id
            ));
        }
        // the item: a UT/ST you forge counts like one that dropped (its tier, once per item; no place bonus)
        let ik = sk;
        let shiny = self.items.is_shiny(item.id);
        let shiny_add = if shiny { shiny_pts } else { 0 };
        let m = self.bonus(item.enchant);
        let mod_name = if m > 0 {
            item.enchant.label().to_lowercase()
        } else {
            String::new()
        };
        let tier = self.tier(item.id);
        match self.have().get(&ik).cloned() {
            None => {
                let base = if item.badge == "ST" {
                    self.st_points(item.id, &item.name, false)
                } else {
                    self.ut_points(tier)
                };
                let extra = self.item_bonus(item.id, &item.name);
                let got = base + extra + shiny_add + m;
                let n = Have {
                    modifier: m,
                    mod_name: mod_name.clone(),
                    shiny,
                };
                self.have().insert(ik.clone(), n.clone());
                new_item = true;
                if got > 0 {
                    pts += got;
                    let mut s = if item.badge == "ST" {
                        format!("ST ({base})")
                    } else {
                        tier_text(tier, base)
                    };
                    if m > 0 {
                        s += &format!(" + {mod_name} ({m})");
                    }
                    if shiny {
                        s += &format!(" + shiny ({shiny_add})");
                    }
                    if extra > 0 {
                        s += &format!(" + {extra} bonus");
                    }
                    parts.push(s);
                }
                rows.push(format!(
                    "{at}|{}|{}|{tier}|{}|{got}|The Forge|forge#{}#{at}|{ik}|{}|{m}|{}",
                    item.id,
                    item.name.replace('|', "/"),
                    shiny_add + m,
                    item.id,
                    n.why(),
                    shiny as i32
                ));
            }
            Some(mut old) => {
                let mut add = 0;
                let mut up = Vec::new();
                if m > old.modifier {
                    add += m - old.modifier;
                    up.push(format!(
                        "{} to {mod_name} ({})",
                        if old.mod_name.is_empty() {
                            "no modification"
                        } else {
                            &old.mod_name
                        },
                        m - old.modifier
                    ));
                    old.modifier = m;
                    old.mod_name = mod_name.clone();
                }
                if shiny && !old.shiny {
                    old.shiny = true;
                    add += shiny_add;
                    up.push(format!("first shiny ({shiny_add})"));
                }
                if add > 0 {
                    pts += add;
                    parts.push(format!("upgrade, {}", up.join(" + ")));
                    rows.push(format!(
                        "{at}|{}|{}|{tier}|{}|{add}|The Forge|forge#{}#{at}|{ik}|{}|{}|{}",
                        item.id,
                        item.name.replace('|', "/"),
                        old.bonus(shiny_pts),
                        item.id,
                        old.why(),
                        old.modifier,
                        old.shiny as i32
                    ));
                } else {
                    parts.push("item already counted (0)".into());
                }
                self.have().insert(ik, old);
            }
        }
        if pts <= 0 {
            return Some(format!("{}: {how} again, already counted (0)", item.name));
        }
        self.last = format!("{} +{pts}", item.name);
        let t = self.total() + pts;
        self.set_total(t);
        if new_item {
            let n = self.items_counted() + 1;
            self.p.insert("contest.items".into(), n.to_string());
        }
        self.write(&rows);
        Some(format!("{}: {} = {pts}", item.name, parts.join(" + ")))
    }

    /// An item already scored this run went up in rarity where it sits: adds the difference. The diary line, or none
    /// if it adds nothing (not scored yet, can't be worn, or no better than what's counted).
    pub fn upgrade(&mut self, item: &It, class_type: i32, to: Enchant) -> Option<String> {
        if !self.counts(item) || (class_type > 0 && !self.can_equip(class_type, item.id)) {
            return None;
        }
        let ik = self.score_key(item);
        let shiny_pts = self.shiny_bonus();
        let mut h = self.have().get(&ik).cloned()?; // only upgrades of counted items add points
        let m = self.bonus(to);
        if m <= h.modifier {
            return None;
        }
        let add = m - h.modifier;
        let mod_name = to.label().to_lowercase();
        let line = format!(
            "{}: upgraded, {} to {mod_name} (+{add})",
            item.name,
            if h.mod_name.is_empty() {
                "no modification"
            } else {
                &h.mod_name
            }
        );
        h.modifier = m;
        h.mod_name = mod_name;
        self.have().insert(ik.clone(), h.clone());
        self.last = format!("{} +{add}", item.name);
        let t = self.total() + add;
        self.set_total(t);
        let at = now_secs();
        let row = format!(
            "{at}|{}|{}|{}|{}|{add}|Upgraded|upgrade#{}#{at}|{ik}|{}|{}|{}",
            item.id,
            item.name.replace('|', "/"),
            self.tier(item.id),
            h.bonus(shiny_pts),
            item.id,
            h.why(),
            h.modifier,
            h.shiny as i32
        );
        self.write(&[row]);
        Some(line)
    }

    /// "+9 points  ·  Total: 245  ·  Wizard Sophie #7" for a bag post.
    pub fn bag_note(&self, sum: i32) -> String {
        format!(
            "+{sum}{}  \u{b7}  Total: {}  \u{b7}  {}",
            if sum == 1 { " point" } else { " points" },
            self.total(),
            self.who()
        )
    }

    /// This run's items (since the last "started" line), each once: {name, points in all, map}, best first.
    pub fn best(&self) -> Vec<[String; 3]> {
        best_of(&self.read_lines())
    }

    /// The total post's text: total, items and best drops (the pup's own count).
    pub fn summary_text(&self, died: bool) -> String {
        let best = self.best();
        let (total, n) = (self.total(), self.items_counted());
        let who = java_trim(&format!(
            "{} {}",
            self.p.get("contest.class").cloned().unwrap_or_default(),
            self.char_name()
        ))
        .to_string();
        let to = self.p.get("contest.diedTo").cloned().unwrap_or_default();
        let mut sb = if died {
            format!(
                "\u{1F480} **RIP {who}**{}\n",
                if to.is_empty() {
                    String::new()
                } else {
                    format!(" (killed by {to})")
                }
            )
        } else {
            format!("\u{1F3C6} **{who}'s UPE so far**\n")
        };
        sb += &format!(
            "**Total: {total} points** from {n}{}\n",
            if n == 1 { " item" } else { " items" }
        );
        let fresh = self.fresh();
        if !fresh.is_empty() {
            sb += &format!("\u{2705} Fresh at start: {fresh}\n");
        }
        if !best.is_empty() {
            sb += "\n**Best drops**\n";
            for b in best.iter().take(10) {
                sb += &format!(
                    "\u{2022} {}: {} pts{}\n",
                    b[0],
                    b[1],
                    if b[2].is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", b[2])
                    }
                );
            }
        }
        sb
    }

    /// The total post ("Contest total", or "Contest run over" when the character died); with `picture`, it shows the
    /// attached game.jpg.
    pub fn summary_json(&self, died: bool, picture: bool) -> String {
        use wbp_post_json::json_str;
        format!(
            "{{\"username\":{},\"embeds\":[{{\"title\":{},\"description\":{},\"color\":{}{}}}]}}",
            json_str(&wbp_core::app_name::get()),
            json_str(if died {
                "Contest run over"
            } else {
                "Contest total"
            }),
            json_str(&self.summary_text(died)),
            if died { 0x8A7F99 } else { 0xE8B12A },
            if picture {
                ",\"image\":{\"url\":\"attachment://game.jpg\"}"
            } else {
                ""
            }
        )
    }

    // -------------------------------------------------------------------------------------------- 0-point drops

    fn shown(&self, id: i32, name: &str) -> String {
        self.display(id).unwrap_or_else(|| name.to_string())
    }

    /// The forge blueprints in a bag, by the names the game shows.
    pub fn blueprints(&self, drop: &BagDrop) -> Vec<String> {
        drop.items()
            .into_iter()
            .filter_map(|(id, _)| {
                let name = self.items.info(id).name;
                let shown = self.shown(id, &name);
                (shown.to_lowercase().contains("blueprint") || name.starts_with("Blueprint_"))
                    .then_some(shown)
            })
            .collect()
    }

    /// The quest chests in a bag.
    pub fn chests(&self, drop: &BagDrop) -> Vec<String> {
        drop.items()
            .into_iter()
            .filter_map(|(id, _)| {
                let shown = self.shown(id, &self.items.info(id).name);
                shown
                    .to_lowercase()
                    .ends_with("quest chest")
                    .then_some(shown)
            })
            .collect()
    }

    /// The ST set tokens in a bag, for any class.
    pub fn shards(&self, drop: &BagDrop) -> Vec<String> {
        drop.items()
            .into_iter()
            .filter_map(|(id, _)| {
                let name = self.items.info(id).name;
                let shown = self.shown(id, &name);
                let (low, inner) = (shown.to_lowercase(), name.to_lowercase());
                let token = low.ends_with("set token")
                    || low.ends_with("set shard")
                    || inner.ends_with("set token")
                    || inner.ends_with("set shard")
                    || inner.ends_with("sttoken");
                token.then_some(shown)
            })
            .collect()
    }
}

/// "🎁 **Moonlit Epic Quest Chest**: quest chest, logged (0 points)", one a line.
pub fn chest_lines(chests: &[String]) -> String {
    chests
        .iter()
        .map(|b| format!("\u{1F381} **{b}**: quest chest, logged (0 points)"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// "🔷 **... Set Token**: ST set token, logged (0 points)", one a line.
pub fn shard_lines(shards: &[String]) -> String {
    shards
        .iter()
        .map(|b| format!("\u{1F537} **{b}**: ST set token, logged (0 points)"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// "📜 **Divinity Blueprint**: blueprint, logged (0 points)", one a line.
pub fn blueprint_lines(bps: &[String]) -> String {
    bps.iter()
        .map(|b| format!("\u{1F4DC} **{b}**: blueprint, logged (0 points)"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// JSON strings with the pup's escaping (as `DiscordWebhook.str`).
pub mod wbp_post_json {
    pub fn json_str(s: &str) -> String {
        let mut out = String::from("\"");
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }
}

pub use wbp_post_json::json_str;

/// The UPE starts on a fresh character (Java 2.34.68): at most this level...
pub const FRESH_MAX_LEVEL: i32 = 5;
/// ...and this much fame.
pub const FRESH_MAX_FAME: i32 = 50;

/// What stops a character from being a fresh UPE character (empty if it's fine): level over 5, more than 50 fame, an
/// older character than the newest one the pup has seen on the account, or a UT/ST worn in the four gear slots
/// (`worn`: each item's badge and name). `level` and `fame` are -1 when not known (then not held against it);
/// `newest_seen` is the highest character number seen on the account, -1 if none. Java's `Contest.freshProblems`.
pub fn fresh_problems(
    level: i32,
    fame: i32,
    char_id: i32,
    newest_seen: i32,
    worn: &[(String, String)],
) -> Vec<String> {
    let mut out = Vec::new();
    if level > FRESH_MAX_LEVEL {
        out.push(format!("Level {level} ({FRESH_MAX_LEVEL} or less)"));
    }
    if fame > FRESH_MAX_FAME {
        out.push(format!(
            "Fame {} ({FRESH_MAX_FAME} or less)",
            thousands(fame)
        ));
    }
    if newest_seen > char_id {
        out.push(format!(
            "Not your newest character: #{char_id} (I've seen #{newest_seen})"
        ));
    }
    for (badge, name) in worn {
        if badge == "UT" || badge == "ST" {
            out.push(format!("Wearing {badge}: {name}"));
        }
    }
    out
}

/// 12345 -> "12,345" (Java's `%,d`).
fn thousands(n: i32) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}
