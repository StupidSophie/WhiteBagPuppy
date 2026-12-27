//! Settings > Something not working? (Java `Doctor`): the Connection check (does Biscuit know your link, is the
//! leaderboard getting through, can the pup see the game, can it save) and Copy debug info, a summary to paste to
//! Sophie with links, codes, Discord ids and your user name hidden. Neither posts anything.

use std::sync::OnceLock;

use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Ok,
    Warn,
    Bad,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub mark: Mark,
    pub title: String,
    pub detail: String,
}

impl Line {
    pub fn new(mark: Mark, title: impl Into<String>, detail: impl Into<String>) -> Line {
        Line {
            mark,
            title: title.into(),
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let m = match self.mark {
            Mark::Ok => "OK",
            Mark::Warn => "WARN",
            Mark::Bad => "BAD",
            Mark::Info => "INFO",
        };
        write!(
            f,
            "[{m}] {}{}",
            self.title,
            if self.detail.is_empty() {
                String::new()
            } else {
                format!(" - {}", self.detail)
            }
        )
    }
}

/// "everything looks good!" or "1 problem and 2 things to look at."
pub fn summary(lines: &[Line]) -> String {
    let bad = lines.iter().filter(|l| l.mark == Mark::Bad).count();
    let warn = lines.iter().filter(|l| l.mark == Mark::Warn).count();
    if bad == 0 && warn == 0 {
        return "everything looks good!".into();
    }
    let mut p = Vec::new();
    if bad > 0 {
        p.push(format!(
            "{bad} {}",
            if bad == 1 { "problem" } else { "problems" }
        ));
    }
    if warn > 0 {
        p.push(format!(
            "{warn} {} to look at",
            if warn == 1 { "thing" } else { "things" }
        ));
    }
    format!("{}.", p.join(" and "))
}

/// "just now", "5 minutes ago", "2 days ago".
pub fn ago(secs: i64) -> String {
    let s = secs.max(0);
    match s {
        0..=1 => "just now".into(),
        2..=59 => format!("{s} seconds ago"),
        60..=3599 => format!(
            "{} {}",
            s / 60,
            if s / 60 == 1 {
                "minute ago"
            } else {
                "minutes ago"
            }
        ),
        3600..=86399 => format!(
            "{} {}",
            s / 3600,
            if s / 3600 == 1 {
                "hour ago"
            } else {
                "hours ago"
            }
        ),
        _ => format!(
            "{} {}",
            s / 86400,
            if s / 86400 == 1 {
                "day ago"
            } else {
                "days ago"
            }
        ),
    }
}

/// ("https://host", "code") from a Biscuit link.
pub fn base_and_code(link: &str) -> Option<(String, String)> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"^(https?://[^/?#\s]+)/pup/post\?code=([\w-]+)").unwrap());
    let c = r.captures(link.trim())?;
    Some((c[1].to_string(), c[2].to_string()))
}

pub fn host(url: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"^https?://([^/?#\s]+)").unwrap());
    r.captures(url.trim())
        .map_or("?".into(), |c| c[1].to_string())
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// What Biscuit says about your link: a GET of /pup/check (status and body), or the webhook when there's no link.
pub fn biscuit(
    link: Option<&str>,
    webhook: Option<&str>,
    get: &dyn Fn(&str) -> (i32, String),
) -> Line {
    let Some(link) = link else {
        let Some(hook) = webhook else {
            return Line::new(Mark::Warn, "No Biscuit link yet", "Bags only show in the pup. Type /pup link in the Femcore Discord and paste it in Settings > Discord.");
        };
        let (code, _) = get(hook);
        return if code / 100 == 2 {
            Line::new(Mark::Ok, "Your Discord webhook works", "Tip: a Biscuit link (/pup link) posts with your Discord name and picture, and the leaderboard needs it.")
        } else if code == 401 || code == 404 {
            Line::new(Mark::Bad, "Discord says your webhook was deleted", "Type /pup link in the Femcore Discord and paste the Biscuit link in Settings > Discord.")
        } else {
            Line::new(
                Mark::Bad,
                "Couldn't reach Discord",
                if code < 0 {
                    "Check your internet connection.".to_string()
                } else {
                    format!("Discord answered {code}.")
                },
            )
        };
    };
    let Some((base, code)) = base_and_code(link) else {
        return Line::new(
            Mark::Bad,
            "Your Biscuit link looks broken",
            "Type /pup link in Discord and paste the new link in Settings > Discord.",
        );
    };
    let (status, body) = get(&format!("{base}/pup/check?code={code}"));
    match status {
        200 => {
            let j: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
            let s = |k: &str| j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let (name, bags, deaths, upe) = (s("name"), s("bags"), s("deaths"), s("upe"));
            let mut w = vec![format!("bags go to {}", if bags.is_empty() { "no channel yet (an admin can set one with /pup channel)".to_string() } else { bags.clone() })];
            if !deaths.is_empty() {
                w.push(format!("guild deaths to {deaths}"));
            }
            w.push(if upe.is_empty() { "you don't have a UPE channel yet".into() } else { format!("UPE posts to {upe}") });
            Line::new(
                if bags.is_empty() { Mark::Warn } else { Mark::Ok },
                format!("Biscuit knows your link{}", if name.is_empty() { String::new() } else { format!(" (it's {name}'s)") }),
                format!("{}.", cap(&w.join(", "))),
            )
        }
        403 => Line::new(Mark::Bad, "Biscuit doesn't know your link any more", "It was replaced or removed. Type /pup link in Discord and paste the new link in Settings > Discord."),
        404 => Line::new(Mark::Ok, "Biscuit is answering", "It's an older Biscuit, so it couldn't say more than that."),
        429 => Line::new(Mark::Info, "Biscuit is answering", "You checked a lot just now: try again in a minute for the details."),
        c if c < 0 => Line::new(
            Mark::Bad,
            format!("Couldn't reach Biscuit ({})", host(&base)),
            "Check your internet connection. If other sites work, Biscuit may be restarting: femcore.gay/status says whether it's up.",
        ),
        c => Line::new(Mark::Bad, format!("Biscuit answered with a problem ({c})"), "Try again in a few minutes (femcore.gay/status says whether Biscuit is up), or Copy debug info and send it to Sophie."),
    }
}

/// Can the pup write in its folder?
pub fn folder(dir: &std::path::Path) -> Line {
    let t = dir.join(format!("pupcheck-{}.tmp", std::process::id()));
    match std::fs::write(&t, b"x").and_then(|_| std::fs::remove_file(&t)) {
        Ok(()) => Line::new(Mark::Ok, "The pup can save in its folder", ""),
        Err(_) => Line::new(
            Mark::Bad,
            "The pup can't save in its folder",
            "Settings and logs won't stick. Move the pup's folder somewhere like Documents (not Program Files) and open it from there.",
        ),
    }
}

/// Is Npcap there (Windows; elsewhere there's nothing to install)?
pub fn npcap_installed() -> bool {
    if !cfg!(windows) {
        return true;
    }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let r = std::path::Path::new(&root).join("System32");
    r.join("Npcap").join("wpcap.dll").is_file() || r.join("wpcap.dll").is_file()
}

const HIDDEN_KEYS: [&str; 11] = [
    "url",
    "webhook",
    "ping",
    "code",
    "key",
    "token",
    "pass",
    "secret",
    "email",
    "atti.ua",
    "user.home",
];

/// Hides links (keeps the site's name), link codes, keys, email addresses, Discord ids and the user name.
pub fn redact(s: &str, home: &str) -> String {
    static R: OnceLock<[Regex; 9]> = OnceLock::new();
    let r = R.get_or_init(|| {
        [
            Regex::new(r"(?i)([A-Z]:\\Users\\)[^\\\s]+").unwrap(),
            Regex::new(r"(/home/|/Users/)[^/\s]+").unwrap(),
            Regex::new(r#"https?://([^/\s?#]+)[^\s)"']*"#).unwrap(),
            Regex::new(
                r#"(?i)\b((?:[\w-]+\.)+(?:gay|com|app|net|org|dev|io))/(?:pup|recap|api)[^\s)"']*"#,
            )
            .unwrap(),
            Regex::new(r"(?i)\b(code|key|token)=[\w.-]+").unwrap(),
            Regex::new(r"\bWBP-[\w-]+").unwrap(),
            Regex::new(r"[\w.+-]+@[\w-]+\.[\w.]+").unwrap(),
            Regex::new(r"\b\d{17,20}\b").unwrap(),
            Regex::new(r"^$").unwrap(),
        ]
    });
    let mut s = s.to_string();
    if home.len() > 3 {
        s = s.replace(home, "%USERPROFILE%");
    }
    s = r[0].replace_all(&s, "${1}<you>").into_owned();
    s = r[1].replace_all(&s, "${1}<you>").into_owned();
    s = r[2].replace_all(&s, "${1}/(hidden)").into_owned();
    s = r[3].replace_all(&s, "${1}/(hidden)").into_owned();
    s = r[4].replace_all(&s, "${1}=(hidden)").into_owned();
    s = r[5].replace_all(&s, "WBP-(hidden)").into_owned();
    s = r[6].replace_all(&s, "(email hidden)").into_owned();
    r[7].replace_all(&s, "(id hidden)").into_owned()
}

/// The settings for the debug info: links and ids hidden, long values cut.
pub fn settings_lines(
    settings: &std::collections::BTreeMap<String, String>,
    home: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    for (k, v) in settings {
        if k.starts_with("lastDrop.")
            || k.starts_with("recap.last.")
            || k.starts_with("atti.")
            || k == "chat.pings"
        {
            continue;
        }
        let hide = HIDDEN_KEYS.iter().any(|h| k.to_lowercase().contains(h));
        let mut v = if hide {
            if v.trim().is_empty() {
                "(empty)".into()
            } else {
                "(set)".into()
            }
        } else {
            redact(v, home)
        };
        if v.chars().count() > 80 {
            v = v.chars().take(80).collect::<String>() + "...";
        }
        out.push(format!("  {k} = {v}"));
    }
    out
}

/// The PC's memory: total and available bytes (Linux: /proc/meminfo; Windows asks the system, in the window).
pub fn meminfo(text: &str) -> Option<(u64, u64)> {
    let kb = |key: &str| -> Option<u64> {
        let l = text.lines().find(|l| l.starts_with(key))?;
        l[key.len()..]
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()
            .map(|v| v * 1024)
    };
    let total = kb("MemTotal:")?;
    let free = kb("MemAvailable:").or_else(|| kb("MemFree:"))?;
    (total > 0).then_some((total, free))
}

/// Memory this full slows everything down (Java `PcHealth.HIGH_PERCENT`).
pub const MEMORY_HIGH: i32 = 90;

/// How full the memory is, in percent, and "12.4 of 15.7 GB" (Java `PcHealth.memoryPercent` and `memoryText`).
pub fn memory_use(total: u64, free: u64) -> (i32, String) {
    let used = total.saturating_sub(free);
    (
        (100.0 * used as f64 / total as f64).round() as i32,
        format!("{:.1} of {:.1} GB", used as f64 / 1e9, total as f64 / 1e9),
    )
}

/// The Doctor's line about the PC's memory (Java `Doctor.pc`).
pub fn memory_line(total: u64, free: u64) -> Line {
    let (used, text) = memory_use(total, free);
    if used >= MEMORY_HIGH {
        Line::new(
            Mark::Warn,
            format!("Your PC is low on memory ({used}% used, {text})"),
            "The game, the pup and everything else slow down when memory is this full. Close Chrome and other apps you're not using while you play, turn off Discord's hardware acceleration, and restart the game every few hours.",
        )
    } else {
        Line::new(
            Mark::Ok,
            format!("Your PC has memory to spare ({used}% used)"),
            "",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_as_the_java_says_it() {
        let m =
            meminfo("MemTotal:       16000000 kB\nMemFree:  100 kB\nMemAvailable:    1000000 kB\n")
                .unwrap();
        assert_eq!(m, (16_384_000_000, 1_024_000_000));
        assert_eq!(memory_use(m.0, m.1), (94, "15.4 of 16.4 GB".to_string()));
        assert_eq!(memory_line(m.0, m.1).mark, Mark::Warn);
        assert_eq!(
            memory_line(16_000_000_000, 8_000_000_000).title,
            "Your PC has memory to spare (50% used)"
        );
        assert!(meminfo("nothing").is_none());
    }

    #[test]
    fn hides_whats_private() {
        let s = redact("posted to https://biscuit.femcore.gay/pup/post?code=WBP-abc123 by 123456789012345678 at C:\\Users\\sophie\\pup, me@mail.com, key=abcd", "");
        assert_eq!(s, "posted to biscuit.femcore.gay/(hidden) by (id hidden) at C:\\Users\\<you>\\pup, (email hidden), key=(hidden)");
        assert_eq!(
            base_and_code("https://b.example.com/pup/post?code=AB-12"),
            Some(("https://b.example.com".into(), "AB-12".into()))
        );
        assert_eq!(
            summary(&[
                Line::new(Mark::Bad, "x", ""),
                Line::new(Mark::Warn, "y", "")
            ]),
            "1 problem and 1 thing to look at."
        );
        let l = biscuit(
            Some("https://b.example.com/pup/post?code=ABC"),
            None,
            &|_| (200, "{\"name\":\"Sophie\",\"bags\":\"#loot\"}".into()),
        );
        assert_eq!(
            (l.mark, l.title.as_str()),
            (Mark::Ok, "Biscuit knows your link (it's Sophie's)")
        );
        assert_eq!(ago(3700), "1 hour ago");
    }
}
