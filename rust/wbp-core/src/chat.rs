//! The in-game chat, sorted into kinds (the Java pup's `ChatLog`).

use wbp_proto::game::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    All,
    Guild,
    Party,
    Whisper,
    /// the game, NPCs and bosses
    System,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub time_ms: i64,
    pub kind: Kind,
    pub name: String,
    /// for whispers: the other person
    pub other: String,
    pub from_me: bool,
    pub to_me: bool,
    pub text: String,
    pub stars: i32,
}

impl Line {
    /// Mine, to me, or mentioning my name.
    pub fn about_me(&self, my_name: &str) -> bool {
        self.from_me
            || self.to_me
            || (!my_name.is_empty() && self.text.to_lowercase().contains(&my_name.to_lowercase()))
    }
}

/// A TEXT packet as a chat line (none for an empty one), as `ChatLog.classify`.
pub fn classify(p: &Text, my_name: &str, now: i64) -> Option<Line> {
    if p.text.trim().is_empty() {
        return None;
    }
    let mut name = p.name.split(',').next().unwrap_or("").trim().to_string();
    let recipient = p.recipient.trim();
    let from_me = !my_name.is_empty() && name.eq_ignore_ascii_case(my_name);
    let (mut other, mut to_me) = (String::new(), false);
    let kind = if recipient.contains("*Guild*") {
        Kind::Guild
    } else if recipient.contains("*Party*") {
        Kind::Party
    } else if !recipient.is_empty() {
        let to = recipient.split(',').next().unwrap_or("").trim();
        if from_me {
            other = to.to_string();
        } else {
            other = name.clone();
            to_me = my_name.is_empty() || to.eq_ignore_ascii_case(my_name);
        }
        Kind::Whisper
    } else if name.is_empty() || name.starts_with('#') || name.starts_with('*') {
        if let Some(n) = name.strip_prefix('#') {
            name = n.to_string(); // NPCs and bosses talk with a leading #
        }
        if name.starts_with('*') && name.ends_with('*') {
            name.clear();
        }
        Kind::System
    } else {
        Kind::All
    };
    Some(Line {
        time_ms: now,
        kind,
        name,
        other,
        from_me,
        to_me,
        text: p.text.clone(),
        stars: (p.num_stars as i32).max(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(name: &str, recipient: &str, text: &str) -> Text {
        Text {
            name: name.into(),
            object_id: 0,
            num_stars: 70,
            bubble_time: 0,
            recipient: recipient.into(),
            text: text.into(),
            clean_text: String::new(),
            is_supporter: false,
            star_background: 0,
        }
    }

    #[test]
    fn kinds() {
        let me = "Sophie";
        assert_eq!(
            classify(&t("Bob,9a", "", "hi"), me, 0).unwrap().kind,
            Kind::All
        );
        assert_eq!(
            classify(&t("Bob", "*Guild*", "hi"), me, 0).unwrap().kind,
            Kind::Guild
        );
        assert_eq!(
            classify(&t("Bob", "*Party*", "hi"), me, 0).unwrap().kind,
            Kind::Party
        );
        let w = classify(&t("Bob", "Sophie,1", "psst"), me, 0).unwrap();
        assert_eq!(
            (w.kind, w.other.as_str(), w.to_me),
            (Kind::Whisper, "Bob", true)
        );
        let mine = classify(&t("Sophie", "Bob", "hey"), me, 0).unwrap();
        assert_eq!((mine.from_me, mine.other.as_str()), (true, "Bob"));
        let npc = classify(&t("#Oryx the Mad God", "", "I SHALL"), me, 0).unwrap();
        assert_eq!(
            (npc.kind, npc.name.as_str()),
            (Kind::System, "Oryx the Mad God")
        );
        let sys = classify(&t("*Error*", "", "nope"), me, 0).unwrap();
        assert_eq!((sys.kind, sys.name.as_str()), (Kind::System, ""));
        assert!(classify(&t("Bob", "", "  "), me, 0).is_none());
    }
}

/// Chat pings (Java `ChatPings`): a chime when someone in chat says your name, whispers you, or says one of your
/// words ("chat.pings", "chat.pingName", "chat.pingWhispers"). Your own lines and NPCs never ping.
#[derive(Debug, Clone, PartialEq)]
pub struct Pings {
    pub words: Vec<String>,
    pub name: bool,
    pub whispers: bool,
}

impl Default for Pings {
    fn default() -> Self {
        Pings {
            words: Vec::new(),
            name: true,
            whispers: true,
        }
    }
}

impl Pings {
    /// "white bag, oryx , lf trickster" -> [white bag, oryx, lf trickster]
    pub fn parse(text: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for w in text.split(',') {
            let t = w.trim().to_lowercase();
            if t.chars().count() >= 2 && !out.contains(&t) {
                out.push(t);
            }
        }
        out
    }

    pub fn words_text(&self) -> String {
        self.words.join(", ")
    }

    /// Why this line pings ("your name", "a whisper", "\"oryx\""), or none.
    pub fn reason(&self, l: &Line, my_name: &str) -> Option<String> {
        if l.from_me || l.kind == Kind::System || server_notice(l) {
            return None;
        }
        if self.whispers && l.kind == Kind::Whisper && l.to_me {
            return Some("a whisper".into());
        }
        let text = l.text.to_lowercase();
        if self.name
            && my_name.chars().count() >= 2
            && contains_word(&text, &my_name.to_lowercase())
        {
            return Some("your name".into());
        }
        self.words
            .iter()
            .find(|w| contains_word(&text, w))
            .map(|w| format!("\"{w}\""))
    }
}

/// The game's own notices ("Sophie has come online." in guild chat when you log in): no sender, or someone came
/// online or left. They never ping, even with your name in them.
pub fn server_notice(l: &Line) -> bool {
    let n = l.name.trim();
    if n.is_empty() || n.starts_with('*') || n.starts_with('#') {
        return true;
    }
    static NOTICE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    NOTICE
        .get_or_init(|| {
            regex::Regex::new(r"(?i)\bhas (come online|gone offline|joined|left)( the (guild|party))?\b|\bis now (online|offline)\b").unwrap()
        })
        .is_match(&l.text)
}

/// The word on its own, not inside another one ("oryx" matches "oryx 3?" but not "oryxsanctuary").
pub fn contains_word(text: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(k) = text[from..].find(word) {
        let i = from + k;
        let j = i + word.len();
        let before = text[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after = text[j..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
        from = i + text[i..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

#[cfg(test)]
mod ping_tests {
    use super::*;

    fn l(kind: Kind, name: &str, text: &str) -> Line {
        Line {
            time_ms: 0,
            kind,
            name: name.into(),
            other: String::new(),
            from_me: false,
            to_me: false,
            text: text.into(),
            stars: 0,
        }
    }

    #[test]
    fn pings_as_the_java_does() {
        let p = Pings {
            words: Pings::parse("White Bag, oryx , x, oryx"),
            ..Default::default()
        };
        assert_eq!(p.words, ["white bag", "oryx"]);
        assert_eq!(
            p.reason(&l(Kind::All, "Bob", "oryx 3?"), "Sophie")
                .as_deref(),
            Some("\"oryx\"")
        );
        assert_eq!(
            p.reason(&l(Kind::All, "Bob", "oryxsanctuary"), "Sophie"),
            None
        );
        assert_eq!(
            p.reason(&l(Kind::Guild, "Bob", "hi sophie!"), "Sophie")
                .as_deref(),
            Some("your name")
        );
        assert_eq!(
            p.reason(
                &l(Kind::Guild, "Sophie", "Sophie has come online."),
                "Sophie"
            ),
            None
        );
        assert_eq!(
            p.reason(&l(Kind::All, "#Oryx", "Sophie, you die"), "Sophie"),
            None
        );
        assert_eq!(p.reason(&l(Kind::System, "Bob", "sophie"), "Sophie"), None);
        let mut w = l(Kind::Whisper, "Bob", "hey");
        w.to_me = true;
        assert_eq!(p.reason(&w, "Sophie").as_deref(), Some("a whisper"));
        assert!(contains_word("éoryx oryx", "oryx"));
        assert!(!contains_word("éoryxé", "oryx"));
    }
}
