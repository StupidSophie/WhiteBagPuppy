//! The app's icon (the window's and the taskbar's), as the Java pup's `AppIcon`: pixel-art presets picked on
//! Settings and kept as "app.icon"; some open with a badge (from `badges.txt`, shared with the Java pup).
//! The art is the Java's own (generated from its arrays).

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Cat,
    Pup,
    Paw,
    Heart,
    Bone,
    Star,
    Moon,
    Gem,
    Rainbow,
    Sword,
    Crown,
    Trophy,
}

impl Icon {
    pub const ALL: [Icon; 12] = [
        Icon::Cat,
        Icon::Pup,
        Icon::Paw,
        Icon::Heart,
        Icon::Bone,
        Icon::Star,
        Icon::Moon,
        Icon::Gem,
        Icon::Rainbow,
        Icon::Sword,
        Icon::Crown,
        Icon::Trophy,
    ];

    /// As saved (the Java's names).
    pub fn key(self) -> &'static str {
        match self {
            Icon::Cat => "CAT",
            Icon::Pup => "PUP",
            Icon::Paw => "PAW",
            Icon::Heart => "HEART",
            Icon::Bone => "BONE",
            Icon::Star => "STAR",
            Icon::Moon => "MOON",
            Icon::Gem => "GEM",
            Icon::Rainbow => "RAINBOW",
            Icon::Sword => "SWORD",
            Icon::Crown => "CROWN",
            Icon::Trophy => "TROPHY",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Icon::Cat => "Golden cat",
            Icon::Pup => "Your pup",
            Icon::Paw => "Pink paw",
            Icon::Heart => "Heart",
            Icon::Bone => "Bone",
            Icon::Star => "Shiny star",
            Icon::Moon => "Sleepy moon",
            Icon::Gem => "Divine gem",
            Icon::Rainbow => "Rainbow",
            Icon::Sword => "Sword",
            Icon::Crown => "Crown",
            Icon::Trophy => "Trophy",
        }
    }

    /// The badge that opens it (its id and name), or none if it's always there.
    pub fn badge(self) -> Option<(&'static str, &'static str)> {
        match self {
            Icon::Moon => Some(("nightpup", "Night Pup")),
            Icon::Gem => Some(("divine", "Divine Intervention")),
            Icon::Rainbow => Some(("rainbow", "Taste the Rainbow")),
            Icon::Sword => Some(("boss500", "Boss Slayer")),
            Icon::Crown => Some(("white100", "Blizzard")),
            Icon::Trophy => Some(("badges25", "Badge Collector")),
            _ => None,
        }
    }

    /// From the setting: the golden cat unless another is named (as the Java).
    pub fn of(name: Option<&str>) -> Icon {
        let n = name.unwrap_or("").trim();
        Icon::ALL
            .into_iter()
            .find(|i| i.key() == n)
            .unwrap_or(Icon::Cat)
    }
}

/// Each letter's colour (ARGB).
fn colour(c: char) -> Option<u32> {
    Some(match c {
        'O' => 0xFF3A2B4E,
        'W' => 0xFFFFFFFF,
        'G' => 0xFFD9CFE6,
        'P' => 0xFFFF8DBA,
        'Q' => 0xFFE0609A,
        'Y' => 0xFFFFCF4D,
        'D' => 0xFFD69A1F,
        'R' => 0xFFFF6FA8,
        'B' => 0xFF6EC6FF,
        'b' => 0xFF3F95D9,
        'V' => 0xFFB388FF,
        'M' => 0xFF7BDCB5,
        'A' => 0xFFFFB347,
        'L' => 0xFFFFE066,
        'S' => 0xFFE3E8F0,
        's' => 0xFF8E9AB0,
        'H' => 0xFF8A5A3C,
        _ => return None,
    })
}

const PAW: [&str; 16] = [
    "................",
    "....OO....OO....",
    "...OPPO..OPPO...",
    "...OPPO..OPPO...",
    ".OO.OO....OO.OO.",
    "OPPO........OPPO",
    "OPPO..OOOO..OPPO",
    ".OO..OPPPPO..OO.",
    "....OPPPPPPO....",
    "...OPPPPPPPPO...",
    "...OPPPPPPPQO...",
    "...OPPPPPPQQO...",
    "....OPPOOPQO....",
    ".....OO..OO.....",
    "................",
    "................",
];
const HEART: [&str; 16] = [
    "................",
    "................",
    "..OOOO....OOOO..",
    ".OPPPPO..OPPPPO.",
    "OPPWWPPOOPPPPPPO",
    "OPWWPPPPPPPPPPPO",
    "OPWPPPPPPPPPPPPO",
    "OPPPPPPPPPPPPPQO",
    ".OPPPPPPPPPPPQO.",
    "..OPPPPPPPPPQO..",
    "...OPPPPPPPQO...",
    "....OPPPPPQO....",
    ".....OPPPQO.....",
    "......OPQO......",
    ".......OO.......",
    "................",
];
const BONE: [&str; 16] = [
    "................",
    "................",
    "................",
    "..OO........OO..",
    ".OWWO......OWWO.",
    "OWWWWOOOOOOWWWWO",
    "OWWWWWWWWWWWWWGO",
    ".OWWWWWWWWWWWGO.",
    "OWWWWWWWWWWWWWGO",
    "OWWGGOOOOOOWWGGO",
    ".OGGO......OGGO.",
    "..OO........OO..",
    "................",
    "................",
    "................",
    "................",
];
const STAR: [&str; 16] = [
    ".......OO.......",
    "......OYYO......",
    "......OYYO......",
    ".....OYYYYO.....",
    "OOOOOOYWYYOOOOOO",
    "OYYYYYWYYYYYYYYO",
    ".OYYYYYYYYYYYYO.",
    "..OYYYYYYYYYDO..",
    "...OYYYYYYYYO...",
    "...OYYYYYYYDO...",
    "..OYYYYOOYYYDO..",
    "..OYYYO..OYYDO..",
    ".OYYYO....OYYDO.",
    ".OYYO......OYDO.",
    ".OOO........OOO.",
    "................",
];
const MOON: [&str; 16] = [
    "................",
    "......OOOO......",
    "....OOLLLO......",
    "...OLLLLO.......",
    "..OLLLLO........",
    "..OLLLO.....O...",
    ".OLLLLO....OLO..",
    ".OLLLLO.....O...",
    ".OLLLLO.........",
    ".OLLLLLO........",
    "..OLLLLLO.....O.",
    "..OLLLLLLOOOOO..",
    "...OLLLLLLLLLO..",
    "....OOLLLLLOO...",
    "......OOOOO.....",
    "................",
];
const GEM: [&str; 16] = [
    "................",
    "................",
    "....OOOOOOOO....",
    "...OWBBWBBBBO...",
    "..OWBBBWBBBbbO..",
    ".OOOOOOOOOOOOOO.",
    ".OWBBBBWBBBBbbO.",
    "..OWBBBWBBBbbO..",
    "...OWBBWBBbbO...",
    "....OWBWBbbO....",
    ".....OWWbbO.....",
    "......OWbO......",
    ".......OO.......",
    "................",
    "................",
    "................",
];
const RAINBOW: [&str; 16] = [
    "................",
    "................",
    "....OOOOOOOO....",
    "..OOPPPPPPPPOO..",
    ".OPPAAAAAAAAPPO.",
    ".OPAALLLLLLAAPO.",
    "OPALLMMMMMMLLAPO",
    "OPALMMBBBBMMLAPO",
    "OPALMBVVVVBMLAPO",
    "OPALMBVOOVBMLAPO",
    "OPALMBO..OBMLAPO",
    "OPALMBO..OBMLAPO",
    "OOOOOOO..OOOOOOO",
    "................",
    "................",
    "................",
];
const SWORD: [&str; 16] = [
    "............OOO.",
    "...........OSSO.",
    "..........OSSsO.",
    ".........OSSsO..",
    "........OSSsO...",
    ".......OSSsO....",
    "..OO..OSSsO.....",
    "..OYOOSSsO......",
    "...OYYSsO.......",
    "....OYYO........",
    "...OHOYYO.......",
    "..OHO.OYYO......",
    ".OHO...OO.......",
    "OHO.............",
    "OO..............",
    "................",
];
const CROWN: [&str; 16] = [
    "................",
    "................",
    "................",
    "..O....OO....O..",
    ".OYO..OYYO..OYO.",
    ".OYYO.OYYO.OYYO.",
    ".OYYYOYYYYOYYYO.",
    ".OYYYYYYYYYYYYO.",
    ".OYYPYYYBYYYPYO.",
    ".OYYYYYYYYYYYYO.",
    ".ODDDDDDDDDDDDO.",
    ".OOOOOOOOOOOOOO.",
    "................",
    "................",
    "................",
    "................",
];
const TROPHY: [&str; 16] = [
    "................",
    "..OOOOOOOOOOOO..",
    ".OOYYYYYYYYWYOO.",
    "OYOYYYYYYYYWYOYO",
    "OYOYYYYYYYYWYOYO",
    ".OOYYYYYYYYYYOO.",
    "...OYYYYYYYYDO..",
    "....OYYYYYYDO...",
    ".....OYYYYDO....",
    "......OYYDO.....",
    ".......OYO......",
    ".......OYO......",
    ".....OOOYOOO....",
    "....ODDDDDDDO...",
    "....OOOOOOOOO...",
    "................",
];
/// The golden cat (`Cute.catIcon`), with its own colours.
const CAT: [&str; 16] = [
    "................",
    ".OO..........OO.",
    ".OYO........OYO.",
    ".OPYO......OYPO.",
    ".OPPYOOOOOOYPPO.",
    ".OYYYYYYYYYYYYO.",
    "OYYYYYYYYYYYYYYO",
    "OYYKKYYYYYYKKYYO",
    "OYYKWYYYYYYKWYYO",
    "OYYKKYYYYYYKKYYO",
    "OYYYYYYNNYYYYYYO",
    "OYPYYYOYYOYYYPYO",
    "OYYYYYYOOYYYYYYO",
    ".OYYYYYYYYYYYYO.",
    "..OOYYYYYYYYOO..",
    "....OOOOOOOO....",
];

fn cat_colour(c: char) -> Option<u32> {
    Some(match c {
        'O' => 0xFF5A3A1E,
        'Y' => 0xFFFFC83D,
        'P' => 0xFFFF9EBB,
        'K' => 0xFF2B1B12,
        'W' => 0xFFFFFFFF,
        'N' => 0xFFF0789C,
        _ => return None,
    })
}

fn sprite(rows: &[&str], colour: fn(char) -> Option<u32>) -> (usize, Vec<u32>) {
    let n = rows.len();
    let mut px = vec![0u32; n * n];
    for (y, r) in rows.iter().enumerate() {
        for (x, c) in r.chars().enumerate().take(n) {
            px[y * n + x] = colour(c).unwrap_or(0);
        }
    }
    (n, px)
}

/// The pup as it is today (happy, ears and tail up, in the month's hat), trimmed and set in a square.
fn pup(month: u32) -> (usize, Vec<u32>) {
    use crate::pup_art::{frame, seasonal_hat, Ears, Face, Tail, H, W};
    let f = frame(Face::Happy, Ears::Up, Tail::Up, seasonal_hat(month));
    let (mut x0, mut y0, mut x1, mut y1) = (W, H, 0, 0);
    let mut any = false;
    for y in 0..H {
        for x in 0..W {
            if f[y * W + x] >> 24 != 0 {
                any = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if !any {
        return sprite(&PAW, colour);
    }
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let s = w.max(h);
    let mut sq = vec![0u32; s * s];
    let (ox, oy) = ((s - w) / 2, s - h);
    for y in 0..h {
        for x in 0..w {
            sq[(oy + y) * s + ox + x] = f[(y0 + y) * W + x0 + x];
        }
    }
    (s, sq)
}

/// The icon's pixel art at its own size (square), as ARGB.
pub fn art(i: Icon, month: u32) -> (usize, Vec<u32>) {
    match i {
        Icon::Cat => sprite(&CAT, cat_colour),
        Icon::Pup => pup(month),
        Icon::Paw => sprite(&PAW, colour),
        Icon::Heart => sprite(&HEART, colour),
        Icon::Bone => sprite(&BONE, colour),
        Icon::Star => sprite(&STAR, colour),
        Icon::Moon => sprite(&MOON, colour),
        Icon::Gem => sprite(&GEM, colour),
        Icon::Rainbow => sprite(&RAINBOW, colour),
        Icon::Sword => sprite(&SWORD, colour),
        Icon::Crown => sprite(&CROWN, colour),
        Icon::Trophy => sprite(&TROPHY, colour),
    }
}

/// The icon drawn `size` pixels square with crisp pixels (whole pixels, centred, when they fit), as RGBA.
pub fn rgba(i: Icon, month: u32, size: usize) -> Vec<u8> {
    let (n, px) = art(i, month);
    let mut out = vec![0u8; size * size * 4];
    let scale = size / n;
    let (k, off) = if scale >= 1 {
        (scale, (size - n * scale) / 2)
    } else {
        (0, 0)
    };
    for y in 0..size {
        for x in 0..size {
            let (sx, sy) = if k > 0 {
                if x < off || y < off || x >= off + n * k || y >= off + n * k {
                    continue;
                }
                ((x - off) / k, (y - off) / k)
            } else {
                (x * n / size, y * n / size)
            };
            let c = px[sy * n + sx];
            out[(y * size + x) * 4..][..4].copy_from_slice(&[
                (c >> 16) as u8,
                (c >> 8) as u8,
                c as u8,
                (c >> 24) as u8,
            ]);
        }
    }
    out
}

/// The badges any account has unlocked (`badges.txt`: `account|badge|time|quiet`).
pub fn unlocked(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("badges.txt"))
        .map(|t| {
            t.lines()
                .filter_map(|l| {
                    let f: Vec<&str> = l.split('|').collect();
                    (f.len() >= 3).then(|| f[1].to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Whether it can be picked (no badge needed, or some account has the badge).
pub fn open(i: Icon, unlocked: &[String]) -> bool {
    i.badge()
        .is_none_or(|(b, _)| unlocked.iter().any(|u| u == b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons() {
        assert_eq!(Icon::of(None), Icon::Cat);
        assert_eq!(Icon::of(Some("PUP")), Icon::Pup);
        for i in Icon::ALL {
            let px = rgba(i, 12, 48);
            assert_eq!(px.len(), 48 * 48 * 4);
            assert!(px.chunks(4).any(|p| p[3] == 255), "{i:?} draws something");
        }
        let dir = std::env::temp_dir().join(format!("wbp-icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("badges.txt"),
            "acc|divine|1|0\nacc|~white100|2|1\n",
        )
        .unwrap();
        let u = unlocked(&dir);
        assert!(open(Icon::Gem, &u) && open(Icon::Paw, &u));
        assert!(!open(Icon::Crown, &u), "~ marks aren't unlocks");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
