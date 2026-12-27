//! Updates for Rust Puppy (Java `UpdateCheck`): the newest GitHub release tagged `rust-<version>` (marked as a
//! pre-release, so the Java pup's own check never picks it) with `rust-puppy.exe` on it. The download is checked
//! against the SHA-256 GitHub lists for it, when it lists one.

use sha2::{Digest, Sha256};

pub const DEFAULT_REPO: &str = "StupidSophie/WhiteBagPuppy";
pub const ASSET: &str = "rust-puppy.exe";
pub const TAG_PREFIX: &str = "rust-";

/// A newer release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub tag: String,
    pub version: String,
    pub page: String,
    pub url: String,
    /// lower-case hex, when GitHub said
    pub sha256: Option<String>,
}

/// The repo to check: "update.repo" if set, else the default.
pub fn repo(setting: &str) -> String {
    let r = setting.trim();
    if r.is_empty() {
        DEFAULT_REPO.into()
    } else {
        r.into()
    }
}

pub fn releases_url(repo: &str) -> String {
    format!("https://api.github.com/repos/{repo}/releases?per_page=100")
}

fn parts(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect()
}

/// True if `a` is a newer version than `b` (3.1.2 > 3.1, 3.10 > 3.9).
pub fn newer(a: &str, b: &str) -> bool {
    let (x, y) = (parts(a), parts(b));
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (
            x.get(i).copied().unwrap_or(0),
            y.get(i).copied().unwrap_or(0),
        );
        if p != q {
            return p > q;
        }
    }
    false
}

/// The newest Rust Puppy release in GitHub's answer that's newer than `current`.
pub fn pick(body: &str, current: &str) -> Option<Found> {
    let list: serde_json::Value = serde_json::from_str(body).ok()?;
    let mut best: Option<Found> = None;
    for r in list.as_array()? {
        if r.get("draft").and_then(|d| d.as_bool()) == Some(true) {
            continue;
        }
        let tag = r.get("tag_name").and_then(|t| t.as_str()).unwrap_or("");
        let Some(version) = tag.strip_prefix(TAG_PREFIX) else {
            continue;
        };
        if !newer(version, current) || best.as_ref().is_some_and(|b| !newer(version, &b.version)) {
            continue;
        }
        let Some(asset) = r.get("assets").and_then(|a| a.as_array()).and_then(|a| {
            a.iter()
                .find(|x| x.get("name").and_then(|n| n.as_str()) == Some(ASSET))
        }) else {
            continue;
        };
        let url = asset
            .get("browser_download_url")
            .and_then(|u| u.as_str())
            .unwrap_or("");
        if !url.starts_with("https://") {
            continue;
        }
        let sha256 = asset
            .get("digest")
            .and_then(|d| d.as_str())
            .and_then(|d| d.strip_prefix("sha256:"))
            .filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
            .map(|h| h.to_lowercase());
        best = Some(Found {
            tag: tag.into(),
            version: version.into(),
            page: r
                .get("html_url")
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .into(),
            url: url.into(),
            sha256,
        });
    }
    best
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Puts the downloaded exe in place of the running one: the running one is moved aside (Windows lets a running
/// program be renamed, not overwritten) and removed the next time the pup starts.
pub fn swap_in(exe: &std::path::Path, data: &[u8]) -> Result<(), String> {
    let new = exe.with_extension("exe.new");
    let old = exe.with_extension("exe.old");
    std::fs::write(&new, data).map_err(|e| format!("couldn't save the download ({e})"))?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("couldn't move the old pup aside ({e})"))?;
    if let Err(e) = std::fs::rename(&new, exe) {
        let _ = std::fs::rename(&old, exe); // put it back
        return Err(format!("couldn't put the new pup in place ({e})"));
    }
    Ok(())
}

/// At start-up: the pup the last update replaced.
pub fn tidy(exe: &std::path::Path) {
    let _ = std::fs::remove_file(exe.with_extension("exe.old"));
    let _ = std::fs::remove_file(exe.with_extension("exe.new"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_releases() {
        assert!(
            newer("3.1.2", "3.1")
                && newer("3.10", "3.9")
                && !newer("3.1", "3.1.0")
                && !newer("3.0.9", "3.1")
        );
        let h = "a".repeat(64);
        let body = format!(
            r#"[{{"tag_name":"3.2","draft":false,"assets":[{{"name":"WhiteBagPuppy.jar","browser_download_url":"https://x/j"}}]}},
               {{"tag_name":"rust-3.1.2","draft":false,"html_url":"https://g/r2","assets":[{{"name":"rust-puppy.exe","browser_download_url":"https://x/r2","digest":"sha256:{h}"}}]}},
               {{"tag_name":"rust-3.1.5","draft":true,"assets":[{{"name":"rust-puppy.exe","browser_download_url":"https://x/r5"}}]}},
               {{"tag_name":"rust-3.1.1","draft":false,"assets":[{{"name":"rust-puppy.exe","browser_download_url":"https://x/r1"}}]}}]"#
        );
        let f = pick(&body, "3.1.0").unwrap();
        assert_eq!(
            (f.version.as_str(), f.url.as_str(), f.sha256.as_deref()),
            ("3.1.2", "https://x/r2", Some(h.as_str()))
        );
        assert_eq!(pick(&body, "3.1.2"), None);
        let dir = std::env::temp_dir().join(format!("wbp-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("rust-puppy.exe");
        std::fs::write(&exe, b"old").unwrap();
        swap_in(&exe, b"new").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert!(dir.join("rust-puppy.exe.old").is_file());
        tidy(&exe);
        assert!(!dir.join("rust-puppy.exe.old").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
