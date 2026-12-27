//! Little sounds, as the Java's `Squeak`: made in code (`squeak.rs`), or your own `.wav` from the `sounds` folder next
//! to the settings. Settings shared with the Java pup: `sounds` (all of them on or off), `sound.volume` (0 to 100),
//! `sound.pack`, `sound.<bag>` (a bag's own sound on or off), `alertsound.<id>` (the sound picked for an alert on
//! Alerts > Sounds), `dungeon.volume` and `divine.sound`. Played one after another (never two at once, Java 2.34.66)
//! with Windows' own `PlaySound`; elsewhere it stays quiet for now.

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

use crate::squeak::{self, Pack, OWN};
use wbp_core::bags::BagKind;

fn bells(notes: &[(f64, f64)]) -> Vec<i16> {
    squeak::bells(notes)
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

/// These samples at the volume slider's level (squared, as the Java: it feels more even than a straight line). Over
/// 100 (the dungeon sound's own slider goes to 200) they're louder, without wrapping round.
pub fn at_volume(samples: &[i16], volume: u16) -> Vec<i16> {
    if volume == 100 {
        return samples.to_vec();
    }
    let k = (volume as f64 / 100.0).powi(2);
    samples
        .iter()
        .map(|&v| {
            (v as f64 * k)
                .round()
                .clamp(i16::MIN as f64, i16::MAX as f64) as i16
        })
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
pub fn wav_at_volume(mut file: Vec<u8>, volume: u16) -> Vec<u8> {
    if volume == 100 || file.len() < 12 || &file[0..4] != b"RIFF" || &file[8..12] != b"WAVE" {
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
                let b = ((v as f64 * k)
                    .round()
                    .clamp(i16::MIN as f64, i16::MAX as f64) as i16)
                    .to_le_bytes();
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

/// True if a sound menu choice is one of your files (a .wav), not one of the pup's.
pub fn is_mine(choice: &str) -> bool {
    choice.to_lowercase().ends_with(".wav")
}

/// Every .wav in the sounds folder, by name, for the sound menus.
pub fn mine(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .filter(|f| f.path().is_file())
                .map(|f| f.file_name().to_string_lossy().into_owned())
                .filter(|n| is_mine(n) && !n.contains('|') && !n.contains(';'))
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|n| n.to_lowercase());
    out
}

/// "white", "boosted-white", "egg"...: a bag's sound file name (the Java's `soundName`).
pub fn bag_name(k: BagKind) -> String {
    let base = match k.colour() {
        BagKind::Egg => "egg".to_string(),
        c => c.name().to_lowercase(),
    };
    if k.colour() == k {
        base
    } else {
        format!("boosted-{base}")
    }
}

/// Every alert with a sound on Alerts > Sounds: {id, label, bag colour (0 for none)}. The ids are the sound file
/// names, so gold.wav still works with "Pup's own".
pub const BAG_ALERTS: [(&str, &str, u32); 7] = [
    ("white", "White bag", 0xF5F5F5),
    ("red", "Red bag", 0xE53935),
    ("orange", "Orange bag", 0xFB8C00),
    ("gold", "Gold bag", 0xFDD835),
    ("egg", "Egg basket", 0xF8BBD0),
    ("blue", "Blue bag", 0x1E88E5),
    ("cyan", "Cyan bag", 0x26C6DA),
];
pub const OTHER_ALERTS: [(&str, &str); 10] = [
    ("divine", "Divine item"),
    ("shiny", "Shiny item"),
    ("chat-ping", "Your name in chat"),
    ("danger", "Danger (something that's killed you)"),
    ("dungeon", "Loading into a dungeon"),
    ("proc-matrix", "Protective Matrix procs"),
    ("proc-ready-matrix", "Protective Matrix ready again"),
    ("proc-amulet", "Amulet of Restoration procs"),
    ("proc-ready-amulet", "Amulet of Restoration ready again"),
    ("proc-ready-refinery", "Coral Juice Refinery ready again"),
];

/// The sound picked for an alert ("Pup's own" when none); one picked before for "Matrix or amulet" carries over to
/// each of them (Java 2.34.70).
pub fn chosen(s: &Settings, id: &str) -> String {
    let old = if id.starts_with("proc-ready-") {
        Some("proc-ready")
    } else if id.starts_with("proc-") {
        Some("proc")
    } else {
        None
    };
    s.get(&format!("alertsound.{id}"))
        .or_else(|| old.and_then(|o| s.get(&format!("alertsound.{o}"))))
        .unwrap_or(OWN)
        .to_string()
}

/// Everything that decides what plays, read from the settings.
#[derive(Clone)]
pub struct Sounds {
    pub level: Level,
    pub dir: PathBuf,
    pub pack: Pack,
    /// "alertsound.<id>": what's picked for each alert
    chosen: std::collections::HashMap<String, String>,
    /// bags whose own sound is off ("sound.<bag>" false)
    muted: Vec<BagKind>,
    /// the dungeon sound's own volume, 0 to 200 (% of the main one)
    dungeon_volume: u16,
}

impl Sounds {
    pub fn of(s: &Settings) -> Sounds {
        let mut chosen = std::collections::HashMap::new();
        for id in BAG_ALERTS
            .iter()
            .map(|b| b.0)
            .chain(OTHER_ALERTS.iter().map(|o| o.0))
        {
            let c = self::chosen(s, id);
            if c != OWN {
                chosen.insert(id.to_string(), c);
            }
        }
        Sounds {
            level: Level::of(s),
            dir: folder(&crate::live::data_dir(s)),
            pack: Pack::of(s.get("sound.pack")),
            chosen,
            muted: BagKind::ALL
                .into_iter()
                .filter(|k| s.get(&sound_key(*k)).is_some_and(|v| v.trim() == "false"))
                .collect(),
            dungeon_volume: s
                .get("dungeon.volume")
                .and_then(|v| v.trim().parse::<i32>().ok())
                .map_or(100, |v| v.clamp(0, 200) as u16),
        }
    }

    /// The same, but playing even with sounds switched off (a preview).
    pub fn preview(mut self) -> Sounds {
        self.level.on = true;
        self
    }

    fn volume(&self, own: u16) -> u16 {
        (self.level.volume as f64 * own as f64 / 100.0).round() as u16
    }

    fn samples(&self, v: Vec<i16>, own: u16) {
        if self.level.on {
            enqueue(wav(&at_volume(&v, self.volume(own))));
        }
    }

    fn file(&self, f: Vec<u8>, own: u16) {
        if self.level.on {
            enqueue(wav_at_volume(f, self.volume(own)));
        }
    }

    /// Your sounds/<name>.wav, if it's there; true if it played (or sounds are off: nothing should play).
    pub fn file_named(&self, name: &str) -> bool {
        self.file_named_at(name, 100)
    }

    fn file_named_at(&self, name: &str, own: u16) -> bool {
        if !self.level.on {
            return true;
        }
        match self::own(&self.dir, name) {
            Some(f) => {
                self.file(f, own);
                true
            }
            None => false,
        }
    }

    /// A file from the sounds folder picked in a sound menu; false if it's gone.
    pub fn play_mine(&self, file: &str) -> bool {
        if !self.level.on {
            return true;
        }
        if !is_mine(file) || file.contains('/') || file.contains('\\') {
            return false;
        }
        match std::fs::read(self.dir.join(file)) {
            Ok(f) => {
                self.file(f, 100);
                true
            }
            Err(_) => false,
        }
    }

    /// One of the pup's sounds by name ("Sparkle"), never swapped for your file; false if there's no such sound.
    pub fn built_in(&self, name: &str) -> bool {
        self.built_in_at(name, 100)
    }

    fn built_in_at(&self, name: &str, own: u16) -> bool {
        match squeak::built_in(name, self.pack) {
            Some(v) => {
                self.samples(v, own);
                true
            }
            None => false,
        }
    }

    /// The sound picked for this alert, if one is; true if it played (then the usual sound doesn't).
    pub fn play_chosen(&self, id: &str) -> bool {
        self.play_chosen_at(id, 100)
    }

    fn play_chosen_at(&self, id: &str, own: u16) -> bool {
        if !self.level.on {
            return true;
        }
        match self.chosen.get(id) {
            None => false,
            Some(c) if is_mine(c) => self.play_mine(c),
            Some(c) => self.built_in_at(c, own),
        }
    }

    /// A bag dropped: the sound picked for it, else your file (boosted-white.wav, then white.wav), else the pack's.
    /// A bag with its own sound switched off stays quiet.
    pub fn bag(&self, k: BagKind) {
        if !self.level.on || self.muted.contains(&k) {
            return;
        }
        if self.play_chosen(&bag_name(k.colour())) {
            return;
        }
        let mut names = vec![bag_name(k)];
        if k.colour() != k {
            names.push(bag_name(k.colour()));
        }
        if names.iter().any(|n| self.file_named(n)) {
            return;
        }
        self.samples(squeak::bag_sound(k, self.pack), 100);
    }

    /// The pack's sound for this bag, even if it's switched off (to preview it).
    pub fn bag_default(&self, k: BagKind) {
        self.samples(squeak::bag_sound(k, self.pack), 100);
    }

    /// The alert's sound as it would play now (Alerts > Sounds' "Woof").
    pub fn alert(&self, id: &str) {
        match id {
            "divine" => self.divine(),
            "shiny" => self.shiny(),
            "chat-ping" => self.ping(),
            "danger" => self.danger(),
            "dungeon" => self.dungeon(),
            "proc-matrix" => self.proc(Family::Matrix),
            "proc-amulet" => self.proc(Family::Amulet),
            "proc-ready-matrix" => self.proc_ready(Family::Matrix),
            "proc-ready-amulet" => self.proc_ready(Family::Amulet),
            "proc-ready-refinery" => self.proc_ready(Family::Refinery),
            bag => {
                if let Some(k) = BagKind::ALL
                    .into_iter()
                    .find(|k| k.colour() == *k && bag_name(*k) == bag)
                {
                    if !self.play_chosen(bag) && !self.file_named(bag) {
                        self.bag_default(k);
                    }
                }
            }
        }
    }

    fn named_or(&self, id: &str, made: impl Fn() -> Vec<i16>) {
        if self.play_chosen(id) || self.file_named(id) {
            return;
        }
        self.samples(made(), 100);
    }

    pub fn divine(&self) {
        self.named_or("divine", squeak::divine_chime);
    }

    pub fn shiny(&self) {
        self.named_or("shiny", squeak::sparkle);
    }

    pub fn ping(&self) {
        self.named_or("chat-ping", squeak::ding);
    }

    pub fn danger(&self) {
        self.named_or("danger", squeak::warning);
    }

    /// You loaded into a dungeon (2.34.80), at the dungeon sound's own volume.
    pub fn dungeon(&self) {
        let v = self.dungeon_volume;
        if self.play_chosen_at("dungeon", v) || self.file_named_at("dungeon", v) {
            return;
        }
        self.samples(squeak::dungeon_chime(), v);
    }

    /// A realm event: sounds/<its name>.wav, else sounds/<kind>.wav, else event.wav, else the two-bell chime.
    pub fn event(&self, name: &str, kind: &str) {
        let slug = slug(name);
        for n in [slug.as_str(), kind, "event"] {
            if !n.is_empty() && self.file_named(n) {
                return;
            }
        }
        self.samples(squeak::event_chime(), 100);
    }

    /// An enchant alert's sound: one of your files, else sounds/enchant.wav, else the built-in sound picked (Sparkle
    /// if it's none of them).
    pub fn enchant(&self, sound: &str) {
        if is_mine(sound) && self.play_mine(sound) {
            return;
        }
        if self.file_named("enchant") {
            return;
        }
        if !self.built_in(sound) {
            self.built_in("Sparkle");
        }
    }

    /// A proc: the sound picked for that item, else proc-matrix.wav, else the shared choice and proc.wav, else the
    /// item's chime.
    pub fn proc(&self, f: Family) {
        let id = format!("proc-{}", f.key().to_lowercase());
        if self.play_chosen(&id) || self.file_named(&id) {
            return;
        }
        if (self.chosen.contains_key("proc") && self.play_chosen("proc")) || self.file_named("proc")
        {
            return;
        }
        self.samples(proc_chime(f), 100);
    }

    pub fn proc_ready(&self, f: Family) {
        let id = format!("proc-ready-{}", f.key().to_lowercase());
        if self.play_chosen(&id) || self.file_named(&id) {
            return;
        }
        if (self.chosen.contains_key("proc-ready") && self.play_chosen("proc-ready"))
            || self.file_named("proc-ready")
        {
            return;
        }
        self.samples(proc_ready_chime(f), 100);
    }

    /// A soft boop for clicks and petting.
    pub fn boop(&self) {
        self.samples(squeak::boop(), 100);
    }

    /// Plays this a moment from now (after a bag's own sound, as the Java's timers).
    pub fn later(&self, ms: u64, what: impl FnOnce(&Sounds) + Send + 'static) {
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            what(&me);
        });
    }
}

/// "sound.white", "sound.boosted_white": a bag's own sound on or off (the Java's `BagType.soundKey`).
pub fn sound_key(k: BagKind) -> String {
    let mut s = String::from("sound.");
    for (i, c) in format!("{k:?}").chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            s.push('_');
        }
        s.push(c.to_ascii_lowercase());
    }
    s
}

/// "Oryx's Sanctuary" -> "oryxs-sanctuary", for sound file names.
pub fn slug(name: &str) -> String {
    let lower = name.to_lowercase().replace('\'', "");
    let mut out = String::new();
    for c in lower.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// The sounds waiting to play, one after another.
fn enqueue(file: Vec<u8>) {
    use std::sync::mpsc;
    use std::sync::OnceLock;
    static QUEUE: OnceLock<std::sync::Mutex<mpsc::Sender<Vec<u8>>>> = OnceLock::new();
    let q = QUEUE.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            for f in rx {
                play(f);
            }
        });
        std::sync::Mutex::new(tx)
    });
    if let Ok(q) = q.lock() {
        let _ = q.send(file);
    }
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
    // SYNC on the player's thread: one after another, and the bytes live until it has finished
    unsafe {
        PlaySoundA(
            file.as_ptr(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_NODEFAULT | SND_SYNC,
        );
    }
}

#[cfg(not(windows))]
fn play(_file: Vec<u8>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chime_is_the_javas_length_and_quiet_enough() {
        let c = crate::squeak::divine_chime();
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
        assert_eq!(
            at_volume(&[30000], 200),
            vec![i16::MAX],
            "louder, without wrapping"
        );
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
        assert_eq!(slug("Oryx's Sanctuary"), "oryxs-sanctuary");
        assert_eq!(slug("The Shatters!"), "the-shatters");
        assert_eq!(sound_key(BagKind::BoostedWhite), "sound.boosted_white");
        assert_eq!(bag_name(BagKind::BoostedEgg), "boosted-egg");
        // not a wav: as it is
        assert_eq!(wav_at_volume(b"nope".to_vec(), 10), b"nope");
    }
}
