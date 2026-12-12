//! The game's sprites: where each object's picture is in the game's sprite sheets, and the picture itself.
//!
//! An object's XML names its picture as a sheet name and an index (`<Texture><File>lofiObj3</File><Index>…`). The
//! game's `spritesheetf` (a FlatBuffers file among its text assets) says where that is in one of four big atlases,
//! which are Texture2D pictures in the same Unity file. As the pup's `PackedSheets`, but nothing is unpacked ahead:
//! a sprite reads just its own rows straight from the game file (an atlas is 128 MB unpacked).
//!
//! The FlatBuffers layout is the one RealmShark's generated classes read (MIT): SpriteSheetRoot { sprites:
//! [SpriteSheet], animatedSprites: [AnimatedSprite] }, SpriteSheet { name, atlasId, sprites: [Sprite] }, Sprite {
//! position: Position, maskPosition, padding, index, mostCommonColor, isT, spriteSheetName, aId }, Position { x, y,
//! h, w } (floats), AnimatedSprite { name, index, set, direction, action, sprites: Sprite }.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::unity::SheetImage;
use crate::xml::Object;

/// The atlases by the id spritesheetf gives them (as `PackedSheets.FILES` in the Java).
pub const ATLASES: [Option<&str>; 5] = [
    None,
    Some("groundTiles"),
    Some("characters"),
    Some("characters_masks"),
    Some("mapObjects"),
];

/// A piece of an atlas: x, y (from the top), width, height, and which atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub atlas: i32,
}

/// A picture: `w` by `h`, 4 bytes a pixel (R, G, B, A), rows from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Sprite {
    pub fn new(w: u32, h: u32) -> Sprite {
        Sprite {
            w,
            h,
            rgba: vec![0; (w * h * 4) as usize],
        }
    }

    /// The pixel as 0xAARRGGBB (Java's ARGB), 0 outside.
    pub fn argb(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return 0;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let p = &self.rgba[i..i + 4];
        (p[3] as u32) << 24 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32
    }

    pub fn set_argb(&mut self, x: i32, y: i32, c: u32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        self.rgba[i..i + 4].copy_from_slice(&[
            (c >> 16) as u8,
            (c >> 8) as u8,
            c as u8,
            (c >> 24) as u8,
        ]);
    }

    pub fn is_blank(&self) -> bool {
        self.rgba.chunks(4).all(|p| p[3] == 0)
    }
}

// ------------------------------------------------------------------------------------------------ spritesheetf

/// Reads a FlatBuffers table's fields (little-endian, offsets relative to where they're stored).
struct Fb<'a>(&'a [u8]);

impl Fb<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        Some(u16::from_le_bytes(self.0.get(at..at + 2)?.try_into().ok()?))
    }
    fn u32(&self, at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.0.get(at..at + 4)?.try_into().ok()?))
    }
    fn i32(&self, at: usize) -> Option<i32> {
        Some(self.u32(at)? as i32)
    }
    fn i64(&self, at: usize) -> Option<i64> {
        Some(i64::from_le_bytes(self.0.get(at..at + 8)?.try_into().ok()?))
    }
    fn f32(&self, at: usize) -> Option<f32> {
        Some(f32::from_bits(self.u32(at)?))
    }
    /// Where field `n` of the table at `t` is (none if it isn't there).
    fn field(&self, t: usize, n: usize) -> Option<usize> {
        let vt = (t as i64 - self.i32(t)? as i64) as usize;
        let vlen = self.u16(vt)? as usize;
        let slot = 4 + 2 * n;
        if slot + 2 > vlen {
            return None;
        }
        match self.u16(vt + slot)? {
            0 => None,
            o => Some(t + o as usize),
        }
    }
    fn indirect(&self, at: usize) -> Option<usize> {
        Some(at + self.u32(at)? as usize)
    }
    /// A vector field: where its items start, and how many.
    fn vector(&self, t: usize, n: usize) -> Option<(usize, usize)> {
        let v = self.indirect(self.field(t, n)?)?;
        Some((v + 4, self.u32(v)? as usize))
    }
    fn string(&self, t: usize, n: usize) -> Option<String> {
        let (at, len) = self.vector(t, n)?;
        Some(String::from_utf8_lossy(self.0.get(at..at + len)?).into_owned())
    }
}

/// A Sprite table's place: (index, rect).
fn sprite(fb: &Fb, t: usize) -> Option<(i32, Rect)> {
    let p = fb.field(t, 0)?; // position: x, y, h, w
    let index = fb.field(t, 3).and_then(|o| fb.i32(o)).unwrap_or(0);
    let atlas = fb.field(t, 7).and_then(|o| fb.i64(o)).unwrap_or(0) as i32;
    // Java's (int) on a float: towards zero, saturating, NaN as 0 (as Rust's `as`)
    let rect = Rect {
        x: fb.f32(p)? as i32,
        y: fb.f32(p + 4)? as i32,
        h: fb.f32(p + 8)? as i32,
        w: fb.f32(p + 12)? as i32,
        atlas,
    };
    Some((index, rect))
}

/// Every sprite's place, by sheet name and index (as the Java's `SpriteFlatBuffer`).
pub fn read_spritesheetf(data: &[u8]) -> HashMap<String, HashMap<i32, Rect>> {
    let fb = Fb(data);
    let mut out: HashMap<String, HashMap<i32, Rect>> = HashMap::new();
    let Some(root) = fb.indirect(0) else {
        return out;
    };
    if let Some((at, n)) = fb.vector(root, 0) {
        for k in 0..n {
            let Some(sheet) = fb.indirect(at + 4 * k) else {
                continue;
            };
            let Some(name) = fb.string(sheet, 0) else {
                continue;
            };
            let map = out.entry(name).or_default();
            if let Some((sat, sn)) = fb.vector(sheet, 2) {
                for j in 0..sn {
                    if let Some((index, rect)) =
                        fb.indirect(sat + 4 * j).and_then(|s| sprite(&fb, s))
                    {
                        map.insert(index, rect);
                    }
                }
            }
        }
    }
    if let Some((at, n)) = fb.vector(root, 1) {
        for k in 0..n {
            let Some(anim) = fb.indirect(at + 4 * k) else {
                continue;
            };
            let Some(name) = fb.string(anim, 0) else {
                continue;
            };
            let index = fb.field(anim, 1).and_then(|o| fb.u32(o)).unwrap_or(0) as i32;
            if let Some((_, rect)) = fb
                .field(anim, 5)
                .and_then(|o| fb.indirect(o))
                .and_then(|s| sprite(&fb, s))
            {
                out.entry(name).or_default().insert(index, rect);
            }
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------ the sprites

/// The game's sprites, read from its `resources.assets` when asked for.
pub struct Sprites {
    path: PathBuf,
    places: HashMap<String, HashMap<i32, Rect>>,
    /// the atlases, by their id
    sheets: HashMap<i32, SheetImage>,
    cut: Mutex<HashMap<Rect, Option<Arc<Sprite>>>>,
}

impl Sprites {
    /// From the game file's sprite sheets and its spritesheetf.
    pub fn new(path: &Path, sheets: &[SheetImage], spritesheetf: &[u8]) -> Sprites {
        let mut by_id = HashMap::new();
        for (id, name) in ATLASES.iter().enumerate() {
            // the last sheet of that name, as the Java's files (each overwrote the one before)
            if let Some(s) = name.and_then(|n| sheets.iter().rev().find(|s| s.name == n)) {
                by_id.insert(id as i32, s.clone());
            }
        }
        Sprites {
            path: path.to_path_buf(),
            places: read_spritesheetf(spritesheetf),
            sheets: by_id,
            cut: Mutex::new(HashMap::new()),
        }
    }

    /// Where a sheet's picture is.
    pub fn rect(&self, file: &str, index: i32) -> Option<Rect> {
        self.places.get(file)?.get(&index).copied()
    }

    /// The sprite sheets found (names), for checking.
    pub fn atlases(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.sheets.values().map(|s| s.name.as_str()).collect();
        v.sort();
        v
    }

    /// An object's picture as the game draws it at rest (its first texture), if the game files have one.
    pub fn of(&self, obj: &Object) -> Option<Arc<Sprite>> {
        let (file, index) = obj.textures.first()?;
        self.cut(self.rect(file, *index)?)
    }

    /// The piece of an atlas, read from the game file (and kept for next time).
    pub fn cut(&self, r: Rect) -> Option<Arc<Sprite>> {
        if r.w <= 0 || r.h <= 0 {
            return None;
        }
        if let Some(hit) = self.cut.lock().unwrap().get(&r) {
            return hit.clone();
        }
        let got = self
            .sheets
            .get(&r.atlas)
            .and_then(|s| read_piece(&self.path, s, r).ok())
            .map(Arc::new);
        self.cut.lock().unwrap().insert(r, got.clone());
        got
    }
}

/// Reads a rectangle of a sheet from the file: only its rows, flipped (Unity keeps the bottom row first).
pub fn read_piece(path: &Path, s: &SheetImage, r: Rect) -> io::Result<Sprite> {
    let mut f = File::open(path)?;
    piece_from(&mut f, s, r)
}

/// The JDK's `div8table` (Java2D's AlphaMath): `p / a` in 0-255 terms, as Java2D builds it in fixed point.
fn div8() -> &'static [[u8; 256]; 256] {
    static T: std::sync::OnceLock<Box<[[u8; 256]; 256]>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = Box::new([[0u8; 256]; 256]);
        for i in 1..256u32 {
            let inc = ((0xffu32 << 24) + i / 2) / i;
            let mut val: u32 = 1 << 23;
            for j in 0..i {
                t[i as usize][j as usize] = (val >> 24) as u8;
                val = val.wrapping_add(inc);
            }
            for j in i..256 {
                t[i as usize][j as usize] = 255;
            }
        }
        t
    })
}

/// A pixel as the Java pup's extractor leaves it: it reads the sheet as premultiplied and draws it back, so a
/// partly see-through pixel's colour goes `c * a` (Java's float maths, rounded) then back through Java2D's divide
/// table, losing a little; a see-through pixel becomes 0. Checked against Java for every alpha and colour value.
pub fn java_round_trip(px: &mut [u8]) {
    let a = px[3];
    if a == 255 {
        return;
    }
    if a == 0 {
        px.copy_from_slice(&[0, 0, 0, 0]);
        return;
    }
    let na = a as f32 * (1.0f32 / 255.0);
    let row = &div8()[a as usize];
    for c in &mut px[..3] {
        let p = (*c as f32 * na + 0.5) as usize;
        *c = row[p.min(255)];
    }
}

pub fn piece_from<R: Read + Seek>(f: &mut R, s: &SheetImage, r: Rect) -> io::Result<Sprite> {
    let mut out = Sprite::new(r.w as u32, r.h as u32);
    let (sw, sh) = (s.width as i64, s.height as i64);
    // the columns inside the sheet
    let x0 = (r.x as i64).max(0);
    let x1 = (r.x as i64 + r.w as i64).min(sw);
    if x1 <= x0 {
        return Ok(out);
    }
    let mut row = vec![0u8; ((x1 - x0) * 4) as usize];
    for y in 0..r.h as i64 {
        let sy = r.y as i64 + y;
        if sy < 0 || sy >= sh {
            continue;
        }
        let from_bottom = sh - 1 - sy;
        f.seek(SeekFrom::Start(
            s.data_at + ((from_bottom * sw + x0) * 4) as u64,
        ))?;
        f.read_exact(&mut row)?;
        let at = ((y * r.w as i64 + (x0 - r.x as i64)) * 4) as usize;
        out.rgba[at..at + row.len()].copy_from_slice(&row);
    }
    for px in out.rgba.chunks_mut(4) {
        java_round_trip(px);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn like_the_java_extractor() {
        // (alpha, colour) -> colour, from the Java pup's own conversion
        for (a, c, want) in [
            (22u8, 122u8, 127u8),
            (138, 47, 46),
            (2, 64, 128),
            (104, 2, 2),
            (17, 8, 15),
            (254, 250, 250),
            (1, 200, 255),
            (255, 37, 37),
        ] {
            let mut px = [c, c, c, a];
            super::java_round_trip(&mut px);
            assert_eq!(px, [want, want, want, a], "alpha {a}, colour {c}");
        }
        let mut px = [9, 9, 9, 0];
        super::java_round_trip(&mut px);
        assert_eq!(px, [0, 0, 0, 0]);
    }
}
