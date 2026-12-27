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

/// A Sprite table's mask (its maskPosition, on the characters_masks atlas), if it has one.
fn mask_of(fb: &Fb, t: usize) -> Option<Rect> {
    let m = fb.field(t, 1)?;
    let r = Rect {
        x: fb.f32(m)? as i32,
        y: fb.f32(m + 4)? as i32,
        h: fb.f32(m + 8)? as i32,
        w: fb.f32(m + 12)? as i32,
        atlas: MASK_ATLAS,
    };
    (r.w > 0 && r.h > 0).then_some(r)
}

/// The characters_masks atlas's id.
pub const MASK_ATLAS: i32 = 3;

/// Every character sprite that can be dyed: its place and its mask's, by sheet name and index. As the Java's
/// `DyedLook.read`: only animated sprites on the characters atlas with a mask, the last frame listed winning.
pub fn read_masks(data: &[u8]) -> HashMap<String, HashMap<i32, (Rect, Rect)>> {
    let fb = Fb(data);
    let mut out: HashMap<String, HashMap<i32, (Rect, Rect)>> = HashMap::new();
    let Some(root) = fb.indirect(0) else {
        return out;
    };
    if let Some((at, n)) = fb.vector(root, 1) {
        for k in 0..n {
            let Some(anim) = fb.indirect(at + 4 * k) else {
                continue;
            };
            let Some(name) = fb.string(anim, 0) else {
                continue;
            };
            let index = fb.field(anim, 1).and_then(|o| fb.u32(o)).unwrap_or(0) as i32;
            let Some(t) = fb.field(anim, 5).and_then(|o| fb.indirect(o)) else {
                continue;
            };
            let (Some((_, rect)), Some(mask)) = (sprite(&fb, t), mask_of(&fb, t)) else {
                continue;
            };
            if rect.atlas == 2 {
                out.entry(name).or_default().insert(index, (rect, mask));
            }
        }
    }
    out
}

/// Recolours a sprite (the Java's `DyedLook.recolour`): where the mask's red is set the clothing texture shows,
/// shaded by the red; where its green is set, the accessory texture, shaded by the green. Pixels outside the mask keep
/// their colour; a missing texture leaves that part as it is.
pub fn recolour(src: &Sprite, mask: &Sprite, t1: Option<&Sprite>, t2: Option<&Sprite>) -> Sprite {
    let mut out = Sprite::new(src.w, src.h);
    let sample = |t: &Sprite, x: i32, y: i32| t.argb(x % t.w as i32, y % t.h as i32);
    let shade = |pixel: u32, tex: u32, strength: u32| {
        let r = ((tex >> 16) & 0xFF) * strength / 255;
        let g = ((tex >> 8) & 0xFF) * strength / 255;
        let b = (tex & 0xFF) * strength / 255;
        (pixel & 0xFF00_0000) | (r << 16) | (g << 8) | b
    };
    for y in 0..src.h as i32 {
        for x in 0..src.w as i32 {
            let mut p = src.argb(x, y);
            if (p >> 24) != 0 && x < mask.w as i32 && y < mask.h as i32 {
                let m = mask.argb(x, y); // its alpha isn't used: the red and green carry it
                let (r, g) = ((m >> 16) & 0xFF, (m >> 8) & 0xFF);
                if let (true, Some(t)) = (r > 0, t1) {
                    p = shade(p, sample(t, x, y), r);
                }
                if let (true, Some(t)) = (g > 0, t2) {
                    p = shade(p, sample(t, x, y), g);
                }
            }
            out.set_argb(x, y, p);
        }
    }
    out
}

/// A player's sprite (the Java's `LootImage.lookSprite`): the skin (else the class), dyed when they wear dyes and the
/// dyes can be drawn; the class when the skin isn't in the game files yet.
pub fn look_sprite(
    class: i32,
    skin: i32,
    tex1: i32,
    tex2: i32,
    plain: &dyn Fn(i32) -> Option<Arc<Sprite>>,
    dyed: &dyn Fn(i32, i32, i32) -> Option<Arc<Sprite>>,
) -> Option<Arc<Sprite>> {
    let ty = if skin > 0 { skin } else { class };
    if ty <= 0 {
        return None;
    }
    let mut s = if tex1 != 0 || tex2 != 0 {
        dyed(ty, tex1, tex2)
    } else {
        None
    };
    if s.is_none() {
        s = plain(ty);
    }
    if s.as_ref().is_none_or(|s| s.is_blank()) && ty != class && class > 0 {
        return look_sprite(class, 0, tex1, tex2, plain, dyed);
    }
    s
}

// ------------------------------------------------------------------------------------------------ the sprites

/// A dyed picture's key: (object, tex1, tex2).
type DyeKey = (i32, i32, i32);

/// The game's sprites, read from its `resources.assets` when asked for.
pub struct Sprites {
    path: PathBuf,
    places: HashMap<String, HashMap<i32, Rect>>,
    /// the atlases, by their id
    sheets: HashMap<i32, SheetImage>,
    cut: Mutex<HashMap<Rect, Option<Arc<Sprite>>>>,
    /// character sprites that can be dyed, with their masks
    masks: HashMap<String, HashMap<i32, (Rect, Rect)>>,
    /// dyed pictures made so far, by (object, tex1, tex2)
    dyed: Mutex<HashMap<DyeKey, Option<Arc<Sprite>>>>,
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
            masks: read_masks(spritesheetf),
            dyed: Mutex::new(HashMap::new()),
        }
    }

    /// A dye value as a tile: a 1x1 colour or a cloth pattern from a "textile{S}x{S}" sheet; none for none or unknown
    /// (the Java's `DyedLook.texture`). `dye_of` gives a dye item's own value.
    fn texture(&self, stat: i32, dye_of: &dyn Fn(i32) -> Option<i32>) -> Option<Arc<Sprite>> {
        let tex = if stat == 0 || (stat as u32 >> 24) != 0 {
            stat
        } else {
            dye_of(stat).unwrap_or(0)
        };
        if tex == 0 {
            return None;
        }
        let (size, idx) = ((tex as u32 >> 24) & 0xFF, (tex as u32 & 0xFF_FFFF) as i32);
        if size == 1 {
            let mut c = Sprite::new(1, 1);
            c.set_argb(0, 0, 0xFF00_0000 | idx as u32);
            return Some(Arc::new(c));
        }
        let t = self.cut(self.rect(&format!("textile{size}x{size}"), idx)?)?;
        (!t.is_blank()).then_some(t)
    }

    /// The object's sprite recoloured with the dyes (TEX1, TEX2 stats), unscaled; none if it can't be made, and the
    /// caller draws the plain sprite (the Java's `DyedLook.sprite`).
    pub fn dyed(
        &self,
        obj: &Object,
        type_id: i32,
        tex1: i32,
        tex2: i32,
        dye_of: &dyn Fn(i32) -> Option<i32>,
    ) -> Option<Arc<Sprite>> {
        if type_id <= 0 || (tex1 == 0 && tex2 == 0) {
            return None;
        }
        let key = (type_id, tex1, tex2);
        if let Some(hit) = self.dyed.lock().unwrap().get(&key) {
            return hit.clone();
        }
        let made = (|| {
            let (file, index) = obj.textures.first()?;
            let (at, mask_at) = *self.masks.get(file)?.get(index)?;
            let src = self.cut(at)?;
            let mask = self.cut(mask_at)?;
            if src.is_blank() {
                return None;
            }
            let used = mask.rgba.chunks(4).any(|p| p[0] != 0 || p[1] != 0);
            if !used {
                return None;
            }
            let (t1, t2) = (self.texture(tex1, dye_of), self.texture(tex2, dye_of));
            Some(Arc::new(recolour(
                &src,
                &mask,
                t1.as_deref(),
                t2.as_deref(),
            )))
        })();
        let mut cache = self.dyed.lock().unwrap();
        if cache.len() > 300 {
            cache.clear();
        }
        cache.insert(key, made.clone());
        made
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

#[cfg(test)]
mod dye_tests {
    use super::*;

    #[test]
    fn recolour_like_the_java() {
        let mut src = Sprite::new(2, 1);
        src.set_argb(0, 0, 0xFF10_2030);
        src.set_argb(1, 0, 0x8040_5060);
        let mut mask = Sprite::new(2, 1);
        mask.set_argb(0, 0, 0xFFFF_0000); // clothing, full strength
        mask.set_argb(1, 0, 0x0000_8000); // accessory, half
        let mut t1 = Sprite::new(1, 1);
        t1.set_argb(0, 0, 0xFFC8_6432);
        let mut t2 = Sprite::new(1, 1);
        t2.set_argb(0, 0, 0xFFFF_FFFF);
        let out = recolour(&src, &mask, Some(&t1), Some(&t2));
        assert_eq!(out.argb(0, 0), 0xFFC8_6432);
        assert_eq!(out.argb(1, 0), 0x8080_8080); // 255 * 128 / 255 = 128, the sprite's own alpha kept
                                                 // no texture: as it was
        assert_eq!(recolour(&src, &mask, None, None).argb(1, 0), 0x8040_5060);
    }

    #[test]
    fn a_skin_not_in_the_files_is_the_class() {
        let mut blank = Sprite::new(1, 1);
        blank.set_argb(0, 0, 0);
        let class = Arc::new({
            let mut s = Sprite::new(1, 1);
            s.set_argb(0, 0, 0xFF00_00FF);
            s
        });
        let blank = Arc::new(blank);
        let plain = |t: i32| match t {
            782 => Some(class.clone()),
            900 => Some(blank.clone()),
            _ => None,
        };
        let none = |_: i32, _: i32, _: i32| None;
        assert_eq!(
            look_sprite(782, 900, 0, 0, &plain, &none)
                .unwrap()
                .argb(0, 0),
            0xFF00_00FF
        );
        assert_eq!(
            look_sprite(782, 901, 5, 0, &plain, &none)
                .unwrap()
                .argb(0, 0),
            0xFF00_00FF
        );
        assert!(look_sprite(-1, 0, 0, 0, &plain, &none).is_none());
    }
}
