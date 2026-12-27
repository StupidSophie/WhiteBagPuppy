//! A character's statistics string ("pcStats", sent when you load in): how many times it completed each dungeon
//! (RealmShark's `RealmCharacterStats`, as White Bag Puppy reads it). Six-bit text, then a flag, the flags saying
//! which stats are there (32 bytes, or 16 in older strings), then each stat present as a compressed number.

pub use crate::pcstats_tables::DUNGEONS;
use crate::pcstats_tables::{KNOWN, LATE_ORDER, READ_ORDER};
use std::collections::HashMap;

/// The text as bytes (`PcStatsDecoder.sixBitStringToBytes`); None if it isn't whole groups of four.
pub fn six_bit_bytes(s: &str) -> Option<Vec<u8>> {
    let c: Vec<char> = s.chars().collect();
    if !c.len().is_multiple_of(4) {
        return None;
    }
    let value = |ch: char| -> i32 {
        let u = ch as i32;
        match ch {
            '0'..='9' => u + 4,
            'A'..='Z' => u - 65,
            'a'..='z' => u - 71,
            '-' => 62,
            '_' => 63,
            '=' => 0,
            _ => u,
        }
    };
    let padding = c.iter().position(|&x| x == '=').map_or(0, |i| c.len() - i);
    let n = (c.len() / 4 * 3).checked_sub(padding)?;
    let mut out = vec![0u8; n];
    let mut o = 0;
    for q in c.chunks(4) {
        let (v1, v2, v3, v4) = (value(q[0]), value(q[1]), value(q[2]), value(q[3]));
        let put = |out: &mut Vec<u8>, at: usize, b: i32| -> Option<()> {
            *out.get_mut(at)? = b as u8;
            Some(())
        };
        put(&mut out, o, (v1 << 2) | (v2 >> 4))?;
        if q[2] != '=' {
            put(&mut out, o + 1, ((v2 & 0b1111) << 4) | (v3 >> 2))?;
            if q[3] != '=' {
                put(&mut out, o + 2, ((v3 & 0b11) << 6) | v4)?;
            }
        }
        o += 3;
    }
    Some(out)
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let v = *self.b.get(self.at)?;
        self.at += 1;
        Some(v)
    }
    fn int(&mut self) -> Option<i32> {
        let s = self.b.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn compressed(&mut self) -> Option<i32> {
        let mut u = self.byte()? as i32;
        let negative = u & 64 != 0;
        let (mut shift, mut v) = (6, u & 63);
        while u & 128 != 0 {
            u = self.byte()? as i32;
            v |= (u & 127).wrapping_shl(shift);
            shift += 7;
        }
        Some(if negative { -v } else { v })
    }
    fn left(&self) -> usize {
        self.b.len() - self.at
    }
}

fn bits(r: &mut Reader, n: usize) -> Option<Vec<bool>> {
    let mut out = Vec::with_capacity(n * 8);
    for _ in 0..n {
        let b = r.byte()?;
        for k in 0..8 {
            out.push(b & (1 << k) != 0);
        }
    }
    Some(out)
}

fn set(bits: &[bool], id: i32) -> bool {
    id >= 0 && (id as usize) < bits.len() && bits[id as usize]
}

/// Every stat present, by id; None if the data ran out.
fn stats(r: &mut Reader, bits: &[bool]) -> Option<HashMap<i32, i32>> {
    let mut out = HashMap::new();
    for &id in READ_ORDER.iter().chain(LATE_ORDER.iter()) {
        if set(bits, id) {
            let v = r.compressed()?;
            out.insert(id, v);
        }
    }
    Some(out)
}

fn unknown(bits: &[bool]) -> usize {
    bits.iter()
        .enumerate()
        .filter(|(i, b)| **b && !KNOWN.contains(&(*i as i32)))
        .count()
}

/// Bytes left over (times 1000) plus flags the pup doesn't know, or huge if the data ran out.
fn score(data: &[u8], flag_bytes: usize) -> u64 {
    if data.len() < 4 + flag_bytes {
        return u64::MAX;
    }
    let mut r = Reader { b: data, at: 4 };
    let Some(b) = bits(&mut r, flag_bytes) else {
        return u64::MAX;
    };
    if stats(&mut r, &b).is_none() {
        return u64::MAX;
    }
    r.left() as u64 * 1000 + unknown(&b) as u64
}

fn counts(values: &HashMap<i32, i32>) -> Vec<i32> {
    DUNGEONS
        .iter()
        .map(|(_, id)| values.get(id).copied().unwrap_or(0))
        .collect()
}

/// Each dungeon's completions, in [`DUNGEONS`] order; None unless the whole string could be read (a part isn't trusted).
pub fn completion_counts(pc_stats: &str) -> Option<Vec<i32>> {
    let data = six_bit_bytes(pc_stats)?;
    let mut r = Reader { b: &data, at: 0 };
    let flag = r.int()?;
    if flag == 0 {
        return (r.left() == 0).then(|| vec![0; DUNGEONS.len()]);
    }
    // 16 or 32 flag bytes: whichever reads to the end; ties go to 32
    let flag_bytes = if score(&data, 16) < score(&data, 32) {
        16
    } else {
        32
    };
    let b = bits(&mut r, flag_bytes)?;
    let values = stats(&mut r, &b)?;
    let c = counts(&values);
    if r.left() == 0 {
        return Some(c);
    }
    // new stats the game added at the end: trusted when what's left fits them (1 to 5 bytes each) and counts look sane
    let n = unknown(&b);
    let left = r.left();
    (n > 0 && left >= n && left <= n * 5 && c.iter().all(|v| (0..=50_000).contains(v))).then_some(c)
}
