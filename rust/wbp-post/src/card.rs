//! The pictures that go with a bag post: the items' card (loot.png), the bag (bag.png) and its small icon
//! (bagicon.png). Port of the pup's `LootImage` and the bits of `Cute` it draws with (the default look: Nunito, the
//! pink card with paw prints).
//!
//! Sprites are drawn the game's way, exactly as the Java does (checked pixel for pixel): scaled up in whole-number
//! steps, then a 1-pixel black outline. The rest (rounded shapes, text) is drawn with the same sizes, places and
//! colours; anti-aliased edges can differ a little from Java's.

use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, OutlineCurve, ScaleFont};
use tiny_skia::{
    Color, FillRule, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform,
};
use wbp_core::enchant::Rarity as Enchant;
use wbp_items::{Rarity, Sprite};

use crate::message::PostItem;

// ------------------------------------------------------------------------------------------------ colours (Cute)

const BG: u32 = 0xFFF4F7;
const CARD_EDGE: u32 = 0xF8D7E3;
const SHADOW: u32 = 0xF2C9D8;
const MUTED: u32 = 0xA8909F;
const PINK: u32 = 0xFF9EBB;
const WHITE: u32 = 0xFFFFFF;
const PAW_SOFT: u32 = 0xFFC2D4;
const CARD_PAW: u32 = 0xFFD9E5;

/// The colour of an enchantment rarity (the Java's `Enchant`).
pub fn enchant_color(e: Enchant) -> u32 {
    match e {
        Enchant::None => 0xC9BBC3,
        Enchant::Uncommon => 0x4FC46A,
        Enchant::Rare => 0x4D9BFF,
        Enchant::Legendary => 0xB063FF,
        Enchant::Divine => 0xF0B10A,
    }
}

/// Java's `Cute.mix`: each channel `a + (b - a) * t`, cut towards zero.
pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as f64;
    let one = |s: u32| (ch(a, s) + (ch(b, s) - ch(a, s)) * t) as i32 as u32;
    one(16) << 16 | one(8) << 8 | one(0)
}

fn paint(rgb: u32, alpha: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
        alpha,
    ));
    p.anti_alias = true;
    p
}

// ------------------------------------------------------------------------------------------------ shapes

/// Java's control-point factor for a quarter ellipse.
const K: f32 = 0.552_284_8;

/// A rounded rectangle as Java's `RoundRectangle2D(x, y, w, h, arcW, arcH)` (the arcs are corner diameters).
fn round_rect(x: f32, y: f32, w: f32, h: f32, arc: f32) -> Option<Path> {
    let r = (arc / 2.0).min(w / 2.0).min(h / 2.0).max(0.0);
    let c = r * K;
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - r + c, y, x + w, y + r - c, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - r + c, x + w - r + c, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + r - c, y + h, x, y + h - r + c, x, y + h - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + r - c, x + r - c, y, x + r, y);
    p.close();
    p.finish()
}

/// An ellipse in the box (x, y, w, h), as Java's `Ellipse2D`.
fn ellipse(p: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32) {
    let (rx, ry) = (w / 2.0, h / 2.0);
    let (cx, cy) = (x + rx, y + ry);
    let (kx, ky) = (rx * K, ry * K);
    p.move_to(cx + rx, cy);
    p.cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
    p.cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
    p.cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
    p.cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
    p.close();
}

fn fill(
    pm: &mut Pixmap,
    path: Option<Path>,
    rgb: u32,
    alpha: u8,
    t: Transform,
    mask: Option<&Mask>,
) {
    if let Some(path) = path {
        pm.fill_path(&path, &paint(rgb, alpha), FillRule::Winding, t, mask);
    }
}

/// A little paw print: one big pad and four toe beans; (cx, cy) is the big pad's centre (`Cute.drawPaw`).
fn paw(pm: &mut Pixmap, cx: f32, cy: f32, s: f32, rgb: u32, t: Transform, mask: Option<&Mask>) {
    let mut p = PathBuilder::new();
    ellipse(&mut p, cx - s * 0.5, cy - s * 0.32, s, s * 0.78);
    ellipse(&mut p, cx - s * 0.78, cy - s * 0.86, s * 0.36, s * 0.44);
    ellipse(&mut p, cx - s * 0.42, cy - s * 1.18, s * 0.36, s * 0.44);
    ellipse(&mut p, cx + s * 0.06, cy - s * 1.18, s * 0.36, s * 0.44);
    ellipse(&mut p, cx + s * 0.42, cy - s * 0.86, s * 0.36, s * 0.44);
    fill(pm, p.finish(), rgb, 255, t, mask);
}

/// A heart in the box from (x, y), s wide (`Cute.drawHeart`).
fn heart(pm: &mut Pixmap, x: f32, y: f32, s: f32, rgb: u32) {
    let mut p = PathBuilder::new();
    p.move_to(x + s * 0.5, y + s * 0.9);
    p.cubic_to(
        x - s * 0.1,
        y + s * 0.45,
        x + s * 0.15,
        y - s * 0.05,
        x + s * 0.5,
        y + s * 0.25,
    );
    p.cubic_to(
        x + s * 0.85,
        y - s * 0.05,
        x + s * 1.1,
        y + s * 0.45,
        x + s * 0.5,
        y + s * 0.9,
    );
    p.close();
    fill(pm, p.finish(), rgb, 255, Transform::identity(), None);
}

/// Soft tilted paw prints all over a card, w by h, clipped to its rounded shape (`Cute.cardPaws`).
fn card_paws(pm: &mut Pixmap, w: u32, h: u32) {
    let mut clip = Mask::new(pm.width(), pm.height()).unwrap();
    if let Some(shape) = round_rect(0.0, 0.0, w as f32, h as f32, 28.0) {
        clip.fill_path(&shape, FillRule::Winding, true, Transform::identity());
    }
    let mut row = 0;
    let mut y = -10;
    while y < h as i32 + 30 {
        let mut x = (row % 2) * 26 - 10;
        while x < w as i32 + 30 {
            let deg = if row % 2 == 0 { -18.0 } else { 18.0 };
            let t = Transform::from_rotate_at(deg, x as f32, y as f32);
            paw(pm, x as f32, y as f32, 9.0, CARD_PAW, t, Some(&clip));
            x += 52;
        }
        y += 38;
        row += 1;
    }
}

/// The card everything sits on: the pink background, its paws, its edge and two corner paws.
fn card(w: u32, h: u32) -> Pixmap {
    let mut pm = Pixmap::new(w, h).unwrap();
    let id = Transform::identity();
    fill(
        &mut pm,
        round_rect(0.0, 0.0, w as f32, h as f32, 28.0),
        BG,
        255,
        id,
        None,
    );
    card_paws(&mut pm, w, h);
    if let Some(edge) = round_rect(1.0, 1.0, w as f32 - 2.0, h as f32 - 2.0, 28.0) {
        let s = Stroke {
            width: 2.0,
            ..Default::default()
        };
        pm.stroke_path(&edge, &paint(CARD_EDGE, 255), &s, id, None);
    }
    paw(&mut pm, w as f32 - 9.0, 13.0, 5.0, PAW_SOFT, id, None);
    paw(&mut pm, 8.0, h as f32 - 6.0, 5.0, PAW_SOFT, id, None);
    pm
}

// ------------------------------------------------------------------------------------------------ text

fn font_bold() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| {
        FontRef::try_from_slice(include_bytes!(
            "../../../src/main/resources/whitebag/fonts/Nunito_700Bold.ttf"
        ))
        .unwrap()
    })
}

fn font_heavy() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| {
        FontRef::try_from_slice(include_bytes!(
            "../../../src/main/resources/whitebag/fonts/Nunito_800ExtraBold.ttf"
        ))
        .unwrap()
    })
}

/// The pup's bold font at a size (`Cute.font(BOLD, size)`: Nunito Bold, extra bold from 18).
fn font(size: f32) -> &'static FontRef<'static> {
    if size >= 18.0 {
        font_heavy()
    } else {
        font_bold()
    }
}

/// The scale for a font size, where the size is the em in pixels as in Java (ab_glyph's `pt_to_px_scale` assumes
/// 96 dpi, which would make everything a third bigger).
fn scale(f: &FontRef, size: f32) -> ab_glyph::PxScale {
    let s = size * f.height_unscaled() / f.units_per_em().unwrap_or(1000.0);
    ab_glyph::PxScale { x: s, y: s }
}

/// Java's `FontMetrics` for a size: the string's width, the line's ascent and height (whole pixels, rounded up
/// as Java does).
struct Metrics {
    ascent: i32,
    height: i32,
}

fn metrics(size: f32) -> Metrics {
    let f = font(size);
    let s = f.as_scaled(scale(f, size));
    let up = |v: f32| (0.95 + v) as i32;
    let ascent = up(s.ascent());
    let descent = up(-s.descent());
    let leading = up(-s.descent() + s.line_gap()) - descent;
    Metrics {
        ascent,
        height: ascent + descent + leading,
    }
}

fn string_width(text: &str, size: f32) -> i32 {
    let f = font(size);
    let s = f.as_scaled(scale(f, size));
    let w: f32 = text.chars().map(|c| s.h_advance(f.glyph_id(c))).sum();
    (w + 0.5) as i32
}

/// Text with its baseline starting at (x, y).
fn text(pm: &mut Pixmap, s: &str, x: f32, y: f32, size: f32, rgb: u32) {
    let f = font(size);
    let sf = f.as_scaled(scale(f, size));
    let mut pen = x;
    let mut p = PathBuilder::new();
    // Java's font size is the em: font units to pixels
    let k = size / f.units_per_em().unwrap_or(1000.0);
    for c in s.chars() {
        let g = f.glyph_id(c);
        if let Some(outline) = f.outline(g) {
            // font units, y up: to pixels, y down
            let pt = |q: ab_glyph::Point| (pen + q.x * k, y - q.y * k);
            let mut last: Option<(f32, f32)> = None;
            for curve in &outline.curves {
                let (a, end) = match curve {
                    OutlineCurve::Line(a, b) => (*a, *b),
                    OutlineCurve::Quad(a, _, c) => (*a, *c),
                    OutlineCurve::Cubic(a, _, _, d) => (*a, *d),
                };
                let start = pt(a);
                if last != Some(start) {
                    if last.is_some() {
                        p.close();
                    }
                    p.move_to(start.0, start.1);
                }
                match curve {
                    OutlineCurve::Line(_, b) => {
                        let b = pt(*b);
                        p.line_to(b.0, b.1);
                    }
                    OutlineCurve::Quad(_, b, c) => {
                        let (b, c) = (pt(*b), pt(*c));
                        p.quad_to(b.0, b.1, c.0, c.1);
                    }
                    OutlineCurve::Cubic(_, b, c, d) => {
                        let (b, c, d) = (pt(*b), pt(*c), pt(*d));
                        p.cubic_to(b.0, b.1, c.0, c.1, d.0, d.1);
                    }
                }
                last = Some(pt(end));
            }
            if last.is_some() {
                p.close();
            }
        }
        pen += sf.h_advance(g);
    }
    fill(pm, p.finish(), rgb, 255, Transform::identity(), None);
}

// ------------------------------------------------------------------------------------------------ sprites, the game's way

/// A sprite in whole-number blocks of `k`, then a 1-pixel black outline around it (diagonals too), so the outline
/// is one screen pixel thick (the Java's `thinOutlined`, 2.34.24).
pub fn thin_outlined(src: &Sprite, k: u32) -> Sprite {
    let k = k.max(1) as i32;
    let (sw, sh) = (src.w as i32 * k, src.h as i32 * k);
    let at = |x: i32, y: i32| -> u32 {
        if x < 0 || y < 0 || x >= sw || y >= sh {
            0
        } else {
            src.argb(x / k, y / k)
        }
    };
    let (w, h) = (sw + 2, sh + 2);
    let mut out = Sprite::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = (x - 1, y - 1);
            let c = at(sx, sy);
            if c >> 24 > 0 {
                out.set_argb(x, y, c);
                continue;
            }
            let edge = (-1..=1).any(|dy| {
                (-1..=1).any(|dx| (dx != 0 || dy != 0) && at(sx + dx, sy + dy) >> 24 > 0)
            });
            if edge {
                out.set_argb(x, y, 0xFF00_0000);
            }
        }
    }
    out
}

/// A sprite for a picture `fit` pixels across: the step is from the whole sprite cell (so every item is drawn at
/// the same scale), then trimmed to what's in it and outlined (the Java's `gameIcon` without a glow). None for a
/// blank sprite.
pub fn game_icon(src: &Sprite, fit: u32) -> Option<Sprite> {
    if src.is_blank() {
        return None;
    }
    let k = ((fit as i32 - 2) / src.w.max(src.h) as i32).max(1) as u32;
    let (mut x0, mut y0, mut x1, mut y1) = (src.w, src.h, 0, 0);
    for y in 0..src.h {
        for x in 0..src.w {
            if src.argb(x as i32, y as i32) >> 24 > 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    let mut body = Sprite::new(x1 - x0 + 1, y1 - y0 + 1);
    for y in 0..body.h {
        for x in 0..body.w {
            body.set_argb(
                x as i32,
                y as i32,
                src.argb((x0 + x) as i32, (y0 + y) as i32),
            );
        }
    }
    Some(thin_outlined(&body, k))
}

/// A box blur of radius `r` on premultiplied pixels (Java's 9x9 `ConvolveOp` for r = 4): edge pixels within `r` of
/// the border are left as they were (EDGE_NO_OP).
fn box_blur(pm: &[[f32; 4]], w: usize, h: usize, r: usize) -> Vec<[f32; 4]> {
    let mut out = pm.to_vec();
    let k = ((2 * r + 1) * (2 * r + 1)) as f32;
    for y in r..h.saturating_sub(r) {
        for x in r..w.saturating_sub(r) {
            let mut sum = [0f32; 4];
            for yy in y - r..=y + r {
                for xx in x - r..=x + r {
                    let p = pm[yy * w + xx];
                    for c in 0..4 {
                        sum[c] += p[c];
                    }
                }
            }
            out[y * w + x] = sum.map(|v| (v / k).round().clamp(0.0, 255.0));
        }
    }
    out
}

/// A sprite made the game's way with a soft glow in a colour around it (the Java's `gameIcon` with a glow, for
/// enchanted gear on death cards): 10 pixels of room, the shape in the colour blurred twice, drawn twice under it.
pub fn game_icon_glow(src: &Sprite, fit: u32, glow: u32) -> Option<Sprite> {
    let body = game_icon(src, fit)?;
    let pad = 10usize;
    let (w, h) = (body.w as usize + pad * 2, body.h as usize + pad * 2);
    let mut mask = vec![[0f32; 4]; w * h];
    let (r, g, b) = ((glow >> 16) & 255, (glow >> 8) & 255, glow & 255);
    for y in 0..body.h as usize {
        for x in 0..body.w as usize {
            if body.argb(x as i32, y as i32) >> 24 > 0 {
                mask[(y + pad) * w + x + pad] = [r as f32, g as f32, b as f32, 255.0];
            }
        }
    }
    let blurred = box_blur(&box_blur(&mask, w, h, 4), w, h, 4);
    let mut out = Pixmap::new(w as u32, h as u32)?;
    let mut glow_pm = Pixmap::new(w as u32, h as u32)?;
    for (k, p) in blurred.iter().enumerate() {
        let a = p[3] as u8;
        let c = |v: f32| (v as u8).min(a);
        glow_pm.pixels_mut()[k] =
            tiny_skia::PremultipliedColorU8::from_rgba(c(p[0]), c(p[1]), c(p[2]), a).unwrap();
    }
    // twice: a stronger glow, like the game's
    for _ in 0..2 {
        out.draw_pixmap(
            0,
            0,
            glow_pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    draw_sprite(&mut out, &body, pad as i32, pad as i32);
    let mut s = Sprite::new(w as u32, h as u32);
    for (k, p) in out.pixels().iter().enumerate() {
        let c = p.demultiply();
        s.rgba[k * 4..k * 4 + 4].copy_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Some(s)
}

/// Draws a sprite with its top left at (x, y), as Java's `drawImage` (blended over what's there).
fn draw_sprite(pm: &mut Pixmap, s: &Sprite, x: i32, y: i32) {
    let Some(mut img) = Pixmap::new(s.w, s.h) else {
        return;
    };
    for (k, px) in s.rgba.chunks(4).enumerate() {
        let c = tiny_skia::ColorU8::from_rgba(px[0], px[1], px[2], px[3]).premultiply();
        img.pixels_mut()[k] = c;
    }
    pm.draw_pixmap(
        x,
        y,
        img.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

// ------------------------------------------------------------------------------------------------ the pictures

const SLOT: i32 = 88;
const GAP: i32 = 16;
const PAD: i32 = 20;
const PER_ROW: i32 = 4;

/// One item for the card: what the post says about it, and its sprite.
pub struct CardItem<'a> {
    pub item: &'a PostItem,
    /// the badge's colour group
    pub rarity: Rarity,
    pub sprite: Option<&'a Sprite>,
}

/// A small rounded label: a white rim, the colour, white text (the enchantment tag and the tier badge).
#[allow(clippy::too_many_arguments)]
fn pill(
    pm: &mut Pixmap,
    label: &str,
    rgb: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    size: f32,
    text_dx: i32,
) {
    let id = Transform::identity();
    fill(
        pm,
        round_rect(
            (x - 2) as f32,
            (y - 2) as f32,
            (w + 4) as f32,
            (h + 4) as f32,
            (h + 4) as f32,
        ),
        WHITE,
        255,
        id,
        None,
    );
    fill(
        pm,
        round_rect(x as f32, y as f32, w as f32, h as f32, h as f32),
        rgb,
        255,
        id,
        None,
    );
    let m = metrics(size);
    text(
        pm,
        label,
        (x + text_dx) as f32,
        (y + (h - m.height) / 2 + m.ascent) as f32,
        size,
        WHITE,
    );
}

/// One slot of the card (`LootImage.drawSlot`).
fn slot(pm: &mut Pixmap, x: i32, y: i32, c: &CardItem, icon: Option<&Sprite>) {
    let id = Transform::identity();
    let accent = c.rarity.rgb();
    let ench = c.item.enchant;
    let (xf, yf, s) = (x as f32, y as f32, SLOT as f32);
    if ench != Enchant::None {
        // the game gives enchanted items a glow in their rarity's colour
        for r in [7, 5, 3, 1] {
            let r = r as f32;
            fill(
                pm,
                round_rect(xf - r, yf - r, s + 2.0 * r, s + 2.0 * r, 22.0 + 2.0 * r),
                enchant_color(ench),
                34,
                id,
                None,
            );
        }
    }
    fill(
        pm,
        round_rect(xf, yf + 3.0, s, s, 22.0),
        SHADOW,
        255,
        id,
        None,
    );
    fill(
        pm,
        round_rect(xf, yf, s, s, 22.0),
        mix(WHITE, accent, 0.16),
        255,
        id,
        None,
    );
    if let Some(edge) = round_rect(xf + 1.5, yf + 1.5, s - 3.0, s - 3.0, 20.0) {
        let border = if ench != Enchant::None {
            enchant_color(ench)
        } else {
            accent
        };
        pm.stroke_path(
            &edge,
            &paint(border, 255),
            &Stroke {
                width: 3.0,
                ..Default::default()
            },
            id,
            None,
        );
    }
    paw(
        pm,
        xf + 13.0,
        yf + s - 11.0,
        7.0,
        mix(accent, WHITE, 0.45),
        id,
        None,
    );
    // shine
    fill(
        pm,
        round_rect(xf + 8.0, yf + 7.0, s - 34.0, 7.0, 7.0),
        WHITE,
        150,
        id,
        None,
    );
    match icon {
        Some(i) => draw_sprite(
            pm,
            i,
            x + (SLOT - i.w as i32) / 2,
            y + (SLOT - i.h as i32) / 2 - 2,
        ),
        None => {
            let m = metrics(30.0);
            let w = string_width("?", 30.0);
            text(
                pm,
                "?",
                (x + (SLOT - w) / 2) as f32,
                (y + (SLOT - m.height) / 2 + m.ascent) as f32,
                30.0,
                MUTED,
            );
        }
    }
    if ench != Enchant::None {
        // the rarity's name on the top edge
        let w = string_width(ench.label(), 11.0) + 12;
        pill(
            pm,
            ench.label(),
            enchant_color(ench),
            x - 4,
            y - 7,
            w,
            18,
            11.0,
            6,
        );
    }
    let badge = &c.item.badge;
    if !badge.is_empty() {
        let (bw, bh) = (string_width(badge, 13.0) + 16, 22);
        pill(
            pm,
            badge,
            accent,
            x + SLOT - bw + 6,
            y + SLOT - bh + 6,
            bw,
            bh,
            13.0,
            8,
        );
        if badge == "UT" || badge == "ST" || c.rarity == Rarity::Legendary {
            heart(
                pm,
                (x + SLOT - 17) as f32,
                (y + 7) as f32,
                11.0,
                mix(accent, WHITE, 0.15),
            );
        }
    }
}

fn png(pm: &Pixmap) -> Option<Vec<u8>> {
    pm.encode_png().ok()
}

/// The items' card (loot.png): a row of slots per 4 items, each with its sprite, tier badge and rarity tag. None
/// when no item has a sprite (the post is then text only), as the Java.
pub fn loot_png(items: &[CardItem]) -> Option<Vec<u8>> {
    if items.is_empty() {
        return None;
    }
    let icons: Vec<Option<Sprite>> = items
        .iter()
        .map(|c| c.sprite.and_then(|s| game_icon(s, (SLOT - 32) as u32)))
        .collect();
    if icons.iter().all(Option::is_none) {
        return None;
    }
    let n = items.len() as i32;
    let cols = n.min(PER_ROW);
    let rows = (n + PER_ROW - 1) / PER_ROW;
    let w = PAD * 2 + cols * SLOT + (cols - 1) * GAP;
    let h = PAD * 2 + rows * SLOT + (rows - 1) * GAP;
    let mut pm = card(w as u32, h as u32);
    for (k, c) in items.iter().enumerate() {
        let k = k as i32;
        let x = PAD + (k % PER_ROW) * (SLOT + GAP);
        let y = PAD + (k / PER_ROW) * (SLOT + GAP);
        slot(&mut pm, x, y, c, icons[k as usize].as_ref());
    }
    png(&pm)
}

/// A slim death card (death.png): the character, then its equipment like a bag card; enchanted gear glows in its
/// enchantment's colour. None when there are no pictures at all.
pub fn death_png(class: Option<&Sprite>, gear: &[CardItem]) -> Option<Vec<u8>> {
    let who = class.and_then(|s| game_icon(s, SLOT as u32));
    let icons: Vec<Option<Sprite>> = gear
        .iter()
        .map(|c| {
            c.sprite.and_then(|s| match c.item.enchant {
                Enchant::None => game_icon(s, (SLOT - 32) as u32),
                e => game_icon_glow(s, (SLOT - 32) as u32, enchant_color(e)),
            })
        })
        .collect();
    if who.is_none() && icons.iter().all(Option::is_none) {
        return None;
    }
    let n = gear.len() as i32;
    let lead = if who.is_some() { SLOT + GAP } else { 0 };
    let mut w = PAD * 2 + lead + n * SLOT + (n - 1).max(0) * GAP;
    let h = PAD * 2 + SLOT;
    if n == 0 {
        w = PAD * 2 + SLOT;
    }
    let mut pm = card(w as u32, h as u32);
    if let Some(c) = &who {
        draw_sprite(
            &mut pm,
            c,
            PAD + (SLOT - c.w as i32) / 2,
            PAD + (SLOT - c.h as i32) / 2,
        );
    }
    for (k, c) in gear.iter().enumerate() {
        slot(
            &mut pm,
            PAD + lead + k as i32 * (SLOT + GAP),
            PAD,
            c,
            icons[k].as_ref(),
        );
    }
    png(&pm)
}

/// The bag for the post's thumbnail (bag.png): its sprite with a paw and a heart. None without a sprite.
pub fn bag_png(bag: Option<&Sprite>) -> Option<Vec<u8>> {
    let icon = game_icon(bag?, 96)?;
    let mut pm = Pixmap::new(112, 112)?;
    draw_sprite(
        &mut pm,
        &icon,
        (112 - icon.w as i32) / 2,
        (112 - icon.h as i32) / 2 + 2,
    );
    paw(
        &mut pm,
        100.0,
        102.0,
        8.0,
        PINK,
        Transform::identity(),
        None,
    );
    heart(&mut pm, 96.0, 8.0, 13.0, PINK);
    png(&pm)
}

/// The small bag in front of its name (bagicon.png). None without a sprite.
pub fn bag_icon_png(bag: Option<&Sprite>) -> Option<Vec<u8>> {
    let icon = game_icon(bag?, 44)?;
    let mut pm = Pixmap::new(64, 64)?;
    draw_sprite(
        &mut pm,
        &icon,
        (64 - icon.w as i32) / 2,
        (64 - icon.h as i32) / 2,
    );
    png(&pm)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Java test's made-up 8x8 sprite: a red 4x4 square in the middle.
    fn square() -> Sprite {
        let mut s = Sprite::new(8, 8);
        for y in 2..6 {
            for x in 2..6 {
                s.set_argb(x, y, 0xFFE5_3935);
            }
        }
        s
    }

    #[test]
    fn sharp_pictures() {
        // the pup's own test (sharpPictures, 2.34.24-2.34.26)
        let t = thin_outlined(&square(), 3);
        assert_eq!((t.w, t.h), (26, 26), "scaled 3x with a 1px border");
        assert_eq!(
            t.argb(1 + 4 * 3, 1 + 4 * 3),
            0xFFE5_3935,
            "the inside keeps its colour"
        );
        assert_eq!(
            t.argb(1 + 2 * 3 - 1, 1 + 4 * 3),
            0xFF00_0000,
            "a 1px black outline at the edge"
        );
        assert_eq!(
            t.argb(1 + 2 * 3 - 1, 1 + 2 * 3 - 1),
            0xFF00_0000,
            "the outline wraps the corners too"
        );
        assert_eq!(
            t.argb(1 + 2 * 3 - 2, 1 + 4 * 3) >> 24,
            0,
            "nothing past the outline"
        );
        let icon = game_icon(&square(), 56).unwrap();
        assert_eq!(
            icon.w,
            4 * 6 + 2,
            "post icons scale by the whole sprite cell: 6x for an 8x8 cell in a 56px box"
        );
    }

    #[test]
    fn text_measures_like_java() {
        // Java's FontMetrics for the pup's bold font (Nunito Bold, extra bold at 30), as measured from the jar
        for (size, legendary, ut, q, ascent, height) in [
            (11.0, 54, 15, 5, 12, 16),
            (13.0, 64, 18, 6, 14, 19),
            (30.0, 150, 41, 14, 31, 42),
        ] {
            let m = metrics(size);
            assert_eq!(
                (
                    string_width("Legendary", size),
                    string_width("UT", size),
                    string_width("?", size),
                    m.ascent,
                    m.height
                ),
                (legendary, ut, q, ascent, height),
                "size {size}"
            );
        }
    }

    #[test]
    fn mixing() {
        assert_eq!(mix(0xFFFFFF, 0xB98CFF, 0.16), 0xF3ECFF); // 255 - 70 * 0.16 = 243.8, cut to 243
        assert_eq!(mix(0xB98CFF, 0xFFFFFF, 0.45), 0xD8BFFF);
    }
}

// ------------------------------------------------------------------------------------------------ a fight's board

/// The board for the picture: all of it, or the top 10 plus you if you placed lower (Java 2.34.77,
/// `pictureBoard`), with each row's place on the whole board and, when cut down, how many fought (named players).
#[derive(Debug, Clone)]
pub struct PictureBoard {
    pub board: wbp_core::dps::Board,
    pub places: Vec<usize>,
    pub all: Option<usize>,
}

pub fn picture_board(b: &wbp_core::dps::Board, top10: bool) -> PictureBoard {
    let named: Vec<usize> = (0..b.rows.len())
        .filter(|i| b.rows[*i].name != wbp_core::dps::UNKNOWN)
        .collect();
    let mut keep: Vec<usize> = (0..b.rows.len()).collect();
    let mut all = None;
    if top10 && b.rows.len() > 10 {
        keep = (0..10)
            .chain((10..b.rows.len()).filter(|i| b.rows[*i].you))
            .collect();
        all = Some(named.len());
    }
    let keep: Vec<usize> = keep
        .into_iter()
        .filter(|i| b.rows[*i].name != wbp_core::dps::UNKNOWN)
        .collect();
    let mut board = b.clone();
    board.rows = keep.iter().map(|i| b.rows[*i].clone()).collect();
    let places = keep
        .iter()
        .map(|i| named.iter().position(|n| n == i).unwrap_or(*i) + 1)
        .collect();
    PictureBoard { board, places, all }
}

/// "1,234,567"
fn grouped(n: i64) -> String {
    let d = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (k, c) in d.chars().enumerate() {
        if k > 0 && (d.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

fn mins(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A fight's whole board as one picture to share (Java 2.34.76, `ShareImage`): the title, how it went, and every
/// player with their place, class, damage, share and DPS, then where and when it was at the bottom. `icons` is each
/// row's class picture (as they looked); `all` how many fought, for a Top 10 picture ("Top 10 of 14"). Drawn twice
/// the size, for a sharp picture.
pub fn fight_png(pb: &PictureBoard, icons: &[Option<Sprite>], footer: &str) -> Option<Vec<u8>> {
    let (b, all) = (&pb.board, pb.all);
    const K: f32 = 2.0;
    const W: f32 = 760.0;
    const ROW: f32 = 46.0;
    let rows: Vec<&wbp_core::dps::Row> = b
        .rows
        .iter()
        .filter(|r| r.name != wbp_core::dps::UNKNOWN)
        .collect();
    let head = 92.0;
    let h = head + rows.len() as f32 * ROW + 56.0;
    let mut pm = card((W * K) as u32, (h * K) as u32);
    let id = Transform::identity();
    let t = |pm: &mut Pixmap, s: &str, x: f32, y: f32, size: f32, rgb: u32| {
        text(pm, s, x * K, y * K, size * K, rgb)
    };
    let width = |s: &str, size: f32| string_width(s, size * K) as f32 / K;
    // the title and how it went
    t(&mut pm, &b.title, 28.0, 46.0, 24.0, 0x4A3A4F);
    let named = all.unwrap_or(rows.len());
    let how = format!(
        "{} in {} · {} player{} · {} damage",
        if b.killed { "Killed" } else { "Not killed" },
        mins(b.seconds),
        named,
        if named == 1 { "" } else { "s" },
        grouped(b.total)
    );
    t(&mut pm, &how, 28.0, 70.0, 13.0, MUTED);
    let top = rows.iter().map(|r| r.dps).fold(0.0, f64::max).max(1.0);
    for (i, r) in rows.iter().enumerate() {
        let y = head + i as f32 * ROW;
        let place = pb.places.get(i).copied().unwrap_or(i + 1);
        let back = if r.you { 0xFFE3EC } else { 0xFFFFFF };
        fill(
            &mut pm,
            round_rect(20.0 * K, y * K, (W - 40.0) * K, (ROW - 6.0) * K, 14.0 * K),
            back,
            255,
            id,
            None,
        );
        // the share of the damage, as a soft bar behind the row
        let bar = ((W - 40.0) * (r.dps / top) as f32).max(14.0);
        fill(
            &mut pm,
            round_rect(20.0 * K, y * K, bar * K, (ROW - 6.0) * K, 14.0 * K),
            PINK,
            46,
            id,
            None,
        );
        let medal = match place {
            1 => 0xF0B10A,
            2 => 0xB9C2CC,
            3 => 0xD9925B,
            _ => 0xE9DCE4,
        };
        let mut c = PathBuilder::new();
        ellipse(&mut c, 30.0 * K, (y + 7.0) * K, 26.0 * K, 26.0 * K);
        fill(&mut pm, c.finish(), medal, 255, id, None);
        let n = place.to_string();
        t(
            &mut pm,
            &n,
            43.0 - width(&n, 13.0) / 2.0,
            y + 25.0,
            13.0,
            if place <= 3 { WHITE } else { 0x6E5A6B },
        );
        if let Some(Some(s)) = icons.get(i) {
            if let Some(icon) = game_icon(s, (32.0 * K) as u32) {
                draw_sprite(&mut pm, &icon, (66.0 * K) as i32, ((y + 4.0) * K) as i32);
            }
        }
        let name = if r.died {
            format!("{}  (died)", r.name)
        } else {
            r.name.clone()
        };
        t(
            &mut pm,
            &name,
            108.0,
            y + 26.0,
            15.0,
            if r.you { 0xD9467A } else { 0x4A3A4F },
        );
        let dps = format!("{} DPS", grouped(r.dps.round() as i64));
        let right = W - 36.0;
        t(
            &mut pm,
            &dps,
            right - width(&dps, 15.0),
            y + 26.0,
            15.0,
            0x4A3A4F,
        );
        let dmg = format!("{} · {:.1}%", grouped(r.damage), r.percent);
        t(
            &mut pm,
            &dmg,
            right - 150.0 - width(&dmg, 13.0),
            y + 26.0,
            13.0,
            MUTED,
        );
    }
    let foot = match all {
        Some(n) if n > rows.len() => format!("Top 10 of {n} · {footer}"),
        _ => footer.to_string(),
    };
    t(&mut pm, &foot, 32.0, h - 24.0, 13.0, MUTED);
    png(&pm)
}

#[cfg(test)]
mod fight_tests {
    use super::*;

    #[test]
    fn a_board_picture_and_its_top_10() {
        let row = |name: &str, you: bool, dps: f64| wbp_core::dps::Row {
            name: name.into(),
            you,
            damage: (dps * 30.0) as i64,
            percent: 10.0,
            dps,
            class_type: -1,
            ..Default::default()
        };
        let mut b = wbp_core::dps::Board {
            title: "Oryx the Mad God 3".into(),
            seconds: 95.0,
            killed: true,
            total: 1_234_567,
            ..Default::default()
        };
        for k in 0..14 {
            b.rows
                .push(row(&format!("P{k}"), k == 12, 1000.0 - k as f64 * 50.0));
        }
        let c = picture_board(&b, true);
        assert_eq!(c.board.rows.len(), 11, "the top 10 and you");
        assert_eq!(c.all, Some(14));
        assert!(c.board.rows[10].you);
        assert_eq!(c.places[10], 13);
        assert_eq!(picture_board(&b, false).board.rows.len(), 14);
        let png = fight_png(&c, &[], "O3 · 25 Dec 2026, 4:31 PM · White Bag Puppy V1").unwrap();
        assert_eq!(&png[1..4], b"PNG");
        if let Ok(f) = std::env::var("WBP_FIGHT_PNG") {
            let _ = std::fs::write(f, &png);
        }
        assert_eq!(grouped(1234567), "1,234,567");
        assert_eq!(mins(95.4), "1:35");
    }
}

/// One dungeon on a shared collection picture: its name, how many of its items you have, of how many, and the
/// pictures of the ones you have.
pub struct CollectionRow {
    pub place: String,
    pub have: usize,
    pub of: usize,
    pub icons: Vec<Option<Sprite>>,
}

/// A picture of your collection for Discord (Java `BookPage.sharePng`): the total with a bar, then each dungeon
/// with a bar and what you've found. `what` is "collection" or "shiny collection".
pub fn collection_png(
    who: &str,
    what: &str,
    found: usize,
    total: usize,
    rows: &[CollectionRow],
) -> Option<Vec<u8>> {
    const K: f32 = 2.0;
    const W: f32 = 640.0;
    const PAD: f32 = 24.0;
    const ICON: f32 = 30.0;
    const PER: usize = 16;
    let mut h = PAD + 34.0 + 22.0 + 24.0 + 16.0;
    for r in rows {
        h += 22.0 + 12.0 + if r.icons.is_empty() { 0.0 } else { ICON + 6.0 } + 14.0;
    }
    h += PAD - 10.0;
    let mut pm = card((W * K) as u32, (h * K) as u32);
    let id = Transform::identity();
    let t = |pm: &mut Pixmap, s: &str, x: f32, y: f32, size: f32, rgb: u32| {
        text(pm, s, x * K, y * K, size * K, rgb)
    };
    let width = |s: &str, size: f32| string_width(s, size * K) as f32 / K;
    let bar = |pm: &mut Pixmap, x: f32, y: f32, w: f32, bh: f32, f: f64| {
        fill(
            pm,
            round_rect(x * K, y * K, w * K, bh * K, bh * K),
            0xF3E6EE,
            255,
            id,
            None,
        );
        let fw = (w as f64 * f.clamp(0.0, 1.0)).round() as f32;
        if fw > 0.0 {
            fill(
                pm,
                round_rect(x * K, y * K, fw.max(bh) * K, bh * K, bh * K),
                PINK,
                255,
                id,
                None,
            );
        }
    };
    let ink = 0x4A3A4F;
    let mut y = PAD;
    let title = if who.is_empty() {
        format!("My {what}")
    } else {
        format!("{who}'s {what}")
    };
    t(&mut pm, &title, PAD, y + 24.0, 24.0, ink);
    y += 34.0;
    let line = if what.starts_with("shiny") {
        format!(
            "{} of {} shiny items found",
            grouped(found as i64),
            grouped(total as i64)
        )
    } else {
        format!(
            "{} of {} UT and ST items found",
            grouped(found as i64),
            grouped(total as i64)
        )
    };
    t(&mut pm, &line, PAD, y + 15.0, 15.0, ink);
    y += 22.0;
    bar(
        &mut pm,
        PAD,
        y,
        W - PAD * 2.0,
        14.0,
        found as f64 / total.max(1) as f64,
    );
    y += 24.0 + 16.0;
    for r in rows {
        t(&mut pm, &r.place, PAD, y + 15.0, 15.0, ink);
        let n = format!("{} / {}", r.have, r.of);
        t(&mut pm, &n, W - PAD - width(&n, 15.0), y + 15.0, 15.0, ink);
        y += 22.0;
        bar(
            &mut pm,
            PAD,
            y,
            W - PAD * 2.0,
            8.0,
            r.have as f64 / r.of.max(1) as f64,
        );
        y += 12.0;
        if !r.icons.is_empty() {
            y += 4.0;
            let mut x = PAD;
            for icon in r.icons.iter().take(PER) {
                fill(
                    &mut pm,
                    round_rect(x * K, y * K, ICON * K, ICON * K, 8.0 * K),
                    WHITE,
                    255,
                    id,
                    None,
                );
                if let Some(s) = icon.as_ref().and_then(|s| game_icon(s, (24.0 * K) as u32)) {
                    let (ox, oy) = ((ICON * K - s.w as f32) / 2.0, (ICON * K - s.h as f32) / 2.0);
                    draw_sprite(&mut pm, &s, (x * K + ox) as i32, (y * K + oy) as i32);
                }
                x += ICON + 4.0;
            }
            if r.icons.len() > PER {
                t(
                    &mut pm,
                    &format!("+{}", r.icons.len() - PER),
                    x + 2.0,
                    y + ICON / 2.0 + 5.0,
                    13.0,
                    MUTED,
                );
            }
            y += ICON + 2.0;
        }
        y += 14.0;
    }
    png(&pm)
}

/// A badge's medal (Java `BadgesPage.Card.medal`) at (x, y), `s` wide: a ribbon, a coin in the tier's colour with
/// a lighter ring, and its glyph (a letter, ♥, ★, a paw or a bone). Prismatic coins are a rainbow.
fn medal(pm: &mut Pixmap, x: f32, y: f32, s: f32, tier_rgb: u32, glyph: &str, prismatic: bool) {
    let id = Transform::identity();
    let c = tier_rgb;
    // ribbon
    let mut rib = PathBuilder::new();
    let pts = [
        (0.30, 0.55),
        (0.18, 1.02),
        (0.34, 0.92),
        (0.44, 1.05),
        (0.50, 0.62),
        (0.56, 1.05),
        (0.66, 0.92),
        (0.82, 1.02),
        (0.70, 0.55),
    ];
    rib.move_to(x + s * pts[0].0, y + s * pts[0].1);
    for (px, py) in &pts[1..] {
        rib.line_to(x + s * px, y + s * py);
    }
    rib.close();
    fill(pm, rib.finish(), mix(c, PINK, 0.5), 255, id, None);
    // coin
    let r = s * 0.40;
    let (cx, cy) = (x + s / 2.0, y + s * 0.42);
    let mut shadow = PathBuilder::new();
    ellipse(&mut shadow, cx - r, cy - r + 2.0, r * 2.0, r * 2.0);
    fill(pm, shadow.finish(), mix(c, 0x000000, 0.22), 255, id, None);
    let mut coin = PathBuilder::new();
    ellipse(&mut coin, cx - r, cy - r, r * 2.0, r * 2.0);
    if prismatic {
        let stops: Vec<tiny_skia::GradientStop> = [
            0xFF6FA8u32,
            0xFFB347,
            0xFFE066,
            0x7BDCB5,
            0x6EC6FF,
            0xB388FF,
        ]
        .iter()
        .enumerate()
        .map(|(i, rgb)| {
            tiny_skia::GradientStop::new(
                i as f32 / 5.0,
                Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, *rgb as u8, 255),
            )
        })
        .collect();
        if let (Some(path), Some(shader)) = (
            coin.finish(),
            tiny_skia::LinearGradient::new(
                tiny_skia::Point::from_xy(cx - r, cy - r),
                tiny_skia::Point::from_xy(cx + r, cy + r),
                stops,
                tiny_skia::SpreadMode::Pad,
                id,
            ),
        ) {
            let paint = Paint {
                shader,
                anti_alias: true,
                ..Default::default()
            };
            pm.fill_path(&path, &paint, FillRule::Winding, id, None);
        }
    } else {
        fill(pm, coin.finish(), c, 255, id, None);
    }
    // the ring
    let mut ring = PathBuilder::new();
    ellipse(
        &mut ring,
        cx - r + 4.0,
        cy - r + 4.0,
        r * 2.0 - 8.0,
        r * 2.0 - 8.0,
    );
    if let Some(p) = ring.finish() {
        let stroke = tiny_skia::Stroke {
            width: 2.0,
            ..Default::default()
        };
        pm.stroke_path(&p, &paint(mix(c, WHITE, 0.45), 255), &stroke, id, None);
    }
    let white = WHITE;
    match glyph {
        "paw" => paw(pm, cx, cy + s * 0.12, s * 0.30, white, id, None),
        "bone" => {
            let rr = s * 0.34;
            let t = Transform::from_rotate_at(-45.0, cx, cy);
            fill(
                pm,
                round_rect(
                    cx - rr * 0.75,
                    cy - rr * 0.17,
                    rr * 1.5,
                    rr * 0.34,
                    rr * 0.2,
                ),
                white,
                255,
                t,
                None,
            );
            let k = rr * 0.24;
            let mut ends = PathBuilder::new();
            for sx in [-1.0f32, 1.0] {
                for sy in [-1.0f32, 1.0] {
                    ellipse(
                        &mut ends,
                        cx + sx * rr * 0.78 - k,
                        cy + sy * rr * 0.15 - k,
                        k * 2.0,
                        k * 2.0,
                    );
                }
            }
            fill(pm, ends.finish(), white, 255, t, None);
        }
        "♥" => heart(pm, cx - s * 0.2, cy - s * 0.18, s * 0.4, white),
        "★" => {
            let mut st = PathBuilder::new();
            for k in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
                let rad = if k % 2 == 0 { s * 0.2 } else { s * 0.085 };
                let (px, py) = (cx + rad * a.cos(), cy + rad * a.sin());
                if k == 0 {
                    st.move_to(px, py);
                } else {
                    st.line_to(px, py);
                }
            }
            st.close();
            fill(pm, st.finish(), white, 255, id, None);
        }
        g => {
            let size = s * 0.36;
            text(
                pm,
                g,
                cx - string_width(g, size) as f32 / 2.0,
                cy + size * 0.36,
                size,
                white,
            );
        }
    }
}

/// The medal picture for a badge's Discord post (Java `BadgesPage.medalPng`): 120 by 128.
pub fn medal_png(tier_rgb: u32, glyph: &str, prismatic: bool) -> Option<Vec<u8>> {
    let mut pm = Pixmap::new(120, 128)?;
    medal(&mut pm, 10.0, 6.0, 100.0, tier_rgb, glyph, prismatic);
    png(&pm)
}

/// One bag in a recap picture: its sprite (or its colour, drawn when there's no sprite), a title ("Pirate Cave ·
/// 9:05 pm") and its items.
pub struct RecapBag<'a> {
    pub bag: Option<&'a Sprite>,
    pub colour: u32,
    pub title: String,
    pub items: Vec<CardItem<'a>>,
}

/// A recap page (Java `LootImage.recapPage`): each bag with its title, then its items six to a row. None when no
/// item has a picture (the recap then goes out as text).
pub fn recap_png(bags: &[RecapBag], page: usize, pages: usize) -> Option<Vec<u8>> {
    const PER: i32 = 6;
    const HEAD: i32 = 46;
    if bags.is_empty() {
        return None;
    }
    let icons: Vec<Vec<Option<Sprite>>> = bags
        .iter()
        .map(|b| {
            b.items
                .iter()
                .map(|c| c.sprite.and_then(|s| game_icon(s, (SLOT - 30) as u32)))
                .collect()
        })
        .collect();
    if icons.iter().flatten().all(Option::is_none) {
        return None;
    }
    let w = PAD * 2 + PER * SLOT + (PER - 1) * GAP;
    let mut h = PAD + 22;
    for b in bags {
        let rows = ((b.items.len() as i32 + PER - 1) / PER).max(1);
        h += HEAD + rows * (SLOT + GAP) + 8;
    }
    h += PAD - 8;
    let mut pm = card(w as u32, h as u32);
    let id = Transform::identity();
    if pages > 1 {
        let s = format!("page {page} of {pages}");
        text(
            &mut pm,
            &s,
            (w - PAD - string_width(&s, 13.0)) as f32,
            (PAD + 9) as f32,
            13.0,
            MUTED,
        );
    }
    let mut y = PAD + 22;
    for (n, b) in bags.iter().enumerate() {
        let mut tx = PAD;
        match b.bag.and_then(|s| game_icon(s, 36)) {
            Some(icon) => {
                draw_sprite(&mut pm, &icon, PAD, y + (HEAD - 8 - icon.h as i32) / 2);
                tx += icon.w as i32 + 10;
            }
            None => {
                fill(
                    &mut pm,
                    round_rect(PAD as f32, (y + 4) as f32, 30.0, 28.0, 10.0),
                    b.colour,
                    255,
                    id,
                    None,
                );
                tx += 42;
            }
        }
        let mut t = b.title.clone();
        while string_width(&t, 17.0) > w - tx - PAD && t.chars().count() > 4 {
            t = t.chars().take(t.chars().count() - 2).collect();
        }
        if t != b.title {
            t.push('…');
        }
        text(
            &mut pm,
            &t,
            tx as f32,
            (y + (HEAD - 8) / 2 + 6) as f32,
            17.0,
            0x5A4A55,
        );
        y += HEAD;
        for (i, c) in b.items.iter().enumerate() {
            let i = i as i32;
            let x = PAD + (i % PER) * (SLOT + GAP);
            slot(
                &mut pm,
                x,
                y + 8 + (i / PER) * (SLOT + GAP),
                c,
                icons[n][i as usize].as_ref(),
            );
        }
        let rows = ((b.items.len() as i32 + PER - 1) / PER).max(1);
        y += rows * (SLOT + GAP) + 8;
        if n + 1 < bags.len() {
            fill(
                &mut pm,
                round_rect(PAD as f32, (y - 6) as f32, (w - PAD * 2) as f32, 2.0, 1.0),
                CARD_EDGE,
                255,
                id,
                None,
            );
        }
    }
    png(&pm)
}
