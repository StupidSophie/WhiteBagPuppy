//! The built-in backgrounds behind the pages (the Java pup's `Backgrounds` presets): soft patterns in the app's own
//! colours, so they follow dark mode, plus Sunset and Glow. Picked on Settings and saved as "background.preset".

use std::collections::HashMap;

use eframe::egui::{self, epaint, Color32, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2};

use crate::draw::lerp;
use crate::theme::{rgb, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Preset {
    Plain,
    /// `background.png` beside the settings
    Picture,
    Paws,
    Hearts,
    Stars,
    Clouds,
    Gingham,
    Confetti,
    Sunset,
    Glow,
}

impl Preset {
    pub const ALL: [Preset; 10] = [
        Preset::Plain,
        Preset::Picture,
        Preset::Paws,
        Preset::Hearts,
        Preset::Stars,
        Preset::Clouds,
        Preset::Gingham,
        Preset::Confetti,
        Preset::Sunset,
        Preset::Glow,
    ];

    /// As saved (the Java's names).
    pub fn key(self) -> &'static str {
        match self {
            Preset::Plain => "PLAIN",
            Preset::Picture => "PICTURE",
            Preset::Paws => "PAWS",
            Preset::Hearts => "HEARTS",
            Preset::Stars => "STARS",
            Preset::Clouds => "CLOUDS",
            Preset::Gingham => "GINGHAM",
            Preset::Confetti => "CONFETTI",
            Preset::Sunset => "SUNSET",
            Preset::Glow => "GLOW",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Preset::Plain => "Plain",
            Preset::Picture => "Your picture",
            Preset::Paws => "Paw prints",
            Preset::Hearts => "Hearts",
            Preset::Stars => "Stars",
            Preset::Clouds => "Clouds",
            Preset::Gingham => "Gingham",
            Preset::Confetti => "Confetti",
            Preset::Sunset => "Sunset",
            Preset::Glow => "Glow",
        }
    }

    /// From the setting; none set: your picture if there is one, else Plain (as the Java's `Preset.of`).
    pub fn of(name: Option<&str>, have_picture: bool) -> Preset {
        let n = name.unwrap_or("").trim();
        match Preset::ALL.into_iter().find(|p| p.key() == n) {
            Some(p) => p,
            None if have_picture => Preset::Picture,
            None => Preset::Plain,
        }
    }

    fn tile_size(self) -> u32 {
        match self {
            Preset::Gingham => 48,
            Preset::Confetti => 180,
            _ => 120,
        }
    }
}

/// Mixes `with` into `base` by `t` (the Java's `Cute.mix`).
fn mix(base: Color32, with: Color32, t: f32) -> Color32 {
    lerp(base, with, t)
}

struct Tile {
    pm: tiny_skia::Pixmap,
    scale: f32,
}

impl Tile {
    fn paint(c: Color32) -> tiny_skia::Paint<'static> {
        let mut p = tiny_skia::Paint::default();
        p.set_color_rgba8(c.r(), c.g(), c.b(), c.a());
        p.anti_alias = true;
        p
    }

    fn fill(&mut self, c: Color32, build: impl FnOnce(&mut tiny_skia::PathBuilder)) {
        let mut pb = tiny_skia::PathBuilder::new();
        build(&mut pb);
        if let Some(path) = pb.finish() {
            let t = tiny_skia::Transform::from_scale(self.scale, self.scale);
            self.pm.fill_path(
                &path,
                &Self::paint(c),
                tiny_skia::FillRule::Winding,
                t,
                None,
            );
        }
    }

    fn oval(&mut self, c: Color32, x: f32, y: f32, w: f32, h: f32) {
        self.fill(c, |p| {
            if let Some(r) = tiny_skia::Rect::from_xywh(x, y, w, h) {
                p.push_oval(r);
            }
        });
    }

    fn rect(&mut self, c: Color32, x: f32, y: f32, w: f32, h: f32) {
        self.fill(c, |p| {
            if let Some(r) = tiny_skia::Rect::from_xywh(x, y, w, h) {
                p.push_rect(r);
            }
        });
    }

    /// A paw print (`Cute.drawPaw`).
    fn paw(&mut self, cx: f32, cy: f32, s: f32, c: Color32) {
        self.oval(c, cx - s * 0.5, cy - s * 0.32, s, s * 0.78);
        self.oval(c, cx - s * 0.78, cy - s * 0.86, s * 0.36, s * 0.44);
        self.oval(c, cx - s * 0.42, cy - s * 1.18, s * 0.36, s * 0.44);
        self.oval(c, cx + s * 0.06, cy - s * 1.18, s * 0.36, s * 0.44);
        self.oval(c, cx + s * 0.42, cy - s * 0.86, s * 0.36, s * 0.44);
    }

    /// A heart (`Cute.drawHeart`).
    fn heart(&mut self, x: f32, y: f32, s: f32, c: Color32) {
        self.fill(c, |p| {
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
        });
    }

    /// A four-pointed star (`Backgrounds.star`).
    fn star(&mut self, cx: f32, cy: f32, r: f32, c: Color32) {
        self.fill(c, |p| {
            for i in 0..8 {
                let a = std::f32::consts::FRAC_PI_4 * i as f32 - std::f32::consts::FRAC_PI_2;
                let rr = if i % 2 == 0 { r } else { r * 0.32 };
                let (x, y) = (cx + a.cos() * rr, cy + a.sin() * rr);
                if i == 0 {
                    p.move_to(x, y);
                } else {
                    p.line_to(x, y);
                }
            }
            p.close();
        });
    }

    /// A little cloud (`Backgrounds.cloud`).
    fn cloud(&mut self, x: f32, y: f32, k: f32, c: Color32) {
        self.oval(c, x, y + 10.0 * k, 44.0 * k, 18.0 * k);
        self.oval(c, x + 8.0 * k, y, 20.0 * k, 20.0 * k);
        self.oval(c, x + 20.0 * k, y + 3.0 * k, 18.0 * k, 18.0 * k);
    }
}

/// A small repeating random sequence, the same every time (for Confetti).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n as u64) as u32
    }
}

/// One repeating tile of a pattern, `ppp` screen pixels per point, as RGBA (premultiplied).
fn tile(p: Preset, pal: &Palette, ppp: f32) -> (u32, Vec<u8>) {
    let s = p.tile_size();
    let px = ((s as f32) * ppp).round().max(1.0) as u32;
    let mut t = Tile {
        pm: tiny_skia::Pixmap::new(px, px).expect("a tile"),
        scale: px as f32 / s as f32,
    };
    let page = pal.page;
    let (s, dark) = (s as f32, pal.dark);
    t.rect(page, 0.0, 0.0, s, s);
    match p {
        Preset::Paws => {
            let c = mix(page, pal.pink, if dark { 0.22 } else { 0.28 });
            t.paw(30.0, 34.0, 16.0, c);
            t.paw(90.0, 94.0, 16.0, c);
        }
        Preset::Hearts => {
            let c = mix(page, pal.pink, if dark { 0.25 } else { 0.3 });
            t.heart(18.0, 18.0, 22.0, c);
            t.heart(78.0, 78.0, 22.0, c);
            let small = mix(page, pal.pink, 0.18);
            t.heart(84.0, 22.0, 10.0, small);
            t.heart(24.0, 84.0, 10.0, small);
        }
        Preset::Stars => {
            let gold = mix(page, rgb(0xFFCF5C), if dark { 0.55 } else { 0.6 });
            t.star(26.0, 30.0, 9.0, gold);
            t.star(86.0, 82.0, 12.0, gold);
            t.star(92.0, 24.0, 5.0, gold);
            t.star(30.0, 96.0, 5.0, gold);
            let dot = mix(page, pal.ink, 0.15);
            for (x, y) in [
                (60.0, 12.0),
                (12.0, 62.0),
                (108.0, 54.0),
                (64.0, 104.0),
                (54.0, 58.0),
            ] {
                t.oval(dot, x, y, 3.0, 3.0);
            }
        }
        Preset::Clouds => {
            let sky_base = if dark {
                crate::theme::night(0x9FD3FF)
            } else {
                rgb(0x9FD3FF)
            };
            let sky = mix(page, sky_base, if dark { 0.2 } else { 0.3 });
            t.rect(sky, 0.0, 0.0, s, s);
            let cloud = if dark {
                mix(sky, pal.ink, 0.12)
            } else {
                mix(sky, Color32::WHITE, 0.75)
            };
            t.cloud(14.0, 20.0, 1.0, cloud);
            t.cloud(70.0, 76.0, 0.8, cloud);
        }
        Preset::Gingham => {
            let band = Color32::from_rgba_unmultiplied(
                pal.pink.r(),
                pal.pink.g(),
                pal.pink.b(),
                if dark { 34 } else { 44 },
            );
            t.rect(band, 0.0, 0.0, s / 2.0, s);
            t.rect(band, 0.0, 0.0, s, s / 2.0);
        }
        Preset::Confetti => {
            let cs = [0xFF6FA8, 0xFFB347, 0xFFE066, 0x7BDCB5, 0x6EC6FF, 0xB388FF];
            let mut d = Dice(7);
            for i in 0..26 {
                let c = mix(page, rgb(cs[i % cs.len()]), if dark { 0.4 } else { 0.45 });
                let (x, y) = (d.below(s as u32) as f32, d.below(s as u32) as f32);
                let w = 4.0 + d.below(5) as f32;
                if d.below(2) == 0 {
                    t.oval(c, x, y, w, w);
                } else {
                    t.rect(c, x, y, w + 3.0, 3.0);
                }
            }
        }
        _ => {}
    }
    (px, t.pm.take())
}

/// The textures already made: (preset, dark, accent, size in pixels).
#[derive(Default)]
pub struct Backgrounds {
    tiles: HashMap<(Preset, bool, u32, u32), TextureHandle>,
}

impl Backgrounds {
    /// Paints a preset over `rect` (Plain: the page colour). The pattern stays put on the window.
    pub fn paint(&mut self, ui: &egui::Ui, p: Preset, pal: &Palette, rect: Rect) {
        self.paint_at(ui, p, pal, rect, 1.0, true);
    }

    /// A small preview (half size, from the pattern's corner, as the Java's picker).
    pub fn preview(&mut self, ui: &egui::Ui, p: Preset, pal: &Palette, rect: Rect) {
        self.paint_at(ui, p, pal, rect, 0.5, false);
    }

    fn paint_at(
        &mut self,
        ui: &egui::Ui,
        p: Preset,
        pal: &Palette,
        rect: Rect,
        scale: f32,
        on_window: bool,
    ) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, pal.page);
        match p {
            Preset::Plain | Preset::Picture => {}
            Preset::Sunset => {
                let top = mix(
                    pal.page,
                    if pal.dark {
                        crate::theme::night(0xFFC3A0)
                    } else {
                        rgb(0xFFC3A0)
                    },
                    if pal.dark { 0.25 } else { 0.55 },
                );
                let mid = mix(pal.page, pal.pink, if pal.dark { 0.18 } else { 0.3 });
                let split = rect.top() + rect.height() * 0.45;
                band(
                    &painter,
                    Rect::from_min_max(rect.min, Pos2::new(rect.right(), split)),
                    top,
                    mid,
                );
                band(
                    &painter,
                    Rect::from_min_max(Pos2::new(rect.left(), split), rect.max),
                    mid,
                    pal.page,
                );
            }
            Preset::Glow => {
                let (w, h) = (rect.width(), rect.height());
                let big = w.max(h);
                let a = if pal.dark { 70 } else { 255 };
                let spots = if pal.dark {
                    [0xFF6FAE, 0xA57BFF, 0xFF8FC0]
                } else {
                    [0xFFB6D5, 0xD7C4FF, 0xFFD9C2]
                };
                let at = [
                    (-0.12, -0.35, 0.62),
                    (0.88, -0.15, 0.64),
                    (0.45, 1.15, 0.58),
                ];
                for (k, (fx, fy, fr)) in at.into_iter().enumerate() {
                    glow(
                        &painter,
                        Pos2::new(rect.left() + fx * w, rect.top() + fy * h),
                        fr * big,
                        rgb(spots[k]),
                        a,
                    );
                }
            }
            _ => {
                let ppp = ui.ctx().pixels_per_point();
                let key = (
                    p,
                    pal.dark,
                    pal.accent as u32,
                    (p.tile_size() as f32 * ppp).round() as u32,
                );
                let tex = self.tiles.entry(key).or_insert_with(|| {
                    let (px, rgba) = tile(p, pal, ppp);
                    ui.ctx().load_texture(
                        format!("background-{}", p.key()),
                        egui::ColorImage::from_rgba_premultiplied(
                            [px as usize, px as usize],
                            &rgba,
                        ),
                        TextureOptions {
                            wrap_mode: egui::TextureWrapMode::Repeat,
                            ..TextureOptions::LINEAR
                        },
                    )
                });
                let s = p.tile_size() as f32 * scale;
                let origin = if on_window { Pos2::ZERO } else { rect.min };
                let uv = Rect::from_min_max(
                    Pos2::new((rect.left() - origin.x) / s, (rect.top() - origin.y) / s),
                    Pos2::new(
                        (rect.right() - origin.x) / s,
                        (rect.bottom() - origin.y) / s,
                    ),
                );
                painter.image(tex.id(), rect, uv, Color32::WHITE);
            }
        }
    }
}

/// A band shaded from `top` to `bottom`.
fn band(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = epaint::Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// Soft light fading out from `c` to nothing over `r`.
fn glow(p: &egui::Painter, c: Pos2, r: f32, col: Color32, alpha: u8) {
    let mut m = epaint::Mesh::default();
    let inner = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha);
    let rings = 12;
    let segs = 48;
    m.colored_vertex(c, inner);
    for ring in 1..=rings {
        let t = ring as f32 / rings as f32;
        let a = (alpha as f32 * (1.0 - t)).round() as u8;
        let ccol = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a);
        for k in 0..segs {
            let ang = k as f32 / segs as f32 * std::f32::consts::TAU;
            m.colored_vertex(c + Vec2::new(ang.cos(), ang.sin()) * r * t, ccol);
        }
    }
    let ring_start = |ring: u32| 1 + (ring - 1) * segs;
    for k in 0..segs {
        m.add_triangle(0, ring_start(1) + k, ring_start(1) + (k + 1) % segs);
    }
    for ring in 2..=rings {
        let (a0, b0) = (ring_start(ring - 1), ring_start(ring));
        for k in 0..segs {
            let k1 = (k + 1) % segs;
            m.add_triangle(a0 + k, b0 + k, b0 + k1);
            m.add_triangle(a0 + k, b0 + k1, a0 + k1);
        }
    }
    p.add(Shape::mesh(m));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_by_name() {
        assert_eq!(Preset::of(Some("HEARTS"), false), Preset::Hearts);
        assert_eq!(Preset::of(Some("PICTURE"), true), Preset::Picture);
        assert_eq!(Preset::of(None, true), Preset::Picture);
        assert_eq!(Preset::of(None, false), Preset::Plain);
        let pal = Palette::new(false, crate::theme::Accent::Lavender);
        for p in Preset::ALL {
            let (px, rgba) = tile(p, &pal, 1.0);
            assert_eq!(rgba.len() as u32, px * px * 4, "{p:?}");
        }
    }
}
