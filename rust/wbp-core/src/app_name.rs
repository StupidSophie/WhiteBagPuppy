//! The name the pup goes by (Java 2.34.51, `AppName`): this one is "Rust Puppy", or "Rust Ouppy" (Settings, "Call me
//! Rust Ouppy", saved as `app.name`, shared with the Java pup's "White Bag Ouppy" switch). Used for the window and
//! taskbar, the pup's own pages and the posts it sends to Discord. Not changed: file names, and the version tag
//! Biscuit reads (WhiteBagPuppy/rust-x.y.z).

use std::sync::RwLock;

pub const DEFAULT: &str = "Rust Puppy";
pub const OUPPY: &str = "Rust Ouppy";
/// What `app.name` says when the Ouppy switch is on (the Java pup's name for it, so both pups agree).
pub const OUPPY_SETTING: &str = "White Bag Ouppy";
pub const MAX: usize = 24;

static NAME: RwLock<String> = RwLock::new(String::new());

/// The name now.
pub fn get() -> String {
    let n = NAME.read().map(|n| n.clone()).unwrap_or_default();
    if n.is_empty() {
        DEFAULT.to_string()
    } else {
        n
    }
}

/// Uses this name (blank, or only spaces and odd characters, means the usual "Rust Puppy"); true if it changed.
pub fn set(wanted: &str) -> bool {
    let n = clean(wanted);
    if n == get() {
        return false;
    }
    if let Ok(mut w) = NAME.write() {
        *w = n;
    }
    true
}

/// The name from the settings' `app.name`: only "White Bag Ouppy" counts, anything else is the usual name (the Java's
/// start-up).
pub fn from_setting(v: Option<&str>) -> &'static str {
    if v == Some(OUPPY_SETTING) || v == Some(OUPPY) {
        OUPPY
    } else {
        DEFAULT
    }
}

pub fn is_custom() -> bool {
    get() != DEFAULT
}

/// One line, no control characters or quotes, at most [`MAX`] characters; blank means the usual name (Java's `clean`).
pub fn clean(s: &str) -> String {
    let kept: String = s
        .chars()
        .filter(|&c| !(c.is_control() || c == '"' || c == '\\'))
        .collect();
    let t = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    // the Java counts UTF-16 units; names this long are rare enough that chars do
    let t: String = if t.chars().count() > MAX {
        t.chars().take(MAX).collect::<String>().trim().to_string()
    } else {
        t
    };
    if t.is_empty() {
        DEFAULT.to_string()
    } else {
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning_like_the_java() {
        assert_eq!(clean(""), DEFAULT);
        assert_eq!(clean("  \t "), DEFAULT);
        assert_eq!(clean(" Rust   Ouppy "), OUPPY);
        assert_eq!(clean("White Bag\tOuppy"), "White BagOuppy"); // a tab is a control character: gone, as in the Java
        assert_eq!(clean("a\"b\\c\u{7}"), "abc");
        assert_eq!(
            clean("abcdefghijklmnopqrstuvw yz"),
            "abcdefghijklmnopqrstuvw"
        );
        assert_eq!(from_setting(Some(OUPPY)), OUPPY);
        // the shared setting the Java pup writes
        assert_eq!(from_setting(Some("White Bag Ouppy")), OUPPY);
        assert_eq!(from_setting(Some("Bob")), DEFAULT);
        assert_eq!(from_setting(None), DEFAULT);
    }
}
