//! What outlives the session (Java `History` and `MeTracker`'s visits and play time), in the files both pups share:
//! fame-log.txt (fame gained per visit to an area), play-log.txt (stretches of time in game), exalt-log.txt (each
//! class's exaltation progress when it changes) and names.txt (each account's in-game name and title codes). The
//! badges, the Fame page and the recaps read them.

use std::io::Write;
use std::path::Path;

fn clean(s: &str) -> String {
    s.replace('|', "/").replace('\n', " ")
}

fn append(path: &Path, line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|t| t.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// "Name,a19d,fe3" (as the game sends it) -> "Name" (Java `DpsTracker.cleanName`).
pub fn clean_name(n: &str) -> String {
    let out = n.split(',').next().unwrap_or("").trim();
    if out.is_empty() {
        n.trim().to_string()
    } else {
        out.to_string()
    }
}

/// The title codes after the name ("a19d,fe3"), or "".
pub fn title_codes(raw: &str) -> String {
    raw.split_once(',')
        .map(|(_, c)| c.trim().to_string())
        .unwrap_or_default()
}

// ------------------------------------------------------------------------------------------------ fame

/// Fame gained in one visit to an area (fame-log.txt: start|end|account|character|area|gained|class).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Fame {
    pub start: i64,
    pub end: i64,
    pub account: String,
    pub character: String,
    pub area: String,
    pub gained: i64,
    /// "" for lines saved before 1.3
    pub class: String,
}

impl Fame {
    pub fn line(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}",
            self.start,
            self.end,
            clean(&self.account),
            clean(&self.character),
            clean(&self.area),
            self.gained,
            clean(&self.class)
        )
    }

    pub fn parse(l: &str) -> Option<Fame> {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 6 {
            return None;
        }
        Some(Fame {
            start: f[0].parse().ok()?,
            end: f[1].parse().ok()?,
            account: f[2].into(),
            character: clean_name(f[3]),
            area: f[4].into(),
            gained: f[5].parse().ok()?,
            class: f.get(6).map(|s| s.to_string()).unwrap_or_default(),
        })
    }
}

pub fn read_fame(path: &Path) -> Vec<Fame> {
    lines(path).iter().filter_map(|l| Fame::parse(l)).collect()
}

// ------------------------------------------------------------------------------------------------ play time

/// One stretch of time in game (play-log.txt: start|end|account|class, Unix seconds).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Play {
    pub start: i64,
    pub end: i64,
    pub account: String,
    pub class: String,
}

impl Play {
    pub fn line(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.start,
            self.end,
            clean(&self.account),
            clean(&self.class)
        )
    }

    pub fn parse(l: &str) -> Option<Play> {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 4 {
            return None;
        }
        let p = Play {
            start: f[0].parse().ok()?,
            end: f[1].parse().ok()?,
            account: f[2].into(),
            class: f[3].into(),
        };
        (p.end > p.start).then_some(p)
    }

    /// Seconds of this stretch inside [from, to).
    pub fn within(&self, from: i64, to: i64) -> i64 {
        (self.end.min(to) - self.start.max(from)).max(0)
    }
}

pub fn read_play(path: &Path) -> Vec<Play> {
    lines(path).iter().filter_map(|l| Play::parse(l)).collect()
}

/// A break of up to this long (character select, a reconnect) doesn't end a sitting.
pub const SITTING_GAP: i64 = 5 * 60;

/// The longest sitting in seconds: the play pieces joined up when one starts within a few minutes of the last.
pub fn longest_sitting(plays: &[Play]) -> i64 {
    let mut sorted: Vec<&Play> = plays.iter().collect();
    sorted.sort_by_key(|p| p.start);
    let (mut best, mut from, mut to) = (0, -1i64, -1i64);
    for p in sorted {
        if from < 0 || p.start - to > SITTING_GAP {
            from = p.start;
            to = p.end;
        } else {
            to = to.max(p.end);
        }
        best = best.max(to - from);
    }
    best
}

// ------------------------------------------------------------------------------------------------ exalts

/// A class's exaltation progress (exalt-log.txt: at|account|class type|8 stats).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Exalt {
    pub at: i64,
    pub account: String,
    pub class: i32,
    pub v: [i32; 8],
}

impl Exalt {
    pub fn total(&self) -> i32 {
        self.v.iter().map(|x| (*x).clamp(0, 75)).sum()
    }

    pub fn line(&self) -> String {
        let mut s = format!("{}|{}|{}", self.at, clean(&self.account), self.class);
        for x in self.v {
            s.push_str(&format!("|{x}"));
        }
        s
    }
}

pub fn read_exalts(path: &Path) -> Vec<Exalt> {
    lines(path)
        .iter()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            if f.len() < 11 {
                return None;
            }
            let mut v = [0; 8];
            for (k, x) in v.iter_mut().enumerate() {
                *x = f[3 + k].parse().ok()?;
            }
            Some(Exalt {
                at: f[0].parse().ok()?,
                account: f[1].into(),
                class: f[2].parse().ok()?,
                v,
            })
        })
        .collect()
}

/// Saves a class's exaltation progress if it changed since the last line for it (Java `History.addExalt`).
pub fn add_exalt(path: &Path, account: &str, class: i32, v: [i32; 8], now_s: i64) -> bool {
    if account.is_empty() {
        return false;
    }
    let last = read_exalts(path)
        .into_iter()
        .rev()
        .find(|e| e.account == account && e.class == class);
    if last.is_some_and(|e| e.v == v) {
        return false;
    }
    append(
        path,
        &Exalt {
            at: now_s,
            account: account.into(),
            class,
            v,
        }
        .line(),
    );
    true
}

// ------------------------------------------------------------------------------------------------ names

/// names.txt: account|name|title codes, one line per account, rewritten when one changes.
pub fn read_names(path: &Path) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = Vec::new();
    for l in lines(path) {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() >= 2 && !f[0].is_empty() && !f[1].is_empty() {
            let t = f.get(2).map(|s| s.to_string()).unwrap_or_default();
            match out.iter_mut().find(|(a, _, _)| a == f[0]) {
                Some(x) => {
                    x.1 = f[1].into();
                    if !t.is_empty() {
                        x.2 = t;
                    }
                }
                None => out.push((f[0].into(), f[1].into(), t)),
            }
        }
    }
    out
}

/// The account's in-game name, or "".
pub fn name_of(path: &Path, account: &str) -> String {
    read_names(path)
        .into_iter()
        .find(|(a, _, _)| a == account)
        .map(|(_, n, _)| clean_name(&n))
        .unwrap_or_default()
}

/// titles-worn.txt: every title (by its hex id) each account has been seen wearing, first time each.
pub fn read_worn(path: &Path) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    for l in lines(path) {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() >= 3 {
            if let Ok(t) = i32::from_str_radix(&f[1].to_lowercase(), 16) {
                if !out.iter().any(|(a, x)| a == f[0] && *x == t) {
                    out.push((f[0].into(), t));
                }
            }
        }
    }
    out
}

/// Remembers the titles an account is wearing ("a19d,fe3") in titles-worn.txt (Java `Titles.noteWorn`).
pub fn note_worn(path: &Path, account: &str, codes: &str, now_s: i64) {
    if account.is_empty() || codes.is_empty() {
        return;
    }
    let known: Vec<String> = lines(path)
        .iter()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            (f.len() >= 3).then(|| format!("{}|{}", f[0], f[1].to_lowercase()))
        })
        .collect();
    for c in codes.split(',') {
        let hex = c.trim().to_lowercase();
        if hex.is_empty()
            || hex.len() > 8
            || !hex.chars().all(|c| c.is_ascii_hexdigit())
            || hex.chars().all(|c| c == '0')
        {
            continue;
        }
        let k = format!("{account}|{hex}");
        if !known.contains(&k) {
            append(path, &format!("{k}|{now_s}"));
        }
    }
}

/// Notes an account's name (as the game sends it, with its title codes); true if names.txt changed.
pub fn remember_name(path: &Path, account: &str, raw: &str) -> bool {
    if account.is_empty() || raw.trim().is_empty() {
        return false;
    }
    let codes = title_codes(raw).replace('|', "/");
    let name = clean(&clean_name(raw));
    let mut all = read_names(path);
    match all.iter_mut().find(|(a, _, _)| a == account) {
        Some(x) if x.1 == name && x.2 == codes => return false,
        Some(x) => {
            x.1 = name;
            x.2 = codes;
        }
        None => all.push((account.into(), name, codes)),
    }
    write_names(path, &all);
    true
}

/// Takes an account's name off names.txt (Settings > Accounts > Forget; Java `History.forgetName`). It comes back if
/// that account logs in again.
pub fn forget_name(path: &Path, account: &str) -> bool {
    let mut all = read_names(path);
    let n = all.len();
    all.retain(|(a, _, _)| a != account);
    if all.len() == n {
        return false;
    }
    write_names(path, &all);
    true
}

fn write_names(path: &Path, all: &[(String, String, String)]) {
    let text: String = all
        .iter()
        .map(|(a, n, t)| {
            format!(
                "{}|{n}{}\n",
                clean(a),
                if t.is_empty() {
                    String::new()
                } else {
                    format!("|{t}")
                }
            )
        })
        .collect();
    let _ = std::fs::write(path, text);
}

// ------------------------------------------------------------------------------------------------ one account

/// Time in game counts while the game sends ticks; a gap this long ends a stretch.
const PLAY_GAP_MS: i64 = 120_000;
/// Stretches are saved at least this often, so a crash loses little.
const PLAY_SAVE_MS: i64 = 10 * 60_000;

#[derive(Debug, Clone)]
struct Visit {
    area: String,
    char_id: i32,
    start_ms: i64,
    end_ms: i64,
    start_fame: i64,
    end_fame: i64,
}

/// One account's fame visits and play stretches (Java `MeTracker`): what to append to fame-log.txt and
/// play-log.txt as they finish.
#[derive(Debug, Default)]
pub struct Tracker {
    visit: Option<Visit>,
    play: Option<(i64, i64, String)>,
    /// play this session (ms), saved stretches only
    pub session_ms: i64,
}

/// Lines to append: fame-log.txt and play-log.txt.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Out {
    pub fame: Vec<Fame>,
    pub play: Vec<Play>,
}

impl Tracker {
    pub fn new() -> Tracker {
        Tracker::default()
    }

    /// A new area: the visit in progress ends (Java `newVisit`).
    pub fn new_area(
        &mut self,
        account: &str,
        character: &str,
        class: &str,
        now_ms: i64,
        out: &mut Out,
    ) {
        if let Some(mut v) = self.visit.take() {
            v.end_ms = v.end_ms.max(now_ms);
            save(&v, account, character, class, out);
        }
    }

    /// Your character's fame as it is now (Java `noteFame`), in `area`.
    #[allow(clippy::too_many_arguments)]
    pub fn fame(
        &mut self,
        account: &str,
        character: &str,
        class: &str,
        area: &str,
        char_id: i32,
        fame: i64,
        now_ms: i64,
        out: &mut Out,
    ) {
        if fame < 0 || char_id == -1 {
            return;
        }
        if self.visit.as_ref().is_none_or(|v| v.char_id != char_id) {
            if let Some(mut v) = self.visit.take() {
                v.end_ms = now_ms;
                save(&v, account, character, class, out);
            }
            self.visit = Some(Visit {
                area: if area.is_empty() {
                    "Somewhere".into()
                } else {
                    area.into()
                },
                char_id,
                start_ms: now_ms,
                end_ms: now_ms,
                start_fame: fame,
                end_fame: fame,
            });
        }
        let v = self.visit.as_mut().unwrap();
        v.end_fame = fame;
        v.end_ms = now_ms;
    }

    /// A game tick while you're in (Java `notePlay`).
    pub fn tick(&mut self, account: &str, class: &str, now_ms: i64, out: &mut Out) {
        if let Some((start, last, cls)) = self.play.clone() {
            if now_ms - last > PLAY_GAP_MS || cls != class || now_ms - start > PLAY_SAVE_MS {
                let cont = now_ms - last <= PLAY_GAP_MS;
                self.close_play(account, out);
                if cont && cls == class {
                    self.play = Some((last, last, cls)); // carry on without losing the moment in between
                }
            }
        }
        match &mut self.play {
            Some(p) => p.1 = now_ms,
            None => self.play = Some((now_ms, now_ms, class.into())),
        }
    }

    fn close_play(&mut self, account: &str, out: &mut Out) {
        if let Some((start, last, cls)) = self.play.take() {
            if last > start && last - start >= 1000 {
                out.play.push(Play {
                    start: start / 1000,
                    end: last / 1000,
                    account: account.into(),
                    class: cls,
                });
                self.session_ms += last - start;
            }
        }
    }

    /// Everything in progress, saved (the app is closing).
    pub fn flush(
        &mut self,
        account: &str,
        character: &str,
        class: &str,
        now_ms: i64,
        out: &mut Out,
    ) {
        self.new_area(account, character, class, now_ms, out);
        self.close_play(account, out);
    }
}

fn save(v: &Visit, account: &str, character: &str, class: &str, out: &mut Out) {
    let gained = v.end_fame - v.start_fame;
    if v.end_ms - v.start_ms < 5_000 && gained <= 0 {
        return;
    }
    out.fame.push(Fame {
        start: v.start_ms / 1000,
        end: v.end_ms / 1000,
        account: account.into(),
        character: character.into(),
        area: v.area.clone(),
        gained: gained.max(0),
        class: class.into(),
    });
}

/// Appends what finished to the files in `dir`; true if anything was written.
pub fn write(dir: &Path, out: &Out) -> bool {
    for f in &out.fame {
        append(&dir.join("fame-log.txt"), &f.line());
    }
    for p in &out.play {
        append(&dir.join("play-log.txt"), &p.line());
    }
    !out.fame.is_empty() || !out.play.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visits_and_play() {
        let mut t = Tracker::new();
        let mut out = Out::default();
        // fame in the Shatters, then a new area
        t.fame(
            "acc",
            "Sophie",
            "Wizard",
            "The Shatters",
            7,
            100,
            0,
            &mut out,
        );
        t.fame(
            "acc",
            "Sophie",
            "Wizard",
            "The Shatters",
            7,
            160,
            60_000,
            &mut out,
        );
        t.new_area("acc", "Sophie", "Wizard", 61_000, &mut out);
        assert_eq!(out.fame.len(), 1);
        assert_eq!(out.fame[0].line(), "0|61|acc|Sophie|The Shatters|60|Wizard");
        // a short visit with nothing gained isn't kept
        t.fame("acc", "Sophie", "Wizard", "Nexus", 7, 160, 62_000, &mut out);
        t.new_area("acc", "Sophie", "Wizard", 63_000, &mut out);
        assert_eq!(out.fame.len(), 1);
        // play: ticks, a gap of 3 minutes ends the stretch
        for s in 0..30 {
            t.tick("acc", "Wizard", 100_000 + s * 1000, &mut out);
        }
        t.tick("acc", "Wizard", 400_000, &mut out);
        assert_eq!(out.play.len(), 1);
        assert_eq!(out.play[0].line(), "100|129|acc|Wizard");
        t.flush("acc", "Sophie", "Wizard", 401_000, &mut out);
        assert_eq!(out.play.len(), 1, "a stretch under a second isn't kept");
        assert_eq!(
            Fame::parse("1|2|a|Name,a19d|x|5").unwrap().character,
            "Name"
        );
        let p = [
            Play {
                start: 0,
                end: 100,
                ..Default::default()
            },
            Play {
                start: 200,
                end: 500,
                ..Default::default()
            },
        ];
        assert_eq!(longest_sitting(&p), 500);
    }

    #[test]
    fn names_and_exalts() {
        let dir = std::env::temp_dir().join(format!("wbp-history-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let n = dir.join("names.txt");
        let _ = std::fs::remove_file(&n);
        assert!(remember_name(&n, "acc", "Sophie,a19d,fe3"));
        assert!(!remember_name(&n, "acc", "Sophie,a19d,fe3"));
        assert_eq!(
            std::fs::read_to_string(&n).unwrap(),
            "acc|Sophie|a19d,fe3\n"
        );
        assert_eq!(name_of(&n, "acc"), "Sophie");
        let e = dir.join("exalt-log.txt");
        let _ = std::fs::remove_file(&e);
        assert!(add_exalt(&e, "acc", 782, [1, 2, 3, 4, 5, 6, 7, 8], 10));
        assert!(!add_exalt(&e, "acc", 782, [1, 2, 3, 4, 5, 6, 7, 8], 11));
        assert_eq!(read_exalts(&e)[0].total(), 36);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
