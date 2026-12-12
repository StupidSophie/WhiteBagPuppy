//! The mascot as pixel art, from the Java pup's `PixelPup` (generated from its layers): the body, ears, tail and
//! face for each mood, and the month's hat. Outfits and the Wardrobe's hats come with that page.

/// Canvas size in sprite pixels (the body sits 8 rows down, leaving room for ears and hats).
pub const W: usize = 22;
pub const H: usize = 28;
const OX: i32 = 1;
const OY: i32 = 8;

/// Each letter's colour (ARGB).
fn colour(c: char) -> Option<u32> {
    Some(match c {
        'k' => 0xFF3A2B4E,
        'w' => 0xFFFFFFFF,
        'g' => 0xFFE6DDF0,
        'b' => 0xFFC98F64,
        'p' => 0xFFFFA9C6,
        'r' => 0xFFFF6FA8,
        'y' => 0xFFFFCF5C,
        'e' => 0xFF3A2B4E,
        'h' => 0xFFFFFFFF,
        't' => 0xFF9CCBFF,
        'v' => 0xFF7A55D9,
        'V' => 0xFF5C3EB5,
        'o' => 0xFFFF9A3C,
        'R' => 0xFFE04848,
        'W' => 0xFFFFFFFF,
        'P' => 0xFF6EC6FF,
        'G' => 0xFFFFC93C,
        'D' => 0xFFD69A1F,
        'j' => 0xFFE84A6A,
        'J' => 0xFF4AA3E8,
        'm' => 0xFFC9D2E0,
        'M' => 0xFF8E9AB0,
        'f' => 0xFFFF8DBA,
        'l' => 0xFF6CC56B,
        'c' => 0xFFFFF09A,
        'n' => 0xFF2E2A3A,
        'N' => 0xFF55506A,
        'x' => 0xFFF3E6C8,
        'q' => 0xFFE5484D,
        'Q' => 0xFFB02E3E,
        's' => 0xFF2FB8A8,
        'S' => 0xFFFFE08A,
        'u' => 0xFF7A3FD0,
        'U' => 0xFF5A2BA0,
        'B' => 0xFF8A5A3C,
        'z' => 0xFFA9C1FF,
        'Z' => 0xFF7E97E6,
        _ => return None,
    })
}

const BODY: &[&str] = &[
    "......kkkkkkkk......",
    ".....kwwwwwwwwk.....",
    "....kwwwwwwwwwwk....",
    "...kwwwwwwwwwwwgk...",
    "...kwwwwwwwwwwwgk...",
    "...kwwwwwwwwwwwgk...",
    "...kwwwwwwwwwwwgk...",
    "...kwwwwwwwwwwwgk...",
    "....kwwwwwwwwwgk....",
    "....krrrryyrrrrk....",
    "....kwwwwyywwwwk....",
    "...kwwwwwwwwwwwgk...",
    "...kwwwwwwwwwwwgk...",
    "...kwwwwwwwwwwwgk...",
    "...kwwwkwwwwkwwgk...",
    "...kwwwkwwwwkwwgk...",
    "....kkk.kkkk.kkk....",
];
const EAR_UP: &[&str] = &[".kkkk", "kbbbk", "kbpbk", "kbpbk", "kbbk.", ".kk.."];
const EAR_DOWN: &[&str] = &[
    ".kkkk", "kbbbk", "kbpbk", "kbpbk", "kbpbk", "kbbbk", ".kbk.", "..k..",
];
const TAIL_UP: &[&str] = &["..kk", ".kwk", "kwk.", "kk.."];
const TAIL_SIDE: &[&str] = &["kkkk", "wwwk", "kkkk"];
const TAIL_DOWN: &[&str] = &["k...", "wk..", "kwk.", ".kk."];
const SANTA: &[&str] = &[
    ".....kkk....",
    "....kWWWk...",
    "....kkRkk...",
    "....kRRRk...",
    "...kRRRRRk..",
    "..kRRRRRRRk.",
    "kkkkkkkkkkkk",
    "kWWWWWWWWWWk",
    "kkkkkkkkkkkk",
];
const WITCH: &[&str] = &[
    ".......kk...",
    "......kvk...",
    ".....kvVk...",
    ".....kvvVk..",
    "....kvvvvVk.",
    "...kooooooko",
    "kvvvvvvvvvVk",
    "kkkkkkkkkkkk",
];
const BUNNY_EARS: &[&str] = &[
    "..kk....kk..",
    ".kwwk..kwwk.",
    ".kwpk..kpwk.",
    ".kwpk..kpwk.",
    ".kwpk..kpwk.",
    ".kwpk..kpwk.",
    ".kwwk..kwwk.",
    "..kk....kk..",
];
const HEART_BAND: &[&str] = &[
    "kk.kk..kk.kk",
    "kfkfk..kfkfk",
    "kfffk..kfffk",
    ".kfk....kfk.",
    "..k......k..",
    "..k......k..",
    "kkkkkkkkkkkk",
    "krrrrrrrrrrk",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Open,
    Closed,
    Happy,
    Sad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ears {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tail {
    Up,
    Side,
    Down,
}

/// The month's hat (`PixelPup.seasonalHat`): a heart headband in February, bunny ears in April, a witch hat in
/// October and a Santa hat in December.
pub fn seasonal_hat(month: u32) -> Option<&'static [&'static str]> {
    match month {
        2 => Some(HEART_BAND),
        4 => Some(BUNNY_EARS),
        10 => Some(WITCH),
        12 => Some(SANTA),
        _ => None,
    }
}

/// One frame, as ARGB pixels (`W` by `H`), as `PixelPup.frame` draws it (no outfit).
pub fn frame(face: Face, ears: Ears, tail: Tail, hat: Option<&[&str]>) -> Vec<u32> {
    let mut img = vec![0u32; W * H];
    let (bx, by) = (OX, OY + 2);
    match tail {
        Tail::Up => layer(&mut img, TAIL_UP, bx + 15, by + 9, false),
        Tail::Side => layer(&mut img, TAIL_SIDE, bx + 15, by + 12, false),
        Tail::Down => layer(&mut img, TAIL_DOWN, bx + 15, by + 13, false),
    }
    layer(&mut img, BODY, bx, by, false);
    draw_face(&mut img, face, bx, by);
    match ears {
        Ears::Up => {
            layer(&mut img, EAR_UP, bx, by - 1, false);
            layer(&mut img, EAR_UP, bx + 15, by - 1, true);
        }
        Ears::Down => {
            layer(&mut img, EAR_DOWN, bx + 1, by + 1, false);
            layer(&mut img, EAR_DOWN, bx + 14, by + 1, true);
        }
    }
    if let Some(h) = hat {
        layer(&mut img, h, bx + 4, by - h.len() as i32 + 1, false);
    }
    img
}

fn put(img: &mut [u32], x: i32, y: i32, c: char) {
    if let Some(col) = colour(c) {
        if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
            img[y as usize * W + x as usize] = col;
        }
    }
}

fn layer(img: &mut [u32], rows: &[&str], x: i32, y: i32, mirrored: bool) {
    for (r, row) in rows.iter().enumerate() {
        let n = row.chars().count() as i32;
        for (c, ch) in row.chars().enumerate() {
            let c = c as i32;
            let cx = if mirrored { x + (n - 1 - c) } else { x + c };
            put(img, cx, y + r as i32, ch);
        }
    }
}

fn draw_face(img: &mut [u32], f: Face, bx: i32, by: i32) {
    let ey = by + 4;
    let mut p = |x: i32, y: i32, c: char| put(img, bx + x, y, c);
    match f {
        Face::Open => {
            for dy in -1..=1 {
                for x in [6, 7, 12, 13] {
                    p(x, ey + dy, 'e');
                }
            }
            p(6, ey - 1, 'h');
            p(12, ey - 1, 'h');
            p(9, ey + 2, 'k');
            p(10, ey + 2, 'k');
            p(8, ey + 3, 'k');
            p(11, ey + 3, 'k');
            p(9, ey + 4, 'k');
            p(10, ey + 4, 'k');
        }
        Face::Closed => {
            for x in [6, 7, 12, 13] {
                p(x, ey + 1, 'k');
            }
            p(9, ey + 2, 'k');
            p(10, ey + 2, 'k');
        }
        Face::Happy => {
            p(6, ey, 'k');
            p(5, ey + 1, 'k');
            p(7, ey + 1, 'k');
            p(13, ey, 'k');
            p(12, ey + 1, 'k');
            p(14, ey + 1, 'k');
            p(9, ey + 2, 'k');
            p(10, ey + 2, 'k');
            p(8, ey + 3, 'k');
            p(9, ey + 3, 'p');
            p(10, ey + 3, 'p');
            p(11, ey + 3, 'k');
            p(9, ey + 4, 'k');
            p(10, ey + 4, 'k');
        }
        Face::Sad => {
            p(7, ey - 1, 'k');
            p(6, ey - 2, 'k');
            p(12, ey - 1, 'k');
            p(13, ey - 2, 'k');
            for x in [6, 7, 12, 13] {
                p(x, ey + 1, 'e');
            }
            p(6, ey + 2, 't');
            p(6, ey + 3, 't');
            p(9, ey + 2, 'k');
            p(10, ey + 2, 'k');
            p(9, ey + 4, 'k');
            p(10, ey + 4, 'k');
            p(8, ey + 4, 'g');
            p(11, ey + 4, 'g');
        }
    }
    if f != Face::Sad {
        for x in [4, 5, 14, 15] {
            p(x, ey + 2, 'p');
        }
    }
}
