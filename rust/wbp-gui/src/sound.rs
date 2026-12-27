//! Little sounds, as the Java's `Squeak`: made in code (the same bells), or your own `.wav` from the `sounds` folder
//! next to the settings. Settings shared with the Java pup: `sounds` (all of them on or off), `sound.volume` (0 to 100)
//! and `divine.sound`. Played with Windows' own `PlaySound` on a thread of its own; elsewhere it stays quiet for now.

use std::path::{Path, PathBuf};

use wbp_app::Settings;
use wbp_core::procs::Family;

const RATE: f64 = 44100.0;

/// The settings that say whether, and how loud.
#[derive(Clone, Copy)]
pub struct Level {
    pub on: bool,
    /// 0 to 100
    pub volume: u8,
}

impl Level {
    pub fn of(s: &Settings) -> Level {
        Level {
            on: s.get("sounds").is_none_or(|v| v.trim() != "false"),
            volume: s
                .get("sound.volume")
                .and_then(|v| v.trim().parse::<i32>().ok())
                .map_or(100, |v| v.clamp(0, 100) as u8),
        }
    }
}

/// A soft bell: a sine with a gentle overtone that rings out (the Java's `Squeak.bell`).
fn bell(freq: f64, seconds: f64) -> Vec<i16> {
    let n = (RATE * seconds) as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 / RATE;
            let env = (i as f64 / (RATE * 0.004)).min(1.0) * (-t * 9.0).exp();
            let v = (2.0 * std::f64::consts::PI * freq * t).sin()
                + 0.3 * (2.0 * std::f64::consts::PI * freq * 2.76 * t).sin();
            (v / 1.3 * env * 0.28 * i16::MAX as f64) as i16
        })
        .collect()
}

/// A Divine item dropped: a bright four-note chime (the Java's `Squeak.playDivine`).
pub fn divine_chime() -> Vec<i16> {
    [
        (1760.0, 0.12),
        (2093.0, 0.12),
        (2637.0, 0.12),
        (3520.0, 0.42),
    ]
    .iter()
    .flat_map(|&(f, s)| bell(f, s))
    .collect()
}

fn bells(notes: &[(f64, f64)]) -> Vec<i16> {
    notes.iter().flat_map(|&(f, s)| bell(f, s)).collect()
}

/// A proc: each item's own (Java 2.34.70, `Squeak.playProc`): a rising shield chime for the Matrix, four notes up for
/// the amulet, two quick ones for the refinery.
pub fn proc_chime(f: Family) -> Vec<i16> {
    match f {
        Family::Amulet => bells(&[(523.0, 0.1), (659.0, 0.1), (784.0, 0.1), (1047.0, 0.35)]),
        Family::Refinery => bells(&[(988.0, 0.06), (1319.0, 0.2)]),
        Family::Matrix => bells(&[(784.0, 0.08), (1175.0, 0.08), (1568.0, 0.3)]),
    }
}

/// Ready again: each item's own (`Squeak.playProcReady`): the soft "ding-dong" for the Matrix.
pub fn proc_ready_chime(f: Family) -> Vec<i16> {
    match f {
        Family::Amulet => bells(&[(880.0, 0.14), (1175.0, 0.14), (880.0, 0.4)]),
        Family::Refinery => bells(&[(1568.0, 0.08), (1976.0, 0.08), (2349.0, 0.25)]),
        Family::Matrix => bells(&[(1319.0, 0.14), (1047.0, 0.4)]),
    }
}

/// These samples at the volume slider's level (squared, as the Java: it feels more even than a straight line).
pub fn at_volume(samples: &[i16], volume: u8) -> Vec<i16> {
    if volume >= 100 {
        return samples.to_vec();
    }
    let k = (volume as f64 / 100.0).powi(2);
    samples
        .iter()
        .map(|&v| (v as f64 * k).round() as i16)
        .collect()
}

/// 16-bit mono samples as a .wav file.
pub fn wav(samples: &[i16]) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut w = Vec::with_capacity(44 + data as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // mono
    w.extend_from_slice(&(RATE as u32).to_le_bytes());
    w.extend_from_slice(&(RATE as u32 * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

/// A .wav of your own at the volume slider's level: 16-bit PCM is turned down, anything else plays as it is.
pub fn wav_at_volume(mut file: Vec<u8>, volume: u8) -> Vec<u8> {
    if volume >= 100 || file.len() < 12 || &file[0..4] != b"RIFF" || &file[8..12] != b"WAVE" {
        return file;
    }
    let k = (volume as f64 / 100.0).powi(2);
    let (mut at, mut pcm16) = (12usize, false);
    while at + 8 <= file.len() {
        let id = [file[at], file[at + 1], file[at + 2], file[at + 3]];
        let len =
            u32::from_le_bytes([file[at + 4], file[at + 5], file[at + 6], file[at + 7]]) as usize;
        let body = at + 8;
        if &id == b"fmt " && body + 16 <= file.len() {
            let format = u16::from_le_bytes([file[body], file[body + 1]]);
            let bits = u16::from_le_bytes([file[body + 14], file[body + 15]]);
            pcm16 = format == 1 && bits == 16;
        } else if &id == b"data" && pcm16 {
            let end = (body + len).min(file.len());
            for i in (body..end.saturating_sub(1)).step_by(2) {
                let v = i16::from_le_bytes([file[i], file[i + 1]]);
                let b = ((v as f64 * k).round() as i16).to_le_bytes();
                file[i] = b[0];
                file[i + 1] = b[1];
            }
            return file;
        }
        at = body + len + (len & 1);
    }
    file
}

/// The folder for your own sounds: `sounds` next to the settings (where the Java pup keeps its own).
pub fn folder(settings_dir: &Path) -> PathBuf {
    settings_dir.join("sounds")
}

/// Your own sound by this name (like "divine"), if you've added one.
fn own(dir: &Path, name: &str) -> Option<Vec<u8>> {
    std::fs::read(dir.join(format!("{name}.wav"))).ok()
}

/// A Divine item dropped: sounds/divine.wav, else the four-note chime.
pub fn play_divine(level: Level, dir: &Path) {
    play_named(level, dir, "divine", divine_chime);
}

/// A proc: sounds/proc-matrix.wav (the item's own), else sounds/proc.wav, else the item's chime.
pub fn play_proc(level: Level, dir: &Path, f: Family) {
    let own_name = format!("proc-{}", f.key().to_lowercase());
    play_first(level, dir, &[&own_name, "proc"], || proc_chime(f));
}

/// Ready again: sounds/proc-ready-matrix.wav, else sounds/proc-ready.wav, else the item's ding-dong.
pub fn play_proc_ready(level: Level, dir: &Path, f: Family) {
    let own_name = format!("proc-ready-{}", f.key().to_lowercase());
    play_first(level, dir, &[&own_name, "proc-ready"], || {
        proc_ready_chime(f)
    });
}

/// Your own sounds/<name>.wav, else the one made in code, at the volume slider's level.
fn play_named(level: Level, dir: &Path, name: &str, made: fn() -> Vec<i16>) {
    play_first(level, dir, &[name], made);
}

/// The first of your own sounds that's there, else the one made in code.
fn play_first(level: Level, dir: &Path, names: &[&str], made: impl Fn() -> Vec<i16>) {
    if !level.on || level.volume == 0 {
        return;
    }
    let file = match names.iter().find_map(|n| own(dir, n)) {
        Some(f) => wav_at_volume(f, level.volume),
        None => wav(&at_volume(&made(), level.volume)),
    };
    play(file);
}

/// A sound switch for one proc item ("proc.sound.MATRIX"): your choice for that item, else the old shared switch
/// ("proc.sound"), so nothing changes until you set them one by one (Java 2.34.70, `procSetting`).
pub fn proc_setting(s: &Settings, key: &str, f: Family) -> bool {
    match s.get(&format!("{key}.{}", f.key())) {
        Some(own) => own == "true",
        None => s.get(key) == Some("true"),
    }
}

#[cfg(windows)]
fn play(file: Vec<u8>) {
    use windows_sys::Win32::Media::Audio::{PlaySoundA, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
    std::thread::spawn(move || unsafe {
        // SYNC on its own thread: the sound's bytes live until it has finished
        PlaySoundA(
            file.as_ptr(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_NODEFAULT | SND_SYNC,
        );
    });
}

#[cfg(not(windows))]
fn play(_file: Vec<u8>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chime_is_the_javas_length_and_quiet_enough() {
        let c = divine_chime();
        let want = (RATE * 0.12) as usize * 3 + (RATE * 0.42) as usize;
        assert_eq!(c.len(), want);
        let peak = c.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!(
            peak > 5000 && peak < (0.29 * i16::MAX as f64) as u16,
            "{peak}"
        );
    }

    #[test]
    fn volume_is_squared_like_the_java() {
        assert_eq!(at_volume(&[1000, -1000], 50), vec![250, -250]);
        assert_eq!(at_volume(&[1000], 100), vec![1000]);
        assert_eq!(at_volume(&[1000], 0), vec![0]);
    }

    #[test]
    fn a_wav_and_turning_it_down() {
        let w = wav(&[1000, -2000]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(w.len(), 48);
        let quiet = wav_at_volume(w.clone(), 50);
        assert_eq!(
            &quiet[44..48],
            &[250i16.to_le_bytes(), (-500i16).to_le_bytes()].concat()[..]
        );
        // not a wav: as it is
        assert_eq!(wav_at_volume(b"nope".to_vec(), 10), b"nope");
    }
}
