//! An item's equipment rarity (Uncommon, Rare, Legendary, Divine): how many enchantment slots it rolled.
//!
//! Port of the pup's `Enchant`. The game sends a bag's (or your character's) extra item data as one comma-separated
//! string, one entry per slot. Each entry is URL-safe Base64: a 3-byte header (0, 2, 4), then little-endian shorts,
//! one per enchantment slot: an enchantment id, -1 for an unlocked empty slot, -2 for a locked slot, -3 to end.
//! (Format as decoded by the RealmShark community fork by DaAwesomePwner, MIT licence.)

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Rarity {
    #[default]
    None,
    Uncommon,
    Rare,
    Legendary,
    Divine,
}

impl Rarity {
    pub const ALL: [Rarity; 5] = [
        Rarity::None,
        Rarity::Uncommon,
        Rarity::Rare,
        Rarity::Legendary,
        Rarity::Divine,
    ];

    /// The word the pup shows ("" for none).
    pub fn label(self) -> &'static str {
        ["", "Uncommon", "Rare", "Legendary", "Divine"][self as usize]
    }

    /// The Java's enum name.
    pub fn java_name(self) -> &'static str {
        ["NONE", "UNCOMMON", "RARE", "LEGENDARY", "DIVINE"][self as usize]
    }

    /// The rarity for one slot's data entry; none when the item has no slots or the data is missing or unreadable.
    pub fn of(entry: &str) -> Rarity {
        match unlocked_slots(Some(entry)) {
            n @ 1..=4 => Rarity::ALL[n as usize],
            _ => Rarity::None,
        }
    }
}

/// Java's `Base64.getUrlDecoder().decode(String)`, with its strictness: only the URL alphabet, padding optional but
/// right if there, nothing after it, and no lone last character.
pub fn base64_url(s: &str) -> Option<Vec<u8>> {
    base64_java(s, true)
}

/// Java's `Base64.getDecoder().decode(String)`: the same, with the standard alphabet (+ and /).
pub fn base64_std(s: &str) -> Option<Vec<u8>> {
    base64_java(s, false)
}

fn base64_java(s: &str, url: bool) -> Option<Vec<u8>> {
    let (c62, c63) = if url { (b'-', b'_') } else { (b'+', b'/') };
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a') as u32 + 26,
            b'0'..=b'9' => (c - b'0') as u32 + 52,
            c if c == c62 => 62,
            c if c == c63 => 63,
            _ => return None,
        })
    };
    let src = s.as_bytes();
    if !s.is_ascii() {
        return None;
    }
    let mut out = Vec::with_capacity(src.len() * 3 / 4);
    let (mut bits, mut shift): (u32, i32) = (0, 18);
    let mut sp = 0;
    while sp < src.len() {
        let c = src[sp];
        sp += 1;
        if c == b'=' {
            // "xx==" needs both; "x=" or a leading "=" is wrong
            if shift == 6 {
                if sp == src.len() || src[sp] != b'=' {
                    return None;
                }
                sp += 1;
            } else if shift == 18 {
                return None;
            }
            break;
        }
        bits |= val(c)? << shift;
        shift -= 6;
        if shift < 0 {
            out.extend_from_slice(&[(bits >> 16) as u8, (bits >> 8) as u8, bits as u8]);
            shift = 18;
            bits = 0;
        }
    }
    match shift {
        6 => out.push((bits >> 16) as u8),
        0 => out.extend_from_slice(&[(bits >> 16) as u8, (bits >> 8) as u8]),
        12 => return None, // one character on its own
        _ => {}
    }
    if sp < src.len() {
        return None;
    }
    Some(out)
}

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// The entry's bytes, whichever Base64 style it's in: web-safe (- and _) or standard (+ and /), padded or not; none if
/// it's neither (Java 2.34.66, `Enchant.decode`).
pub fn decode(entry: &str) -> Option<Vec<u8>> {
    let t = java_trim(entry);
    if t.is_empty() {
        return Some(Vec::new());
    }
    if let Some(b) = base64_url(t) {
        return Some(b);
    }
    if let Some(b) = base64_std(t) {
        return Some(b);
    }
    // missing padding with the standard alphabet
    let pad = (4 - t.encode_utf16().count() % 4) % 4;
    base64_std(&format!("{t}{}", &"==="[..pad]))
}

/// Everything in an item's code (Java 2.34.67, `Enchant.Code`): a version byte, then records, each a type byte and its
/// data (as RealmHound reads them): 1 = a key's grade letter and its dungeon modifiers, 2 = the enchantment slots,
/// 3 = unlocked enchantments, 4 = times rerolled, 5 = meters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Code {
    /// record 2: each slot (an enchantment, -1 empty, -2 locked, -3 no slot); none if the code has none
    pub slots: Option<Vec<i32>>,
    /// record 1: a key's grade ('A'.., or '#'), or '\0' if it isn't a key, and its modifiers' numbers
    pub grade: char,
    pub key_mods: Vec<i32>,
}

/// Reads a code; none if it's missing, broken or cut short (the Java's `Enchant.read`).
pub fn read(entry: &str) -> Option<Code> {
    if entry.encode_utf16().count() > 4096 {
        return None;
    }
    let b = decode(entry)?;
    if b.len() < 2 || b[0] != 0 {
        return None;
    }
    let mut at = 1usize;
    let mut byte = || -> Option<u8> {
        let v = *b.get(at)?;
        at += 1;
        Some(v)
    };
    let mut c = Code::default();
    // a cut-short code is no code (the Java's BufferUnderflowException)
    let mut read_all = || -> Option<Option<()>> {
        loop {
            let Some(t) = byte() else {
                return Some(Some(()));
            };
            let short = |byte: &mut dyn FnMut() -> Option<u8>| -> Option<i16> {
                let lo = byte()?;
                let hi = byte()?;
                Some(i16::from_le_bytes([lo, hi]))
            };
            match t {
                1 => {
                    let g = byte()?;
                    let n = byte()?;
                    c.grade = if char::from(g).is_alphabetic() {
                        char::from(g)
                    } else {
                        '#'
                    };
                    for _ in 0..n {
                        c.key_mods.push(short(&mut byte)? as u16 as i32);
                    }
                }
                2 => {
                    let n = byte()?;
                    let mut sl = Vec::with_capacity(n as usize);
                    for _ in 0..n {
                        let id = short(&mut byte)?;
                        if id < -3 {
                            return Some(None);
                        }
                        sl.push(id as i32);
                    }
                    c.slots = Some(sl);
                }
                3 => {
                    let n = short(&mut byte)?;
                    for _ in 0..n.max(0) {
                        short(&mut byte)?;
                    }
                }
                4 => {
                    byte()?;
                }
                5 => {
                    let n = byte()?;
                    for _ in 0..n {
                        byte()?;
                        short(&mut byte)?;
                    }
                }
                // a record the pup doesn't know yet: keep what was read, if it had the slots
                _ => {
                    return Some(if c.slots.is_some() || c.grade != '\0' {
                        Some(())
                    } else {
                        None
                    });
                }
            }
        }
    };
    match read_all() {
        Some(Some(())) => Some(c),
        _ => None,
    }
}

/// The unlocked slots in order: an enchantment id, or -1 for an empty one. None if the data is missing or
/// unreadable; empty if the item has no slots (a key, say).
pub fn slots(entry: Option<&str>) -> Option<Vec<i32>> {
    let entry = entry?;
    if java_trim(entry).is_empty() {
        return Some(Vec::new());
    }
    let c = read(entry)?;
    Some(c.slots.map_or(Vec::new(), |s| {
        s.into_iter().filter(|&id| id >= -1).collect()
    }))
}

/// Unlocked enchantment slots, or -1 if the data is missing or unreadable.
pub fn unlocked_slots(entry: Option<&str>) -> i32 {
    let Some(entry) = entry else {
        return -1;
    };
    if entry.is_empty() {
        return 0;
    }
    slots(Some(entry)).map_or(-1, |s| s.len() as i32)
}

/// True if the new data keeps every enchantment the old had, in its place: an upgrade adds slots, it doesn't swap
/// the enchantments (that's another copy of the item). Unreadable data gets the benefit of the doubt.
pub fn keeps_enchants(old: Option<&str>, new: Option<&str>) -> bool {
    let (Some(a), Some(b)) = (slots(old), slots(new)) else {
        return true;
    };
    for (k, &id) in a.iter().enumerate() {
        if id < 0 {
            continue; // an empty slot can be filled
        }
        if b.get(k) != Some(&id) {
            return false;
        }
    }
    true
}

/// Splits extra item data into its per-slot entries, as Java's `split(",", -1)`.
pub fn entries(unique: &str) -> Vec<&str> {
    unique.split(',').collect()
}

/// A key's grade and modifiers, for its line in a bag: "grade B: Weakboss III, Loot Boost" (numbers shown as "mod 85"
/// when the modifier's name isn't known). Empty if the code isn't a key's (Java 2.34.67, `DungeonMods.keyText`).
pub fn key_text(c: Option<&Code>, name_of: impl Fn(i32) -> Option<String>) -> String {
    let Some(c) = c.filter(|c| c.grade != '\0') else {
        return String::new();
    };
    let mods: Vec<String> = c
        .key_mods
        .iter()
        .map(|t| name_of(*t).unwrap_or_else(|| format!("mod {t}")))
        .collect();
    let g = if c.grade == '#' {
        String::new()
    } else {
        format!("grade {}", c.grade)
    };
    match (mods.is_empty(), g.is_empty()) {
        (true, _) => g,
        (false, true) => mods.join(", "),
        (false, false) => format!("{g}: {}", mods.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(ids: &[i16]) -> String {
        let mut b = vec![0u8, 2, ids.len() as u8]; // version 0, the slots record, how many
        for id in ids {
            b.extend_from_slice(&id.to_le_bytes());
        }
        // URL-safe Base64 with padding, as Java's encoder
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut s = String::new();
        for c in b.chunks(3) {
            let n = (c[0] as u32) << 16
                | (*c.get(1).unwrap_or(&0) as u32) << 8
                | *c.get(2).unwrap_or(&0) as u32;
            for k in 0..4 {
                if k <= c.len() {
                    s.push(A[(n >> (18 - 6 * k)) as usize & 63] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }

    #[test]
    fn rarities() {
        assert_eq!(Rarity::of(&entry(&[-3, -3, -3, -3])), Rarity::None);
        assert_eq!(Rarity::of(&entry(&[0x111, -3, -3, -3])), Rarity::Uncommon);
        assert_eq!(Rarity::of(&entry(&[0x111, -1, -3, -3])), Rarity::Rare);
        assert_eq!(
            Rarity::of(&entry(&[0x111, 0x5b1, -2, 7])),
            Rarity::Legendary
        );
        assert_eq!(Rarity::of(&entry(&[1, 2, 3, 4])), Rarity::Divine);
        assert_eq!(Rarity::of(""), Rarity::None);
        assert_eq!(Rarity::of("not base64!"), Rarity::None);
        assert_eq!(
            slots(Some(&entry(&[0x111, -1, -2, -3]))),
            Some(vec![0x111, -1])
        );
        assert!(keeps_enchants(
            Some(&entry(&[0x111, -1])),
            Some(&entry(&[0x111, 0x5b1]))
        ));
        assert!(!keeps_enchants(
            Some(&entry(&[0x111, -3])),
            Some(&entry(&[0x222, 0x333]))
        ));
    }

    #[test]
    fn java_base64_strictness() {
        assert_eq!(base64_url("AAIE"), Some(vec![0, 2, 4]));
        assert_eq!(base64_url("AAIEEQE"), Some(vec![0, 2, 4, 0x11, 1]));
        assert_eq!(base64_url("AAIEEQE="), Some(vec![0, 2, 4, 0x11, 1]));
        assert_eq!(base64_url("AAIEEQ=="), Some(vec![0, 2, 4, 0x11]));
        assert_eq!(base64_url("AAIEEQ="), None);
        assert_eq!(base64_url("AAIEE"), None);
        assert_eq!(base64_url("AAIE="), None);
        assert_eq!(base64_url("AAIE+/"), None);
        assert_eq!(base64_url("AA==AA"), None);
    }
}
