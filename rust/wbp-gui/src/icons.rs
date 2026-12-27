//! The sidebar's little line icons, drawn as the Java's `Sidebar.icon` draws them: on a 16 by 16 grid with 1.8 wide
//! round strokes, scaled to the size shown. Each is a white shape (premultiplied RGBA) that's tinted when painted;
//! the puppy face's eyes and nose are holes.

use tiny_skia::{
    BlendMode, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke,
    Transform,
};

/// A rounded rectangle (`Pixel.round`: corner radius `r`).
fn round(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = 0.552_284_8 * r;
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
}

fn oval(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) {
        pb.push_oval(r);
    }
}

struct Canvas {
    pm: Pixmap,
    t: Transform,
}

impl Canvas {
    fn paint(clear: bool) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color_rgba8(255, 255, 255, 255);
        p.anti_alias = true;
        if clear {
            p.blend_mode = BlendMode::Clear;
        }
        p
    }

    fn fill(&mut self, path: Option<Path>) {
        if let Some(path) = path {
            self.pm
                .fill_path(&path, &Self::paint(false), FillRule::Winding, self.t, None);
        }
    }

    fn hole(&mut self, path: Option<Path>) {
        if let Some(path) = path {
            self.pm
                .fill_path(&path, &Self::paint(true), FillRule::Winding, self.t, None);
        }
    }

    fn stroke(&mut self, path: Option<Path>, width: f32) {
        if let Some(path) = path {
            let s = Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            self.pm
                .stroke_path(&path, &Self::paint(false), &s, self.t, None);
        }
    }
}

fn build(f: impl FnOnce(&mut PathBuilder)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    f(&mut pb);
    pb.finish()
}

/// The icon `name` drawn `px` pixels square, as premultiplied RGBA.
pub fn draw(name: &str, px: u32) -> Vec<u8> {
    let Some(pm) = Pixmap::new(px, px) else {
        return vec![0; (px * px * 4) as usize];
    };
    let s = px as f32 / 16.0;
    let mut c = Canvas {
        pm,
        t: Transform::from_scale(s, s),
    };
    const W: f32 = 1.8;
    match name {
        "home" => {
            c.stroke(
                build(|p| {
                    p.move_to(1.5, 8.0);
                    p.line_to(8.0, 2.0);
                    p.line_to(14.5, 8.0);
                    p.move_to(3.5, 6.5);
                    p.line_to(3.5, 14.5);
                    p.line_to(12.5, 14.5);
                    p.line_to(12.5, 6.5);
                }),
                W,
            );
            c.stroke(build(|p| round(p, 6.5, 10.0, 3.0, 4.5, 1.0)), W);
        }
        "loot" | "gift" => {
            c.stroke(build(|p| round(p, 2.0, 6.5, 12.0, 8.0, 2.0)), W);
            c.fill(build(|p| round(p, 1.2, 4.0, 13.6, 3.6, 1.5)));
            c.stroke(
                build(|p| {
                    p.move_to(8.0, 4.0);
                    p.line_to(8.0, 14.5);
                    p.move_to(8.0, 4.0);
                    p.cubic_to(6.0, 0.5, 2.5, 2.0, 5.0, 4.0);
                    p.move_to(8.0, 4.0);
                    p.cubic_to(10.0, 0.5, 13.5, 2.0, 11.0, 4.0);
                }),
                W,
            );
        }
        "fights" => c.stroke(
            build(|p| {
                p.move_to(2.0, 2.0);
                p.line_to(12.0, 12.0);
                p.move_to(14.0, 2.0);
                p.line_to(4.0, 12.0);
                p.move_to(10.0, 14.0);
                p.line_to(14.0, 10.0);
                p.move_to(2.0, 10.0);
                p.line_to(6.0, 14.0);
            }),
            W,
        ),
        "me" | "dog" => {
            c.fill(build(|p| {
                oval(p, 3.0, 3.0, 10.0, 10.5);
                round(p, 0.5, 2.5, 4.5, 8.0, 2.2);
                round(p, 11.0, 2.5, 4.5, 8.0, 2.2);
            }));
            c.hole(build(|p| {
                oval(p, 5.4, 6.5, 1.8, 1.8);
                oval(p, 8.8, 6.5, 1.8, 1.8);
                oval(p, 6.8, 9.4, 2.4, 1.7);
            }));
        }
        "chat" => c.stroke(
            build(|p| {
                p.move_to(3.0, 2.5);
                p.line_to(13.0, 2.5);
                p.quad_to(14.5, 2.5, 14.5, 4.0);
                p.line_to(14.5, 10.0);
                p.quad_to(14.5, 11.5, 13.0, 11.5);
                p.line_to(7.0, 11.5);
                p.line_to(4.0, 14.5);
                p.line_to(4.0, 11.5);
                p.line_to(3.0, 11.5);
                p.quad_to(1.5, 11.5, 1.5, 10.0);
                p.line_to(1.5, 4.0);
                p.quad_to(1.5, 2.5, 3.0, 2.5);
            }),
            W,
        ),
        // a bell (Java 2.34.63)
        "alerts" => {
            c.stroke(
                build(|p| {
                    p.move_to(3.0, 12.0);
                    p.line_to(13.0, 12.0);
                    p.quad_to(11.6, 10.4, 11.6, 7.4);
                    p.quad_to(11.6, 3.2, 8.0, 3.2);
                    p.quad_to(4.4, 3.2, 4.4, 7.4);
                    p.quad_to(4.4, 10.4, 3.0, 12.0);
                    p.close();
                }),
                W,
            );
            c.fill(build(|p| {
                oval(p, 6.6, 12.4, 2.8, 2.6);
                oval(p, 7.1, 1.2, 1.8, 1.8);
            }));
        }
        "upe" => c.fill(build(|p| {
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 7.5 } else { 3.2 };
                let (x, y) = (8.0 + a.cos() * r, 8.5 + a.sin() * r);
                if i == 0 {
                    p.move_to(x, y);
                } else {
                    p.line_to(x, y);
                }
            }
            p.close();
        })),
        "settings" | "bone" => c.fill(build(|p| {
            round(p, 4.0, 6.0, 8.0, 4.0, 1.0);
            oval(p, 1.0, 3.4, 4.6, 4.6);
            oval(p, 1.0, 8.0, 4.6, 4.6);
            oval(p, 10.4, 3.4, 4.6, 4.6);
            oval(p, 10.4, 8.0, 4.6, 4.6);
        })),
        "heart" => c.fill(build(|p| {
            p.move_to(8.0, 14.0);
            p.cubic_to(1.0, 9.0, 0.5, 4.5, 3.5, 2.8);
            p.cubic_to(5.5, 1.8, 7.3, 3.0, 8.0, 4.6);
            p.cubic_to(8.7, 3.0, 10.5, 1.8, 12.5, 2.8);
            p.cubic_to(15.5, 4.5, 15.0, 9.0, 8.0, 14.0);
            p.close();
        })),
        "search" => c.stroke(
            build(|p| {
                oval(p, 1.5, 1.5, 10.0, 10.0);
                p.move_to(10.0, 10.0);
                p.line_to(14.5, 14.5);
            }),
            W,
        ),
        _ => c.fill(build(|p| oval(p, 4.0, 4.0, 8.0, 8.0))),
    }
    c.pm.take()
}

/// A little loot bag (`Cute.drawBag` without a face): a round body with a shine, a ruffled top and a pink ribbon,
/// `px` pixels square, as premultiplied RGBA.
pub fn bag(fill: u32, px: u32) -> Vec<u8> {
    let Some(mut pm) = Pixmap::new(px, px) else {
        return vec![0; (px * px * 4) as usize];
    };
    let s = px as f32;
    let (r, g, b) = ((fill >> 16) as u8, (fill >> 8) as u8, fill as u8);
    // the outline: a little darker, or a soft mauve round a white bag
    let edge = if r > 230 && g > 230 && b > 230 {
        (0xD9, 0xC9, 0xD3)
    } else {
        let d = |c: u8| (c as f32 * 0.78) as u8;
        (d(r), d(g), d(b))
    };
    let paint = |c: (u8, u8, u8), a: u8| {
        let mut p = Paint::default();
        p.set_color_rgba8(c.0, c.1, c.2, a);
        p.anti_alias = true;
        p
    };
    let t = Transform::identity();
    let stroke = Stroke {
        width: (s / 22.0).max(1.2),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    let body = build(|p| {
        p.move_to(s * 0.36, s * 0.34);
        p.cubic_to(s * 0.08, s * 0.46, s * 0.04, s * 0.95, s * 0.5, s * 0.95);
        p.cubic_to(s * 0.96, s * 0.95, s * 0.92, s * 0.46, s * 0.64, s * 0.34);
        p.close();
    });
    let shine = build(|p| oval(p, s * 0.22, s * 0.5, s * 0.14, s * 0.22));
    let top = build(|p| {
        p.move_to(s * 0.36, s * 0.33);
        p.cubic_to(s * 0.22, s * 0.18, s * 0.34, s * 0.08, s * 0.42, s * 0.2);
        p.cubic_to(s * 0.46, s * 0.06, s * 0.56, s * 0.06, s * 0.58, s * 0.2);
        p.cubic_to(s * 0.66, s * 0.08, s * 0.78, s * 0.18, s * 0.64, s * 0.33);
        p.close();
    });
    let pink = (0xFF, 0x9E, 0xBB);
    if let (Some(body), Some(shine), Some(top)) = (body, shine, top) {
        pm.fill_path(&body, &paint((r, g, b), 255), FillRule::Winding, t, None);
        pm.fill_path(
            &shine,
            &paint((255, 255, 255), 120),
            FillRule::Winding,
            t,
            None,
        );
        pm.stroke_path(&body, &paint(edge, 255), &stroke, t, None);
        pm.fill_path(&top, &paint((r, g, b), 255), FillRule::Winding, t, None);
        pm.stroke_path(&top, &paint(edge, 255), &stroke, t, None);
    }
    let ribbon = Stroke {
        width: s / 14.0,
        ..stroke
    };
    if let Some(line) = build(|p| {
        p.move_to((s * 0.37).floor(), (s * 0.34).floor());
        p.line_to((s * 0.63).floor(), (s * 0.34).floor());
    }) {
        pm.stroke_path(&line, &paint(pink, 255), &ribbon, t, None);
    }
    if let Some(knot) = build(|p| oval(p, s * 0.44, s * 0.3, s * 0.12, s * 0.09)) {
        pm.fill_path(&knot, &paint(pink, 255), FillRule::Winding, t, None);
    }
    pm.take()
}

/// The colour of each bag's tile when the game files aren't read (`Cute.chipColor`).
pub fn bag_colour(k: wbp_core::bags::BagKind) -> u32 {
    use wbp_core::bags::BagKind::*;
    match k.colour() {
        White => 0xFFFDFE,
        Red => 0xFF8A8A,
        Orange => 0xFFB570,
        Gold => 0xFFE071,
        Egg => 0xFFD1E1,
        Blue => 0x8EC5FF,
        Cyan => 0x8FE8F2,
        _ => 0xFFFFFF,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_icon_draws_something() {
        for name in [
            "home", "loot", "fights", "me", "chat", "upe", "settings", "heart", "search",
        ] {
            let px = super::draw(name, 40);
            let ink = px.chunks(4).filter(|p| p[3] > 128).count();
            assert!(ink > 40, "{name}: {ink} pixels");
        }
        // the puppy's eyes are holes
        let dog = super::draw("me", 160);
        let at = |x: usize, y: usize| dog[(y * 160 + x) * 4 + 3];
        assert_eq!(at(63, 75), 0, "left eye");
        assert_eq!(at(40, 80), 255, "face");
    }
}
