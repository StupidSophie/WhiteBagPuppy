//! Whether Biscuit still takes your /pup link (Java 2.34.57/80, `LinkHealth`): each new /pup link turns the old one
//! off. Biscuit's answers to posts set it (a refused link: 401 or 403; anything getting through clears it); the window
//! locks while it's dead.

use std::sync::atomic::{AtomicU8, Ordering};

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// 0: fine (or not known), 1: Biscuit refused the link.
static DEAD: AtomicU8 = AtomicU8::new(0);

/// Whether Biscuit has refused the link (from a post's answer).
pub fn dead() -> bool {
    DEAD.load(Ordering::Relaxed) == 1
}

/// One of Biscuit's answers to your link: 2xx it works, 401/403 it's been turned off; anything else says nothing
/// (Java's `LinkHealth.answered`).
pub fn answered(url: &str, code: i32) {
    let plain = crate::message::is_biscuit_link(url) || {
        // a death post's link carries its details after &kind=deaths
        let t = java_trim(url);
        match t.find("&kind=") {
            Some(k) => {
                let after = &t[k + 6..];
                let end = after.find('&').map_or(t.len(), |e| k + 6 + e);
                crate::message::is_biscuit_link(&t[..end])
            }
            None => false,
        }
    };
    if !plain {
        return;
    }
    if (200..300).contains(&code) {
        DEAD.store(0, Ordering::Relaxed);
    } else if code == 401 || code == 403 {
        DEAD.store(1, Ordering::Relaxed);
    }
}

/// A new link was pasted: the benefit of the doubt until Biscuit answers.
pub fn new_link() {
    DEAD.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_from_answers() {
        new_link();
        answered("https://discord.com/api/webhooks/1/x", 401);
        assert!(!dead(), "not Biscuit");
        answered(
            "https://femcore.gay/pup/post?code=a&kind=deaths&key=sophie&name=Sophie",
            403,
        );
        assert!(dead());
        answered("https://femcore.gay/pup/post?code=a&kind=bags", 200);
        assert!(!dead());
    }
}
