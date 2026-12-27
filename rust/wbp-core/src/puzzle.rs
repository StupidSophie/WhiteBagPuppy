//! The Shatters' Puzzle Room (Java `ShattersPuzzle`): nine towers in a 3x3 grid, each red or green. Shooting a tower
//! flips it and the towers straight above, below, left and right of it; the way opens when all nine are green. The
//! solver works on any board; the reader finds the towers in game by their names while you're in The Shatters.

use std::collections::HashMap;

/// All nine green.
pub const SOLVED: u16 = 0x1FF;

/// Which towers flip when you shoot tower i (0..8, left to right, top to bottom).
pub fn effect(i: usize) -> u16 {
    let (r, c) = (i / 3, i % 3);
    let mut m = 1 << i;
    if r > 0 {
        m |= 1 << (i - 3);
    }
    if r < 2 {
        m |= 1 << (i + 3);
    }
    if c > 0 {
        m |= 1 << (i - 1);
    }
    if c < 2 {
        m |= 1 << (i + 1);
    }
    m
}

/// The towers to shoot (bit i = tower i) to make the board (bit set = green) all green, with as few shots as can be.
pub fn solve(green: u16) -> u16 {
    let want = !green & SOLVED;
    let mut best: Option<u16> = None;
    for shots in 0u16..512 {
        let flip = (0..9)
            .filter(|i| shots >> i & 1 != 0)
            .fold(0, |f, i| f ^ effect(i));
        if flip == want && best.is_none_or(|b| shots.count_ones() < b.count_ones()) {
            best = Some(shots);
        }
    }
    best.unwrap_or(0)
}

pub fn shoot(green: u16, tower: usize) -> u16 {
    green ^ effect(tower)
}

pub const PLACES: [&str; 9] = [
    "top left",
    "top middle",
    "top right",
    "middle left",
    "centre",
    "middle right",
    "bottom left",
    "bottom middle",
    "bottom right",
];

/// True for an object that looks like a puzzle tower.
pub fn candidate(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("puzzle") || (n.contains("tower") && !n.contains("spawner") && !n.contains("power"))
}

/// Green or red from the tower's name; None if the name doesn't say.
pub fn colour_of(name: &str) -> Option<bool> {
    let n = name.to_lowercase();
    let words: Vec<&str> = n
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect();
    let any = |ws: &[&str]| words.iter().any(|w| ws.contains(w));
    if any(&[
        "green",
        "on",
        "lit",
        "active",
        "activated",
        "solved",
        "open",
    ]) {
        Some(true)
    } else if any(&["red", "off", "unlit", "inactive", "deactivated", "closed"]) {
        Some(false)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
struct Tower {
    x: f32,
    y: f32,
    green: bool,
}

/// Reads the board in game (one per account).
#[derive(Debug, Default)]
pub struct Reader {
    in_shatters: bool,
    towers: HashMap<i32, Tower>,
    last: Option<u16>,
    pending: Option<(u16, i64)>,
    /// tower object types seen: (green, red), for the page's pictures
    pub types: (Option<i32>, Option<i32>),
}

impl Reader {
    pub fn new() -> Reader {
        Reader::default()
    }

    /// In The Shatters (where the towers are looked for).
    pub fn active(&self) -> bool {
        self.in_shatters
    }

    pub fn map(&mut self, map: &str) {
        self.in_shatters = map.to_lowercase().contains("shatters");
        self.towers.clear();
        self.last = None;
        self.pending = None;
    }

    /// New objects (id, object type, name, position) and objects gone.
    pub fn update(&mut self, new: &[(i32, i32, String, f32, f32)], gone: &[i32], now: i64) {
        if !self.in_shatters {
            return;
        }
        let mut changed = false;
        for (id, kind, name, x, y) in new {
            if name.is_empty() || !candidate(name) {
                continue;
            }
            // only the on/off towers are the board (the setup, switcher and lock objects sit on top of them)
            let Some(green) = colour_of(name) else {
                continue;
            };
            if green {
                self.types.0 = Some(*kind);
            } else {
                self.types.1 = Some(*kind);
            }
            // a shot tower is replaced by a new object in the same spot
            self.towers
                .retain(|_, t| (t.x - x).abs() >= 0.5 || (t.y - y).abs() >= 0.5);
            self.towers.insert(
                *id,
                Tower {
                    x: *x,
                    y: *y,
                    green,
                },
            );
            changed = true;
        }
        for id in gone {
            changed |= self.towers.remove(id).is_some();
        }
        if changed {
            self.check(now);
        }
    }

    /// Each tick: a board that has settled (a shot flips up to five towers, over a few packets), once.
    pub fn tick(&mut self, now: i64) -> Option<u16> {
        let (b, at) = self.pending?;
        if now - at < 400 {
            return None;
        }
        self.pending = None;
        if Some(b) == self.last {
            return None;
        }
        self.last = Some(b);
        Some(b)
    }

    fn check(&mut self, now: i64) {
        let list: Vec<&Tower> = self.towers.values().collect();
        if list.len() < 9 {
            return;
        }
        for centre in &list {
            let mut near = list.clone();
            near.sort_by(|a, b| dist(a, centre).total_cmp(&dist(b, centre)));
            let nine = &near[..9];
            let Some(cell) = grid(nine) else { continue };
            let green = (0..9)
                .filter(|&k| nine[k].green)
                .fold(0u16, |g, k| g | 1 << cell[k]);
            if Some(green) != self.pending.map(|p| p.0).or(self.last) {
                self.pending = Some((green, now));
            }
            return;
        }
    }
}

fn dist(a: &Tower, b: &Tower) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Each tower's place (0..8) if the nine sit on 3 columns and 3 rows.
fn grid(nine: &[&Tower]) -> Option<[usize; 9]> {
    let xs = clusters(nine.iter().map(|t| t.x).collect());
    let ys = clusters(nine.iter().map(|t| t.y).collect());
    if xs.len() != 3 || ys.len() != 3 {
        return None;
    }
    let mut out = [0; 9];
    let mut used = [false; 9];
    for (k, t) in nine.iter().enumerate() {
        let i = nearest(&ys, t.y) * 3 + nearest(&xs, t.x);
        if used[i] {
            return None;
        }
        used[i] = true;
        out[k] = i;
    }
    Some(out)
}

fn clusters(mut v: Vec<f32>) -> Vec<f32> {
    v.sort_by(f32::total_cmp);
    let mut centres = Vec::new();
    let (mut start, mut sum, mut n) = (v[0], 0.0, 0);
    for f in v {
        if f - start > 1.2 {
            centres.push(sum / n as f32);
            (start, sum, n) = (f, 0.0, 0);
        }
        sum += f;
        n += 1;
    }
    centres.push(sum / n as f32);
    centres
}

fn nearest(c: &[f32], v: f32) -> usize {
    (1..c.len()).fold(0, |b, i| {
        if (c[i] - v).abs() < (c[b] - v).abs() {
            i
        } else {
            b
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_board_solves() {
        for b in 0..512u16 {
            let s = solve(b);
            let after = (0..9)
                .filter(|i| s >> i & 1 != 0)
                .fold(b, |g, i| shoot(g, i));
            assert_eq!(after, SOLVED, "board {b:09b}");
        }
        assert_eq!(solve(SOLVED), 0);
        assert_eq!(solve(SOLVED ^ effect(4)), 1 << 4);
    }

    #[test]
    fn reads_the_towers() {
        let mut r = Reader::new();
        r.map("The Shatters");
        let mut new = Vec::new();
        for i in 0..9 {
            let name = if i == 4 {
                "Shatters Puzzle Tower Red"
            } else {
                "Shatters Puzzle Tower Green"
            };
            new.push((
                100 + i,
                if i == 4 { 2 } else { 1 },
                name.to_string(),
                (i % 3) as f32 * 3.0,
                (i / 3) as f32 * 3.0,
            ));
        }
        r.update(&new, &[], 0);
        assert_eq!(r.tick(100), None); // not settled yet
        assert_eq!(r.tick(500), Some(SOLVED & !(1 << 4)));
        assert_eq!(r.tick(900), None);
        assert_eq!(r.types, (Some(1), Some(2)));
        assert_eq!(colour_of("Tower Online"), None);
        assert!(!candidate("Tower Spawner"));
    }
}
