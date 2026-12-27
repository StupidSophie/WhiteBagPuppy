//! The game's object XML: each `<Object type="0x..." id="...">` with the fields the pup uses.
//!
//! As the Java's `AssetExtractor` (names, class, labels) and `ItemXml` (tier, rarity, slot, potion, consumable,
//! soulbound): only an object's direct children are read, and their text is trimmed.

use quick_xml::events::Event;
use quick_xml::Reader;

/// One game object (an item, a monster, a bag...).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Object {
    /// The number the game sends for it (`type`).
    pub id: i32,
    /// Its internal name (`id`), such as "AoOSkull".
    pub id_name: String,
    /// The name the game shows (`DisplayId`), such as "Demon Lord's Skull"; sometimes a text key in braces.
    pub display: String,
    pub class: String,
    pub group: String,
    pub labels: String,
    pub tier: String,
    pub rarity: String,
    /// Which slot it goes in, if it's an item (`SlotType`): the pup treats objects with one as items.
    pub slot_type: Option<String>,
    pub potion: bool,
    pub consumable: bool,
    pub soulbound: bool,
    /// Its pictures (`<Texture>` and `<AnimatedTexture>`, in order): the sprite sheet's name and the index in it.
    /// The first is how the game draws it at rest.
    pub textures: Vec<(String, i32)>,
    /// A class's equipment slot types (`<SlotTypes>`, as written), for which items it can wear.
    pub slot_types: Option<String>,
    /// A class's stat caps (the `max` of MaxHitPoints, MaxMagicPoints, Attack, Defense, Speed, Dexterity, HpRegen,
    /// MpRegen), 0 where not given.
    pub max_stats: [i32; 8],
    /// A weapon's (or ability's) shots (`<Projectile>`), for working out your damage.
    pub projectiles: Vec<Projectile>,
    /// The longest cooldown its data lists anywhere (a `cooldown` attribute or a `<Cooldown>` with no children), in
    /// whole seconds, 0 if none looks right (the Java's `ProcWatch.longestCooldown`).
    pub longest_cooldown: i32,
    /// A dye or cloth's colour or pattern (its `<Tex1>` or `<Tex2>`, 0xSSIIIIII), for drawing dyed characters
    /// (the Java's `DyedLook.readDyeItems`).
    pub dye: Option<i32>,
    /// Its own XML, as written in the game files (for reading what the pup doesn't keep otherwise: weapon procs and
    /// ability effects, Java's `ItemXml.Info.xml`).
    pub xml: std::sync::Arc<str>,
}

/// One kind of shot an item fires: its damage range and whether it ignores defence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Projectile {
    /// its `id` (or its place in the list when it has none)
    pub id: i32,
    pub min_damage: i32,
    pub max_damage: i32,
    pub armor_piercing: bool,
}

impl Object {
    /// The shot with this id, if the object has it.
    pub fn projectile(&self, id: i32) -> Option<&Projectile> {
        self.projectiles.iter().find(|p| p.id == id)
    }
}

/// The tags whose `max` is a class's stat cap, in the pup's order (HP, MP, ATT, DEF, SPD, DEX, VIT, WIS).
pub const MAX_STAT_TAGS: [&str; 8] = [
    "MaxHitPoints",
    "MaxMagicPoints",
    "Attack",
    "Defense",
    "Speed",
    "Dexterity",
    "HpRegen",
    "MpRegen",
];

impl Object {
    pub fn is_item(&self) -> bool {
        self.slot_type.is_some()
    }

    /// The slot as a number, -1 if it isn't one (as the Java).
    pub fn slot(&self) -> i32 {
        self.slot_type
            .as_deref()
            .and_then(|s| s.parse().ok())
            .unwrap_or(-1)
    }
}

/// Java's `Integer.decode`: decimal, `0x`/`#` hex, or a leading 0 for octal, with an optional sign.
pub fn decode_int(s: &str) -> Option<i32> {
    let (neg, rest) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let (radix, digits) =
        if let Some(h) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, h)
        } else if let Some(h) = rest.strip_prefix('#') {
            (16, h)
        } else if rest.len() > 1 && rest.starts_with('0') {
            (8, &rest[1..])
        } else {
            (10, rest)
        };
    if digits.is_empty() || digits.starts_with(['-', '+']) {
        return None;
    }
    let v = i64::from_str_radix(digits, radix).ok()?;
    let v = if neg { -v } else { v };
    i32::try_from(v).ok()
}

/// A picture's index as the Java's extractor reads it: hex after "0x", otherwise decimal ("09" is 9, not octal).
fn texture_index(s: &str) -> Option<i32> {
    match s.strip_prefix("0x") {
        Some(h) => decode_int(&format!("0x{h}")),
        None => s.parse().ok(),
    }
}

/// An object being read, and the child element whose text is being collected.
struct Open {
    obj: Object,
    has_type: bool,
    depth: usize,
    child: Option<(String, String)>,
    seen: Vec<String>,
    /// a `<Texture>` being read: its File, its Index, and the element inside it whose text is being collected
    texture: Option<Texture>,
    /// a `<Projectile>` being read
    projectile: Option<Shot>,
    /// the longest cooldown seen so far, in seconds
    cooldown: f64,
    /// `<Cooldown>` elements inside it still open: their depth, text, and whether they have an element inside
    cooldowns: Vec<(usize, String, bool)>,
    /// where its start tag began in the file
    start: usize,
}

/// A cooldown value as seconds; a number too big to be seconds is taken as milliseconds; 0 if it doesn't look
/// right (the Java's `ProcWatch.seconds`).
fn cooldown_seconds(v: &str) -> f64 {
    let Ok(mut d) = java_trim(v).parse::<f64>() else {
        return 0.0;
    };
    if d > 7200.0 && d / 1000.0 <= 7200.0 {
        d /= 1000.0;
    }
    if (5.0..=7200.0).contains(&d) {
        d
    } else {
        0.0
    }
}

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// The object's finished cooldown, as the Java rounds it.
fn whole_seconds(d: f64) -> i32 {
    (d + 0.5).floor() as i32
}

#[derive(Default)]
struct Shot {
    p: Projectile,
    min: Option<i32>,
    max: Option<i32>,
    damage: Option<i32>,
    inner: Option<(String, String)>,
}

#[derive(Default)]
struct Texture {
    file: Option<String>,
    index: i32,
    inner: Option<(String, String)>,
}

fn set(o: &mut Open, tag: &str, text: &str) {
    // the first of each child counts (as ItemXml's child()); a repeated one is ignored
    if o.seen.iter().any(|s| s == tag) {
        return;
    }
    o.seen.push(tag.to_string());
    let t = text.trim().to_string();
    let obj = &mut o.obj;
    match tag {
        "DisplayId" => obj.display = t,
        "Class" => obj.class = t,
        "Group" => obj.group = t,
        "Labels" => obj.labels = t,
        "Tier" => obj.tier = t,
        "Rarity" => obj.rarity = t,
        "SlotType" => obj.slot_type = Some(t),
        "Potion" => obj.potion = true,
        "Consumable" => obj.consumable = true,
        "Soulbound" => obj.soulbound = true,
        "SlotTypes" => obj.slot_types = Some(t),
        "Tex1" | "Tex2" if obj.dye.is_none() => {
            let hex = t
                .strip_prefix("0x")
                .filter(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()));
            if let Some(v) = hex.and_then(|h| u64::from_str_radix(h, 16).ok()) {
                obj.dye = Some(v as u32 as i32);
            }
        }
        _ => {}
    }
}

/// Every `<Object>` in an XML file, at any depth, in order. A file that isn't well-formed gives what was read
/// before the fault (the Java drops such a file whole: such files aren't in the game).
pub fn objects(xml: &[u8]) -> Vec<Object> {
    let mut r = Reader::from_reader(xml);
    r.config_mut().trim_text(false);
    let mut out = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    let mut depth = 0usize;
    let mut buf = Vec::new();
    // a fault in the XML ends the read: what came before it counts
    let raw = |a: usize, b: usize| -> std::sync::Arc<str> {
        String::from_utf8_lossy(xml.get(a..b.min(xml.len())).unwrap_or_default())
            .as_ref()
            .into()
    };
    loop {
        let before = r.buffer_position() as usize;
        let Ok(ev) = r.read_event_into(&mut buf) else {
            break;
        };
        if matches!(ev, Event::Eof) {
            break;
        }
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                depth += 1;
                // cooldowns, anywhere inside an object: an element inside an open <Cooldown> makes it not count
                // as one, and a "cooldown" attribute counts wherever it is
                let attr_cd = e
                    .attributes()
                    .flatten()
                    .filter(|a| a.key.as_ref().eq_ignore_ascii_case(b"cooldown"))
                    .map(|a| cooldown_seconds(&a.unescape_value().unwrap_or_default()))
                    .fold(0.0, f64::max);
                for o in stack.iter_mut() {
                    for c in o.cooldowns.iter_mut() {
                        c.2 = true;
                    }
                    o.cooldown = o.cooldown.max(attr_cd);
                    if !empty && name.eq_ignore_ascii_case("Cooldown") {
                        o.cooldowns.push((depth, String::new(), false));
                    }
                }
                if let Some(top) = stack.last_mut() {
                    if depth == top.depth + 1 {
                        // a stat cap is an attribute: <MaxHitPoints max="750">
                        if let Some(k) = MAX_STAT_TAGS.iter().position(|t| *t == name) {
                            if !top.seen.iter().any(|s| s == &name) {
                                let max = e
                                    .attributes()
                                    .flatten()
                                    .find(|a| a.key.as_ref() == b"max")
                                    .and_then(|a| {
                                        a.unescape_value().ok().and_then(|v| v.trim().parse().ok())
                                    });
                                top.obj.max_stats[k] = max.unwrap_or(0);
                            }
                        }
                        top.child = Some((name.clone(), String::new()));
                        if empty {
                            let (tag, text) = top.child.take().unwrap();
                            set(top, &tag, &text);
                        } else if name == "Texture" || name == "AnimatedTexture" {
                            top.texture = Some(Texture {
                                index: -1,
                                ..Default::default()
                            });
                        }
                        if name == "Projectile" {
                            let id = e
                                .attributes()
                                .flatten()
                                .find(|a| a.key.as_ref() == b"id")
                                .and_then(|a| {
                                    a.unescape_value().ok().and_then(|v| decode_int(v.trim()))
                                })
                                .unwrap_or(top.obj.projectiles.len() as i32);
                            let shot = Shot {
                                p: Projectile {
                                    id,
                                    ..Default::default()
                                },
                                ..Default::default()
                            };
                            if empty {
                                top.obj.projectiles.push(shot.p);
                            } else {
                                top.projectile = Some(shot);
                            }
                        }
                    } else if depth == top.depth + 2 {
                        if let Some(t) = top.texture.as_mut() {
                            t.inner = (!empty).then(|| (name.clone(), String::new()));
                        }
                        if let Some(sh) = top.projectile.as_mut() {
                            if name == "ArmorPiercing" {
                                sh.p.armor_piercing = true;
                            }
                            sh.inner = (!empty).then(|| (name.clone(), String::new()));
                        }
                    }
                }
                if name == "Object" {
                    let mut o = Open {
                        obj: Object::default(),
                        has_type: false,
                        depth,
                        child: None,
                        seen: Vec::new(),
                        texture: None,
                        projectile: None,
                        cooldown: attr_cd,
                        cooldowns: Vec::new(),
                        start: before,
                    };
                    for a in e.attributes().flatten() {
                        let v = a
                            .unescape_value()
                            .map(|v| v.into_owned())
                            .unwrap_or_default();
                        match a.key.as_ref() {
                            b"id" => o.obj.id_name = v,
                            b"type" => {
                                if let Some(id) = decode_int(v.trim()) {
                                    o.obj.id = id;
                                    o.has_type = true;
                                }
                            }
                            _ => {}
                        }
                    }
                    if empty {
                        if o.has_type {
                            o.obj.longest_cooldown = whole_seconds(o.cooldown);
                            o.obj.xml = raw(before, r.buffer_position() as usize);
                            out.push(o.obj);
                        }
                    } else {
                        stack.push(o);
                    }
                }
                if empty {
                    depth -= 1;
                }
            }
            Event::Text(t) => {
                let t = t.unescape().map(|c| c.into_owned()).unwrap_or_default();
                for o in stack.iter_mut() {
                    for c in o.cooldowns.iter_mut() {
                        c.1.push_str(&t);
                    }
                }
                if let Some(top) = stack.last_mut() {
                    if let Some((_, inner)) = top.texture.as_mut().and_then(|x| x.inner.as_mut()) {
                        inner.push_str(&t);
                    }
                    if let Some((_, inner)) = top.projectile.as_mut().and_then(|x| x.inner.as_mut())
                    {
                        inner.push_str(&t);
                    }
                    if let Some((_, text)) = top.child.as_mut() {
                        text.push_str(&t);
                    }
                }
            }
            Event::CData(t) => {
                for o in stack.iter_mut() {
                    for c in o.cooldowns.iter_mut() {
                        c.1.push_str(&String::from_utf8_lossy(&t));
                    }
                }
                if let Some((_, text)) = stack.last_mut().and_then(|o| o.child.as_mut()) {
                    text.push_str(&String::from_utf8_lossy(&t));
                }
            }
            Event::End(_) => {
                for o in stack.iter_mut() {
                    if let Some((_, text, false)) = o.cooldowns.pop_if(|c| c.0 == depth) {
                        o.cooldown = o.cooldown.max(cooldown_seconds(&text));
                    }
                }
                if let Some(top) = stack.last_mut() {
                    if depth == top.depth {
                        let mut o = stack.pop().unwrap();
                        if o.has_type {
                            o.obj.longest_cooldown = whole_seconds(o.cooldown);
                            o.obj.xml = raw(o.start, r.buffer_position() as usize);
                            out.push(o.obj);
                        }
                    } else if depth == top.depth + 1 {
                        if let Some((tag, text)) = top.child.take() {
                            set(top, &tag, &text);
                        }
                        if let Some(sh) = top.projectile.take() {
                            let mut p = sh.p;
                            p.min_damage = sh.min.or(sh.damage).unwrap_or(0);
                            p.max_damage = sh.max.or(sh.damage).unwrap_or(p.min_damage);
                            top.obj.projectiles.push(p);
                        }
                        // as the Java's extractor: a picture counts with both a file and an index
                        if let Some(t) = top.texture.take() {
                            if let (Some(file), true) = (t.file, t.index != -1) {
                                top.obj.textures.push((file, t.index));
                            }
                        }
                    } else if depth == top.depth + 2 {
                        if let Some(sh) = top.projectile.as_mut() {
                            if let Some((tag, text)) = sh.inner.take() {
                                let v = text.trim().parse::<f64>().ok().map(|v| v as i32);
                                match tag.as_str() {
                                    "MinDamage" => sh.min = v,
                                    "MaxDamage" => sh.max = v,
                                    "Damage" => sh.damage = v,
                                    "ArmorPiercing" => sh.p.armor_piercing = text.trim() != "false",
                                    _ => {}
                                }
                            }
                        }
                        if let Some(t) = top.texture.as_mut() {
                            if let Some((tag, text)) = t.inner.take() {
                                match tag.as_str() {
                                    "File" => t.file = Some(text.trim().to_string()),
                                    "Index" => t.index = texture_index(text.trim()).unwrap_or(-1),
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                depth = depth.saturating_sub(1);
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_integer_decode() {
        assert_eq!(decode_int("0x0a2a"), Some(0xa2a));
        assert_eq!(decode_int("#FF"), Some(255));
        assert_eq!(decode_int("2591"), Some(2591));
        assert_eq!(decode_int("017"), Some(15));
        assert_eq!(decode_int("0"), Some(0));
        assert_eq!(decode_int("-0x10"), Some(-16));
        assert_eq!(decode_int(""), None);
        assert_eq!(decode_int("0x"), None);
        assert_eq!(decode_int("12ab"), None);
        assert_eq!(decode_int("0x100000000"), None);
    }

    #[test]
    fn reads_objects_and_their_children() {
        let xml = br#"<?xml version="1.0"?>
<Objects>
  <Object type="0xc1d" id="AoOSkull">
    <Class>Equipment</Class>
    <DisplayId> Demon Lord&apos;s Skull </DisplayId>
    <SlotType>11</SlotType>
    <Labels>UT, SKULL</Labels>
    <Soulbound/>
    <Projectile><Damage>10</Damage><Tier>99</Tier></Projectile>
    <Texture><File>lofiObj3</File><Index>0x2a1</Index></Texture>
    <AnimatedTexture><File>chars8x8rEncounters</File><Index>7</Index></AnimatedTexture>
    <Texture><File>noIndex</File></Texture>
    <AnimatedTexture><File>petsDivine</File><Index>09</Index></AnimatedTexture>
    <Tier>4</Tier>
    <Tier>5</Tier>
  </Object>
  <Object type="0x0a1f" id="Potion of Life"><SlotType>10</SlotType><Potion/><Consumable/></Object>
  <Object id="no type"><SlotType>1</SlotType></Object>
  <Object type="0x12" id="Empty"/>
  <Object type="0x30e" id="Wizard"><Class>Player</Class><SlotTypes>17, 11, 14, 9, 0, 0</SlotTypes>
    <MaxHitPoints max="670">100</MaxHitPoints><Attack max="75">12</Attack><MpRegen max="60">10</MpRegen></Object>
  <Ground type="0x5" id="Grass"/>
</Objects>"#;
        let o = objects(xml);
        assert_eq!(o.len(), 4);
        assert_eq!(o[3].slot_types.as_deref(), Some("17, 11, 14, 9, 0, 0"));
        assert_eq!(o[3].max_stats, [670, 0, 75, 0, 0, 0, 0, 60]);
        assert_eq!(o[0].id, 0xc1d);
        assert_eq!(o[0].id_name, "AoOSkull");
        assert_eq!(o[0].display, "Demon Lord's Skull");
        assert_eq!(o[0].slot(), 11);
        assert_eq!(o[0].labels, "UT, SKULL");
        assert_eq!(
            o[0].tier, "4",
            "the object's own Tier (the first), not its projectile's"
        );
        assert!(o[0].soulbound && !o[0].potion);
        assert!(o[1].potion && o[1].consumable && o[1].is_item());
        assert_eq!(o[2].id_name, "Empty");
        assert!(!o[2].is_item());
    }
}

#[cfg(test)]
mod projectile_tests {
    #[test]
    fn shots_and_their_damage() {
        let xml = br#"<Objects><Object type="0x10" id="Bow"><SlotType>3</SlotType>
            <Projectile id="0"><ObjectId>Arrow</ObjectId><MinDamage>40</MinDamage><MaxDamage>80</MaxDamage></Projectile>
            <Projectile id="1"><Damage>55</Damage><ArmorPiercing/></Projectile>
            <Projectile><MinDamage>5</MinDamage><MaxDamage>6</MaxDamage><ArmorPiercing>false</ArmorPiercing></Projectile>
            <Texture><File>lofiObj</File><Index>0x10</Index></Texture>
        </Object></Objects>"#;
        let o = &super::objects(xml)[0];
        assert_eq!(o.projectiles.len(), 3);
        let p0 = o.projectile(0).unwrap();
        assert_eq!(
            (p0.min_damage, p0.max_damage, p0.armor_piercing),
            (40, 80, false)
        );
        let p1 = o.projectile(1).unwrap();
        assert_eq!(
            (p1.min_damage, p1.max_damage, p1.armor_piercing),
            (55, 55, true)
        );
        let p2 = o.projectile(2).unwrap();
        assert_eq!(
            (p2.min_damage, p2.max_damage, p2.armor_piercing),
            (5, 6, false)
        );
        assert_eq!(o.textures, vec![("lofiObj".to_string(), 16)]);
        assert_eq!(o.slot_type.as_deref(), Some("3"));
    }
}

#[cfg(test)]
mod raw_tests {
    #[test]
    fn each_object_keeps_its_own_xml() {
        let x = br#"<Objects><Object type="0x1" id="A"><Projectile><MinDamage>5</MinDamage></Projectile></Object>
<Object type="0x2" id="B"/></Objects>"#;
        let o = super::objects(x);
        assert_eq!(
            &*o[0].xml,
            r#"<Object type="0x1" id="A"><Projectile><MinDamage>5</MinDamage></Projectile></Object>"#
        );
        assert_eq!(&*o[1].xml, r#"<Object type="0x2" id="B"/>"#);
    }
}
