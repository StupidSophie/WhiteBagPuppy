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
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a') as u32 + 26,
            b'0'..=b'9' => (c - b'0') as u32 + 52,
            b'-' => 62,
            b'_' => 63,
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

/// The shorts after the header (at most 4 of them), if the entry decodes and has the right header.
fn shorts(entry: &str) -> Option<Vec<i16>> {
    let b = base64_url(java_trim(entry))?;
    if b.len() < 3 || b[0] != 0 || b[1] != 2 || b[2] != 4 {
        return None;
    }
    let body = &b[3..b.len().min(3 + 8)];
    Some(
        body.as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes(*c))
            .collect(),
    )
}

/// The unlocked slots in order: an enchantment id, or -1 for an empty one. None if the data is missing or
/// unreadable; empty if the item has no slots.
pub fn slots(entry: Option<&str>) -> Option<Vec<i32>> {
    let entry = entry?;
    if java_trim(entry).is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    for id in shorts(entry)? {
        match id {
            -3 => break,
            -2 => continue,
            id if id < -3 => return None,
            id => out.push(id as i32),
        }
    }
    Some(out)
}

/// Unlocked enchantment slots, or -1 if the data is missing or unreadable.
pub fn unlocked_slots(entry: Option<&str>) -> i32 {
    let Some(entry) = entry else {
        return -1;
    };
    if entry.is_empty() {
        return 0;
    }
    // Java counts the length in UTF-16 units
    if entry.encode_utf16().count() > 4096 {
        return -1;
    }
    let Some(b) = base64_url(java_trim(entry)) else {
        return -1;
    };
    if b.len() < 3 || b[0] != 0 || b[1] != 2 || b[2] != 4 {
        return -1;
    }
    let size = b.len().min(3 + 8);
    if (size - 3) % 2 != 0 {
        return -1;
    }
    let mut n = 0;
    for c in b[3..size].as_chunks::<2>().0 {
        match i16::from_le_bytes(*c) {
            -3 => break,
            -2 => continue,
            id if id < -3 => return -1,
            _ => n += 1,
        }
    }
    n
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

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(ids: &[i16]) -> String {
        let mut b = vec![0u8, 2, 4];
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
