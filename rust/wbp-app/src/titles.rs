//! Player titles ("Sophie the Wanderer", Java `Titles`). The game sends a name as "Sophie,a19d,fe3": the name, then
//! the title parts as hex ids, each an object of class Title in the game files with its words in DisplayId and a
//! TitleType of Prefix or Suffix. Like in game, both go after the name: name, prefix, suffix.

use wbp_items::{dom, Items};

/// One title from the game files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub id: i32,
    pub words: String,
    /// "prefix", "suffix" or ""
    pub kind: String,
    pub tier: i32,
}

/// The game's stand-ins for an empty slot ("the Blank Suffix", "Empty Prefix", "None"): not shown.
pub fn placeholder(title: &str) -> bool {
    let t = title.trim().to_lowercase();
    let words: Vec<&str> = t
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    words
        .iter()
        .any(|w| ["blank", "empty", "placeholder"].contains(w))
        || [
            "none",
            "no title",
            "unset",
            "the none",
            "the no title",
            "the unset",
        ]
        .contains(&t.as_str())
}

/// Game ids like "Title_Wanderer" or "the_Wanderer" become "the Wanderer".
fn pretty(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut t = s;
    for p in ["title", "prefix", "suffix"] {
        if lower.starts_with(p) {
            let rest = &s[p.len()..];
            let trimmed = rest.trim_start_matches([' ', '_', '.', ':', '-']);
            if trimmed.len() < rest.len() {
                t = trimmed;
            }
            break;
        }
    }
    t.replace('_', " ").trim().chars().take(40).collect()
}

fn read(o: &wbp_items::Object) -> Option<(String, String, i32)> {
    let el = dom::parse(&o.xml)?;
    let words = if el.child("DisplayId").is_some() {
        el.child_text("DisplayId")
    } else {
        pretty(&o.id_name)
    };
    let t = el.child_text("TitleType").to_lowercase();
    let kind = if t.starts_with("pre") {
        "prefix"
    } else if t.starts_with("suf") {
        "suffix"
    } else {
        ""
    };
    Some((
        words,
        kind.into(),
        el.child_text("TitleTier").parse().unwrap_or(0),
    ))
}

/// Every title in the game files (empty ones left out), by tier then words.
pub fn all(items: &Items) -> Vec<Info> {
    let mut out: Vec<Info> = items
        .ids_of_class("Title")
        .into_iter()
        .filter_map(|id| {
            let (words, kind, tier) = read(items.object(id)?)?;
            (!words.is_empty() && !placeholder(&words)).then_some(Info {
                id,
                words,
                kind,
                tier,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        a.tier
            .cmp(&b.tier)
            .then_with(|| a.words.to_lowercase().cmp(&b.words.to_lowercase()))
    });
    out
}

/// "Sophie the Wanderer" from "Sophie" and "a19d,fe3" (just the name when the titles aren't known).
pub fn titled(name: &str, codes: &str, items: &Items) -> String {
    if name.is_empty() || codes.is_empty() {
        return name.to_string();
    }
    let (mut prefix, mut suffix, mut other) = (String::new(), String::new(), String::new());
    for code in codes.split(',') {
        let Ok(id) = i32::from_str_radix(code.trim(), 16) else {
            continue;
        };
        if id == 0 {
            continue;
        }
        let Some((w, kind, _)) = items
            .object(id)
            .filter(|o| o.class.eq_ignore_ascii_case("Title"))
            .and_then(read)
        else {
            continue;
        };
        let w: String = w.chars().take(40).collect();
        if w.is_empty() || placeholder(&w) {
            continue;
        }
        let slot = match kind.as_str() {
            "prefix" => &mut prefix,
            "suffix" => &mut suffix,
            _ => &mut other,
        };
        slot.push(' ');
        slot.push_str(&w);
    }
    format!("{name}{prefix}{other}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        let xml = r#"<Objects>
<Object type="0xa19d" id="Title_the"><Class>Title</Class><DisplayId>the</DisplayId><TitleType>Prefix</TitleType><TitleTier>1</TitleTier></Object>
<Object type="0xfe3" id="Title_Wanderer"><Class>Title</Class><DisplayId>Wanderer</DisplayId><TitleType>Suffix</TitleType><TitleTier>2</TitleTier></Object>
<Object type="0x10" id="Title_Blank_Suffix"><Class>Title</Class><DisplayId></DisplayId><TitleType>Suffix</TitleType></Object>
<Object type="0x11" id="Title_Brave"><Class>Title</Class><TitleType>Prefix</TitleType></Object>
</Objects>"#;
        let items = Items::from_xml([xml.as_bytes()]);
        let all = all(&items);
        let names: Vec<&str> = all.iter().map(|t| t.words.as_str()).collect();
        assert_eq!(names, ["Brave", "the", "Wanderer"]);
        assert_eq!(titled("Sophie", "fe3,a19d", &items), "Sophie the Wanderer");
        assert_eq!(titled("Sophie", "10", &items), "Sophie");
        assert_eq!(titled("Sophie", "", &items), "Sophie");
        assert!(
            placeholder("the Blank Suffix")
                && placeholder("None")
                && !placeholder("Second to None")
        );
    }
}
