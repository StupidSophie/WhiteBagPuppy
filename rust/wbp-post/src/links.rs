//! Biscuit links (the pup's `BiscuitLinks`): where UPE posts go, the gear added to UPE and death posts, finding the
//! `/pup` link among the saved settings, and Biscuit's moves between addresses.

use std::collections::HashMap;

use crate::message::{for_kind, is_biscuit_link, is_discord_webhook, with_scheme};

/// Biscuit's old addresses and where it lives now. Its links keep their code, so only the address changes.
const BISCUIT_MOVED: [(&str, &str); 1] = [("femcore-production.up.railway.app", "femcore.gay")];

/// A link at Biscuit's current address (anything else comes back as it was, with "https://" put back if it lost it).
pub fn moved_biscuit(value: &str) -> String {
    let mut s = with_scheme(value);
    for (old, new) in BISCUIT_MOVED {
        // (?i)(https?://)old followed by / ? # or the end, each one
        let mut out = String::with_capacity(s.len());
        let mut rest = s.as_str();
        loop {
            let lower = rest.to_ascii_lowercase();
            let hit = ["https://", "http://"]
                .iter()
                .filter_map(|p| {
                    let mut from = 0;
                    while let Some(i) = lower[from..].find(p) {
                        let at = from + i;
                        let host = at + p.len();
                        let after = host + old.len();
                        if lower.get(host..after) == Some(old) {
                            // Java's `$` is also just before a line ending that ends the text
                            let tail = &rest[after..];
                            let ends = ["", "\n", "\r\n", "\r", "\u{85}", "\u{2028}", "\u{2029}"]
                                .contains(&tail);
                            if ends || tail.starts_with(['/', '?', '#']) {
                                return Some((at, after));
                            }
                        }
                        from = at + 1;
                    }
                    None
                })
                .min();
            match hit {
                Some((at, after)) => {
                    out.push_str(&rest[..at]);
                    out.push_str("https://");
                    out.push_str(new);
                    rest = &rest[after..];
                }
                None => {
                    out.push_str(rest);
                    break;
                }
            }
        }
        s = out;
    }
    s
}

/// The `/pup` link saved in any box (bags, deaths, badges, UPE).
pub fn biscuit_link_in(settings: &HashMap<String, String>) -> Option<String> {
    ["webhook.url", "deaths.url", "badges.url", "contest.webhook"]
        .iter()
        .filter_map(|k| settings.get(*k))
        .find(|u| is_biscuit_link(u))
        .map(|u| u.trim_matches(|c: char| c <= ' ').to_string())
}

/// Where UPE posts go: the contest webhook if one is saved, else the Biscuit link with kind=upe (Biscuit posts in
/// the link owner's own UPE channel); "" if neither. The /pup link wins over a plain webhook unless someone asked
/// for their webhooks.
pub fn upe_url(settings: &HashMap<String, String>) -> String {
    let c = settings
        .get("contest.webhook")
        .map(|s| s.trim_matches(|c: char| c <= ' '))
        .unwrap_or("");
    if is_biscuit_link(c) {
        return for_kind(c, "upe");
    }
    let biscuit = biscuit_link_in(settings);
    let prefer_webhooks =
        settings.get("biscuit.preferWebhooks").map(String::as_str) == Some("true");
    if let Some(b) = &biscuit {
        if !prefer_webhooks {
            return for_kind(b, "upe");
        }
    }
    if is_discord_webhook(c) {
        return c.to_string();
    }
    biscuit.map(|b| for_kind(&b, "upe")).unwrap_or_default()
}

/// Java's `URLEncoder.encode(s, "UTF-8")`: letters, digits and `.-*_` as they are, space as `+`, the rest `%XX`.
pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// What the UPE character is wearing, for a UPE post through a Biscuit link (2.34.25): the /upe leaderboard shows
/// their gear. Plain webhooks get nothing extra.
pub fn with_gear(
    url: &str,
    name: &str,
    gear: &[i32; 4],
    rarity: Option<&[i32; 4]>,
    char_id: i32,
    class_name: Option<&str>,
) -> String {
    if !is_biscuit_link(url) || name.is_empty() {
        return url.to_string();
    }
    let join = |v: &[i32; 4]| {
        v.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let mut b = format!("{url}&gname={}&gear={}", url_encode(name), join(gear));
    if let Some(r) = rarity {
        b += &format!("&grar={}", join(r));
    }
    if char_id > 0 {
        b += &format!("&gchar={char_id}");
    }
    if let Some(c) = class_name {
        b += &format!("&gcls={}", url_encode(c));
    }
    b
}

/// What a character died wearing, for a death post to a Biscuit link (2.34.30); empty for webhooks.
pub fn death_gear(
    url: &str,
    name: &str,
    char_id: i32,
    class_name: Option<&str>,
    gear: &[i32; 4],
) -> String {
    if !is_biscuit_link(url) || name.is_empty() {
        return String::new();
    }
    let gear: Vec<String> = gear.iter().map(|x| x.to_string()).collect();
    let mut b = format!("&gname={}&gear={}", url_encode(name), gear.join(","));
    if char_id > 0 {
        b += &format!("&gchar={char_id}");
    }
    if let Some(c) = class_name {
        b += &format!("&gcls={}", url_encode(c));
    }
    b
}

/// Where a kind of post goes (the pup's `postUrl`): its own saved link if it's a good one, else the bag link; but
/// the /pup link wins (unless someone asked for their webhooks), and a Biscuit link says the kind. With no kind, a
/// Biscuit link's `&kind=` is taken off.
pub fn post_url(settings: &HashMap<String, String>, own: &str, kind: Option<&str>) -> String {
    use crate::message::is_valid_url;
    let biscuit = biscuit_link_in(settings);
    let trim = |s: &str| s.trim_matches(|c: char| c <= ' ').to_string();
    let mut mine = trim(own);
    if !is_valid_url(&mine) {
        mine = trim(
            settings
                .get("webhook.url")
                .map(String::as_str)
                .unwrap_or(""),
        );
    }
    let webhooks_first = settings.get("biscuit.preferWebhooks").map(String::as_str) == Some("true");
    let u = match &biscuit {
        Some(b) if !is_biscuit_link(&mine) && !webhooks_first => b.clone(),
        _ => mine,
    };
    match kind {
        None if is_biscuit_link(&u) => match u.rfind("&kind=") {
            Some(at)
                if u[at + 6..]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && at + 6 < u.len() =>
            {
                u[..at].to_string()
            }
            _ => u,
        },
        None => u,
        Some(k) => for_kind(&u, k),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biscuit_links() {
        // the pup's own test (biscuitLinks, 2.34.29)
        assert_eq!(
            moved_biscuit("https://femcore-production.up.railway.app/pup/post?code=ab-1"),
            "https://femcore.gay/pup/post?code=ab-1",
            "an old Railway link moves to femcore.gay"
        );
        let mut s = HashMap::new();
        s.insert(
            "webhook.url".to_string(),
            "https://femcore.gay/pup/post?code=ab-1".to_string(),
        );
        assert_eq!(
            upe_url(&s),
            "https://femcore.gay/pup/post?code=ab-1&kind=upe",
            "UPE posts go through the /pup link"
        );
        assert_eq!(
            with_gear(
                "https://discord.com/api/webhooks/1/x",
                "Sophie",
                &[1, 2, 3, 4],
                None,
                7,
                None
            ),
            "https://discord.com/api/webhooks/1/x",
            "plain webhooks get nothing extra"
        );
        assert_eq!(
            with_gear("https://femcore.gay/pup/post?code=ab-1&kind=upe", "Só phie", &[1, 2, 3, 4], Some(&[0, 1, 2, 3]), 7, Some("Wizard")),
            "https://femcore.gay/pup/post?code=ab-1&kind=upe&gname=S%C3%B3+phie&gear=1,2,3,4&grar=0,1,2,3&gchar=7&gcls=Wizard"
        );
        assert_eq!(
            moved_biscuit("femcore-production.up.railway.app/pup/post?code=x"),
            "https://femcore.gay/pup/post?code=x"
        );
        assert_eq!(
            moved_biscuit("https://femcore-production.up.railway.appx/a"),
            "https://femcore-production.up.railway.appx/a"
        );
    }
}
