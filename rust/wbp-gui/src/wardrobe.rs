//! Me > Wardrobe (Java `Wardrobe` and `WardrobePage`): dress the pup in hats and outfits that badges unlock, and
//! pick her fur and the colours of her collar and outfits. What she wears is saved in the settings under the Java
//! pup's names ("pup.hat", "pup.outfit", "pup.fur", "pup.collar", "pup.colour.OUTFIT"); badges come from
//! `badges.txt`, which both pups share.

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::PupApp;
use crate::draw;
use crate::pup_art::{self, Colour, Ears, Face, Fur, Hat, Outfit, Tail, Wear};
use crate::widgets;

/// Hat -> the badge that unlocks it (None: always there).
pub fn hat_badge(h: Hat) -> Option<&'static str> {
    Some(match h {
        Hat::Party => "runs10",
        Hat::Bow => "bellyrubs",
        Hat::Flowers => "walkies",
        Hat::TopHat => "fame10k",
        Hat::Viking => "boss500",
        Hat::Halo => "blessed",
        Hat::Crown => "dungeonmaster",
        Hat::CatEars => "pets1",
        Hat::Beanie => "time50",
        Hat::Chef => "trades25",
        Hat::Pirate => "runs250",
        Hat::Wizard => "practice1000",
        Hat::Antlers => "festive",
        Hat::Tiara => "fame50k",
        _ => return None,
    })
}

pub fn outfit_badge(o: Outfit) -> Option<&'static str> {
    Some(match o {
        Outfit::Bowtie => "white10",
        Outfit::Bandana => "fetch",
        Outfit::Scarf => "loyal",
        Outfit::Cape => "solo",
        Outfit::GoldCollar => "white100",
        Outfit::RoyalCape => "mythic",
        Outfit::Hoodie => "days7",
        Outfit::BellCollar => "partners5",
        Outfit::Pearls => "legendary10",
        Outfit::Tutu => "sweetheart",
        Outfit::Sweater => "days60",
        Outfit::Armor => "boss1000",
        Outfit::RainbowScarf => "doublerainbow",
        _ => return None,
    })
}

pub fn fur_badge(f: Fur) -> Option<&'static str> {
    Some(match f {
        Fur::Golden => "gold25",
        Fur::Ginger => "orange100",
        Fur::Charcoal => "midnight",
        Fur::Lavender => "divine",
        Fur::Pink => "spoiled",
        Fur::Mint => "sniffer",
        _ => return None,
    })
}

pub fn colour_badge(c: Colour) -> Option<&'static str> {
    Some(match c {
        Colour::Teal => "cyan1",
        Colour::Green => "egg10",
        Colour::Yellow => "earlybird",
        Colour::Orange => "orange10",
        Colour::Purple => "legendary",
        _ => return None,
    })
}

/// The badges the Wardrobe uses: id, name and what earns it (from the Java's `Badges`).
const BADGES: &[(&str, &str, &str)] = &[
    ("runs10", "Getting Started", "Finish 10 dungeon runs"),
    ("bellyrubs", "Belly Rubs", "Pet the pup 25 times"),
    ("walkies", "Walkies", "Run 10 different dungeons"),
    ("fame10k", "Famous", "Gain 10,000 fame"),
    ("boss500", "Boss Slayer", "Help kill 500 bosses"),
    ("blessed", "Blessed", "Loot 10 Divine items"),
    (
        "dungeonmaster",
        "Dungeon Master",
        "Finish 1,000 dungeon runs",
    ),
    ("time50", "Comfy", "Play for 50 hours"),
    ("trades25", "Market Regular", "Finish 25 trades"),
    ("runs250", "Seasoned Explorer", "Finish 250 dungeon runs"),
    (
        "practice1000",
        "Puzzle Wizard",
        "Solve 1,000 practice puzzles",
    ),
    ("pets1", "First Pat", "Pet the pup"),
    ("fame50k", "Celebrity", "Gain 50,000 fame"),
    ("festive", "Festive Pup", "Loot a white bag in December"),
    ("white10", "White Collar", "Loot 10 white bags"),
    ("fetch", "Fetch!", "Loot 100 bags of any colour"),
    ("loyal", "Loyal Companion", "Play on 30 different days"),
    ("solo", "Solo Act", "Kill a boss doing all the damage"),
    ("white100", "Blizzard", "Loot 100 white bags"),
    ("mythic", "Mythic", "Gain 1,000,000 fame"),
    ("days60", "Two Months Strong", "Play on 60 different days"),
    ("days7", "First Week", "Play on 7 different days"),
    ("boss1000", "Boss Bane", "Help kill 1,000 bosses"),
    ("sweetheart", "Sweetheart", "Loot a white bag in February"),
    ("legendary10", "Shiny Things", "Loot 10 Legendary items"),
    (
        "doublerainbow",
        "Double Rainbow",
        "Loot a bag of every colour in one day",
    ),
    (
        "partners5",
        "Making Friends",
        "Trade with 5 different players",
    ),
    ("gold25", "Golden Retriever", "Loot 25 gold bags"),
    ("orange100", "Tangerine Dream", "Loot 100 orange bags"),
    (
        "midnight",
        "Midnight Walkies",
        "Start a dungeon run between midnight and 4 am",
    ),
    ("divine", "Divine Intervention", "Loot a Divine item"),
    ("spoiled", "Spoiled Rotten", "Pet the pup 500 times"),
    ("sniffer", "Sniffer Dog", "Sniff out a shiny item"),
    ("legendary", "Ooh, Shiny", "Loot a Legendary item"),
    ("cyan1", "Cyan Sighting", "Loot a cyan bag"),
    ("egg10", "Egg Hunt", "Loot 10 egg baskets"),
    (
        "earlybird",
        "Early Bird",
        "Start a dungeon run between 5 and 7 am",
    ),
    ("orange10", "Orange You Glad", "Loot 10 orange bags"),
];

pub fn badge(id: &str) -> Option<(&'static str, &'static str)> {
    BADGES.iter().find(|b| b.0 == id).map(|b| (b.1, b.2))
}

/// "the Crown" / "Mint fur" this badge unlocks (Java `Wardrobe.unlockedBy`), or None: for the Badges page.
#[allow(dead_code)]
pub fn unlocked_by(id: &str) -> Option<String> {
    if let Some(h) = Hat::ALL.iter().find(|h| hat_badge(**h) == Some(id)) {
        return Some(h.label().into());
    }
    if let Some(o) = Outfit::ALL.iter().find(|o| outfit_badge(**o) == Some(id)) {
        return Some(o.label().into());
    }
    if let Some(f) = Fur::ALL.iter().find(|f| fur_badge(**f) == Some(id)) {
        return Some(format!("{} fur", f.label()));
    }
    Colour::ALL
        .iter()
        .find(|c| colour_badge(**c) == Some(id))
        .map(|c| format!("{} for the collar and outfits", c.label().to_lowercase()))
}

fn has(badge: Option<&str>, unlocked: &[String]) -> bool {
    badge.is_none_or(|b| unlocked.iter().any(|u| u == b))
}

/// How many of the choices are open, of all of them (Java `owned` and `total`).
pub fn owned(unlocked: &[String]) -> (usize, usize) {
    let all: Vec<Option<&str>> = Hat::ALL
        .iter()
        .map(|h| hat_badge(*h))
        .chain(Outfit::ALL.iter().map(|o| outfit_badge(*o)))
        .chain(Fur::ALL.iter().map(|f| fur_badge(*f)))
        .chain(Colour::ALL.iter().map(|c| colour_badge(*c)))
        .collect();
    (all.iter().filter(|b| has(**b, unlocked)).count(), all.len())
}

/// Locked art in grey (Java `WardrobePage.grey`).
fn grey(px: Vec<u32>) -> Vec<u32> {
    px.into_iter()
        .map(|c| {
            let a = c >> 24;
            let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
            let l = (0.3 * r as f64 + 0.59 * g as f64 + 0.11 * b as f64) as u32;
            let l = 160 + l / 3;
            (a * 55 / 100) << 24 | l << 16 | l << 8 | l
        })
        .collect()
}

/// One choice: what to draw and what it does.
struct Choice {
    label: String,
    badge: Option<&'static str>,
    /// what the picture looks like (a key for its cache, and how to draw it)
    look: (Hat, Outfit, Fur, Option<Colour>, Option<Colour>),
    worn: bool,
    wear: Box<dyn Fn(&mut crate::app::PupApp)>,
}

const CELL: Vec2 = Vec2::new(104.0, 124.0);

fn grid(app: &mut PupApp, ui: &mut egui::Ui, id: &str, unlocked: &[String], choices: Vec<Choice>) {
    let pal = app.pal;
    let per_row = ((ui.available_width() + 10.0) / (CELL.x + 10.0))
        .floor()
        .max(1.0) as usize;
    let mut clicked = None;
    for (row, chunk) in choices.chunks(per_row).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (k, c) in chunk.iter().enumerate() {
                let open = has(c.badge, unlocked);
                let (rect, resp) = ui
                    .allocate_exact_size(CELL, if open { Sense::click() } else { Sense::hover() });
                let p = ui.painter();
                let fill = if c.worn {
                    pal.pink_soft
                } else if !open {
                    pal.lav_soft
                } else if resp.hovered() {
                    pal.primary_soft
                } else {
                    pal.sheet
                };
                p.rect_filled(rect, draw::rr(14.0), fill);
                let edge = if c.worn {
                    Stroke::new(2.4, pal.pink)
                } else {
                    Stroke::new(1.4, pal.line)
                };
                p.rect_stroke(
                    rect.shrink(1.0),
                    draw::rr(13.0),
                    edge,
                    egui::StrokeKind::Inside,
                );
                let (h, o, f, collar, oc) = c.look;
                let key = format!(
                    "wardrobe-{}-{}-{}-{:?}-{:?}-{open}",
                    h.key(),
                    o.key(),
                    f.key(),
                    collar,
                    oc
                );
                let at = Pos2::new(rect.center().x - pup_art::W as f32 * 1.5, rect.top() + 4.0);
                app.pics.art(
                    ui,
                    &key,
                    [pup_art::W, pup_art::H],
                    || {
                        let px = pup_art::frame_in(
                            Face::Open,
                            Ears::Up,
                            Tail::Side,
                            h,
                            o,
                            f,
                            collar,
                            oc,
                        );
                        if open {
                            px
                        } else {
                            grey(px)
                        }
                    },
                    at,
                    3.0,
                );
                let p = ui.painter();
                let ink = if open { pal.ink } else { pal.muted };
                let name_y = rect.bottom() - if open { 16.0 } else { 26.0 };
                p.text(
                    Pos2::new(rect.center().x, name_y),
                    egui::Align2::CENTER_CENTER,
                    draw::fit(p, &c.label, &draw::bold(12.0), CELL.x - 8.0),
                    draw::bold(12.0),
                    ink,
                );
                let b = c.badge.and_then(badge);
                if !open {
                    if let Some((name, _)) = b {
                        p.text(
                            Pos2::new(rect.center().x, rect.bottom() - 11.0),
                            egui::Align2::CENTER_CENTER,
                            draw::fit(p, name, &draw::text(10.0), CELL.x - 10.0),
                            draw::text(10.0),
                            pal.muted,
                        );
                    }
                } else if c.worn {
                    heart(
                        p,
                        Pos2::new(rect.right() - 18.0, rect.top() + 6.0),
                        pal.pink,
                        pal.ink,
                    );
                }
                let resp = match b {
                    Some((name, _)) if open => {
                        resp.on_hover_text(format!("Unlocked with the {name} badge"))
                    }
                    Some((name, desc)) => {
                        resp.on_hover_text(format!("Unlock with the {name} badge: {desc}"))
                    }
                    None => resp,
                };
                if open && resp.clicked() {
                    clicked = Some(row * per_row + k);
                }
                if open {
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
            }
        });
        ui.add_space(10.0);
    }
    let _ = id;
    if let Some(i) = clicked {
        crate::sound::Sounds::of(&app.settings).boop();
        (choices[i].wear)(app);
        app.save_settings();
        app.dress();
    }
}

/// A little pixel heart on the worn choice (`PixelPup.heart`).
fn heart(p: &egui::Painter, at: Pos2, fill: Color32, ink: Color32) {
    const H: [&str; 6] = [
        ".kk.kk.", "krrkrrk", "krrrrrk", ".krrrk.", "..krk..", "...k...",
    ];
    let s = 10.0 / 7.0;
    for (r, row) in H.iter().enumerate() {
        for (c, ch) in row.chars().enumerate() {
            let col = match ch {
                'k' => ink,
                'r' => fill,
                _ => continue,
            };
            let min = at + Vec2::new(c as f32 * s, r as f32 * s);
            p.rect_filled(Rect::from_min_size(min, Vec2::splat(s + 0.1)), 0.0, col);
        }
    }
}

fn heading(ui: &mut egui::Ui, pal: &crate::theme::Palette, title: &str, extra: Option<&str>) {
    ui.horizontal(|ui| {
        let r = ui.label(
            RichText::new(title.to_uppercase())
                .font(draw::heavy(13.0))
                .color(pal.ink),
        );
        crate::search::note(ui, r.rect, title, false);
        if let Some(e) = extra {
            ui.label(RichText::new(e).font(draw::text(12.5)).color(pal.muted));
        }
    });
    ui.add_space(8.0);
}

pub fn show(app: &mut PupApp, ui: &mut egui::Ui) {
    let pal = app.pal;
    let w = ui.available_width();
    let dir = crate::live::data_dir(&app.settings);
    let unlocked = app.ui_state.unlocked_cache.get(
        app.state.files_version,
        "",
        std::time::Duration::from_secs(5),
        || crate::app_icon::unlocked(&dir),
    );
    let wear: Wear = app.pics.wear.clone();
    let month = chrono::Datelike::month(&chrono::Local::now());
    let hat_now = wear.hat_for(month);
    let on = wear.outfit_now();
    let (n, of) = owned(&unlocked);
    widgets::card(ui, &pal, w, true, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, &pal, &mut app.pics, "me", "Wardrobe");
            ui.label(
                RichText::new(format!("{n} of {of} unlocked"))
                    .font(draw::text(12.5))
                    .color(pal.muted),
            );
        });
        ui.add_space(4.0);
        widgets::hint(
            ui,
            &pal,
            "Dress up the pup at the top of the app. New hats and outfits unlock with badges: hover over a locked one to \
             see which. The seasonal hats are always here, and with Seasonal picked the pup wears them by itself: the \
             heart headband in February, bunny ears in April, the witch hat in October and the Santa hat in December. \
             Pick a fur and colours for the collar and outfits further down: some of those unlock with badges too.",
        );
        ui.add_space(12.0);
        // the pup as she looks now, big
        let (r, _) = ui.allocate_exact_size(
            Vec2::new(
                pup_art::W as f32 * 6.0 + 24.0,
                pup_art::H as f32 * 6.0 + 16.0,
            ),
            Sense::hover(),
        );
        ui.painter()
            .rect_filled(r, draw::rr(18.0), pal.primary_soft);
        let px = pup_art::frame_worn(Face::Happy, Ears::Up, Tail::Up, month, &wear);
        let key = format!("wardrobe-now-{:?}-{month}", wear);
        app.pics.art(
            ui,
            &key,
            [pup_art::W, pup_art::H],
            || px,
            r.min + Vec2::new(12.0, 8.0),
            6.0,
        );
    });
    ui.add_space(14.0);
    widgets::card(ui, &pal, w, false, |ui| {
        let (fu, collar) = (wear.fur, wear.collar);
        heading(ui, &pal, "Hats", None);
        let mut hats = vec![Choice {
            label: "Seasonal".into(),
            badge: None,
            look: (pup_art::seasonal_hat(month), Outfit::None, fu, collar, None),
            worn: wear.hat.is_none(),
            wear: Box::new(|a| a.settings.set("pup.hat", "SEASONAL")),
        }];
        for h in Hat::ALL.iter().copied() {
            hats.push(Choice {
                label: h.label().into(),
                badge: hat_badge(h),
                look: (h, Outfit::None, fu, collar, None),
                worn: wear.hat == Some(h),
                wear: Box::new(move |a| a.settings.set("pup.hat", h.key())),
            });
        }
        grid(app, ui, "hats", &unlocked, hats);
        ui.add_space(4.0);
        heading(ui, &pal, "Outfits", None);
        let fits = Outfit::ALL
            .iter()
            .copied()
            .map(|o| Choice {
                label: o.label().into(),
                badge: outfit_badge(o),
                look: (Hat::None, o, fu, collar, wear.colours.get(&o).copied()),
                worn: wear.outfit == o,
                wear: Box::new(move |a| a.settings.set("pup.outfit", o.key())),
            })
            .collect();
        grid(app, ui, "outfits", &unlocked, fits);
        ui.add_space(4.0);
        heading(ui, &pal, "Fur", None);
        let oc = wear.colours.get(&on).copied();
        let furs = Fur::ALL
            .iter()
            .copied()
            .map(|f| Choice {
                label: f.label().into(),
                badge: fur_badge(f),
                look: (hat_now, on, f, collar, oc),
                worn: wear.fur == f,
                wear: Box::new(move |a| a.settings.set("pup.fur", f.key())),
            })
            .collect();
        grid(app, ui, "fur", &unlocked, furs);
        ui.add_space(4.0);
        heading(ui, &pal, "Collar colour", None);
        let mut collars = vec![Choice {
            label: "Usual pink".into(),
            badge: None,
            look: (Hat::None, Outfit::None, fu, None, None),
            worn: collar.is_none(),
            wear: Box::new(|a| a.settings.set("pup.collar", "")),
        }];
        for c in Colour::ALL.iter().copied() {
            collars.push(Choice {
                label: c.label().into(),
                badge: colour_badge(c),
                look: (Hat::None, Outfit::None, fu, Some(c), None),
                worn: collar == Some(c),
                wear: Box::new(move |a| a.settings.set("pup.collar", c.key())),
            });
        }
        grid(app, ui, "collar", &unlocked, collars);
        ui.add_space(4.0);
        // the colour of the outfit she has on (each outfit keeps its own)
        heading(
            ui,
            &pal,
            "Outfit colour",
            on.recolourable().then(|| on.label()),
        );
        const EVERY: &str =
            "the bow tie, bandana, scarf, capes, pyjamas, festive jumper, hoodie and tutu all come in every colour.";
        if !on.recolourable() {
            let t = if on == Outfit::None {
                format!("Put an outfit on the pup to pick its colour: {EVERY}")
            } else {
                format!(
                    "{} keeps its own colours. The bow tie, bandana, scarf, capes, pyjamas, festive jumper, hoodie and tutu come in every colour.",
                    on.label()
                )
            };
            widgets::hint(ui, &pal, &t);
        } else {
            let key = format!("pup.colour.{}", on.key());
            let mut tints = vec![Choice {
                label: "Usual".into(),
                badge: None,
                look: (Hat::None, on, fu, collar, None),
                worn: oc.is_none(),
                wear: {
                    let key = key.clone();
                    Box::new(move |a| a.settings.set(&key, ""))
                },
            }];
            for c in Colour::ALL.iter().copied() {
                let key = key.clone();
                tints.push(Choice {
                    label: c.label().into(),
                    badge: colour_badge(c),
                    look: (Hat::None, on, fu, collar, Some(c)),
                    worn: oc == Some(c),
                    wear: Box::new(move |a| a.settings.set(&key, c.key())),
                });
            }
            grid(app, ui, "tint", &unlocked, tints);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_unlock_the_wardrobe() {
        assert_eq!(owned(&[]), (17, 55));
        let all: Vec<String> = BADGES.iter().map(|b| b.0.to_string()).collect();
        assert_eq!(owned(&all), (55, 55));
        assert_eq!(unlocked_by("dungeonmaster").as_deref(), Some("Crown"));
        assert_eq!(unlocked_by("sniffer").as_deref(), Some("Mint fur"));
        assert_eq!(
            unlocked_by("cyan1").as_deref(),
            Some("teal for the collar and outfits")
        );
        assert_eq!(unlocked_by("runs10000"), None);
        for b in BADGES {
            assert!(unlocked_by(b.0).is_some(), "{} unlocks something", b.0);
        }
    }
}
