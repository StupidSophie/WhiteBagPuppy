//! Which pup this is (Java V1, `UpdateCheck.VERSION` and `name`): the Rust window follows the Java pup's version, 3.1,
//! shown as "V1". From 3.1 on versions are called V1, V2 ... (3.1 is V1, 3.2 is V2, a test build 3.1.4 is V1.4); the
//! tag behind it keeps counting up, so older pups (which compare tags as numbers) still see each one as newer. Older
//! versions keep their own numbers (2.34.80).

/// The Java version this Rust pup matches.
pub const VERSION: &str = "3.1";

/// What a version is called: "V1" for 3.1, "V1.4" for 3.1.4, "2.34.80" for 2.34.80.
pub fn name(v: &str) -> String {
    let mut s = v.trim();
    if let Some(rest) = s.strip_prefix(['v', 'V']) {
        s = rest;
    }
    match s.strip_prefix("3.") {
        Some(rest) if !rest.is_empty() => format!("V{rest}"),
        _ => s.to_string(),
    }
}

/// This pup's version as it's shown ("V1").
pub fn shown() -> String {
    name(VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_like_the_java() {
        assert_eq!(name("3.1"), "V1");
        assert_eq!(name("3.2"), "V2");
        assert_eq!(name("3.1.4"), "V1.4");
        assert_eq!(name("v3.1"), "V1");
        assert_eq!(name("2.34.80"), "2.34.80");
        assert_eq!(name("3."), "3.");
        assert_eq!(name(" V3.10 "), "V10");
        assert_eq!(shown(), "V1");
    }
}
