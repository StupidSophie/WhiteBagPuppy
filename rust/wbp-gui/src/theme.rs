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

pub fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// The window's colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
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
    pub fn new(dark: bool, accent: Accent) -> Palette {
        let c = |x: u32| if dark { night(x) } else { rgb(x) };
        let t = accent.tints();
        let primary = |k: usize| {
            if dark && k == 3 {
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
