//! The Plushie look's colours, from the Java pup's `Pixel` and `Theme`: lavender, mint and peach on a soft lilac page,
//! with the main colour from the accent picked on Settings ("theme.accent"), and its night colours in dark mode
//! ("theme.dark"): the hand-picked ones, else the same rule the Java uses to turn a colour dark.

use eframe::egui::Color32;

/// The accent colours, as the Java's `Theme.Accent` (lavender is the Plushie look's own).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accent {
    Lavender,
    Pink,
    Mint,
    Peach,
    Sky,
}

impl Accent {
    pub const ALL: [Accent; 5] = [
        Accent::Lavender,
        Accent::Pink,
        Accent::Mint,
        Accent::Peach,
        Accent::Sky,
    ];

    /// From the setting: "PINK", "MINT"...; anything else is lavender.
    pub fn of(name: Option<&str>) -> Accent {
        match name.map(str::trim) {
            Some("PINK") => Accent::Pink,
            Some("MINT") => Accent::Mint,
            Some("PEACH") => Accent::Peach,
            Some("SKY") => Accent::Sky,
            _ => Accent::Lavender,
        }
    }

    /// As saved ("LAVENDER", "PINK"...).
    pub fn key(self) -> &'static str {
        match self {
            Accent::Lavender => "LAVENDER",
            Accent::Pink => "PINK",
            Accent::Mint => "MINT",
            Accent::Peach => "PEACH",
            Accent::Sky => "SKY",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Accent::Lavender => "Lavender",
            Accent::Pink => "Pink",
            Accent::Mint => "Mint",
            Accent::Peach => "Peach",
            Accent::Sky => "Sky blue",
        }
    }

    /// The swatch shown on Settings.
    pub fn swatch(self) -> Color32 {
        rgb(match self {
            Accent::Lavender => 0xA27BF2,
            Accent::Pink => 0xFF6FA8,
            Accent::Mint => 0x45C99A,
            Accent::Peach => 0xFF9C6B,
            Accent::Sky => 0x5AB4F2,
        })
    }

    /// The main colour's tints: main, deep (the ledge under a button), light (the top of its gradient), soft (behind
    /// a chosen tile). `Theme.primary`.
    fn tints(self) -> [u32; 4] {
        match self {
            Accent::Lavender => [0xA58CF0, 0x7F63D9, 0xB9A4F6, 0xEBE4FF],
            Accent::Pink => [0xFF8CBF, 0xD9608F, 0xFFA7CC, 0xFFE4F0],
            Accent::Mint => [0x5CCFA2, 0x2E9E73, 0x7ADDB5, 0xDCF6EA],
            Accent::Peach => [0xFFA27F, 0xD9714D, 0xFFB49A, 0xFFE8DF],
            Accent::Sky => [0x6FB6F2, 0x3F86C9, 0x8CC6F6, 0xE0EFFD],
        }
    }
}

/// The look picked on Settings ("theme.look", Java 2.34.71): the usual Plushie, or one of the sleek ones. Midnight
/// is near-black and neutral grey with flat hairline cards and the Outfit font, with a slim sidebar; Mono is black and
/// white with one pink accent, big thin numbers and a bar across the top. Both are always dark. The Java's Glass look
/// isn't here yet: it shows as Plushie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Look {
    #[default]
    Plushie,
    Midnight,
    Mono,
    /// frosted see-through cards over a soft pink, lilac and peach glow, Outfit, pink-to-lilac buttons (Java 2.33)
    Glass,
}

impl Look {
    pub const ALL: [Look; 4] = [Look::Plushie, Look::Midnight, Look::Mono, Look::Glass];

    pub fn of(name: Option<&str>) -> Look {
        match name.map(|s| s.trim().to_lowercase()).as_deref() {
            Some("midnight") => Look::Midnight,
            Some("mono") => Look::Mono,
            Some("glass") => Look::Glass,
            _ => Look::Plushie,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Look::Plushie => "plushie",
            Look::Midnight => "midnight",
            Look::Mono => "mono",
            Look::Glass => "glass",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Look::Plushie => "Plushie (the usual)",
            Look::Midnight => "Midnight",
            Look::Mono => "Mono",
            Look::Glass => "Glass",
        }
    }

    /// Midnight or Mono: flat, dark, with their own navigation and Home page.
    pub fn sleek(self) -> bool {
        matches!(self, Look::Midnight | Look::Mono)
    }

    /// Anything but Plushie: the Outfit font, and cards without ears.
    pub fn modern(self) -> bool {
        self != Look::Plushie
    }

    /// The sleek looks' surfaces: page, card, raised, line, strong, ink, muted (`Theme.SLEEK_COLOURS`).
    fn surfaces(self) -> [u32; 7] {
        if self == Look::Mono {
            [
                0x0A0A0A, 0x111111, 0x1A1A1A, 0x262626, 0x333333, 0xEDEDED, 0x8A8A8A,
            ]
        } else {
            [
                0x0B0C10, 0x111319, 0x16181F, 0x1F222B, 0x2A2D38, 0xE6E7EB, 0x8B8F9C,
            ]
        }
    }
}

/// A light-mode colour in a sleek look (`Theme.midnight`): its own surfaces, else the night colour with the purple
/// taken out of the greys.
/// The Glass look's colours for the main surfaces and text, in light mode (Java `Theme.GLASS_MAP`).
pub fn glass(c: u32) -> u32 {
    match c {
        0xF3EFFF => 0xFBE9F3, // the page
        0x33294A => 0x2A1F33, // ink
        0x7C7196 => 0x8A7690, // muted text
        0xEEE8FB => 0xF1DDEA, // lines
        0xF7F4FF => 0xFFF3F8, // soft tiles and boxes you type in
        0xD9CCFF => 0xF6C9DD, // ears, other players' bars
        0xE7E0FB => 0xF0DCE7, // a switch that's off
        0xDDD3FB => 0xEFD3E1, // the ledge under a quiet button
        0xFAF8FF => 0xFFF6FA, // an empty slot
        x => x,
    }
}

/// Where the Glass look's gradients end (lilac).
pub fn glass_end(dark: bool) -> Color32 {
    rgb(if dark { 0xA57BFF } else { 0xB58CFF })
}

pub fn sleek(c: u32, look: Look) -> Color32 {
    let [page, card, raised, line, strong, ink, muted] = look.surfaces();
    let own: &[(&[u32], u32)] = &[
        (&[0xF3EFFF, 0xE9E2F3, 0xFFF4F7, 0xF6F2FB], page),
        (&[0xFFFFFF, 0xEFE8F7], card),
        (
            &[
                0xF7F4FF, 0xFAF8FF, 0xFFF9FB, 0xF4F2F7, 0xF1ECF7, 0xE9E1F4, 0xF1EBFB,
            ],
            raised,
        ),
        (&[0xEEE8FB, 0xF1EBF8, 0xE6DDF1, 0xD5C9E4, 0xF8D7E3], line),
        (
            &[
                0xD9CCFF, 0xE7E0FB, 0xDDD3FB, 0xDCD2EA, 0xDDD3EA, 0xE2DCEA, 0xDCD1EA, 0xEFE9F7,
                0xF4EFFA, 0xE9DFF7,
            ],
            strong,
        ),
        (&[0x33294A, 0x000000, 0x3A2B4E, 0x2F2540, 0x5B4A5E], ink),
        (
            &[
                0x7C7196, 0x8A7F99, 0x6E6283, 0x9C92AC, 0xA8909F, 0x84779A, 0x9A8FAB,
            ],
            muted,
        ),
        // soft coloured tiles go neutral too: the colour stays in their text and icons
        (
            &[
                0xFFE4F0, 0xFFE2EE, 0xFFE8DF, 0xDCF6EA, 0xE3F6EC, 0xFFE8EC, 0xEBE4FF,
            ],
            raised,
        ),
        (&[0xF2C9D8], 0x050608),
        (&[0xCFC4DD], 0x3A3D48),
    ];
    if let Some((_, m)) = own.iter().find(|(ks, _)| ks.contains(&c)) {
        return rgb(*m);
    }
    let n = night(c);
    let nu = (n.r() as u32) << 16 | (n.g() as u32) << 8 | n.b() as u32;
    let [_, s, l] = hsl(nu);
    // dark and greyish colours (surfaces, lines, quiet tiles) become neutral cool greys; bright accents stay
    if l < 0.32 || s < 0.45 {
        let sat = if look == Look::Mono { 0.0 } else { s.min(0.10) };
        return from_hsl(0.63, sat, if l < 0.32 { l * 0.72 } else { l });
    }
    n
}

pub fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// The window's colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub look: Look,
    pub accent: Accent,
    pub page: Color32,
    pub side: Color32,
    pub sheet: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub lav_soft: Color32,
    pub lav: Color32,
    pub green: Color32,
    pub mint_soft: Color32,
    pub mint_ink: Color32,
    pub peach: Color32,
    pub peach_soft: Color32,
    pub peach_ink: Color32,
    pub pink: Color32,
    pub pink_soft: Color32,
    pub pink_ink: Color32,
    pub primary: Color32,
    pub primary_deep: Color32,
    pub primary_light: Color32,
    pub primary_soft: Color32,
    pub teal: Color32,
    /// a card's hairline edge
    pub card_edge: Color32,
    /// a status light that's off
    pub light_off: Color32,
    /// a switch that's off
    pub switch_off: Color32,
    /// the ledge under a quiet button
    pub ledge: Color32,
    /// how solid the cards are (255; less over your own background picture, from "card.opacity")
    pub card_alpha: u8,
}

impl Palette {
    #[allow(dead_code)] // the tests, and pages that want the plain look
    pub fn new(dark: bool, accent: Accent) -> Palette {
        Palette::with_look(dark, accent, Look::Plushie)
    }

    /// The colours for a look: the sleek ones are always dark, with their own pink (Midnight's dusty rose, Mono's
    /// hot pink) whatever the accent.
    pub fn with_look(dark: bool, accent: Accent, look: Look) -> Palette {
        let dark = dark || look.sleek();
        let c = |x: u32| {
            if look.sleek() {
                sleek(x, look)
            } else if dark {
                night(x)
            } else if look == Look::Glass {
                rgb(glass(x))
            } else {
                rgb(x)
            }
        };
        let t = match look {
            Look::Mono => [0xFF6FAE, 0xD94A8A, 0xFF9CC7, 0x2A1520],
            Look::Midnight => [0xE7A3C4, 0xC27699, 0xF2C3D9, 0x2A1E26],
            Look::Plushie | Look::Glass => accent.tints(),
        };
        let primary = |k: usize| {
            if dark && k == 3 && !look.sleek() {
                // the soft tint at night: a little of the colour on the dark card
                let (m, card) = (t[0], 0x262036u32);
                let mix =
                    |s: u32| ((((m >> s) & 0xFF) * 22 + ((card >> s) & 0xFF) * 78) / 100) as u8;
                Color32::from_rgb(mix(16), mix(8), mix(0))
            } else {
                rgb(t[k])
            }
        };
        Palette {
            dark,
            look,
            accent,
            page: c(0xF3EFFF),
            side: c(0xFFFFFF),
            sheet: c(0xFFFFFF),
            ink: c(0x33294A),
            muted: c(0x7C7196),
            line: c(0xEEE8FB),
            lav_soft: c(0xF7F4FF),
            lav: c(0xD9CCFF),
            green: c(0x7AD9B4),
            mint_soft: c(0xDCF6EA),
            mint_ink: c(0x2A8F66),
            peach: c(0xFFB49A),
            peach_soft: c(0xFFE8DF),
            peach_ink: c(0xC46A46),
            pink: c(0xFF8CBF),
            pink_soft: c(0xFFE4F0),
            pink_ink: c(0xC2487E),
            primary: primary(0),
            primary_deep: primary(1),
            primary_light: primary(2),
            primary_soft: primary(3),
            teal: c(0x2FA88F),
            card_edge: c(0xF1EBF8),
            light_off: c(0xCFC4DD),
            switch_off: c(0xE7E0FB),
            ledge: c(0xDDD3FB),
            card_alpha: 255,
        }
    }

    /// See-through cards over a picture: `percent` solid (the Java's `Pixel.setCardOpacity`).
    pub fn with_card_opacity(mut self, percent: i32) -> Palette {
        self.card_alpha = (percent.clamp(0, 100) as f32 * 2.55).round() as u8;
        self
    }

    /// The colour of the card shadow's glow.
    pub fn glow(&self) -> Color32 {
        if self.dark {
            Color32::from_rgba_unmultiplied(0, 0, 0, 9)
        } else {
            Color32::from_rgba_unmultiplied(127, 99, 217, 4)
        }
    }
}

/// Hand-picked night colours (`Theme.NIGHT`).
const NIGHT: &[(u32, u32)] = &[
    (0xFFFFFF, 0x262036),
    (0x000000, 0xEEE7F7),
    (0xE9E2F3, 0x16121D),
    (0xFFF4F7, 0x1A1521),
    (0x3A2B4E, 0xF1EAFA),
    (0x5B4A5E, 0xE4D9EA),
    (0xD5C9E4, 0x4A3F5C),
    (0xDCD2EA, 0x2C2438),
    (0xEFE9F7, 0x382E47),
    (0xF1ECF7, 0x2F273B),
    (0xFFE2EE, 0x4D2440),
    (0xF8D7E3, 0x3D3047),
    (0xF2C9D8, 0x0E0B13),
    (0xFFF9FB, 0x1E1826),
    (0xF4F2F7, 0x2A2334),
    (0xE2DCEA, 0x463C55),
    (0x9C92AC, 0x9D93AE),
    (0x8A7F99, 0xADA2BF),
    (0xA8909F, 0xB4A2AF),
    (0x84779A, 0xB0A5C2),
    (0xD63F7E, 0xFF7FB2),
    (0x1F7A67, 0x5FD6B8),
    (0x1F8A70, 0x5FD6B8),
    (0x1F8A72, 0x5FD6B8),
    (0xB0305F, 0xFF7FAE),
    (0xF6F2FB, 0x17131E),
    (0xEFE8F7, 0x1D1826),
    (0x2F2540, 0xF1EAFA),
    (0x6E6283, 0xB4A9C6),
    (0xE6DDF1, 0x3A3148),
    (0xF1EBFB, 0x302840),
    (0xE9DFF7, 0x3B3150),
    (0xDDD3EA, 0x4A3F5C),
    (0xF1EBF8, 0x332A42),
    (0x9A8FAB, 0x8C819E),
    (0xDCD1EA, 0x4A3F5C),
    (0xCFC4DD, 0x51466A),
    (0xB79CE6, 0x9C80D6),
    (0xE9E1F4, 0x251F30),
    (0xF4EFFA, 0x31293F),
    (0xE3F6EC, 0x1E3A2E),
    (0xFFE8EC, 0x3D2330),
    (0xF3EFFF, 0x1B1726),
    (0x33294A, 0xF1ECFF),
    (0x7C7196, 0xA79CC0),
    (0xEEE8FB, 0x332B47),
    (0xF7F4FF, 0x2D2640),
    (0xD9CCFF, 0x5B4A8F),
    (0xDCF6EA, 0x1F3A32),
    (0x2A8F66, 0x6FD9A3),
    (0xFFE8DF, 0x3A2A26),
    (0xC46A46, 0xFFB49A),
    (0xFFE4F0, 0x3B2333),
    (0xC2487E, 0xFF9FCB),
    (0xDDD3FB, 0x3A3150),
    (0xE7E0FB, 0x433A59),
    (0xFAF8FF, 0x2A2339),
    (0x1F8A5C, 0x6FD9A3),
];

/// A light-mode colour at night (`Theme.night`): a hand-picked one, else pale goes dark, dark goes light, and bright
/// accents stay bright.
pub fn night(c: u32) -> Color32 {
    if let Some(&(_, n)) = NIGHT.iter().find(|(d, _)| *d == c) {
        return rgb(n);
    }
    let [h, mut s, mut l] = hsl(c);
    if l >= 0.86 || (s < 0.5 && l >= 0.74) {
        l = 0.12 + (1.0 - l) * 0.95;
        s *= 0.55;
    } else if l <= 0.40 {
        l = 0.93 - l * 0.55;
        s *= 0.8;
    } else {
        l = l.min(0.72);
        s *= 0.92;
    }
    from_hsl(h, s, l)
}

fn hsl(c: u32) -> [f32; 3] {
    let (r, g, b) = (
        ((c >> 16) & 0xFF) as f32 / 255.0,
        ((c >> 8) & 0xFF) as f32 / 255.0,
        (c & 0xFF) as f32 / 255.0,
    );
    let (max, min) = (r.max(g.max(b)), r.min(g.min(b)));
    let l = (max + min) / 2.0;
    let (mut h, mut s) = (0.0, 0.0);
    if max != min {
        let d = max - min;
        s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        h = if max == r {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        } / 6.0;
    }
    [h, s, l]
}

fn from_hsl(h: f32, s: f32, l: f32) -> Color32 {
    let clamp = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    if s == 0.0 {
        let v = clamp(l);
        return Color32::from_rgb(v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    Color32::from_rgb(
        clamp(hue(h + 1.0 / 3.0)),
        clamp(hue(h)),
        clamp(hue(h - 1.0 / 3.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleek_colours_match_the_java() {
        for (look, java) in [
            (
                Look::Midnight,
                include_str!("../tests/data/theme-midnight-java.txt"),
            ),
            (
                Look::Mono,
                include_str!("../tests/data/theme-mono-java.txt"),
            ),
        ] {
            let pal = Palette::with_look(false, Accent::Pink, look);
            assert!(pal.dark, "the sleek looks are always dark");
            for line in java.lines() {
                let (from, to) = line.split_once(' ').unwrap();
                let want = u32::from_str_radix(to, 16).unwrap();
                let got = if let Some(k) = from.strip_prefix("primary") {
                    [
                        pal.primary,
                        pal.primary_deep,
                        pal.primary_light,
                        pal.primary_soft,
                    ][k.parse::<usize>().unwrap()]
                } else {
                    sleek(u32::from_str_radix(from, 16).unwrap(), look)
                };
                let got = (got.r() as u32) << 16 | (got.g() as u32) << 8 | got.b() as u32;
                assert_eq!(
                    format!("{got:06X}"),
                    format!("{want:06X}"),
                    "{look:?} {from}"
                );
            }
        }
    }

    #[test]
    fn day_and_night() {
        let day = Palette::new(false, Accent::Lavender);
        assert_eq!(day.page, rgb(0xF3EFFF));
        assert_eq!(day.primary, rgb(0xA58CF0));
        let n = Palette::new(true, Accent::Lavender);
        assert_eq!(n.page, rgb(0x1B1726));
        assert_eq!(n.sheet, rgb(0x262036));
        // the soft tint at night: 22% of the colour on the card
        assert_eq!(n.primary_soft, Color32::from_rgb(65, 55, 94));
        // not hand-picked: by the rule (teal is a bright accent: it stays bright)
        assert_eq!(
            night(0x2FA88F),
            from_hsl(hsl(0x2FA88F)[0], hsl(0x2FA88F)[1] * 0.92, hsl(0x2FA88F)[2])
        );
        assert_eq!(Accent::of(Some("MINT")), Accent::Mint);
        assert_eq!(Accent::of(Some("nonsense")), Accent::Lavender);
    }
}
