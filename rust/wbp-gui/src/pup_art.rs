//! The mascot as pixel art, from the Java pup's `PixelPup` (its layers copied as they are): the body, ears, tail and
//! face for each mood, the month's hat, and what the Wardrobe dresses her in (hats, outfits, fur and colours).

use std::collections::BTreeMap;

/// Canvas size in sprite pixels (the body sits 8 rows down, leaving room for ears and hats).
pub const W: usize = 22;
pub const H: usize = 28;
const OX: i32 = 1;
const OY: i32 = 8;

macro_rules! named {
    ($(#[$m:meta])* $ty:ident { $($v:ident = $key:literal, $label:literal);* $(;)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[allow(clippy::enum_variant_names)]
        pub enum $ty { $($v),* }
        impl $ty {
            pub const ALL: &'static [$ty] = &[$($ty::$v),*];
            /// Its name in the settings (the Java enum's name).
            pub fn key(self) -> &'static str {
                match self { $($ty::$v => $key),* }
            }
            pub fn label(self) -> &'static str {
                match self { $($ty::$v => $label),* }
            }
            pub fn of(key: &str) -> Option<$ty> {
                Self::ALL.iter().copied().find(|x| x.key() == key)
            }
            #[allow(dead_code)]
            fn index(self) -> u32 {
                Self::ALL.iter().position(|x| *x == self).unwrap_or(0) as u32
            }
        }
    };
}

named!(
    /// The pup's hats (Java `PixelPup.Hat`).
    Hat {
    None = "NONE", "No hat"; Witch = "WITCH", "Witch hat"; Santa = "SANTA", "Santa hat"; Party = "PARTY", "Party hat";
    Bow = "BOW", "Pink bow"; Flowers = "FLOWERS", "Flower crown"; TopHat = "TOPHAT", "Top hat";
    Viking = "VIKING", "Viking helmet"; Halo = "HALO", "Halo"; Crown = "CROWN", "Crown"; Nightcap = "NIGHTCAP", "Nightcap";
    BunnyEars = "BUNNY_EARS", "Bunny ears"; HeartBand = "HEART_BAND", "Heart headband"; Beanie = "BEANIE", "Cosy beanie";
    Chef = "CHEF", "Chef hat"; Pirate = "PIRATE", "Pirate hat"; Wizard = "WIZARD", "Wizard hat"; CatEars = "CAT_EARS", "Cat ears";
    Tiara = "TIARA", "Tiara"; Antlers = "ANTLERS", "Reindeer antlers";
});

named!(
    /// What she wears round the neck or on her body (Java `PixelPup.Outfit`).
    Outfit {
    None = "NONE", "Just the collar"; Bowtie = "BOWTIE", "Bow tie"; Bandana = "BANDANA", "Red bandana";
    Scarf = "SCARF", "Cosy scarf"; Cape = "CAPE", "Hero cape"; GoldCollar = "GOLD_COLLAR", "Gold collar";
    RoyalCape = "ROYAL_CAPE", "Royal cape"; Pyjamas = "PYJAMAS", "Pyjamas"; Sweater = "SWEATER", "Festive jumper";
    Hoodie = "HOODIE", "Pink hoodie"; Armor = "ARMOR", "Knight armour"; Tutu = "TUTU", "Tutu";
    Pearls = "PEARLS", "Pearl necklace"; RainbowScarf = "RAINBOW_SCARF", "Rainbow scarf"; BellCollar = "BELL_COLLAR", "Bell collar";
});

named!(
    /// Fur colours (Java `PixelPup.Fur`).
    Fur {
    White = "WHITE", "White"; Cream = "CREAM", "Cream"; Golden = "GOLDEN", "Golden"; Ginger = "GINGER", "Ginger";
    Chocolate = "CHOCOLATE", "Chocolate"; Grey = "GREY", "Grey"; Charcoal = "CHARCOAL", "Charcoal";
    Lavender = "LAVENDER", "Lavender"; Pink = "PINK", "Pink"; Mint = "MINT", "Mint";
});

named!(
    /// Colours for the collar and outfits (Java `PixelPup.Colour`).
    Colour {
    Red = "RED", "Red"; Pink = "PINK", "Pink"; Purple = "PURPLE", "Purple"; Blue = "BLUE", "Blue"; Teal = "TEAL", "Teal";
    Green = "GREEN", "Green"; Yellow = "YELLOW", "Yellow"; Orange = "ORANGE", "Orange"; Black = "BLACK", "Black";
    White = "WHITE", "White";
});

impl Fur {
    /// The fur, its shade and the ears.
    pub fn rgb(self) -> [u32; 3] {
        match self {
            Fur::White => [0xFFFFFF, 0xE6DDF0, 0xC98F64],
            Fur::Cream => [0xFFF3DC, 0xEEDDBB, 0xD9A66E],
            Fur::Golden => [0xF6CF7A, 0xDDB05B, 0xB97A3A],
            Fur::Ginger => [0xF2A55B, 0xD9843D, 0xA8582A],
            Fur::Chocolate => [0xA97452, 0x8A5A3C, 0x6B4029],
            Fur::Grey => [0xD3CFDC, 0xB3ADC2, 0x8E879F],
            Fur::Charcoal => [0x8A829C, 0x716A84, 0x575069],
            Fur::Lavender => [0xE9DCFF, 0xD1C0F2, 0xB59AE0],
            Fur::Pink => [0xFFE0EC, 0xF5C2D6, 0xE79AB7],
            Fur::Mint => [0xDDF7EC, 0xBDE8D6, 0x86CDB0],
        }
    }
    fn ch(self, k: u32) -> char {
        char::from_u32(0xE000 + self.index() * 3 + k).unwrap_or('.')
    }
}

impl Colour {
    /// The colour and its shade.
    pub fn rgb(self) -> [u32; 2] {
        match self {
            Colour::Red => [0xE5484D, 0xB02E3E],
            Colour::Pink => [0xFF8DBA, 0xE06A98],
            Colour::Purple => [0x8B55E0, 0x6438B5],
            Colour::Blue => [0x4AA3E8, 0x2E78C0],
            Colour::Teal => [0x2FB8A8, 0x1E8C80],
            Colour::Green => [0x6CC56B, 0x4A9A48],
            Colour::Yellow => [0xFFCF5C, 0xD9A93A],
            Colour::Orange => [0xFF9A3C, 0xD9741E],
            Colour::Black => [0x4A4558, 0x302C3C],
            Colour::White => [0xF7F4FB, 0xD8D2E2],
        }
    }
    fn ch(self, k: u32) -> char {
        char::from_u32(0xE100 + self.index() * 2 + k).unwrap_or('.')
    }
}

impl Outfit {
    /// Outfits whose main colour can be changed (gold, pearls, armour and the rainbow scarf keep their own).
    pub fn recolourable(self) -> bool {
        matches!(
            self,
            Outfit::Bowtie
                | Outfit::Bandana
                | Outfit::Scarf
                | Outfit::Cape
                | Outfit::RoyalCape
                | Outfit::Pyjamas
                | Outfit::Sweater
                | Outfit::Hoodie
                | Outfit::Tutu
        )
    }
}

/// What the pup wears (Java `Wardrobe.load`, from "pup.hat", "pup.outfit", "pup.fur", "pup.collar" and
/// "pup.colour.OUTFIT"), and whether it's night (then she's in pyjamas until you pick an outfit yourself).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Wear {
    /// None: the month's hat
    pub hat: Option<Hat>,
    pub outfit: Outfit,
    /// an outfit was picked (even "Just the collar")
    pub picked: bool,
    pub fur: Fur,
    /// None: the usual pink
    pub collar: Option<Colour>,
    /// each outfit's own colour, when it isn't its usual one
    pub colours: BTreeMap<Outfit, Colour>,
    pub dark: bool,
}

#[allow(clippy::derivable_impls)]
impl Default for Outfit {
    fn default() -> Self {
        Outfit::None
    }
}

#[allow(clippy::derivable_impls)]
impl Default for Fur {
    fn default() -> Self {
        Fur::White
    }
}

impl Wear {
    pub fn of(get: impl Fn(&str) -> Option<String>) -> Wear {
        let colour = |k: &str| get(k).and_then(|v| Colour::of(&v));
        let hat = get("pup.hat").unwrap_or_else(|| "SEASONAL".into());
        Wear {
            hat: if hat == "SEASONAL" {
                None
            } else {
                Hat::of(&hat)
            },
            picked: get("pup.outfit").is_some(),
            outfit: get("pup.outfit")
                .and_then(|o| Outfit::of(&o))
                .unwrap_or(Outfit::None),
            fur: get("pup.fur")
                .and_then(|f| Fur::of(&f))
                .unwrap_or(Fur::White),
            collar: colour("pup.collar"),
            colours: Outfit::ALL
                .iter()
                .filter_map(|o| Some((*o, colour(&format!("pup.colour.{}", o.key()))?)))
                .collect(),
            dark: false,
        }
    }

    /// The hat for this month: the one picked, or the seasonal one.
    pub fn hat_for(&self, month: u32) -> Hat {
        self.hat.unwrap_or_else(|| seasonal_hat(month))
    }

    /// The outfit right now (Java `outfitNow`): pyjamas at night until one's picked.
    pub fn outfit_now(&self) -> Outfit {
        if self.outfit == Outfit::None && self.dark && !self.picked {
            Outfit::Pyjamas
        } else {
            self.outfit
        }
    }
}

/// Each letter's colour (ARGB), and the fur and outfit colours' own letters.
fn colour(c: char) -> Option<u32> {
    let u = c as u32;
    if (0xE000..0xE000 + 30).contains(&u) {
        let f = Fur::ALL[((u - 0xE000) / 3) as usize];
        return Some(0xFF000000 | f.rgb()[((u - 0xE000) % 3) as usize]);
    }
    if (0xE100..0xE100 + 20).contains(&u) {
        let k = Colour::ALL[((u - 0xE100) / 2) as usize];
        return Some(0xFF000000 | k.rgb()[((u - 0xE100) % 2) as usize]);
    }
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
pub fn seasonal_hat(month: u32) -> Hat {
    match month {
        2 => Hat::HeartBand,
        4 => Hat::BunnyEars,
        10 => Hat::Witch,
        12 => Hat::Santa,
        _ => Hat::None,
    }
}

fn hat_rows(h: Hat) -> Option<&'static [&'static str]> {
    Some(match h {
        Hat::None => return None,
        Hat::Witch => WITCH,
        Hat::Santa => SANTA,
        Hat::Party => PARTY,
        Hat::Bow => BOW,
        Hat::Flowers => FLOWERS,
        Hat::TopHat => TOPHAT,
        Hat::Viking => VIKING,
        Hat::Halo => HALO,
        Hat::Crown => CROWN,
        Hat::Nightcap => NIGHTCAP,
        Hat::BunnyEars => BUNNY_EARS,
        Hat::HeartBand => HEART_BAND,
        Hat::Beanie => BEANIE,
        Hat::Chef => CHEF,
        Hat::Pirate => PIRATE,
        Hat::Wizard => WIZARD,
        Hat::CatEars => CAT_EARS,
        Hat::Tiara => TIARA,
        Hat::Antlers => ANTLERS,
    })
}

type Rows = Vec<String>;

fn rows(r: &[&str]) -> Rows {
    r.iter().map(|s| s.to_string()).collect()
}

fn swap(r: Rows, pairs: &[(char, char)]) -> Rows {
    r.into_iter()
        .map(|s| {
            s.chars()
                .map(|c| pairs.iter().find(|(a, _)| *a == c).map_or(c, |(_, b)| *b))
                .collect()
        })
        .collect()
}

/// The fur layers in another fur colour (fur, shade and ears).
fn fur(r: &[&str], f: Fur) -> Rows {
    if f == Fur::White {
        return rows(r);
    }
    swap(rows(r), &[('w', f.ch(0)), ('g', f.ch(1)), ('b', f.ch(2))])
}

/// An outfit layer in another colour: its main colour and its shade (None: as drawn). Java replaces one after the
/// other, so a shade letter that's also the main one ends up the main colour.
fn tint(r: Rows, c: Option<Colour>, main: char, shade: char) -> Rows {
    let Some(c) = c else { return r };
    let r = swap(r, &[(main, c.ch(0))]);
    swap(r, &[(shade, c.ch(1))])
}

/// One frame, as ARGB pixels (`W` by `H`), in the plain look (white fur, pink collar, no outfit).
pub fn frame(face: Face, ears: Ears, tail: Tail, hat: Hat) -> Vec<u32> {
    frame_in(face, ears, tail, hat, Outfit::None, Fur::White, None, None)
}

/// One frame as `Wear` dresses her this month.
pub fn frame_worn(face: Face, ears: Ears, tail: Tail, month: u32, w: &Wear) -> Vec<u32> {
    let o = w.outfit_now();
    frame_in(
        face,
        ears,
        tail,
        w.hat_for(month),
        o,
        w.fur,
        w.collar,
        w.colours.get(&o).copied(),
    )
}

/// One frame with a given outfit, fur, collar colour (None: usual) and outfit colour (None: the outfit's usual), as
/// `PixelPup.frame` draws it.
#[allow(clippy::too_many_arguments)]
pub fn frame_in(
    face: Face,
    ears: Ears,
    tail: Tail,
    hat: Hat,
    outfit: Outfit,
    fu: Fur,
    collar: Option<Colour>,
    outfit_colour: Option<Colour>,
) -> Vec<u32> {
    let oc = if outfit.recolourable() {
        outfit_colour
    } else {
        None
    };
    let mut img = vec![0u32; W * H];
    let (bx, by) = (OX, OY + 2);
    let im = &mut img;
    // capes hang behind everything
    if outfit == Outfit::Cape {
        layer(im, &tint(rows(CAPE), oc, 'q', 'Q'), bx, by + 9, false);
    }
    if outfit == Outfit::RoyalCape {
        let royal = swap(rows(CAPE), &[('q', 'u'), ('Q', 'U')]);
        layer(im, &tint(royal, oc, 'u', 'U'), bx, by + 9, false);
    }
    match tail {
        Tail::Up => layer(im, &fur(TAIL_UP, fu), bx + 15, by + 9, false),
        Tail::Side => layer(im, &fur(TAIL_SIDE, fu), bx + 15, by + 12, false),
        Tail::Down => layer(im, &fur(TAIL_DOWN, fu), bx + 15, by + 13, false),
    }
    let mut body = fur(BODY, fu);
    if let Some(c) = collar {
        body = swap(body, &[('r', c.ch(0))]);
    }
    layer(im, &body, bx, by, false);
    match outfit {
        Outfit::Pyjamas => layer(im, &tint(rows(PYJAMAS), oc, 'z', 'Z'), bx, by + 11, false),
        Outfit::Sweater => layer(im, &tint(rows(SWEATER), oc, 'R', 'R'), bx, by + 11, false),
        Outfit::Hoodie => layer(im, &tint(rows(HOODIE), oc, 'f', 'p'), bx, by + 11, false),
        Outfit::Armor => layer(im, &rows(ARMOR), bx, by + 11, false),
        Outfit::Tutu => layer(im, &tint(rows(TUTU), oc, 'f', 'p'), bx, by + 12, false),
        _ => {}
    }
    draw_face(im, face, bx, by, fu);
    match ears {
        Ears::Up => {
            layer(im, &fur(EAR_UP, fu), bx, by - 1, false);
            layer(im, &fur(EAR_UP, fu), bx + 15, by - 1, true);
        }
        Ears::Down => {
            layer(im, &fur(EAR_DOWN, fu), bx + 1, by + 1, false);
            layer(im, &fur(EAR_DOWN, fu), bx + 14, by + 1, true);
        }
    }
    // things worn around the neck go over the collar
    match outfit {
        Outfit::Bowtie => layer(im, &tint(rows(BOWTIE), oc, 'P', 'P'), bx + 7, by + 9, false),
        Outfit::Bandana => layer(
            im,
            &tint(rows(BANDANA), oc, 'q', 'Q'),
            bx + 4,
            by + 9,
            false,
        ),
        Outfit::Scarf => layer(im, &tint(rows(SCARF), oc, 's', 's'), bx + 4, by + 9, false),
        Outfit::GoldCollar => layer(im, &rows(GOLD_COLLAR), bx + 4, by + 9, false),
        Outfit::Cape => layer(im, &rows(&["kGGk"]), bx + 8, by + 9, false),
        Outfit::Pearls => layer(im, &rows(PEARLS), bx + 4, by + 9, false),
        Outfit::RainbowScarf => layer(im, &rows(RAINBOW_SCARF), bx + 4, by + 9, false),
        Outfit::BellCollar => layer(im, &rows(BELL_COLLAR), bx + 4, by + 9, false),
        Outfit::RoyalCape => {
            layer(im, &rows(ERMINE), bx + 3, by + 9, false);
            layer(im, &rows(&["kGGk", ".kk."]), bx + 8, by + 11, false);
        }
        _ => {}
    }
    if let Some(h) = hat_rows(hat) {
        layer(im, &rows(h), bx + 4, by - h.len() as i32 + 1, false);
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

fn layer(img: &mut [u32], rows: &[String], x: i32, y: i32, mirrored: bool) {
    for (r, row) in rows.iter().enumerate() {
        let n = row.chars().count() as i32;
        for (c, ch) in row.chars().enumerate() {
            let c = c as i32;
            let cx = if mirrored { x + (n - 1 - c) } else { x + c };
            put(img, cx, y + r as i32, ch);
        }
    }
}

fn draw_face(img: &mut [u32], f: Face, bx: i32, by: i32, fur: Fur) {
    let shade = if fur == Fur::White { 'g' } else { fur.ch(1) };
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
            p(8, ey + 4, shade);
            p(11, ey + 4, shade);
        }
    }
    if f != Face::Sad {
        for x in [4, 5, 14, 15] {
            p(x, ey + 2, 'p');
        }
    }
}

const PARTY: &[&str] = &[
    ".....yy.....",
    ".....kk.....",
    "....kPPk....",
    "....kwwk....",
    "...kPPPPk...",
    "...kwwwwk...",
    "..kPPPPPPk..",
    "..kkkkkkkk..",
];

const BOW: &[&str] = &[
    ".kkk....kkk.",
    "kfffk..kfffk",
    "kffffkkffffk",
    "kfffkrrkfffk",
    "kffffkkffffk",
    ".kkk....kkk.",
    "............",
];

const FLOWERS: &[&str] = &[
    "..f...y...f.",
    ".fyf.yfy.fyf",
    "..fl.lyl.lf.",
    ".llllllllll.",
];

const TOPHAT: &[&str] = &[
    "...kkkkkk...",
    "...knnnnk...",
    "...knNnnk...",
    "...knNnnk...",
    "...kqqqqk...",
    "..kkkkkkkk..",
    ".knnnnnnnnk.",
    ".kkkkkkkkkk.",
];

const VIKING: &[&str] = &[
    "x..........x",
    "kx........xk",
    "kxk.kkkk.kxk",
    ".kxkmmmmkxk.",
    "..kmmMmmmk..",
    ".kmmmmmmmmk.",
    ".kGGGGGGGGk.",
    ".kkkkkkkkkk.",
];

const HALO: &[&str] = &[
    "..kkkkkkkk..",
    ".kcccccccck.",
    "..kkkkkkkk..",
    "............",
    "............",
];

const CROWN: &[&str] = &[
    ".k...kk...k.",
    "kGk.kGGk.kGk",
    "kGGkGGGGkGGk",
    "kGjGGJJGGjGk",
    "kDDDDDDDDDDk",
    "kkkkkkkkkkkk",
];

const CAPE: &[&str] = &[
    "..kqqqqqqqqqqqqqqk..",
    "..kqqqqqqqqqqqqQQk..",
    "..kqqqqqqqqqqqqqQk..",
    ".kqqqqqqqqqqqqqqQQk.",
    ".kqqqqqqqqqqqqqqqQk.",
    ".kqqqqqqqqqqqqqqqQk.",
    "kqqqqqqqqqqqqqqqqqQk",
    "kkkkkkkkkkkkkkkkkkkk",
];

const BOWTIE: &[&str] = &["kk..kk", "kPkkPk", "kPPPPk", "kPkkPk", "kk..kk"];

const BANDANA: &[&str] = &[
    "kqqqqqqqqqqk",
    ".kqqwqqqwqk.",
    "..kqqqqqqk..",
    "...kqwqqk...",
    "....kqqk....",
    ".....kk.....",
];

const SCARF: &[&str] = &[
    "kssSssSssSsk",
    "kssSssSssSsk",
    ".kkkkkkkskSk",
    "........kssk",
    "........kSsk",
    "........kssk",
    "........kkkk",
];

const GOLD_COLLAR: &[&str] = &[
    "kGGGGjjGGGGk",
    ".....kGGk...",
    ".....kjjk...",
    "......kk....",
];

const PYJAMAS: &[&str] = &[
    "....zZzzzyzzzZzZ....",
    "....zZzzzzzzzZzZ....",
    "....zZzzzyzzzZzZ....",
    "....zZz.zzzz.zZZ....",
    "....ZZZ.ZZZZ.ZZZ....",
];

const NIGHTCAP: &[&str] = &[
    "........kk..",
    ".......kyyk.",
    "......kzkk..",
    ".....kzZk...",
    "....kzzZk...",
    "...kzzzzZk..",
    "..kzZzzZzzk.",
    "kwwwwwwwwwwk",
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

const BEANIE: &[&str] = &[
    ".....kk.....",
    "....kwwk....",
    "....kkkk....",
    "..kkppppkk..",
    ".kpppppppfk.",
    "kpppppppppfk",
    "kfpfpfpfpfpk",
    "kkkkkkkkkkkk",
];

const CHEF: &[&str] = &[
    "..kkk..kkk..",
    ".kwwwkkwwwk.",
    "kwwwwwwwwwgk",
    "kwwwwwwwwwgk",
    ".kwwwwwwwgk.",
    "..kwwwwwwk..",
    "..kwwwwwgk..",
    "..kkkkkkkk..",
];

const PIRATE: &[&str] = &[
    "....kkkk....",
    "..kknnnnkk..",
    ".knnnwwnnnk.",
    "knnnnwwnnnnk",
    "knnnnnnnnnnk",
    "kGGGGGGGGGGk",
    ".kkkkkkkkkk.",
];

const WIZARD: &[&str] = &[
    ".......kk...",
    "......kPk...",
    ".....kPyk...",
    ".....kPPJk..",
    "....kPyPPJk.",
    "...kPPPPyPJk",
    "kJJJJJJJJJJk",
    "kkkkkkkkkkkk",
];

const CAT_EARS: &[&str] = &[
    ".k........k.",
    "kpk......kpk",
    "kppk....kppk",
    "kpppk..kpppk",
    "kkkkkkkkkkkk",
    "knnnnnnnnnnk",
];

const TIARA: &[&str] = &[
    ".....kk.....",
    "....kmJk....",
    "..k.kmmk.k..",
    ".kmkmmmmkmk.",
    "kmmmmmmmmmmk",
    "kkkkkkkkkkkk",
];

const ANTLERS: &[&str] = &[
    ".k.k....k.k.",
    ".kBk....kBk.",
    "kBkBk..kBkBk",
    "kBBBk..kBBBk",
    ".kBk....kBk.",
    ".kBk....kBk.",
    "..k......k..",
];

const SWEATER: &[&str] = &[
    "....RWRRRRRRRRWR....",
    "....RRWRWRRWRWRR....",
    "....RRRRRRRRRRRR....",
    "....RRR.RRRR.RRR....",
    "....WWW.WWWW.WWW....",
];

const HOODIE: &[&str] = &[
    "....pppppppppppf....",
    "....ppfffffffppf....",
    "....ppfppppppfpf....",
    "....ppp.pppp.ppf....",
    "....fff.ffff.fff....",
];

const ARMOR: &[&str] = &[
    "....mmmmMMmmmmmM....",
    "....mMmmmmmmmmMM....",
    "....GGGGGGGGGGGG....",
    "....mmm.mmmm.mmM....",
    "....MMM.MMMM.MMM....",
];

const TUTU: &[&str] = &[
    "...kffffffffffffk...",
    "..kfpfpfpfpfpfpfpk..",
    "...kkkkkkkkkkkkkk...",
];

const PEARLS: &[&str] = &["kckckckckckk", ".....kjjk...", "......kk...."];

const RAINBOW_SCARF: &[&str] = &[
    "krryyllPPvvk",
    "krryyllPPvvk",
    ".kkkkkkkvkPk",
    "........kllk",
    "........kyyk",
    "........krrk",
    "........kkkk",
];

const BELL_COLLAR: &[&str] = &[
    "kqqqqyyqqqqk",
    ".....kyyk...",
    ".....kGGk...",
    "......kk....",
];

const ERMINE: &[&str] = &["kwwkwwwwwwkwwk", "kwwwwwkwwwwwwk", ".kkkkkkkkkkkk."];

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

const EAR_DOWN: &[&str] = &[
    ".kkkk", "kbbbk", "kbpbk", "kbpbk", "kbpbk", "kbbbk", ".kbk.", "..k..",
];

const EAR_UP: &[&str] = &[".kkkk", "kbbbk", "kbpbk", "kbpbk", "kbbk.", ".kk.."];

const TAIL_UP: &[&str] = &["..kk", ".kwk", "kwk.", "kk.."];

const TAIL_SIDE: &[&str] = &["kkkk", "wwwk", "kkkk"];

const TAIL_DOWN: &[&str] = &["k...", "wk..", "kwk.", ".kk."];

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Java's hash of an image: 31 * h + each ARGB pixel, row by row.
    fn hash(img: &[u32]) -> String {
        let mut h: i64 = 1125899906842597;
        for &p in img {
            h = h.wrapping_mul(31).wrapping_add(p as i32 as i64);
        }
        format!("{:x}", h as u64)
    }

    #[test]
    fn every_look_matches_the_java() {
        let faces = [
            (Face::Open, "OPEN"),
            (Face::Closed, "CLOSED"),
            (Face::Happy, "HAPPY"),
            (Face::Sad, "SAD"),
        ];
        let ears = [(Ears::Up, "UP"), (Ears::Down, "DOWN")];
        let tails = [(Tail::Up, "UP"), (Tail::Side, "SIDE"), (Tail::Down, "DOWN")];
        let mut out = Vec::new();
        for (f, fk) in faces {
            for (e, ek) in ears {
                for (t, tk) in tails {
                    let px = frame_in(f, e, t, Hat::None, Outfit::None, Fur::White, None, None);
                    out.push(format!("mood {fk} {ek} {tk} {}", hash(&px)));
                }
            }
        }
        for h in Hat::ALL {
            let px = frame_in(
                Face::Open,
                Ears::Up,
                Tail::Side,
                *h,
                Outfit::None,
                Fur::White,
                None,
                None,
            );
            out.push(format!("hat {} {}", h.key(), hash(&px)));
        }
        for o in Outfit::ALL {
            let px = frame_in(
                Face::Happy,
                Ears::Up,
                Tail::Up,
                Hat::None,
                *o,
                Fur::White,
                None,
                None,
            );
            out.push(format!("outfit {} - {}", o.key(), hash(&px)));
            for c in Colour::ALL {
                let px = frame_in(
                    Face::Happy,
                    Ears::Up,
                    Tail::Up,
                    Hat::None,
                    *o,
                    Fur::White,
                    None,
                    Some(*c),
                );
                out.push(format!("outfit {} {} {}", o.key(), c.key(), hash(&px)));
            }
        }
        for u in Fur::ALL {
            for (f, fk) in faces {
                let px = frame_in(
                    f,
                    Ears::Down,
                    Tail::Down,
                    Hat::Crown,
                    Outfit::Scarf,
                    *u,
                    None,
                    None,
                );
                out.push(format!("fur {} {fk} {}", u.key(), hash(&px)));
            }
        }
        for c in Colour::ALL {
            let px = frame_in(
                Face::Open,
                Ears::Up,
                Tail::Side,
                Hat::None,
                Outfit::None,
                Fur::Mint,
                Some(*c),
                None,
            );
            out.push(format!("collar {} {}", c.key(), hash(&px)));
        }
        let java: Vec<&str> = include_str!("../tests/data/pup-java.txt").lines().collect();
        assert_eq!(out.len(), java.len());
        for (r, j) in out.iter().zip(&java) {
            assert_eq!(r, j);
        }
    }

    #[test]
    fn wear_from_settings() {
        let s = |k: &str| match k {
            "pup.hat" => Some("CROWN".to_string()),
            "pup.fur" => Some("MINT".to_string()),
            "pup.colour.SCARF" => Some("PURPLE".to_string()),
            "pup.collar" => Some(String::new()),
            _ => None,
        };
        let w = Wear::of(s);
        assert_eq!(w.hat, Some(Hat::Crown));
        assert_eq!(w.fur, Fur::Mint);
        assert_eq!(w.collar, None);
        assert_eq!(w.colours.get(&Outfit::Scarf), Some(&Colour::Purple));
        let night = Wear {
            dark: true,
            ..Wear::of(|_| None)
        };
        assert_eq!(night.hat_for(12), Hat::Santa);
        assert_eq!(night.outfit_now(), Outfit::Pyjamas);
    }
}
