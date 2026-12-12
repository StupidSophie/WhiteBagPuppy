//! Settings, shared with the Java pup: `whitebag-notifier.properties`, read and written the way `java.util.Properties`
//! does, so either pup can open the other's file. Every key is kept, including ones only the other pup uses.
//!
//! Reading follows `Properties.load`: lines end in `\n`, `\r` or `\r\n`; a line ending in an odd number of
//! backslashes goes on to the next (whose leading blanks are dropped); `#` and `!` start comments; the key ends at the
//! first unescaped `=`, `:` or blank; and `\t \n \r \f \uXXXX` are unescaped (any other escaped character is itself).
//! The file is Latin-1 unless it starts with a byte-order mark (Notepad's UTF-8, or UTF-16 "Unicode"), as the Java
//! pup's `loadSettings` reads it. A broken `\u` escape stops the reading there, keeping the keys before it, as Java.
//! One difference: half of a character escaped in two parts (a `\uD83D` with no `\uDE00` after it) is U+FFFD here,
//! as Rust's text can't hold half a character; Java keeps the half.
//!
//! Writing follows `Properties.store(OutputStream, ...)` from Java 18 on (the pup brings Java 25): the comment, a date
//! line, then every key in the order Java sorts strings (by UTF-16 unit), with everything outside printable ASCII as
//! `\uXXXX`. The date is written in UTC (Java writes local time; it's only a comment).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The comment the Java pup writes at the top.
pub const COMMENT: &str = "White Bag Notifier settings (keep your webhook URL private)";

/// The settings file's name, in the pup's folder.
pub const FILE: &str = "whitebag-notifier.properties";

/// The file's text: by its byte-order mark (UTF-16 LE or BE, UTF-8), else Latin-1, as the Java pup reads it.
pub fn decode(b: &[u8]) -> String {
    let utf16 = |b: &[u8], le: bool| {
        let units: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&p| {
                if le {
                    u16::from_le_bytes(p)
                } else {
                    u16::from_be_bytes(p)
                }
            })
            .collect();
        let mut s = String::from_utf16_lossy(&units);
        if b.len() % 2 == 1 {
            s.push('\u{FFFD}'); // half a character at the end, as Java's decoder gives it
        }
        s
    };
    match b {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => b.iter().map(|&c| c as char).collect(),
    }
}

/// Reads properties text. The second part is the reason reading stopped early (a broken `\u` escape), if it did: the
/// keys before it are kept, as Java's `load` keeps them.
pub fn parse(text: &str) -> (BTreeMap<String, String>, Option<String>) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = BTreeMap::new();
    let mut lines = Lines { s: &units, at: 0 };
    while let Some(line) = lines.next_line() {
        let (key, value) = split(&line);
        match (unescape(key), unescape(value)) {
            (Ok(k), Ok(v)) => {
                out.insert(k, v);
            }
            (Err(e), _) | (_, Err(e)) => return (out, Some(e)),
        }
    }
    (out, None)
}

/// Java's `Properties.LineReader`: the next logical line (comments, blank lines and continuations dealt with).
struct Lines<'a> {
    s: &'a [u16],
    at: usize,
}

const SPACE: u16 = b' ' as u16;
const TAB: u16 = b'\t' as u16;
const FF: u16 = 0x0C;
const CR: u16 = b'\r' as u16;
const LF: u16 = b'\n' as u16;
const BACKSLASH: u16 = b'\\' as u16;

fn blank(c: u16) -> bool {
    c == SPACE || c == TAB || c == FF
}

impl Lines<'_> {
    /// `readLine`, step by step: a `#` or `!` where the line so far is empty starts a comment (even on a line that
    /// continues an empty one), and a line end at the very end of the file still ends a continued line.
    fn next_line(&mut self) -> Option<Vec<u16>> {
        let mut buf: Vec<u16> = Vec::new();
        let (mut skip_white, mut appended, mut backslash, mut skip_lf) =
            (true, false, false, false);
        loop {
            let Some(&c) = self.s.get(self.at) else {
                if buf.is_empty() {
                    return None;
                }
                if backslash {
                    buf.pop();
                }
                return Some(buf);
            };
            self.at += 1;
            if skip_lf {
                skip_lf = false;
                if c == LF {
                    continue;
                }
            }
            if skip_white {
                if blank(c) || (!appended && (c == CR || c == LF)) {
                    continue;
                }
                skip_white = false;
                appended = false;
            }
            if buf.is_empty() && (c == b'#' as u16 || c == b'!' as u16) {
                // a comment: the rest of the line, its end included
                loop {
                    let d = *self.s.get(self.at)?;
                    self.at += 1;
                    if d == CR || d == LF {
                        break;
                    }
                }
                skip_white = true;
                continue;
            }
            if c != LF && c != CR {
                buf.push(c);
                backslash = c == BACKSLASH && !backslash;
                continue;
            }
            // the end of a line
            if buf.is_empty() {
                skip_white = true;
                continue;
            }
            if self.at >= self.s.len() {
                if backslash {
                    buf.pop();
                }
                return Some(buf);
            }
            if !backslash {
                return Some(buf);
            }
            // goes on to the next line
            buf.pop();
            skip_white = true;
            appended = true;
            backslash = false;
            skip_lf = c == CR;
        }
    }
}

/// A logical line's key and value (still escaped), as Java's `load0` splits it.
fn split(line: &[u16]) -> (&[u16], &[u16]) {
    let limit = line.len();
    let (mut key_len, mut value_start) = (0, limit);
    let (mut has_sep, mut preceding_backslash) = (false, false);
    while key_len < limit {
        let c = line[key_len];
        if (c == b'=' as u16 || c == b':' as u16) && !preceding_backslash {
            value_start = key_len + 1;
            has_sep = true;
            break;
        } else if blank(c) && !preceding_backslash {
            value_start = key_len + 1;
            break;
        }
        preceding_backslash = c == BACKSLASH && !preceding_backslash;
        key_len += 1;
    }
    while value_start < limit {
        let c = line[value_start];
        if !blank(c) {
            if !has_sep && (c == b'=' as u16 || c == b':' as u16) {
                has_sep = true;
            } else {
                break;
            }
        }
        value_start += 1;
    }
    (&line[..key_len], &line[value_start..])
}

/// Java's `loadConvert`.
fn unescape(s: &[u16]) -> Result<String, String> {
    let mut out: Vec<u16> = Vec::with_capacity(s.len());
    let mut k = 0;
    while k < s.len() {
        let c = s[k];
        k += 1;
        if c != BACKSLASH {
            out.push(c);
            continue;
        }
        let Some(&c) = s.get(k) else { break };
        k += 1;
        out.push(match c {
            0x75 /* u */ => {
                if k + 4 > s.len() {
                    return Err("Malformed \\uxxxx encoding.".into());
                }
                let mut v: u16 = 0;
                for &d in &s[k..k + 4] {
                    let digit = char::from_u32(d as u32)
                        .and_then(|ch| ch.to_digit(16))
                        .ok_or_else(|| "Malformed \\uxxxx encoding.".to_string())?;
                    v = (v << 4) | digit as u16;
                }
                k += 4;
                v
            }
            0x74 => TAB,
            0x72 => CR,
            0x6E => LF,
            0x66 => FF,
            other => other,
        });
    }
    Ok(String::from_utf16_lossy(&out))
}

/// Java's `saveConvert` with Unicode escapes on (as `store(OutputStream, ...)` writes).
fn escape(s: &str, key: bool, out: &mut String) {
    for (k, c) in s.encode_utf16().enumerate() {
        if c > 61 && c < 127 {
            if c == BACKSLASH {
                out.push_str("\\\\");
            } else {
                out.push(c as u8 as char);
            }
            continue;
        }
        match c {
            SPACE => out.push_str(if k == 0 || key { "\\ " } else { " " }),
            TAB => out.push_str("\\t"),
            LF => out.push_str("\\n"),
            CR => out.push_str("\\r"),
            FF => out.push_str("\\f"),
            0x3D | 0x3A | 0x23 | 0x21 => {
                out.push('\\');
                out.push(c as u8 as char);
            }
            _ if !(0x20..=0x7E).contains(&c) => out.push_str(&format!("\\u{c:04X}")),
            _ => out.push(c as u8 as char),
        }
    }
}

/// Java's `writeComments`, as Latin-1 bytes: each line starts with `#`, characters past `ÿ` as `\uXXXX`.
fn comment_bytes(comment: &str, newline: &str, out: &mut Vec<u8>) {
    out.push(b'#');
    let units: Vec<u16> = comment.encode_utf16().collect();
    let mut k = 0;
    while k < units.len() {
        let c = units[k];
        k += 1;
        if c > 0xFF {
            out.extend_from_slice(format!("\\u{c:04X}").as_bytes());
        } else if c == LF || c == CR {
            if c == CR && units.get(k) == Some(&LF) {
                k += 1;
            }
            out.extend_from_slice(newline.as_bytes());
            match units.get(k) {
                Some(&n) if n == b'#' as u16 || n == b'!' as u16 => {}
                _ => out.push(b'#'),
            }
        } else {
            out.push(c as u8);
        }
    }
    out.extend_from_slice(newline.as_bytes());
}

/// The date line as Java's `Date.toString` writes it, in UTC: "Sun Dec 13 06:03:00 UTC 2026".
pub fn java_date(unix_secs: i64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = unix_secs.div_euclid(86_400);
    let secs = unix_secs.rem_euclid(86_400);
    // the civil date from days since 1970-01-01 (Howard Hinnant's method)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{} {} {:02} {:02}:{:02}:{:02} UTC {}",
        DAYS[days.rem_euclid(7) as usize],
        MONTHS[(month - 1) as usize],
        day,
        secs / 3600,
        secs % 3600 / 60,
        secs % 60,
        year
    )
}

/// The file's bytes as Java's `store(OutputStream, comment)` writes them (with `date` as its date line, and
/// `newline` between lines: Java uses the system's, `\r\n` on Windows).
pub fn store(
    map: &BTreeMap<String, String>,
    comment: Option<&str>,
    date: &str,
    newline: &str,
) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(c) = comment {
        comment_bytes(c, newline, &mut out);
    }
    out.push(b'#');
    out.extend_from_slice(date.as_bytes());
    out.extend_from_slice(newline.as_bytes());
    let mut keys: Vec<(&String, &String)> = map.iter().collect();
    // Java sorts strings by UTF-16 unit, which differs from Rust's order past U+FFFF
    keys.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let mut line = String::new();
    for (k, v) in keys {
        line.clear();
        escape(k, true, &mut line);
        line.push('=');
        escape(v, false, &mut line);
        out.extend_from_slice(line.as_bytes());
        out.extend_from_slice(newline.as_bytes());
    }
    out
}

/// The system's line ending, as Java writes it.
pub const NEWLINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// The pup's settings: every key in the file, and where it's kept.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    pub path: PathBuf,
    pub map: BTreeMap<String, String>,
}

impl Settings {
    /// Reads the settings file (none yet is no settings). The second part says what went wrong, if anything did; what
    /// could be read is kept.
    pub fn load(path: &Path) -> (Settings, Option<String>) {
        let mut s = Settings {
            path: path.to_path_buf(),
            map: BTreeMap::new(),
        };
        match std::fs::read(path) {
            Ok(b) => {
                let (map, problem) = parse(&decode(&b));
                s.map = map;
                (
                    s,
                    problem.map(|p| format!("couldn't read all of {}: {p}", path.display())),
                )
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (s, None),
            Err(e) => (s, Some(format!("couldn't read {}: {e}", path.display()))),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.map.get(key).map(String::as_str)
    }

    pub fn get_or<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.get(key).unwrap_or(default)
    }

    /// A yes/no setting, read as Java's `Boolean.parseBoolean(getProperty(key, default))`: only "true" (any case) is
    /// yes.
    pub fn flag(&self, key: &str, default: bool) -> bool {
        self.get(key)
            .map_or(default, |v| v.eq_ignore_ascii_case("true"))
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.map.insert(key.to_string(), value.into());
    }

    pub fn remove(&mut self, key: &str) {
        self.map.remove(key);
    }

    /// The file's bytes, as the Java pup writes them.
    pub fn to_bytes(&self) -> Vec<u8> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        store(&self.map, Some(COMMENT), &java_date(now), NEWLINE)
    }

    /// Writes the file: to a new file beside it first, then put in its place, so a pup closed mid-write doesn't leave
    /// half a file (the Java writes straight over it).
    pub fn save(&self) -> std::io::Result<()> {
        let bytes = self.to_bytes();
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".new");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, &bytes)?;
        if std::fs::rename(&tmp, &self.path).is_err() {
            // (Windows can refuse while something else has the file open)
            let _ = std::fs::remove_file(&tmp);
            std::fs::write(&self.path, &bytes)?;
        }
        Ok(())
    }
}
