//! The private Bag Diary sync (Java 2.34.38, `DiarySync`): the pup's diary lines, with links, codes, emails, ids and
//! your folder hidden first (`Doctor.redact`), go to Biscuit's `/pup/diary` through your `/pup` link, grouped by your
//! RotMG character. Chat is never in the diary, so it's never sent.
//!
//! The queue is written before anything is sent and kept until Biscuit says it has the batch: `pup-diary-queue.txt`
//! next to the settings, in the Java's format (`id \t base64(player) \t base64(line)`), so either pup drains what the
//! other left. Each line has its own id, so Biscuit drops a repeat if an answer was lost after it saved them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use regex::Regex;
use std::sync::OnceLock;

const BATCH: usize = 100;
const IDLE: Duration = Duration::from_secs(30);
const AFTER_SENDING: Duration = Duration::from_secs(5);
const FIRST_WAIT: Duration = Duration::from_secs(5);
const LONGEST_WAIT: Duration = Duration::from_secs(300);
/// The queue's file name, next to the settings (the Java's, beside `pup-log.txt`).
pub const QUEUE_FILE: &str = "pup-diary-queue.txt";

// ------------------------------------------------------------------------------------------------ what's sent

/// Java's `LogTabs.noEmoji`: drops arrows, symbols, dingbats, emoji and variation selectors, then trims.
pub fn no_emoji(s: &str) -> String {
    let kept: String = s
        .chars()
        .filter(|&c| {
            let cp = c as u32;
            cp < 0x2190 || (cp > 0x2BFF && cp < 0x1F000 && !(0xFE00..=0xFE0F).contains(&cp))
        })
        .collect();
    java_trim(&kept).to_string()
}

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

struct Hide {
    users: Regex,
    homes: Regex,
    url: Regex,
    bare_link: Regex,
    code: Regex,
    wbp_code: Regex,
    email: Regex,
    snowflake: Regex,
}

/// A word matched without minding case, in ASCII only (Java's `(?i)`; Rust's would fold Unicode too).
fn ci(word: &str) -> String {
    word.chars()
        .map(|c| {
            if c.is_ascii_alphabetic() {
                format!("[{}{}]", c.to_ascii_uppercase(), c.to_ascii_lowercase())
            } else {
                regex::escape(&c.to_string())
            }
        })
        .collect()
}

/// The Java's patterns (`Doctor`), with its ASCII meanings of \w, \s, \d, \b and (?i) spelled out (Rust's are
/// Unicode).
fn hide() -> &'static Hide {
    static H: OnceLock<Hide> = OnceLock::new();
    H.get_or_init(|| {
        const W: &str = "[A-Za-z0-9_]";
        const NOT_S: &str = r"\x20\t\n\x0B\f\r";
        const B: &str = r"(?-u:\b)";
        let r = |p: String| Regex::new(&p).unwrap();
        let tlds = ["gay", "com", "app", "net", "org", "dev", "io"]
            .map(ci)
            .join("|");
        let paths = ["pup", "recap", "api"].map(ci).join("|");
        Hide {
            users: r(format!(r"([A-Za-z]:\\{}\\)[^\\{NOT_S}]+", ci("Users"))),
            homes: r(format!(r"(/home/|/Users/)[^/{NOT_S}]+")),
            url: r(format!(r#"https?://([^/{NOT_S}?#]+)[^{NOT_S})"']*"#)),
            bare_link: r(format!(
                r#"{B}((?:(?:{W}|-)+\.)+(?:{tlds}))/(?:{paths})[^{NOT_S})"']*"#
            )),
            code: r(format!(
                r"{B}({}|{}|{})=(?:{W}|[.-])+",
                ci("code"),
                ci("key"),
                ci("token")
            )),
            wbp_code: r(format!(r"{B}WBP-(?:{W}|-)+")),
            email: r(format!(r"(?:{W}|[.+-])+@(?:{W}|-)+\.(?:{W}|\.)+")),
            snowflake: r(format!(r"{B}[0-9]{{17,20}}{B}")),
        }
    })
}

/// Java's `Doctor.redact`: your folder, links, codes and keys, `WBP-` codes, emails and Discord ids hidden.
pub fn redact(s: &str, home: &str) -> String {
    let h = hide();
    let mut s = s.to_string();
    if home.chars().count() > 3 {
        s = s.replace(home, "%USERPROFILE%");
    }
    s = h.users.replace_all(&s, "${1}<you>").into_owned();
    s = h.homes.replace_all(&s, "${1}<you>").into_owned();
    s = h.url.replace_all(&s, "${1}/(hidden)").into_owned();
    s = h.bare_link.replace_all(&s, "${1}/(hidden)").into_owned();
    s = h.code.replace_all(&s, "${1}=(hidden)").into_owned();
    s = h.wbp_code.replace_all(&s, "WBP-(hidden)").into_owned();
    s = h.email.replace_all(&s, "(email hidden)").into_owned();
    s = h.snowflake.replace_all(&s, "(id hidden)").into_owned();
    s
}

/// Your home folder, as Java's `user.home`.
pub fn home_dir() -> String {
    std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()
}

/// A diary line as it's kept and sent: "2026-12-19 01:35:00  the line", emoji gone, hidden bits hidden, on one line.
pub fn entry_line(stamp: &str, msg: &str, home: &str) -> String {
    let safe = redact(&no_emoji(msg), home).replace(['\n', '\r'], " ");
    format!("{stamp}  {safe}")
}

/// The Bag Diary's address for a `/pup` link (only a proper one: the Java's check), or none.
pub fn diary_url(link: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"^https?://[^ \t\n\x0B\f\r/?#]+/pup/post\?code=[A-Za-z0-9_-]+(?:&kind=[A-Za-z0-9_]+)?$").unwrap()
    });
    re.is_match(link)
        .then(|| link.replacen("/pup/post?", "/pup/diary?", 1))
}

/// Java's `DiarySync.escape` (a JSON string's inside).
fn escape(v: &str) -> String {
    let mut b = String::with_capacity(v.len() + 16);
    for c in v.chars() {
        match c {
            '\\' | '"' => {
                b.push('\\');
                b.push(c);
            }
            '\n' => b.push_str("\\n"),
            '\r' => b.push_str("\\r"),
            '\t' => b.push_str("\\t"),
            c if (c as u32) < 32 => b.push(' '),
            c => b.push(c),
        }
    }
    b
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub player: String,
    pub line: String,
}

/// The body sent for a batch.
pub fn batch_json(entries: &[Entry]) -> String {
    let mut json = String::from("{\"entries\":[");
    for (i, e) in entries.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str(&format!(
            "{{\"id\":\"{}\",\"player\":\"{}\",\"line\":\"{}\"}}",
            escape(&e.id),
            escape(&e.player),
            escape(&e.line)
        ));
    }
    json.push_str("]}");
    json
}

// ------------------------------------------------------------------------------------------------ the queue file

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                out.push(B64[(n >> (18 - 6 * k)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn unb64(s: &str) -> Option<Vec<u8>> {
    let s = s.as_bytes();
    if !s.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    for c in s.chunks(4) {
        let mut n = 0u32;
        let mut pad = 0;
        for (k, &b) in c.iter().enumerate() {
            let v = match b {
                b'=' if k >= 2 => {
                    pad += 1;
                    0
                }
                _ if pad > 0 => return None,
                _ => B64.iter().position(|&x| x == b)? as u32,
            };
            n = n << 6 | v;
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(out)
}

/// The queue's rows, as the Java reads them (older rows had only id and line).
pub fn read_queue(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    for row in text.lines() {
        let Some(first) = row.find('\t') else {
            continue;
        };
        if first == 0 || first == row.len() - 1 {
            continue;
        }
        let id = &row[..first];
        let rest = &row[first + 1..];
        let (player, line) = match rest.find('\t') {
            None => (Some(Vec::new()), unb64(rest)),
            Some(second) => (unb64(&rest[..second]), unb64(&rest[second + 1..])),
        };
        let (Some(player), Some(line)) = (player, line) else {
            continue;
        };
        let (Ok(player), Ok(line)) = (String::from_utf8(player), String::from_utf8(line)) else {
            continue;
        };
        if id.chars().count() <= 80 && player.chars().count() <= 40 && line.chars().count() <= 2000
        {
            out.push(Entry {
                id: id.to_string(),
                player,
                line,
            });
        }
    }
    out
}

pub fn write_queue(entries: &[Entry]) -> String {
    entries
        .iter()
        .map(|e| {
            format!(
                "{}\t{}\t{}\n",
                e.id,
                b64(e.player.as_bytes()),
                b64(e.line.as_bytes())
            )
        })
        .collect()
}

/// A random id like Java's `UUID.randomUUID()`.
fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut bits = [0u8; 16];
    for half in 0..2 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        h.write_usize(half);
        bits[half * 8..half * 8 + 8].copy_from_slice(&h.finish().to_le_bytes());
    }
    bits[6] = (bits[6] & 0x0f) | 0x40;
    bits[8] = (bits[8] & 0x3f) | 0x80;
    let x: String = bits.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &x[0..8],
        &x[8..12],
        &x[12..16],
        &x[16..20],
        &x[20..32]
    )
}

// ------------------------------------------------------------------------------------------------ the sender

struct Inner {
    pending: Vec<Entry>,
    /// the `/pup` link, or none: nothing is sent (the queue waits)
    link: Option<String>,
}

/// The queue and the thread that sends it.
pub struct Diary {
    file: PathBuf,
    inner: Arc<(Mutex<Inner>, Condvar)>,
}

impl Diary {
    /// Reads what's queued in `dir` and starts sending (a queue left last time drains even before a new line).
    pub fn start(dir: &Path, link: Option<String>, user_agent: &str) -> Diary {
        let file = dir.join(QUEUE_FILE);
        let pending = std::fs::read_to_string(&file)
            .map(|t| read_queue(&t))
            .unwrap_or_default();
        let inner = Arc::new((Mutex::new(Inner { pending, link }), Condvar::new()));
        let d = Diary { file, inner };
        let (inner, file, agent) = (d.inner.clone(), d.file.clone(), user_agent.to_string());
        std::thread::Builder::new()
            .name("bag diary sync".into())
            .spawn(move || run(inner, file, agent))
            .ok();
        d
    }

    /// A new `/pup` link (or none).
    pub fn set_link(&self, link: Option<String>) {
        let (m, cv) = &*self.inner;
        m.lock().unwrap().link = link;
        cv.notify_all();
    }

    /// A diary line (already made with [`entry_line`]) for this character.
    pub fn add(&self, line: String, player: &str) {
        if line.is_empty() {
            return;
        }
        let player: String = player.trim().chars().take(40).collect();
        let (m, cv) = &*self.inner;
        let mut g = m.lock().unwrap();
        g.pending.push(Entry {
            id: new_id(),
            player,
            line,
        });
        if save(&self.file, &g.pending).is_err() {
            g.pending.pop(); // as the Java: a line that can't be kept isn't sent either
            return;
        }
        cv.notify_all();
    }

    pub fn waiting(&self) -> usize {
        self.inner.0.lock().unwrap().pending.len()
    }
}

fn save(file: &Path, entries: &[Entry]) -> std::io::Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = file.with_extension("txt.tmp");
    std::fs::write(&tmp, write_queue(entries))?;
    std::fs::rename(&tmp, file)
}

fn run(inner: Arc<(Mutex<Inner>, Condvar)>, file: PathBuf, user_agent: String) {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(10))
        .user_agent(&user_agent)
        .build();
    let mut wait = FIRST_WAIT;
    loop {
        let (batch, link) = {
            let (m, cv) = &*inner;
            let mut g = m.lock().unwrap();
            while g.pending.is_empty() {
                g = cv.wait(g).unwrap();
            }
            (
                g.pending[..g.pending.len().min(BATCH)].to_vec(),
                g.link.clone(),
            )
        };
        let Some(url) = link.as_deref().and_then(diary_url) else {
            pause(&inner, IDLE);
            continue;
        };
        let sent = agent
            .post(&url)
            .set("Content-Type", "application/json; charset=utf-8")
            .send_string(&batch_json(&batch))
            .is_ok_and(|r| (200..300).contains(&r.status()));
        if sent {
            let (m, _) = &*inner;
            let mut g = m.lock().unwrap();
            let kept: Vec<Entry> = g
                .pending
                .iter()
                .filter(|e| !batch.iter().any(|b| b.id == e.id))
                .cloned()
                .collect();
            // if the file can't be rewritten, keep them all: sending again is safe (Biscuit drops repeats)
            if save(&file, &kept).is_ok() {
                g.pending = kept;
                wait = FIRST_WAIT;
            }
            drop(g);
            pause(&inner, AFTER_SENDING);
        } else {
            pause(&inner, wait);
            wait = (wait * 2).min(LONGEST_WAIT);
        }
    }
}

/// Waits, but a new link cuts it short.
fn pause(inner: &Arc<(Mutex<Inner>, Condvar)>, d: Duration) {
    let (m, cv) = &**inner;
    let g = m.lock().unwrap();
    let link = g.link.clone();
    let _ = cv.wait_timeout_while(g, d, |g| g.link == link);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_both_ways() {
        for s in [
            "",
            "a",
            "ab",
            "abc",
            "abcd",
            "Kiinguu",
            "caf\u{e9} \u{1F436}",
        ] {
            assert_eq!(unb64(&b64(s.as_bytes())).unwrap(), s.as_bytes(), "{s}");
        }
        assert_eq!(b64(b"Sophie"), "U29waGll");
        assert_eq!(unb64("bad"), None);
        assert_eq!(unb64("ab=c"), None);
    }

    #[test]
    fn the_queue_reads_like_the_java() {
        let rows = write_queue(&[Entry {
            id: "id-1".into(),
            player: "Sophie".into(),
            line: "2026-12-19 01:35:00  White bag!".into(),
        }]);
        assert_eq!(
            rows,
            "id-1\tU29waGll\tMjAyNi0xMi0xOSAwMTozNTowMCAgV2hpdGUgYmFnIQ==\n"
        );
        let back = read_queue(&(rows + "old\taGk=\n\tnope\nbroken\n"));
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].player, "Sophie");
        assert_eq!(
            (
                back[1].id.as_str(),
                back[1].player.as_str(),
                back[1].line.as_str()
            ),
            ("old", "", "hi")
        );
    }

    #[test]
    fn only_proper_links() {
        assert_eq!(
            diary_url("https://femcore.gay/pup/post?code=AbC-1_2").as_deref(),
            Some("https://femcore.gay/pup/diary?code=AbC-1_2")
        );
        assert!(diary_url("https://femcore.gay/pup/post?code=x&kind=bags").is_some());
        assert!(diary_url("https://femcore.gay/pup/post?code=x&other=1").is_none());
        assert!(diary_url("https://discord.com/api/webhooks/1/abc").is_none());
    }

    #[test]
    fn ids_look_like_uuids() {
        let (a, b) = (new_id(), new_id());
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
    }

    #[test]
    fn json_like_the_java() {
        let j = batch_json(&[Entry {
            id: "1".into(),
            player: "Me".into(),
            line: "a \"b\"\\\t\u{1}".into(),
        }]);
        assert_eq!(
            j,
            r#"{"entries":[{"id":"1","player":"Me","line":"a \"b\"\\\t "}]}"#
        );
    }
}
