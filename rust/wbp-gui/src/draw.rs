//! Drawing the Plushie look: the fonts (Nunito for text, Fredoka for headings, from the Java pup's jar), soft cards
//! with a lavender glow and floppy ears, pillow buttons on a ledge, the sidebar's line icons and the pixel pup.

use std::collections::HashMap;
use std::f32::consts::PI;

use eframe::egui::{
    self, epaint, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Painter,
    Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, Vec2,
};

use crate::theme::Palette;

const NUNITO_SEMIBOLD: &[u8] =
    include_bytes!("../../../src/main/resources/whitebag/fonts/Nunito_600SemiBold.ttf");
const NUNITO_BOLD: &[u8] =
    include_bytes!("../../../src/main/resources/whitebag/fonts/Nunito_700Bold.ttf");
const NUNITO_EXTRABOLD: &[u8] =
    include_bytes!("../../../src/main/resources/whitebag/fonts/Nunito_800ExtraBold.ttf");
const FREDOKA_SEMIBOLD: &[u8] =
    include_bytes!("../../../src/main/resources/whitebag/fonts/Fredoka_600SemiBold.ttf");
const FREDOKA_BOLD: &[u8] =
    include_bytes!("../../../src/main/resources/whitebag/fonts/Fredoka_700Bold.ttf");
const OUTFIT_MEDIUM: &[u8] =
    include_bytes!("../../../src/main/resources/whitebag/fonts/Outfit-Medium.ttf");
const OUTFIT_SEMIBOLD: &[u8] =
    include_bytes!("../../../src/main/resources/whitebag/fonts/Outfit-SemiBold.ttf");
const OUTFIT_BOLD: &[u8] =
    include_bytes!("../../../src/main/resources/whitebag/fonts/Outfit-Bold.ttf");

/// The look on show (set with the colours): the fonts, cards and buttons follow it.
static LOOK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn set_look(l: crate::theme::Look) {
    let n = crate::theme::Look::ALL
        .iter()
        .position(|x| *x == l)
        .unwrap_or(0) as u8;
    LOOK.store(n, std::sync::atomic::Ordering::Relaxed);
}

pub fn look() -> crate::theme::Look {
    let n = LOOK.load(std::sync::atomic::Ordering::Relaxed) as usize;
    crate::theme::Look::ALL.get(n).copied().unwrap_or_default()
}

/// Text is Nunito semibold (as the Java's `Cute.font` plain), bold is Nunito bold, and headings are Fredoka
/// (`Cute.heavy`); the sleek looks use Outfit for all of them (medium, semibold, bold). egui's own fonts stay behind
/// them for emoji and symbols.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        ("nunito", NUNITO_SEMIBOLD),
        ("nunito-bold", NUNITO_BOLD),
        ("nunito-extrabold", NUNITO_EXTRABOLD),
        ("fredoka", FREDOKA_SEMIBOLD),
        ("fredoka-bold", FREDOKA_BOLD),
        ("outfit", OUTFIT_MEDIUM),
        ("outfit-semibold", OUTFIT_SEMIBOLD),
        ("outfit-bold", OUTFIT_BOLD),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
    }
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let family = |first: &str| {
        let mut v = vec![first.to_string()];
        v.extend(fallback.iter().cloned());
        v
    };
    let sleek = look().modern();
    fonts.families.insert(
        FontFamily::Proportional,
        family(if sleek { "outfit" } else { "nunito" }),
    );
    let names: [(&str, &str); 4] = if sleek {
        [
            ("bold", "outfit-semibold"),
            ("extrabold", "outfit-bold"),
            ("heavy", "outfit-semibold"),
            ("heavy-bold", "outfit-bold"),
        ]
    } else {
        [
            ("bold", "nunito-bold"),
            ("extrabold", "nunito-extrabold"),
            ("heavy", "fredoka"),
            ("heavy-bold", "fredoka-bold"),
        ]
    };
    for (name, first) in names {
        fonts
            .families
            .insert(FontFamily::Name(name.into()), family(first));
    }
    ctx.set_fonts(fonts);
}

/// Everyday text (Nunito semibold).
pub fn text(size: f32) -> FontId {
    FontId::new(sized(size), FontFamily::Proportional)
}

/// Outfit is smaller than Nunito at the same size, so the sleek looks' text is a touch bigger (`Cute.font`).
fn sized(size: f32) -> f32 {
    if look().modern() {
        (size * 1.05).round()
    } else {
        size
    }
}

/// Bold text; Nunito's extra bold from 18 px, as the Java's.
pub fn bold(size: f32) -> FontId {
    FontId::new(
        sized(size),
        FontFamily::Name(if size >= 18.0 { "extrabold" } else { "bold" }.into()),
    )
}

/// Headings, titles and big numbers: Fredoka, bold from 26 px.
pub fn heavy(size: f32) -> FontId {
    FontId::new(
        sized(size),
        FontFamily::Name(if size >= 26.0 { "heavy-bold" } else { "heavy" }.into()),
    )
}

pub fn rr(r: f32) -> CornerRadius {
    CornerRadius::from(r.clamp(0.0, 255.0))
}

/// The soft lavender glow under a card (`Pixel.shadow`).
pub fn shadow_shape(rect: Rect, r: f32, pal: &Palette) -> Shape {
    let glow = pal.glow();
    let s = epaint::Shadow {
        offset: [0, 4],
        blur: 22,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(glow.r(), glow.g(), glow.b(), glow.a() * 9),
    };
    Shape::Rect(s.as_shape(rect, rr(r)))
}

pub fn shadow(p: &Painter, rect: Rect, r: f32, pal: &Palette) {
    p.add(shadow_shape(rect, r, pal));
}

/// A white card: rounded, a hairline edge and the glow (`Pixel.card`).
pub fn card_shapes(rect: Rect, pal: &Palette) -> Vec<Shape> {
    if pal.look.sleek() {
        // flat: a hairline, no glow (`Pixel.card` in the sleek looks)
        let r = (rect.width().min(rect.height()) * 0.12).clamp(8.0, 12.0);
        return vec![
            Shape::rect_filled(rect, rr(r), pal.sheet),
            Shape::rect_stroke(
                rect.shrink(0.5),
                rr(r),
                Stroke::new(1.0, pal.line),
                egui::StrokeKind::Middle,
            ),
        ];
    }
    let r = (rect.width().min(rect.height()) * 0.22).clamp(10.0, 26.0);
    if pal.look == crate::theme::Look::Glass {
        // frosted: see-through white with a white edge, over the glow (`Pixel.card` in the Glass look)
        let (fill, edge) = if pal.dark {
            (Color32::from_white_alpha(18), Color32::from_white_alpha(30))
        } else {
            (
                Color32::from_white_alpha(170),
                Color32::from_white_alpha(215),
            )
        };
        return vec![
            shadow_shape(rect, r, pal),
            Shape::rect_filled(rect, rr(r), fill),
            Shape::rect_stroke(
                rect.shrink(0.5),
                rr(r),
                Stroke::new(1.0, edge),
                egui::StrokeKind::Middle,
            ),
        ];
    }
    if pal.card_alpha < 255 {
        // over a picture: see-through white, no shadow, a faint white edge
        let fill = Color32::from_rgba_unmultiplied(
            pal.sheet.r(),
            pal.sheet.g(),
            pal.sheet.b(),
            pal.card_alpha,
        );
        return vec![
            Shape::rect_filled(rect, rr(r), fill),
            Shape::rect_stroke(
                rect.shrink(0.5),
                rr(r),
                Stroke::new(1.0, Color32::from_white_alpha(90)),
                egui::StrokeKind::Middle,
            ),
        ];
    }
    vec![
        shadow_shape(rect, r, pal),
        Shape::rect_filled(rect, rr(r), pal.sheet),
        Shape::rect_stroke(
            rect.shrink(0.5),
            rr(r),
            Stroke::new(1.0, pal.card_edge),
            egui::StrokeKind::Middle,
        ),
    ]
}

/// Room a card with ears needs above it.
pub const EAR: f32 = 25.0;

/// Two floppy ears peeking out from behind a card's top corners (`Pixel.ears`; drawn before the card).
pub fn ear_shapes(rect: Rect, pal: &Palette) -> Vec<Shape> {
    if pal.look.modern() {
        return Vec::new();
    }
    [-1.0f32, 1.0]
        .into_iter()
        .map(|side| {
            let c = Pos2::new(
                if side < 0.0 {
                    rect.left() + 24.0
                } else {
                    rect.right() - 24.0
                },
                rect.top() - 1.0,
            );
            // an oval 28 by 46, its centre 1 px below the corner point, leaning out 32 degrees
            let a = side * 32.0 * PI / 180.0;
            let (sin, cos) = a.sin_cos();
            let centre = Vec2::new(0.0, -1.0);
            let pts: Vec<Pos2> = (0..40)
                .map(|k| {
                    let t = k as f32 / 40.0 * 2.0 * PI;
                    let v = centre + Vec2::new(14.0 * t.cos(), 23.0 * t.sin());
                    c + Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
                })
                .collect();
            Shape::convex_polygon(pts, pal.lav, Stroke::NONE)
        })
        .collect()
}

/// A rounded rectangle's outline, as points (for gradients).
fn round_points(rect: Rect, r: f32) -> Vec<Pos2> {
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (rect.right() - r, rect.bottom() - r, 0.0),
        (rect.left() + r, rect.bottom() - r, 0.5 * PI),
        (rect.left() + r, rect.top() + r, PI),
        (rect.right() - r, rect.top() + r, 1.5 * PI),
    ];
    let mut pts = Vec::new();
    for (cx, cy, start) in corners {
        for k in 0..=8 {
            let a = start + k as f32 / 8.0 * 0.5 * PI;
            pts.push(Pos2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    pts
}

/// A rounded rectangle shaded from `left` to `right`.
pub fn gradient_h(p: &Painter, rect: Rect, r: f32, left: Color32, right: Color32) {
    p.rect_filled(rect, rr(r), lerp(left, right, 0.5));
    let inner = rect.shrink(0.6);
    let pts = round_points(inner, (r - 0.6).max(0.0));
    let mut mesh = epaint::Mesh::default();
    let centre = inner.center();
    let at = |x: f32| {
        lerp(
            left,
            right,
            ((x - inner.left()) / inner.width()).clamp(0.0, 1.0),
        )
    };
    mesh.colored_vertex(centre, at(centre.x));
    for q in &pts {
        mesh.colored_vertex(*q, at(q.x));
    }
    let n = pts.len() as u32;
    for k in 0..n {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % n);
    }
    p.add(Shape::mesh(mesh));
}

/// A rounded rectangle shaded from `top` to `bottom`.
pub fn gradient(p: &Painter, rect: Rect, r: f32, top: Color32, bottom: Color32) {
    // the edge, smoothed, in the middle colour; the gradient just inside it
    p.rect_filled(rect, rr(r), lerp(top, bottom, 0.5));
    let inner = rect.shrink(0.6);
    let pts = round_points(inner, (r - 0.6).max(0.0));
    let mut mesh = epaint::Mesh::default();
    let centre = inner.center();
    let at = |y: f32| {
        lerp(
            top,
            bottom,
            ((y - inner.top()) / inner.height()).clamp(0.0, 1.0),
        )
    };
    mesh.colored_vertex(centre, at(centre.y));
    for q in &pts {
        mesh.colored_vertex(*q, at(q.y));
    }
    let n = pts.len() as u32;
    for k in 0..n {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % n);
    }
    p.add(Shape::mesh(mesh));
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        m(a.a(), b.a()),
    )
}

/// Text cut to fit a width, with "…" (`Sidebar.fit`).
pub fn fit(p: &Painter, s: &str, font: &FontId, w: f32) -> String {
    let width = |t: &str| {
        p.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width(s) <= w {
        return s.to_string();
    }
    let mut t: String = s.to_string();
    while t.chars().count() > 1 && width(&format!("{t}…")) > w {
        t.pop();
    }
    format!("{t}…")
}

/// Icons and the pup, drawn once at the size they're shown and kept.
#[derive(Default)]
pub struct Pictures {
    icons: HashMap<(&'static str, u32), TextureHandle>,
    pups: HashMap<
        (
            crate::pup_art::Face,
            crate::pup_art::Ears,
            crate::pup_art::Tail,
            u32,
            crate::pup_art::Wear,
        ),
        TextureHandle,
    >,
    /// what the pup wears (the Wardrobe), set by the window
    pub wear: crate::pup_art::Wear,
    /// pixel art drawn once by name (the Wardrobe's choices)
    art: HashMap<String, TextureHandle>,
    bags: HashMap<(u32, u32), TextureHandle>,
    sprites: HashMap<i32, TextureHandle>,
    app_icons: HashMap<(crate::app_icon::Icon, u32, bool), TextureHandle>,
}

impl Pictures {
    /// A line icon (`Sidebar.icon`), `size` points square, in `colour`.
    pub fn icon(&mut self, ui: &egui::Ui, name: &'static str, rect: Rect, colour: Color32) {
        let px = (rect.width() * ui.ctx().pixels_per_point())
            .round()
            .max(4.0) as u32;
        let tex = self.icons.entry((name, px)).or_insert_with(|| {
            let rgba = crate::icons::draw(name, px);
            ui.ctx().load_texture(
                format!("icon-{name}-{px}"),
                egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], &rgba),
                TextureOptions::LINEAR,
            )
        });
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            colour,
        );
    }

    /// A little loot bag in `fill` (`Cute.drawBag`, no face), drawn in `rect`; `alpha` fades it.
    pub fn bag(&mut self, ui: &egui::Ui, fill: u32, rect: Rect, alpha: u8) {
        let px = (rect.width() * ui.ctx().pixels_per_point())
            .round()
            .max(4.0) as u32;
        let tex = self.bags.entry((fill, px)).or_insert_with(|| {
            let rgba = crate::icons::bag(fill, px);
            ui.ctx().load_texture(
                format!("bag-{fill:06x}-{px}"),
                egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], &rgba),
                TextureOptions::LINEAR,
            )
        });
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::from_white_alpha(alpha),
        );
    }

    /// A sprite from the game files (`key` names it: the item's id), with crisp pixels, fitted into `rect`.
    pub fn sprite(
        &mut self,
        ui: &egui::Ui,
        key: i32,
        sp: &wbp_items::sprites::Sprite,
        rect: Rect,
        alpha: u8,
    ) {
        if sp.w == 0 || sp.h == 0 {
            return;
        }
        let tex = self.sprites.entry(key).or_insert_with(|| {
            ui.ctx().load_texture(
                format!("sprite-{key}"),
                egui::ColorImage::from_rgba_unmultiplied([sp.w as usize, sp.h as usize], &sp.rgba),
                TextureOptions::NEAREST,
            )
        });
        let s = (rect.width() / sp.w as f32).min(rect.height() / sp.h as f32);
        let r = Rect::from_center_size(rect.center(), Vec2::new(sp.w as f32 * s, sp.h as f32 * s));
        ui.painter().image(
            tex.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::from_white_alpha(alpha),
        );
    }

    /// An app icon, 32 pixels square with crisp pixels; `locked` makes it a pale grey (it needs a badge).
    pub fn app_icon(
        &mut self,
        ui: &egui::Ui,
        i: crate::app_icon::Icon,
        month: u32,
        rect: Rect,
        locked: bool,
    ) {
        let tex = self.app_icons.entry((i, month, locked)).or_insert_with(|| {
            let mut px = crate::app_icon::rgba(i, month, 32);
            if locked {
                for p in px.chunks_mut(4) {
                    if p[3] != 0 {
                        let v = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 12 + 150) as u8;
                        p.copy_from_slice(&[v, v, v, 0x90]);
                    }
                }
            }
            ui.ctx().load_texture(
                format!("app-icon-{}-{locked}", i.key()),
                egui::ColorImage::from_rgba_unmultiplied([32, 32], &px),
                TextureOptions::NEAREST,
            )
        });
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
    }

    /// ARGB pixel art (`w` by `h`) made once under `key`, drawn with crisp pixels at `scale` from `at`.
    pub fn art(
        &mut self,
        ui: &egui::Ui,
        key: &str,
        size: [usize; 2],
        make: impl FnOnce() -> Vec<u32>,
        at: Pos2,
        scale: f32,
    ) {
        if !self.art.contains_key(key) {
            let rgba: Vec<u8> = make()
                .iter()
                .flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8])
                .collect();
            let t = ui.ctx().load_texture(
                key,
                egui::ColorImage::from_rgba_unmultiplied(size, &rgba),
                TextureOptions::NEAREST,
            );
            self.art.insert(key.to_string(), t);
        }
        let r = Rect::from_min_size(at, Vec2::new(size[0] as f32, size[1] as f32) * scale);
        ui.painter().image(
            self.art[key].id(),
            r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    /// The pixel pup, scaled up with crisp pixels into `rect` (whole pixels when there's room).
    pub fn pup(
        &mut self,
        ui: &egui::Ui,
        mood: (
            crate::pup_art::Face,
            crate::pup_art::Ears,
            crate::pup_art::Tail,
        ),
        month: u32,
        rect: Rect,
    ) {
        use crate::pup_art::{H, W};
        let tex = self
            .pups
            .entry((mood.0, mood.1, mood.2, month, self.wear.clone()))
            .or_insert_with(|| {
                let px = crate::pup_art::frame_worn(mood.0, mood.1, mood.2, month, &self.wear);
                let rgba: Vec<u8> = px
                    .iter()
                    .flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8])
                    .collect();
                ui.ctx().load_texture(
                    "pup",
                    egui::ColorImage::from_rgba_unmultiplied([W, H], &rgba),
                    TextureOptions::NEAREST,
                )
            });
        let mut s = (rect.width().min(rect.height())) / W.max(H) as f32;
        if s >= 2.0 {
            s = s.floor();
        }
        let size = Vec2::new(W as f32 * s, H as f32 * s);
        let r = Rect::from_center_size(rect.center() + Vec2::new(0.0, 1.0), size);
        ui.painter().image(
            tex.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}
