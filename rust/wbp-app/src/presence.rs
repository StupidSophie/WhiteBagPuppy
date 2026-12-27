//! Discord status (Rich Presence, Java `DiscordPresence`): your character, class and fame, where you are, how long
//! you've been there, and your party, shown as "Playing ..." on your Discord profile. It talks to the Discord app on
//! this PC through its local pipe (\\.\pipe\discord-ipc-N), the way games do; nothing goes over the internet and no
//! token is used. This is what's sent; the window runs the pipe.

use serde_json::{json, Value};

/// The White Bag Puppy application on Discord's developer portal (its name is what shows after "Playing").
pub const DEFAULT_APP_ID: &str = "1443716608194379846";

/// What to show, read fresh each time from the account that's playing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Info {
    pub name: String,
    pub cls: String,
    pub map: String,
    pub fame: i64,
    pub party_size: i32,
    pub party_max: i32,
    pub party_name: String,
    /// when you came into this area (Unix ms, 0 if not known)
    pub since: i64,
    pub in_game: bool,
}

/// The application id from the settings ("presence.appId", digits only), else the pup's own.
pub fn app_id(setting: &str) -> String {
    let id: String = setting.chars().filter(|c| c.is_ascii_digit()).collect();
    if id.is_empty() {
        DEFAULT_APP_ID.into()
    } else {
        id
    }
}

/// Discord's lines take 2 to 128 characters.
fn cut(s: &str) -> String {
    let mut s = s.to_string();
    if s.chars().count() > 128 {
        s = s.chars().take(127).collect::<String>() + "…";
    }
    if s.chars().count() < 2 {
        s.push(' ');
    }
    s
}

/// The pup's own picture on Discord (uploaded to the pup's Discord application).
pub const PUP_PICTURE: &str = "pup";

/// Your own pictures: up to this many links are kept.
pub const MAX_PICTURES: usize = 12;

/// A link Discord can show as the picture: https, at most 256 characters, no spaces.
pub fn picture_link(s: &str) -> Result<String, &'static str> {
    let s = s.trim();
    if !s.to_lowercase().starts_with("https://") {
        return Err("The link has to start with https://");
    }
    if s.len() > 256 {
        return Err("Discord takes links of up to 256 characters");
    }
    if s.contains(char::is_whitespace) || s.len() < 12 {
        return Err("That doesn't look like a link");
    }
    Ok(s.to_string())
}

/// Your saved pictures ("presence.pictures": links split by spaces), each once, at most `MAX_PICTURES`.
pub fn pictures(setting: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in setting.split_whitespace() {
        if let Ok(l) = picture_link(l) {
            if !out.contains(&l) && out.len() < MAX_PICTURES {
                out.push(l);
            }
        }
    }
    out
}

/// The picture to show: "pup", one of your pictures ("presence.picture" is its link), or, with "presence.rotate" set
/// to some minutes, each of your pictures in turn (`now_s`: the clock, so it's the same picture whenever asked).
pub fn picture_now(chosen: &str, list: &[String], rotate_minutes: i64, now_s: i64) -> String {
    if rotate_minutes > 0 && !list.is_empty() {
        let turn = (now_s / 60 / rotate_minutes).rem_euclid(list.len() as i64) as usize;
        return list[turn].clone();
    }
    if list.iter().any(|l| l == chosen) {
        chosen.to_string()
    } else {
        PUP_PICTURE.into()
    }
}

/// The activity, from the game and the switches in Settings ("presence.name" and so on: `show`), or none when
/// you're not playing (no status at all). `picture`: "pup" or a link; `title`: its hover text ("Rust Puppy V1").
pub fn activity(
    info: &Info,
    show: &dyn Fn(&str) -> bool,
    picture: &str,
    title: &str,
) -> Option<Value> {
    if !info.in_game {
        return None;
    }
    let mut a = serde_json::Map::new();
    // first line: who you are
    let mut who = String::new();
    if show("name") && !info.name.is_empty() {
        who += &info.name;
    }
    if show("class") && !info.cls.is_empty() {
        who += &format!("{}{}", if who.is_empty() { "" } else { " the " }, info.cls);
    }
    if show("fame") && info.fame >= 0 {
        who += &format!(
            "{}{} fame",
            if who.is_empty() { "" } else { "  ·  " },
            crate::fame_dungeons::thousands(info.fame)
        );
    }
    if !who.is_empty() {
        a.insert("details".into(), json!(cut(&who)));
    }
    // second line: where you are, and your party
    let mut place = String::new();
    if show("place") && !info.map.is_empty() {
        place += &format!("In {}", info.map);
    }
    let party = show("party") && info.party_size > 0;
    if party {
        place += &format!(
            "{}{}",
            if place.is_empty() { "" } else { "  ·  " },
            if info.party_name.is_empty() {
                "In a party".to_string()
            } else {
                format!("Party: {}", info.party_name)
            }
        );
    }
    if !place.is_empty() {
        a.insert("state".into(), json!(cut(&place)));
    }
    if party && info.party_max >= info.party_size {
        // Discord adds "(2 of 8)" after the second line
        a.insert(
            "party".into(),
            json!({"id": "wbp-party", "size": [info.party_size, info.party_max]}),
        );
    }
    if show("time") && info.since > 0 {
        // Discord counts up "12:34 elapsed" by itself
        a.insert("timestamps".into(), json!({"start": info.since / 1000}));
    }
    let picture = if picture.is_empty() {
        PUP_PICTURE
    } else {
        picture
    };
    a.insert(
        "assets".into(),
        json!({"large_image": picture, "large_text": cut(title)}),
    );
    Some(Value::Object(a))
}

/// One message to Discord's pipe: its op (0 handshake, 1 a command), the body's length, and the body (little-endian).
pub fn frame(op: u32, json: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 + json.len());
    b.extend_from_slice(&op.to_le_bytes());
    b.extend_from_slice(&(json.len() as u32).to_le_bytes());
    b.extend_from_slice(json.as_bytes());
    b
}

/// A frame's head: (op, body length), or none for a bad one.
pub fn head(h: [u8; 8]) -> Option<(u32, usize)> {
    let op = u32::from_le_bytes([h[0], h[1], h[2], h[3]]);
    let len = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as usize;
    (len <= 1 << 20).then_some((op, len))
}

pub fn handshake(app_id: &str) -> String {
    json!({"v": 1, "client_id": app_id}).to_string()
}

/// SET_ACTIVITY with the activity, or with none to take the status down.
pub fn set_activity(pid: u32, activity: Option<&Value>, nonce: i64) -> String {
    let mut args = json!({"pid": pid});
    if let Some(a) = activity {
        args["activity"] = a.clone();
    }
    json!({"cmd": "SET_ACTIVITY", "args": args, "nonce": nonce.to_string()}).to_string()
}

/// Discord's reason for saying no, if the reply is an error.
pub fn error_in(reply: &str) -> Option<String> {
    let v: Value = serde_json::from_str(reply).ok()?;
    (v.get("evt").and_then(Value::as_str) == Some("ERROR")).then(|| {
        v.pointer("/data/message")
            .and_then(Value::as_str)
            .unwrap_or("an error")
            .to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_discord_is_sent() {
        let mut i = Info {
            name: "Sophie".into(),
            cls: "Wizard".into(),
            map: "Ocean Trench".into(),
            fame: 12345,
            party_size: 2,
            party_max: 8,
            since: 1_766_000_000_123,
            in_game: true,
            ..Default::default()
        };
        let all = |_: &str| true;
        let a = activity(&i, &all, "pup", "Rust Puppy V1").unwrap();
        assert_eq!(a["details"], "Sophie the Wizard  ·  12,345 fame");
        assert_eq!(a["state"], "In Ocean Trench  ·  In a party");
        assert_eq!(a["party"]["size"], json!([2, 8]));
        assert_eq!(a["timestamps"]["start"], 1_766_000_000);
        assert_eq!(a["assets"]["large_image"], "pup");
        let no_name = |p: &str| p != "name" && p != "party";
        let b = activity(&i, &no_name, "https://i.imgur.com/abc.png", "My pup").unwrap();
        assert_eq!(b["assets"]["large_image"], "https://i.imgur.com/abc.png");
        assert_eq!(b["assets"]["large_text"], "My pup");
        assert_eq!(b["details"], "Wizard  ·  12,345 fame");
        assert!(b.get("party").is_none());
        i.in_game = false;
        assert!(activity(&i, &all, "pup", "x").is_none());
        // the picture changer
        assert!(picture_link("http://x.com/a.png").is_err());
        assert!(picture_link(&format!("https://x.com/{}", "a".repeat(260))).is_err());
        let list = pictures("https://a.com/1.png https://a.com/2.png nope https://a.com/1.png");
        assert_eq!(list.len(), 2);
        assert_eq!(
            picture_now("https://a.com/2.png", &list, 0, 0),
            "https://a.com/2.png"
        );
        assert_eq!(picture_now("https://gone.com/x.png", &list, 0, 0), "pup");
        assert_eq!(picture_now("pup", &list, 30, 0), "https://a.com/1.png");
        assert_eq!(
            picture_now("pup", &list, 30, 30 * 60),
            "https://a.com/2.png"
        );
        assert_eq!(picture_now("pup", &[], 30, 0), "pup");
        assert_eq!(frame(1, "{}"), vec![1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
        assert_eq!(head([1, 0, 0, 0, 2, 0, 0, 0]), Some((1, 2)));
        assert_eq!(app_id("  12a3 "), "123");
        assert_eq!(app_id(""), DEFAULT_APP_ID);
        assert!(set_activity(7, None, 5).contains("\"args\":{\"pid\":7}"));
        assert_eq!(
            error_in(r#"{"evt":"ERROR","data":{"code":4000,"message":"bad id"}}"#).as_deref(),
            Some("bad id")
        );
        assert!(error_in(r#"{"evt":null}"#).is_none());
    }
}
