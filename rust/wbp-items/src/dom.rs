//! A small element tree for one object's XML (the Java pup reads item XML with the DOM: `ItemXml.parseOne`).

use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Kid>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kid {
    El(El),
    Text(String),
}

impl El {
    /// An attribute's value ("" when it isn't there, as Java's `getAttribute`).
    pub fn attr(&self, k: &str) -> &str {
        self.attrs
            .iter()
            .find(|(a, _)| a == k)
            .map_or("", |(_, v)| v.as_str())
    }

    pub fn has_attr(&self, k: &str) -> bool {
        self.attrs.iter().any(|(a, _)| a == k)
    }

    /// The element children.
    pub fn elements(&self) -> impl Iterator<Item = &El> {
        self.kids.iter().filter_map(|k| match k {
            Kid::El(e) => Some(e),
            Kid::Text(_) => None,
        })
    }

    /// The first child element with this name.
    pub fn child(&self, tag: &str) -> Option<&El> {
        self.elements().find(|e| e.name == tag)
    }

    /// All the text inside it, nested elements' too (Java's `getTextContent`).
    pub fn text(&self) -> String {
        let mut out = String::new();
        for k in &self.kids {
            match k {
                Kid::Text(t) => out.push_str(t),
                Kid::El(e) => out.push_str(&e.text()),
            }
        }
        out
    }

    /// A child's trimmed text ("" if there's no such child).
    pub fn child_text(&self, tag: &str) -> String {
        self.child(tag)
            .map(|c| c.text().trim().to_string())
            .unwrap_or_default()
    }

    /// Every element inside it with this name, in document order (Java's `getElementsByTagName`).
    pub fn find_all<'a>(&'a self, tag: &str, out: &mut Vec<&'a El>) {
        for e in self.elements() {
            if e.name == tag {
                out.push(e);
            }
            e.find_all(tag, out);
        }
    }

    pub fn all(&self, tag: &str) -> Vec<&El> {
        let mut v = Vec::new();
        self.find_all(tag, &mut v);
        v
    }

    /// A float attribute (Java's `Float.parseFloat`), else the fallback.
    pub fn num(&self, k: &str, fallback: f32) -> f32 {
        let v = self.attr(k).trim();
        if v.is_empty() {
            fallback
        } else {
            v.parse().unwrap_or(fallback)
        }
    }
}

/// The first element of this XML, or none if it can't be read.
pub fn parse(xml: &str) -> Option<El> {
    let mut r = Reader::from_str(xml);
    let mut stack: Vec<El> = Vec::new();
    let attrs = |e: &quick_xml::events::BytesStart| -> Vec<(String, String)> {
        e.attributes()
            .flatten()
            .map(|a| {
                (
                    String::from_utf8_lossy(a.key.as_ref()).into_owned(),
                    a.unescape_value()
                        .map(|v| v.into_owned())
                        .unwrap_or_default(),
                )
            })
            .collect()
    };
    loop {
        match r.read_event().ok()? {
            Event::Start(e) => stack.push(El {
                name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
                attrs: attrs(&e),
                kids: vec![],
            }),
            Event::Empty(e) => {
                let el = El {
                    name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
                    attrs: attrs(&e),
                    kids: vec![],
                };
                match stack.last_mut() {
                    Some(p) => p.kids.push(Kid::El(el)),
                    None => return Some(el),
                }
            }
            Event::Text(t) => {
                if let Some(p) = stack.last_mut() {
                    p.kids.push(Kid::Text(
                        t.unescape().map(|c| c.into_owned()).unwrap_or_default(),
                    ));
                }
            }
            Event::CData(t) => {
                if let Some(p) = stack.last_mut() {
                    p.kids
                        .push(Kid::Text(String::from_utf8_lossy(&t).into_owned()));
                }
            }
            Event::End(_) => {
                let el = stack.pop()?;
                match stack.last_mut() {
                    Some(p) => p.kids.push(Kid::El(el)),
                    None => return Some(el),
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_tree() {
        let e = super::parse(r#"<Object type="0x1"><A x="2.5">hi <B>there</B></A><A/></Object>"#)
            .unwrap();
        assert_eq!(e.attr("type"), "0x1");
        assert_eq!(e.attr("nope"), "");
        assert_eq!(e.child("A").unwrap().text(), "hi there");
        assert_eq!(e.child("A").unwrap().num("x", 0.0), 2.5);
        assert_eq!(e.all("B").len(), 1);
        assert_eq!(e.all("A").len(), 2);
    }
}
