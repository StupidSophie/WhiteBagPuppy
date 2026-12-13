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
