//! The Plushie look's widgets, as the Java pup draws them: cards with floppy ears, the page's title and its switch,
//! mint switches, chips, pillow buttons on a ledge, coloured number tiles and bag slots.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2,
};

use crate::draw::{self, Pictures};
use crate::theme::Palette;

/// Room around a card's contents.
const PAD: Vec2 = Vec2::new(22.0, 20.0);

/// A white card with a soft glow and (with `ears`) floppy ears, `width` wide, holding what `add` puts in it.
pub fn card<R>(
    ui: &mut Ui,
    pal: &Palette,
    width: f32,
    ears: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let ears = ears && !pal.look.modern();
    if ears {
        ui.add_space(draw::EAR);
    }
    let behind = ui.painter().add(Shape::Noop);
    let top = ui.cursor().min;
    let inner_rect = Rect::from_min_size(top + PAD, Vec2::new(width - 2.0 * PAD.x, f32::INFINITY));
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let r = add(&mut inner);
    let used = inner.min_rect();
    let rect = Rect::from_min_size(top, Vec2::new(width, used.height().max(0.0) + 2.0 * PAD.y));
    ui.allocate_rect(rect, Sense::hover());
    let mut shapes = Vec::new();
    if ears {
        shapes.extend(draw::ear_shapes(rect, pal));
    }
    shapes.extend(draw::card_shapes(rect, pal));
    ui.painter().set(behind, Shape::Vec(shapes));
    r
}

/// A card's title: its icon in a soft tile, and the title in the heading font.
pub fn card_title(
    ui: &mut Ui,
    pal: &Palette,
    pics: &mut Pictures,
    icon: &'static str,
    title: &str,
) {
    ui.horizontal(|ui| {
        let (tile, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
        ui.painter()
            .rect_filled(tile, draw::rr(10.0), pal.primary_soft);
        pics.icon(
            ui,
            icon,
            Rect::from_center_size(tile.center(), Vec2::splat(18.0)),
            pal.primary_deep,
        );
        ui.add_space(4.0);
        let r = ui.label(
            egui::RichText::new(title)
                .font(draw::heavy(18.0))
                .color(pal.ink),
        );
        crate::search::note(ui, tile.union(r.rect), title, true);
    });
}

/// Quiet text under a title.
pub fn hint(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(draw::text(12.5))
            .color(pal.muted),
    );
}

/// The top of a page: the greeting (Home only), the title, and the page's switch, if it has one.
pub fn header(
    ui: &mut Ui,
    pal: &Palette,
    greeting: Option<&str>,
    title: &[(&str, bool)],
    switch: Option<(&[&str], usize)>,
) -> Option<usize> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some(g) = greeting {
                ui.label(
                    egui::RichText::new(g)
                        .font(draw::bold(12.5))
                        .color(pal.muted),
                );
            }
            let mut job = egui::text::LayoutJob::default();
            for (part, accent) in title {
                job.append(
                    part,
                    0.0,
                    egui::TextFormat::simple(
                        draw::heavy(24.0),
                        if *accent { pal.primary } else { pal.ink },
                    ),
                );
            }
            ui.label(job);
        });
        if let Some((names, chosen)) = switch {
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.add_space(if greeting.is_some() { 8.0 } else { 0.0 });
                picked = segments(ui, pal, names, chosen);
            });
        }
    });
    picked
}

/// A row of choices in a white pill, the chosen one dark (`LogTabs.Segments` on its track).
pub fn segments(ui: &mut Ui, pal: &Palette, names: &[&str], chosen: usize) -> Option<usize> {
    let font = draw::bold(12.5);
    let widths: Vec<f32> = names
        .iter()
        .map(|n| {
            ui.painter()
                .layout_no_wrap(n.to_string(), font.clone(), pal.ink)
                .size()
                .x
                + 30.0
        })
        .collect();
    let h = 32.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(widths.iter().sum::<f32>() + 6.0, h),
        Sense::hover(),
    );
    let p = ui.painter();
    p.rect_filled(rect, draw::rr(h / 2.0), pal.sheet);
    let mut x = rect.left() + 3.0;
    let mut picked = None;
    for (i, (n, w)) in names.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(Pos2::new(x, rect.top() + 3.0), Vec2::new(*w, h - 6.0));
        let resp = ui.interact(r, ui.scope_id().with(("seg", *n)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let on = i == chosen;
        if on {
            p.rect_filled(r, draw::rr(r.height() / 2.0), pal.ink);
        } else if resp.hovered() {
            p.rect_filled(r, draw::rr(r.height() / 2.0), pal.lav_soft);
        }
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            *n,
            font.clone(),
            if on { pal.sheet } else { pal.muted },
        );
        if resp.clicked() && !on {
            picked = Some(i);
        }
        x += w;
    }
    picked
}

/// A switch with its label: mint when on (`Pixel.Check`).
pub fn switch(ui: &mut Ui, pal: &Palette, on: &mut bool, label: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(44.0, 26.0), Sense::click());
        let t = ui.ctx().animate_bool(resp.id, *on);
        let track = draw::lerp(pal.switch_off, pal.green, t);
        let p = ui.painter();
        if pal.look == crate::theme::Look::Glass && t > 0.5 {
            // the Glass look: pink to lilac when on
            draw::gradient_h(
                p,
                rect,
                13.0,
                pal.primary_light,
                crate::theme::glass_end(pal.dark),
            );
        } else {
            p.rect_filled(rect, draw::rr(13.0), track);
        }
        let x = egui::lerp(rect.left() + 13.0..=rect.right() - 13.0, t);
        p.circle_filled(Pos2::new(x, rect.center().y), 9.5, pal.sheet);
        if t > 0.5 && !pal.look.modern() {
            // a little tick on the knob
            let c = Pos2::new(x, rect.center().y);
            p.line(
                vec![
                    c + Vec2::new(-3.5, 0.0),
                    c + Vec2::new(-1.0, 2.5),
                    c + Vec2::new(3.5, -2.5),
                ],
                Stroke::new(1.6, pal.green),
            );
        }
        let text = ui
            .add(egui::Label::new(egui::RichText::new(label).color(pal.ink)).sense(Sense::click()));
        crate::search::note(ui, rect.union(text.rect), label, false);
        if resp.clicked() || text.clicked() {
            *on = !*on;
            changed = true;
        }
        if resp.hovered() || text.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    });
    changed
}

/// A row of chips, the chosen one in the main colour (`Pixel.Chip`). Gives the one clicked.
pub fn chips(ui: &mut Ui, pal: &Palette, names: &[&str], chosen: usize) -> Option<usize> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (i, n) in names.iter().enumerate() {
            let font = draw::bold(12.5);
            let w = ui
                .painter()
                .layout_no_wrap(n.to_string(), font.clone(), pal.ink)
                .size()
                .x
                + 30.0;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
            let on = i == chosen;
            let p = ui.painter();
            let body = Rect::from_min_size(rect.min, Vec2::new(rect.width(), rect.height() - 3.0));
            let r = if pal.look.sleek() { 8.0 } else { 15.0 };
            if on && pal.look.sleek() {
                p.rect_filled(body, draw::rr(r), pal.primary);
            } else if on {
                p.rect_filled(
                    body.translate(Vec2::new(0.0, 3.0)),
                    draw::rr(15.0),
                    pal.primary_deep,
                );
                p.rect_filled(body, draw::rr(15.0), pal.primary);
            } else {
                p.rect_filled(
                    body,
                    draw::rr(r),
                    if resp.hovered() {
                        pal.primary_soft
                    } else {
                        pal.lav_soft
                    },
                );
            }
            p.text(
                body.center(),
                Align2::CENTER_CENTER,
                *n,
                font,
                if on { Color32::WHITE } else { pal.muted },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() && !on {
                picked = Some(i);
            }
        }
    });
    picked
}

/// The big button: a pillow shaded in the main colour on a darker ledge (`Pixel.Button`).
pub fn big_button(ui: &mut Ui, pal: &Palette, text: &str) -> Response {
    let font = draw::heavy(15.0);
    let w = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), pal.ink)
        .size()
        .x
        + 44.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::click());
    let pressed = resp.is_pointer_button_down_on();
    let lift = if pressed { 2.0 } else { 0.0 };
    let body = Rect::from_min_size(
        rect.min + Vec2::new(0.0, lift),
        Vec2::new(rect.width(), rect.height() - 4.0),
    );
    let p = ui.painter();
    if pal.look == crate::theme::Look::Glass {
        // flat and glossy: no ledge, a pink-to-lilac gradient, presses down a little (`Pixel.Button` in Glass)
        let body = Rect::from_min_size(
            rect.min + Vec2::new(0.0, if pressed { 1.0 } else { 0.0 }),
            Vec2::new(rect.width(), rect.height() - 4.0),
        );
        let left = if resp.hovered() {
            pal.primary_light
        } else {
            pal.primary
        };
        draw::gradient_h(p, body, 16.0, left, crate::theme::glass_end(pal.dark));
        p.text(
            body.center(),
            Align2::CENTER_CENTER,
            text,
            font,
            Color32::WHITE,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        return resp;
    }
    if pal.look.sleek() {
        // flat: a solid accent that presses down a pixel (`Pixel.Button` in the sleek looks)
        let body = Rect::from_min_size(
            rect.min + Vec2::new(0.0, if pressed { 1.0 } else { 0.0 }),
            Vec2::new(rect.width(), rect.height() - 4.0),
        );
        let fill = if resp.hovered() {
            pal.primary_light
        } else {
            pal.primary
        };
        p.rect_filled(body, draw::rr(8.0), fill);
        p.text(body.center(), Align2::CENTER_CENTER, text, font, pal.page);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        return resp;
    }
    p.rect_filled(
        rect.with_min_y(rect.top() + 4.0),
        draw::rr(16.0),
        pal.primary_deep,
    );
    let (top, bottom) = if resp.hovered() {
        (
            draw::lerp(pal.primary_light, Color32::WHITE, 0.15),
            pal.primary_light,
        )
    } else {
        (pal.primary_light, pal.primary)
    };
    draw::gradient(p, body, 16.0, top, bottom);
    p.text(
        body.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        Color32::WHITE,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// The colour of a number tile.
#[derive(Debug, Clone, Copy)]
pub enum Tone {
    Pink,
    Peach,
    Mint,
    Lavender,
}

impl Tone {
    fn colours(self, pal: &Palette) -> (Color32, Color32) {
        match self {
            Tone::Pink => (pal.pink_soft, pal.pink_ink),
            Tone::Peach => (pal.peach_soft, pal.peach_ink),
            Tone::Mint => (pal.mint_soft, pal.mint_ink),
            Tone::Lavender => (pal.primary_soft, pal.primary_deep),
        }
    }
}

/// A coloured tile with an icon in a white circle, a big number and what it counts.
pub fn number_tile(
    ui: &mut Ui,
    pal: &Palette,
    pics: &mut Pictures,
    tone: Tone,
    icon: &'static str,
    (value, what): (&str, &str),
    width: f32,
) {
    let (soft, ink) = tone.colours(pal);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 74.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, draw::rr(18.0), soft);
    let c = Pos2::new(rect.left() + 34.0, rect.center().y);
    p.circle_filled(c, 20.0, pal.sheet);
    pics.icon(ui, icon, Rect::from_center_size(c, Vec2::splat(18.0)), ink);
    let x = rect.left() + 66.0;
    p.text(
        Pos2::new(x, rect.center().y + 2.0),
        Align2::LEFT_BOTTOM,
        value,
        draw::heavy(26.0),
        ink,
    );
    p.text(
        Pos2::new(x, rect.center().y + 4.0),
        Align2::LEFT_TOP,
        what,
        draw::bold(12.0),
        ink,
    );
}

/// A bag slot: a round tile on a food-bowl shadow, the bag in it, outlined when it's on; boosted bags get a "+".
/// Gives true when clicked.
pub fn bag_slot(
    ui: &mut Ui,
    pal: &Palette,
    pics: &mut Pictures,
    bag: (u32, bool),
    sprite: Option<&wbp_items::sprites::Sprite>,
    on: bool,
    tip: &str,
) -> bool {
    let s = 56.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(s, s + 3.0), Sense::click());
    let resp = resp.on_hover_text(tip);
    let p = ui.painter();
    let bowl = if on {
        Color32::from_rgba_unmultiplied(
            pal.primary_deep.r(),
            pal.primary_deep.g(),
            pal.primary_deep.b(),
            60,
        )
    } else {
        pal.line
    };
    p.add(Shape::ellipse_filled(
        Pos2::new(rect.center().x, rect.top() + s - 2.5),
        Vec2::new((s - 10.0) / 2.0, 4.5),
        bowl,
    ));
    let tile = Rect::from_min_size(rect.min, Vec2::new(s, s - 2.0));
    p.rect_filled(
        tile,
        draw::rr(20.0),
        if on {
            pal.primary_soft
        } else if resp.hovered() {
            draw::lerp(pal.lav_soft, pal.primary_soft, 0.6)
        } else {
            pal.lav_soft
        },
    );
    if on {
        p.rect_stroke(
            tile.shrink(1.25),
            draw::rr(19.0),
            Stroke::new(2.5, pal.primary),
            StrokeKind::Middle,
        );
    }
    let alpha = if on { 255 } else { 153 };
    match sprite {
        // the game's own bag, 40 across
        Some(sp) => pics.sprite(
            ui,
            -1 - bag.0 as i32,
            sp,
            Rect::from_center_size(tile.center(), Vec2::splat(40.0)),
            alpha,
        ),
        None => pics.bag(
            ui,
            bag.0,
            Rect::from_min_size(tile.min + Vec2::new(10.0, 8.0), Vec2::splat(36.0)),
            alpha,
        ),
    }
    if bag.1 {
        let c = Pos2::new(tile.right() - 11.5, tile.top() + 10.5);
        p.circle_filled(c, 7.5, if on { pal.peach } else { pal.lav });
        p.rect_filled(
            Rect::from_center_size(c, Vec2::new(2.0, 7.0)),
            0.0,
            Color32::WHITE,
        );
        p.rect_filled(
            Rect::from_center_size(c, Vec2::new(6.0, 2.0)),
            0.0,
            Color32::WHITE,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}
