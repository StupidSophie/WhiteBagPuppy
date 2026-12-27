//! The pup's sounds, made in code as the Java's `Squeak`: the squeaky toy and the other bag sound packs, the bells,
//! and the built-in sounds you can pick for any alert. 16-bit mono samples at 44.1 kHz.

use std::f64::consts::PI;
use std::sync::atomic::{AtomicU64, Ordering};

use wbp_core::bags::BagKind;

pub const RATE: f64 = 44100.0;
const MAX: f64 = i16::MAX as f64;

/// Sets of built-in bag sounds (the Java's `Squeak.Pack`), saved as "sound.pack".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    Squeaky,
    Chime,
    Retro,
    Barks,
    MusicBox,
    Bubbles,
    Meows,
    Sparkles,
}

impl Pack {
    pub const ALL: [Pack; 8] = [
        Pack::Squeaky,
        Pack::Chime,
        Pack::Retro,
        Pack::Barks,
        Pack::MusicBox,
        Pack::Bubbles,
        Pack::Meows,
        Pack::Sparkles,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Pack::Squeaky => "Squeaky toy",
            Pack::Chime => "Soft chime",
            Pack::Retro => "Retro 8-bit",
            Pack::Barks => "Little barks",
            Pack::MusicBox => "Music box",
            Pack::Bubbles => "Bubble pops",
            Pack::Meows => "Kitty meows",
            Pack::Sparkles => "Magic sparkles",
        }
    }

    /// Its saved name, as the Java enum's.
    pub fn key(self) -> &'static str {
        match self {
            Pack::Squeaky => "SQUEAKY",
            Pack::Chime => "CHIME",
            Pack::Retro => "RETRO",
            Pack::Barks => "BARKS",
            Pack::MusicBox => "MUSIC_BOX",
            Pack::Bubbles => "BUBBLES",
            Pack::Meows => "MEOWS",
            Pack::Sparkles => "SPARKLES",
        }
    }

    pub fn of(name: Option<&str>) -> Pack {
        let n = name.unwrap_or("").trim();
        Pack::ALL
            .into_iter()
            .find(|p| p.key() == n)
            .unwrap_or(Pack::Squeaky)
    }
}

/// The pup's own sounds you can pick for any alert, besides "Pup's own" and your files.
pub const BUILT_IN: [&str; 8] = [
    "Squeak", "Sparkle", "Chime", "Ding", "Bark", "Fanfare", "Howl", "Warning",
];
pub const OWN: &str = "Pup's own";

/// A little random number in [0, 1) (the barks' breath and the squeak's pitch).
fn random() -> f64 {
    static SEED: AtomicU64 = AtomicU64::new(0);
    let mut x = SEED.load(Ordering::Relaxed);
    if x == 0 {
        x = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9e37_79b9, |d| d.as_nanos() as u64)
            | 1;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    SEED.store(x, Ordering::Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}

fn n_of(seconds: f64) -> usize {
    (RATE * seconds) as usize
}

pub fn silence(seconds: f64) -> Vec<i16> {
    vec![0; n_of(seconds)]
}

/// A soft bell: a sine with a gentle overtone that rings out.
pub fn bell(freq: f64, seconds: f64) -> Vec<i16> {
    (0..n_of(seconds))
        .map(|i| {
            let t = i as f64 / RATE;
            let env = (i as f64 / (RATE * 0.004)).min(1.0) * (-t * 9.0).exp();
            let v = (2.0 * PI * freq * t).sin() + 0.3 * (2.0 * PI * freq * 2.76 * t).sin();
            (v / 1.3 * env * 0.28 * MAX) as i16
        })
        .collect()
}

/// Frequency sweep with a fast wobble and a rubbery 2nd/3rd harmonic.
pub fn chirp(seconds: f64, f0: f64, f1: f64, volume: f64) -> Vec<i16> {
    let n = n_of(seconds);
    let mut phase = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let ease = 1.0 - (1.0 - t).powi(2);
            let mut f = f0 + (f1 - f0) * ease;
            f *= 1.0 + 0.035 * (2.0 * PI * 38.0 * i as f64 / RATE).sin(); // squeaky wobble
            phase += 2.0 * PI * f / RATE;
            let v = phase.sin() + 0.35 * (2.0 * phase).sin() + 0.12 * (3.0 * phase).sin();
            let env = (t / 0.08).min(1.0) * (1.0 - t).powf(0.6);
            (v / 1.47 * env * volume * MAX) as i16
        })
        .collect()
}

/// "ar-" rising chirp, tiny gap, "-f!" falling chirp.
pub fn squeak(pitch: f64) -> Vec<i16> {
    let mut out = chirp(0.11, 1250.0 * pitch, 2700.0 * pitch, 0.42);
    out.extend(silence(0.045));
    out.extend(chirp(0.15, 2900.0 * pitch, 1500.0 * pitch, 0.42));
    out
}

fn short_squeak(pitch: f64) -> Vec<i16> {
    chirp(0.09, 1600.0 * pitch, 3000.0 * pitch, 0.4)
}

/// A square-wave note with a tiny fade, for the retro pack.
fn square(freq: f64, seconds: f64, volume: f64) -> Vec<i16> {
    let n = n_of(seconds);
    (0..n)
        .map(|i| {
            let t = i as f64 / RATE;
            let v = if (2.0 * PI * freq * t).sin() >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let env =
                (i as f64 / (RATE * 0.003)).min(1.0) * ((n - i) as f64 / (RATE * 0.01)).min(1.0);
            (v * env * volume * MAX) as i16
        })
        .collect()
}

/// One music box tine: bright pluck, quick decay.
fn tine(freq: f64, seconds: f64) -> Vec<i16> {
    (0..n_of(seconds))
        .map(|i| {
            let t = i as f64 / RATE;
            let env = (i as f64 / (RATE * 0.002)).min(1.0) * (-t * 6.0).exp();
            let v = (2.0 * PI * freq * t).sin()
                + 0.25 * (2.0 * PI * freq * 4.0 * t).sin() * (-t * 30.0).exp();
            (v / 1.25 * env * 0.3 * MAX) as i16
        })
        .collect()
}

fn pop(pitch: f64) -> Vec<i16> {
    let n = n_of(0.07);
    let mut phase = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let f = (380.0 + 1100.0 * t * t) * pitch;
            phase += 2.0 * PI * f / RATE;
            let env = (t / 0.05).min(1.0) * (1.0 - t).powf(1.8);
            (phase.sin() * env * 0.34 * MAX) as i16
        })
        .collect()
}

fn meow(pitch: f64, seconds: f64) -> Vec<i16> {
    let n = n_of(seconds);
    let mut phase = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let mut f = (520.0 + 380.0 * (PI * (t * 1.3).min(1.0)).sin() - 120.0 * t) * pitch;
            f *= 1.0 + 0.01 * (2.0 * PI * 6.0 * i as f64 / RATE).sin();
            phase += 2.0 * PI * f / RATE;
            let open = (PI * (t * 1.15).min(1.0)).sin(); // "m" closed, "ia" open, "ow" closing
            let v = phase.sin()
                + (0.3 + 0.5 * open) * (2.0 * phase).sin()
                + 0.35 * open * (3.0 * phase).sin()
                + 0.15 * open * (4.0 * phase).sin();
            let env = (t / 0.08).min(1.0) * (1.0 - t).powf(0.9);
            (v / 2.3 * env * 0.5 * MAX) as i16
        })
        .collect()
}

/// One soft, cartoony bark: a quick pitch hump with a touch of breath.
fn bark(pitch: f64) -> Vec<i16> {
    let n = (RATE * (0.12 / pitch.sqrt())) as usize;
    let mut phase = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let f = (420.0 + 520.0 * (PI * (t * 1.6).min(1.0)).sin()) * pitch;
            phase += 2.0 * PI * f / RATE;
            let mut v = phase.sin()
                + 0.55 * (2.0 * phase).sin()
                + 0.3 * (3.0 * phase).sin()
                + 0.15 * (5.0 * phase).sin();
            v += 0.18 * (random() * 2.0 - 1.0) * (1.0 - t); // breathy start
            let env = (t / 0.06).min(1.0) * (1.0 - t).powf(1.4);
            (v / 2.2 * env * 0.5 * MAX) as i16
        })
        .collect()
}

/// A soft, short boop for clicks and petting.
pub fn boop() -> Vec<i16> {
    let pitch = 0.96 + random() * 0.08;
    let n = n_of(0.07);
    let mut phase = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let f = (720.0 - 180.0 * t) * pitch;
            phase += 2.0 * PI * f / RATE;
            let env = (t / 0.12).min(1.0) * (1.0 - t).powf(2.2);
            ((phase.sin() + 0.15 * (2.0 * phase).sin()) / 1.15 * env * 0.2 * MAX) as i16
        })
        .collect()
}

fn join(parts: Vec<Vec<i16>>) -> Vec<i16> {
    parts.into_iter().flatten().collect()
}

pub fn bells(notes: &[(f64, f64)]) -> Vec<i16> {
    notes
        .iter()
        .flat_map(|&(f, s)| if f == 0.0 { silence(s) } else { bell(f, s) })
        .collect()
}

/// The two-bell chime and squeak of realm events (and "Howl").
pub fn event_chime() -> Vec<i16> {
    let mut v = bells(&[(1318.0, 0.28), (1760.0, 0.32), (0.0, 0.04)]);
    v.extend(squeak(1.05));
    v
}

pub fn sparkle() -> Vec<i16> {
    bells(&[
        (1568.0, 0.09),
        (1976.0, 0.09),
        (2349.0, 0.09),
        (3136.0, 0.4),
    ])
}

pub fn divine_chime() -> Vec<i16> {
    bells(&[
        (1760.0, 0.12),
        (2093.0, 0.12),
        (2637.0, 0.12),
        (3520.0, 0.42),
    ])
}

pub fn ding() -> Vec<i16> {
    bells(&[(1568.0, 0.12), (2093.0, 0.3)])
}

pub fn fanfare() -> Vec<i16> {
    bells(&[
        (1047.0, 0.1),
        (1319.0, 0.1),
        (1568.0, 0.1),
        (0.0, 0.03),
        (2093.0, 0.45),
    ])
}

pub fn warning() -> Vec<i16> {
    bells(&[(523.0, 0.2), (392.0, 0.2), (523.0, 0.2), (392.0, 0.4)])
}

/// The dungeon sound (2.34.80): a soft chime.
pub fn dungeon_chime() -> Vec<i16> {
    bells(&[(1047.0, 0.1), (1568.0, 0.34)])
}

/// One of [`BUILT_IN`], as the pup makes it; none if there's no such sound.
pub fn built_in(name: &str, pack: Pack) -> Option<Vec<i16>> {
    Some(match name.trim().to_lowercase().as_str() {
        "squeak" => squeak(1.0),
        "sparkle" => sparkle(),
        "chime" => divine_chime(),
        "ding" => ding(),
        "bark" => bag_sound(BagKind::White, pack),
        "fanfare" => fanfare(),
        "howl" => event_chime(),
        "warning" => warning(),
        _ => return None,
    })
}

/// A bag's sound in this pack: a tune per colour, and a little sparkle on the end for boosted bags.
pub fn bag_sound(kind: BagKind, pack: Pack) -> Vec<i16> {
    use BagKind::*;
    let colour = kind.colour();
    let mut parts: Vec<Vec<i16>> = Vec::new();
    match pack {
        Pack::Chime => {
            let notes: &[f64] = match colour {
                White => &[1047.0, 1319.0, 1568.0, 2093.0],
                Red => &[1568.0, 1568.0],
                Orange => &[1319.0, 1047.0],
                Gold => &[2093.0, 2637.0, 3136.0],
                Egg => &[2637.0, 2794.0, 3136.0],
                Cyan => &[1175.0, 1760.0],
                _ => &[880.0],
            };
            for (i, f) in notes.iter().enumerate() {
                parts.push(bell(*f, if i == notes.len() - 1 { 0.5 } else { 0.13 }));
            }
        }
        Pack::Retro => {
            let (notes, len): (&[f64], f64) = match colour {
                White => (&[523.0, 659.0, 784.0, 1047.0, 1319.0], 0.07),
                Red => (&[988.0, 0.0, 988.0], 0.07),
                Orange => (&[784.0, 587.0], 0.09),
                Gold => (&[988.0, 1319.0], 0.1),
                Egg => (&[1760.0, 1976.0, 2093.0], 0.05),
                Cyan => (&[659.0, 880.0], 0.07),
                _ => (&[330.0], 0.16),
            };
            for (i, f) in notes.iter().enumerate() {
                let last = i == notes.len() - 1;
                parts.push(if *f == 0.0 {
                    silence(0.04)
                } else {
                    square(*f, if last { len * 2.2 } else { len }, 0.17)
                });
            }
        }
        Pack::Barks => match colour {
            White => parts.extend([
                bark(1.0),
                silence(0.07),
                bark(1.15),
                silence(0.07),
                bark(1.35),
            ]),
            Red => parts.extend([bark(1.25), silence(0.05), bark(1.25)]),
            Orange => parts.extend([bark(1.15), silence(0.06), bark(0.95)]),
            Gold => parts.extend([bark(1.1), bell(1760.0, 0.35)]),
            Egg => {
                for i in 0..3 {
                    parts.push(bark(1.8 + i as f64 * 0.12));
                    parts.push(silence(0.03));
                }
            }
            Cyan => parts.extend([bark(1.05), chirp(0.08, 2400.0, 3200.0, 0.25)]),
            _ => parts.push(bark(0.62)), // blue: one low woof
        },
        Pack::MusicBox => {
            let notes: &[f64] = match colour {
                White => &[1568.0, 1976.0, 2349.0, 3136.0, 2349.0, 3136.0],
                Red => &[2093.0, 2093.0, 2637.0],
                Orange => &[2349.0, 1976.0, 1568.0],
                Gold => &[1568.0, 2093.0, 2637.0, 3136.0],
                Egg => &[3136.0, 3520.0, 3951.0],
                Cyan => &[1760.0, 2217.0],
                _ => &[1175.0, 1568.0],
            };
            for (i, f) in notes.iter().enumerate() {
                parts.push(tine(*f, if i == notes.len() - 1 { 0.6 } else { 0.12 }));
            }
        }
        Pack::Bubbles => {
            let pops: &[f64] = match colour {
                White => &[1.0, 1.25, 1.55],
                Red => &[1.5, 1.5],
                Orange => &[1.3, 1.0],
                Gold => &[1.2],
                Egg => &[2.0, 2.2, 2.4],
                Cyan => &[1.1, 1.4],
                _ => &[0.6],
            };
            for p in pops {
                parts.push(pop(*p));
                parts.push(silence(0.05));
            }
            if colour == Gold {
                parts.push(bell(1760.0, 0.35));
            }
        }
        Pack::Meows => match colour {
            White => parts.extend([
                meow(1.0, 0.3),
                silence(0.06),
                meow(1.15, 0.3),
                silence(0.06),
                meow(1.3, 0.42),
            ]),
            Red => parts.extend([meow(1.3, 0.16), silence(0.04), meow(1.3, 0.16)]),
            Orange => parts.extend([meow(1.15, 0.25), silence(0.05), meow(0.95, 0.3)]),
            Gold => parts.extend([meow(1.1, 0.32), bell(1760.0, 0.35)]),
            Egg => {
                for i in 0..3 {
                    parts.push(meow(1.7 + i as f64 * 0.1, 0.12));
                    parts.push(silence(0.03));
                }
            }
            Cyan => parts.extend([meow(1.05, 0.22), chirp(0.08, 2400.0, 3200.0, 0.22)]),
            _ => parts.push(meow(0.7, 0.45)),
        },
        Pack::Sparkles => {
            let (from, to, grains) = match colour {
                White => (1500.0, 4200.0, 10),
                Red => (2600.0, 3400.0, 4),
                Orange => (3200.0, 1800.0, 6),
                Gold => (1800.0, 4800.0, 12),
                Egg => (3800.0, 4800.0, 5),
                Cyan => (2000.0, 3000.0, 6),
                _ => (900.0, 1300.0, 3),
            };
            let step = n_of(0.045);
            let mut out = vec![0i16; step * grains + n_of(0.35)];
            for g in 0..grains {
                let f = from
                    + (to - from)
                        * if grains == 1 {
                            0.0
                        } else {
                            g as f64 / (grains - 1) as f64
                        };
                let at = g * step;
                for (i, v) in bell(f, 0.35).into_iter().enumerate() {
                    if at + i < out.len() {
                        out[at + i] = (out[at + i] as f64 + v as f64 * 0.48)
                            .clamp(i16::MIN as f64, MAX)
                            as i16;
                    }
                }
            }
            parts.push(out);
        }
        Pack::Squeaky => match colour {
            White => parts.extend([
                squeak(1.0),
                silence(0.05),
                squeak(1.2),
                silence(0.05),
                squeak(1.45),
            ]),
            Red => parts.extend([short_squeak(1.3), silence(0.04), short_squeak(1.3)]),
            Orange => parts.extend([squeak(1.12), silence(0.05), squeak(0.95)]),
            Gold => parts.extend([squeak(1.08), bell(1760.0, 0.35)]),
            Egg => {
                for i in 0..3 {
                    let k = i as f64 * 250.0;
                    parts.push(chirp(0.06, 2600.0 + k, 3400.0 + k, 0.32));
                    parts.push(silence(0.035));
                }
            }
            _ => parts.push(squeak(0.72)), // blue (and cyan, as the Java)
        },
    }
    if colour != kind {
        // boosted
        parts.push(silence(0.03));
        if pack == Pack::Retro {
            for f in [1568.0, 2093.0, 2637.0] {
                parts.push(square(f, 0.05, 0.16));
            }
        } else {
            parts.push(bell(3136.0, 0.22));
            parts.push(bell(3951.0, 0.25));
        }
    }
    join(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sounds_are_the_javas_lengths() {
        let s = squeak(1.0);
        assert_eq!(s.len(), n_of(0.11) + n_of(0.045) + n_of(0.15));
        let w = bag_sound(BagKind::White, Pack::Squeaky);
        assert_eq!(w.len(), 3 * s.len() + 2 * n_of(0.05));
        let boosted = bag_sound(BagKind::BoostedWhite, Pack::Squeaky);
        assert_eq!(
            boosted.len(),
            w.len() + n_of(0.03) + n_of(0.22) + n_of(0.25)
        );
        for p in Pack::ALL {
            for k in BagKind::ALL {
                let v = bag_sound(k, p);
                assert!(!v.is_empty(), "{p:?} {k:?}");
            }
            assert_eq!(Pack::of(Some(p.key())), p);
        }
        assert_eq!(Pack::of(None), Pack::Squeaky);
        for b in BUILT_IN {
            assert!(built_in(b, Pack::Squeaky).is_some(), "{b}");
        }
        assert!(built_in("nope", Pack::Squeaky).is_none());
    }
}
