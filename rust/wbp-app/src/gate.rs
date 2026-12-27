//! The /pup link lock (Java 2.34.80, `LinkGate` and `LinkHealth`): the pup only works with a Femcore /pup link. At
//! start (and every 6 hours) it asks Biscuit whether the link is still on (GET /pup/check). A link Biscuit turned off,
//! or no link at all, locks the pup until a working one is pasted. If Biscuit can't be reached, a link that worked in
//! the last 3 days keeps working, so an outage doesn't lock everyone out. Biscuit's answers to posts count too: a
//! refused link (401 or 403) is dead (`wbp_post::health`).

use std::time::Duration;

use crate::Settings;
use sha2::{Digest, Sha256};

/// How long a link that worked keeps working while Biscuit can't be reached (seconds).
pub const GRACE: i64 = 3 * 86400;
/// How often a running pup asks again.
pub const RECHECK: Duration = Duration::from_secs(6 * 3600);

/// Why it's locked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// no link
    None,
    Checking,
    /// Biscuit turned it off
    Dead,
    /// Biscuit couldn't be reached and the link hasn't worked lately
    Offline,
}

/// What an answer from Biscuit means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Dead,
    NoAnswer,
}

/// Biscuit's answer: 2xx the link is on, 401/403 it's off; anything else (or no connection, -1) says nothing.
pub fn answer_of(code: i32) -> Answer {
    if code / 100 == 2 {
        Answer::Ok
    } else if code == 401 || code == 403 {
        Answer::Dead
    } else {
        Answer::NoAnswer
    }
}

/// A short hash of the link, so the saved "it worked" is for this link only (Java's `fingerprint`).
pub fn fingerprint(link: &str) -> String {
    let h = Sha256::digest(java_trim(link).as_bytes());
    h[..8].iter().map(|b| format!("{b:02x}")).collect()
}

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// Remembers that this link worked just now (seconds).
pub fn worked(s: &mut Settings, link: &str, now: i64) {
    s.set("link.okAt", now.to_string());
    s.set("link.okFor", fingerprint(link));
}

/// Forgets a link that Biscuit turned off, so the grace time can't carry it on.
pub fn forget(s: &mut Settings) {
    s.remove("link.okAt");
    s.remove("link.okFor");
}

/// Whether this link worked within the grace time.
pub fn recently_ok(s: &Settings, link: Option<&str>, now: i64) -> bool {
    let Some(link) = link else { return false };
    if s.get("link.okFor").unwrap_or("") != fingerprint(link) {
        return false;
    }
    match s.get("link.okAt").unwrap_or("0").trim().parse::<i64>() {
        Ok(at) => at > 0 && at <= now + 60 && now - at <= GRACE,
        Err(_) => false,
    }
}

/// What to do with an answer: none to stay open, else why it's locked.
pub fn decide(link: Option<&str>, a: Answer, recently_ok: bool) -> Option<Why> {
    if link.is_none() {
        return Some(Why::None);
    }
    match a {
        Answer::Ok => None,
        Answer::Dead => Some(Why::Dead),
        Answer::NoAnswer => (!recently_ok).then_some(Why::Offline),
    }
}

/// What to do at start: locked (and why), or open.
pub fn at_start(s: &Settings, link: Option<&str>, now: i64) -> Option<Why> {
    match link {
        None => Some(Why::None),
        Some(_) if recently_ok(s, link, now) => None,
        Some(_) => Some(Why::Checking),
    }
}

/// The lock screen's words for each reason.
pub fn message(why: Why) -> &'static str {
    match why {
        Why::Checking => "Checking your /pup link with Biscuit...",
        Why::Dead => {
            "Biscuit isn't taking your link any more (each new /pup link turns the old one off). Type /pup link again \
             and paste the new one."
        }
        Why::Offline => "Couldn't reach Biscuit to check your link. Check your internet, then press Try again.",
        Why::None => {
            "White Bag Puppy is for Femcore members. Type /pup link in the Femcore Discord and paste the link Biscuit \
             gives you."
        }
    }
}

/// The site and code of a /pup link (Java's `Doctor.baseAndCode`).
pub fn base_and_code(link: &str) -> Option<(String, String)> {
    let t = java_trim(link);
    let rest = t
        .strip_prefix("https://")
        .map(|r| ("https://", r))
        .or_else(|| t.strip_prefix("http://").map(|r| ("http://", r)))?;
    let (scheme, rest) = rest;
    let host_end = rest
        .find(['/', '?', '#', ' ', '\t', '\n', '\r', '\x0B', '\x0C'])
        .unwrap_or(rest.len());
    if host_end == 0 {
        return None;
    }
    let (host, path) = rest.split_at(host_end);
    let code_part = path.strip_prefix("/pup/post?code=")?;
    let code: String = code_part
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if code.is_empty() {
        return None;
    }
    Some((format!("{scheme}{host}"), code))
}

/// Asks Biscuit about a link: the HTTP status, -1 if it couldn't connect or the link is broken.
pub fn ask(link: &str, user_agent: &str) -> i32 {
    let Some((base, code)) = base_and_code(link) else {
        return -1;
    };
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(10))
        .user_agent(user_agent)
        .build();
    match agent.get(&format!("{base}/pup/check?code={code}")).call() {
        Ok(r) => r.status() as i32,
        Err(ureq::Error::Status(c, _)) => c as i32,
        Err(_) => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules() {
        assert_eq!(answer_of(200), Answer::Ok);
        assert_eq!(answer_of(204), Answer::Ok);
        assert_eq!(answer_of(401), Answer::Dead);
        assert_eq!(answer_of(403), Answer::Dead);
        assert_eq!(answer_of(500), Answer::NoAnswer);
        assert_eq!(answer_of(-1), Answer::NoAnswer);
        let l = Some("https://femcore.gay/pup/post?code=WBP-a1");
        assert_eq!(decide(None, Answer::Ok, true), Some(Why::None));
        assert_eq!(decide(l, Answer::Ok, false), None);
        assert_eq!(decide(l, Answer::Dead, true), Some(Why::Dead));
        assert_eq!(decide(l, Answer::NoAnswer, true), None);
        assert_eq!(decide(l, Answer::NoAnswer, false), Some(Why::Offline));
    }

    #[test]
    fn grace_is_for_this_link_and_three_days() {
        let mut s = Settings::default();
        let l = "https://femcore.gay/pup/post?code=WBP-a1";
        assert_eq!(at_start(&s, None, 1000), Some(Why::None));
        assert_eq!(at_start(&s, Some(l), 1000), Some(Why::Checking));
        worked(&mut s, l, 1000);
        assert!(recently_ok(&s, Some(l), 1000 + GRACE));
        assert!(!recently_ok(&s, Some(l), 1001 + GRACE));
        assert!(!recently_ok(
            &s,
            Some("https://femcore.gay/pup/post?code=WBP-b2"),
            1000
        ));
        assert!(
            !recently_ok(&s, Some(l), 900),
            "a time from the future doesn't count"
        );
        assert_eq!(at_start(&s, Some(l), 2000), None);
        forget(&mut s);
        assert!(!recently_ok(&s, Some(l), 1000));
        assert_eq!(fingerprint(l).len(), 16);
        assert_eq!(fingerprint(&format!(" {l} ")), fingerprint(l));
    }

    #[test]
    fn site_and_code() {
        assert_eq!(
            base_and_code(" https://femcore.gay/pup/post?code=WBP-a_1&kind=bags"),
            Some(("https://femcore.gay".into(), "WBP-a_1".into()))
        );
        assert_eq!(base_and_code("https://femcore.gay/other?code=x"), None);
        assert_eq!(base_and_code("ftp://x/pup/post?code=a"), None);
    }
}
