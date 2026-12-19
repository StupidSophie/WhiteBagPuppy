//! The post for a loot bag (Discord's webhook format, which Biscuit takes too), and the rules for the links posts go
//! to. Port of the pup's `DiscordWebhook` (its message and link parts), checked against it: `tests/java_parity.rs`.

use std::sync::OnceLock;

use regex::Regex;
use wbp_core::bags::BagDrop;
use wbp_core::enchant::Rarity as Enchant;
use wbp_items::Items;

/// The name posts are made under.
/// The usual name posts go out under; they use the app name now (`wbp_core::app_name`, Java 2.34.51).
pub const USERNAME: &str = wbp_core::app_name::DEFAULT;
const PAW: &str = "\u{1F43E}";
const BARKS: [&str; 6] = [
    "*woof woof!* look what i fetched for you~ \u{1F9B4}",
    "*tail wagging intensifies* \u{1F436}\u{1F495}",
    "*arf!* good pup, good pup!! \u{1F43E}",
    "*happy puppy noises* \u{1F9B4}\u{2728}",
    "*sniff sniff* ...i smell loot!! \u{1F436}",
    "*does a little zoomie* \u{1F43E}\u{1F495}",
];

/// A JSON string with the Java's escaping: `"`, `\`, newline, return and tab by name, other control characters as
/// `\u00xx`, the rest as it is.
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).unwrap())
}

/// Java's `String.trim()`.
fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

fn webhook_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"^https://(?:(?:ptb|canary)\.)?discord(?:app)?\.com/api(?:/v[0-9]+)?/webhooks/[0-9]+/[A-Za-z0-9_-]+/?$",
    )
}

fn biscuit_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"^https?://[^ \t\n\x0B\x0C\r/?#]+/pup/post\?code=[A-Za-z0-9_-]+(?:&kind=[A-Za-z0-9_]+)?$",
    )
}

/// A Discord webhook address.
pub fn is_discord_webhook(url: &str) -> bool {
    webhook_re().is_match(trim(url))
}

/// A personal Biscuit link from `/pup link`: Biscuit posts for you, no webhook needed.
pub fn is_biscuit_link(url: &str) -> bool {
    biscuit_re().is_match(trim(url))
}

/// A Discord webhook, or a Biscuit link.
pub fn is_valid_url(url: &str) -> bool {
    is_discord_webhook(url) || is_biscuit_link(url)
}

/// A Biscuit link or webhook pasted without its "https://" gets it back.
pub fn with_scheme(url: &str) -> String {
    static SCHEME: OnceLock<Regex> = OnceLock::new();
    let t = trim(url);
    // Java's `.` doesn't cross a line ending
    if t.is_empty()
        || re(
            &SCHEME,
            r"^[A-Za-z][A-Za-z0-9+.-]*://[^\n\r\x{85}\x{2028}\x{2029}]*$",
        )
        .is_match(t)
    {
        return url.to_string();
    }
    let fixed = format!("https://{}", t.trim_start_matches('/'));
    if biscuit_re().is_match(&fixed) || webhook_re().is_match(&fixed) {
        fixed
    } else {
        url.to_string()
    }
}

/// A Biscuit link says what it's sending (bags, badges...) so Biscuit picks the channel; webhooks are unchanged.
pub fn for_kind(url: &str, kind: &str) -> String {
    static KIND: OnceLock<Regex> = OnceLock::new();
    if !is_biscuit_link(url) {
        return url.to_string();
    }
    let u = re(&KIND, r"&kind=[A-Za-z0-9_]+$").replace(trim(url), "");
    format!("{u}&kind={kind}")
}

/// A Discord user id (to ping).
pub fn is_valid_discord_id(id: &str) -> bool {
    let t = trim(id);
    (15..=22).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit())
}

/// Where a post really goes, and to whom: a Biscuit link without a `&kind=` is for bags. (The death and UPE posts
/// add more after their `&kind=`.)
pub fn post_target(url: &str) -> (String, Target) {
    static EXTRA: OnceLock<Regex> = OnceLock::new();
    let discord = is_discord_webhook(url);
    let biscuit = is_biscuit_link(url)
        || is_biscuit_link(&re(&EXTRA, r"(&kind=[A-Za-z0-9_]+)&.*$").replace(trim(url), "$1"));
    let mut url = url.to_string();
    if biscuit && !url.contains("&kind=") {
        url = for_kind(&url, "bags");
    }
    (
        url,
        if discord {
            Target::Discord
        } else if biscuit {
            Target::Biscuit
        } else {
            Target::Other
        },
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Discord,
    Biscuit,
    /// someone's own bot
    Other,
}

/// "1.3 MB", rounded the way Java's `%.1f` does (half up).
fn megabytes(bytes: u64) -> String {
    let tenths = (bytes as u128 * 20 + (1 << 20)) / (1 << 21);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

/// What probably went wrong with a post, in plain words (code -1: no answer at all).
pub fn hint(discord: bool, code: i32, bytes: u64) -> String {
    let size = megabytes(bytes);
    if discord {
        return match code {
            401 | 404 => "Please check the webhook URL (the webhook may have been deleted).".into(),
            413 | -1 => format!("The post was {size}; if that's big, Discord may have refused it. Otherwise check your internet."),
            400 => "Discord didn't like the post's format.".into(),
            _ => "Discord may be having trouble; it'll try again next time.".into(),
        };
    }
    match code {
        401 => "Biscuit didn't accept the link. Type /pup link in Discord for a fresh one.".into(),
        403 => "The &channel= in the link isn't in the bot's RECAP_CHANNEL_ID.".into(),
        404 => "That address isn't the recap inbox: check the link ends in /recap?key=..., and that the bot was redeployed with the new code and has RECAP_KEY set.".into(),
        413 => format!("The pictures were too big for the bot ({size})."),
        429 => "Too many recaps this hour; try later.".into(),
        500 => "The bot isn't set up right yet (see its message in brackets).".into(),
        422 => "The bot got it, but Discord refused its post: check the bot can send messages and attach files in that channel.".into(),
        502..=504 => "The bot isn't answering: check it's running (fly logs), has RECAP_KEY set, and that it listens on port 8080.".into(),
        -1 => "The connection was cut off. Usually the bot isn't answering on that address: check the link's address, that RECAP_KEY is set, and that the bot is running.".into(),
        _ => String::new(),
    }
}

fn mention(sb: &mut String, id: Option<&str>) {
    match id.filter(|i| is_valid_discord_id(i)) {
        Some(i) => {
            let i = trim(i);
            sb.push_str(&format!(
                "\"content\":\"<@{i}>\",\"allowed_mentions\":{{\"users\":[\"{i}\"]}},"
            ));
        }
        // item names or map names must never ping @everyone or @here
        None => sb.push_str("\"allowed_mentions\":{\"parse\":[]},"),
    }
}

fn field(name: &str, value: &str, inline: bool) -> String {
    format!(
        "{{\"name\":{},\"value\":{},\"inline\":{inline}}}",
        json_str(name),
        json_str(value)
    )
}

fn non_empty<'a>(s: &'a str, fallback: &'a str) -> &'a str {
    if trim(s).is_empty() {
        fallback
    } else {
        s
    }
}

/// One item in a post: its name, badge, rarity and whether it's shiny.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostItem {
    pub id: i32,
    pub name: String,
    pub badge: String,
    pub enchant: Enchant,
    pub shiny: bool,
}

/// A bag's items as the post shows them.
pub fn post_items(drop: &BagDrop, items: Option<&Items>) -> Vec<PostItem> {
    drop.items()
        .into_iter()
        .map(|(id, enchant)| {
            let (name, badge, shiny) = match items {
                Some(k) => {
                    let i = k.info(id);
                    (i.name, i.badge, k.is_shiny(id))
                }
                None => (format!("Item #{id}"), String::new(), false),
            };
            PostItem {
                id,
                name,
                badge,
                enchant,
                shiny,
            }
        })
        .collect()
}

/// What else a bag post carries besides the bag.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extras {
    /// a line in bold (the drought tracker's celebration)
    pub note: Option<String>,
    /// lines under it (Loot Puppy's contest points)
    pub detail: Option<String>,
    /// collection items in this bag never looted before
    pub new_to_collection: Vec<String>,
}

/// Which pictures go with the post.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pictures {
    /// bag.png, the bag as the thumbnail
    pub bag: bool,
    /// loot.png, the items' card
    pub loot: bool,
    /// bagicon.png, a small bag in front of its name
    pub icon: bool,
}

/// The post for a bag (the Java's `bagJson`). `dropped_at` is in Unix seconds.
pub fn bag_json(
    mention_id: Option<&str>,
    drop: &BagDrop,
    dropped_at: i64,
    list: &[PostItem],
    extras: &Extras,
    pics: Pictures,
) -> String {
    let mut desc = String::new();
    let bark = (dropped_at + drop.object_id as i64).rem_euclid(BARKS.len() as i64) as usize;
    desc.push_str(BARKS[bark]);
    desc.push('\n');
    if let Some(n) = &extras.note {
        desc.push_str(&format!("**{n}**\n"));
    }
    if let Some(d) = extras.detail.as_ref().filter(|d| !d.is_empty()) {
        desc.push_str(d);
        desc.push('\n');
    }
    if !extras.new_to_collection.is_empty() {
        desc.push_str(&format!(
            "\n\u{2728} **NEW to your collection:** {} \u{2728}\n",
            extras.new_to_collection.join(", ")
        ));
    }
    desc.push('\n');
    if list.is_empty() {
        desc.push_str("_still sniffing out what's inside~_");
    } else {
        for i in list {
            desc.push_str(&format!("{PAW} **{}**", i.name));
            if !i.badge.is_empty() {
                desc.push_str(&format!("  `{}`", i.badge));
            }
            if i.enchant != Enchant::None {
                desc.push_str(&format!("  {}", i.enchant.label()));
            }
            if i.shiny {
                desc.push_str("  \u{2728} **Shiny**");
            }
            desc.push('\n');
        }
    }
    let kind = drop.kind;
    let mut sb = String::from("{");
    sb.push_str(&format!(
        "\"username\":{},",
        json_str(&wbp_core::app_name::get())
    ));
    mention(&mut sb, mention_id);
    sb.push_str("\"embeds\":[{");
    if pics.icon {
        // the real bag sprite as a little icon in front of the bag's name
        sb.push_str(&format!(
            "\"author\":{{\"name\":{},\"icon_url\":\"attachment://bagicon.png\"}},",
            json_str(&format!("{} bag!! {PAW}", kind.name()))
        ));
    } else {
        sb.push_str(&format!(
            "\"title\":{},",
            json_str(&format!("{} {} bag!! {PAW}", kind.emoji(), kind.name()))
        ));
    }
    sb.push_str(&format!("\"description\":{},", json_str(trim(&desc))));
    sb.push_str(&format!("\"color\":{},", kind.color()));
    sb.push_str("\"fields\":[");
    sb.push_str(&field(
        "\u{1F4CD} Where",
        non_empty(
            &if drop.map_name.is_empty() {
                String::new()
            } else if drop.map_guessed {
                format!("{} (guessed)", drop.map_name)
            } else {
                drop.map_name.clone()
            },
            "somewhere~",
        ),
        true,
    ));
    sb.push(',');
    sb.push_str(&field(
        "\u{1F436} Good pup",
        non_empty(&drop.player_name, "you!"),
        true,
    ));
    sb.push(',');
    // Discord's time markup: shown in each viewer's own time zone, plus a live "x minutes ago"
    sb.push_str(&field(
        "\u{23F0} When",
        &format!("<t:{dropped_at}:f> (<t:{dropped_at}:R>)"),
        false,
    ));
    sb.push(']');
    if pics.bag {
        sb.push_str(",\"thumbnail\":{\"url\":\"attachment://bag.png\"}");
    }
    if pics.loot {
        sb.push_str(",\"image\":{\"url\":\"attachment://loot.png\"}");
    }
    sb.push_str("}]}");
    sb
}

/// A test post, so someone can check their webhook works.
pub fn test_json(mention_id: Option<&str>, game_shot: bool) -> String {
    let mut sb = String::from("{");
    sb.push_str(&format!(
        "\"username\":{},",
        json_str(&wbp_core::app_name::get())
    ));
    mention(&mut sb, mention_id);
    sb.push_str("\"embeds\":[{");
    sb.push_str(&format!("\"title\":{},", json_str("\u{1F436} *arf arf!*")));
    sb.push_str(&format!(
        "\"description\":{},",
        json_str("your webhook works~ i'll come bark right here whenever a white bag drops \u{1F43E}\u{1F9B4}")
    ));
    sb.push_str(&format!("\"color\":{}", 0xFF9EBB));
    if game_shot {
        sb.push_str(",\"image\":{\"url\":\"attachment://game.jpg\"}");
    }
    sb.push_str("}]}");
    sb
}

/// Discord's upload format: the JSON in "payload_json", each picture in "files[n]".
pub fn multipart(boundary: &str, json: &str, files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json; charset=utf-8\r\n\r\n"
        )
        .as_bytes(),
    );
    out.extend_from_slice(json.as_bytes());
    out.extend_from_slice(b"\r\n");
    for (n, (name, data)) in files.iter().enumerate() {
        let kind = if name.ends_with(".jpg") {
            "image/jpeg"
        } else {
            "image/png"
        };
        out.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"files[{n}]\"; filename=\"{name}\"\r\nContent-Type: {kind}\r\n\r\n"
            )
            .as_bytes(),
        );
        out.extend_from_slice(data);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_round_like_java() {
        assert_eq!(megabytes(262_144), "0.3 MB"); // exactly 0.25: Java rounds half up
        assert_eq!(megabytes(0), "0.0 MB");
        assert_eq!(megabytes(1_363_149), "1.3 MB");
        assert_eq!(megabytes(1_101_005), "1.1 MB");
    }

    #[test]
    fn escaping() {
        assert_eq!(
            json_str("a\"b\\c\nd\u{8}\u{1F43E}"),
            "\"a\\\"b\\\\c\\nd\\u0008\u{1F43E}\""
        );
    }
}
