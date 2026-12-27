//! The search at the top finds settings (Java 2.34.64, `SettingsSearch`): it reads the pup's own pages (card titles,
//! switches and the names of each page's tabs), so anything new is found without a list to keep up to date, and
//! jumps straight there with a soft pink glow around it. The pages are read by drawing each one once, unseen.

use std::cell::RefCell;
use std::time::Instant;

use eframe::egui::{self, Rect, Stroke, StrokeKind};

use crate::app::PupApp;
use crate::sidebar::Page;

thread_local! {
    /// what the page being read has: (text, a title)
    static SEEN: RefCell<Option<Vec<(String, bool)>>> = const { RefCell::new(None) };
    /// the setting just jumped to, and when
    static FLASH: RefCell<Option<(String, Instant)>> = const { RefCell::new(None) };
}

/// A setting that matches: its words, where it is ("Alerts › Dungeon callout"), and how to get there.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub text: String,
    pub place: String,
    pub page: Page,
    pub tab: usize,
    title: bool,
}

/// A title or a switch was drawn (noted while a page is being read; and glowing if it's the one jumped to).
pub fn note(ui: &egui::Ui, rect: Rect, text: &str, title: bool) {
    SEEN.with(|s| {
        if let Some(v) = s.borrow_mut().as_mut() {
            v.push((text.to_string(), title));
        }
    });
    let glow = FLASH.with(|f| {
        f.borrow()
            .as_ref()
            .and_then(|(t, at)| (t == text).then(|| at.elapsed().as_secs_f32()))
    });
    if let Some(t) = glow {
        if t < 0.15 {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
        }
        let a = if t < 1.0 {
            1.0
        } else {
            (1.0 - (t - 1.0) / 0.6).max(0.0)
        };
        if a > 0.0 {
            let pink = egui::Color32::from_rgb(0xFF, 0x6F, 0xA8);
            let r = rect.expand2(egui::vec2(6.0, 4.0));
            let p = ui.painter();
            p.rect_filled(r, crate::draw::rr(12.0), pink.gamma_multiply(0.27 * a));
            p.rect_stroke(
                r,
                crate::draw::rr(12.0),
                Stroke::new(2.0, pink.gamma_multiply(0.86 * a)),
                StrokeKind::Middle,
            );
            ui.ctx().request_repaint();
        }
    }
}

/// True if every word you typed is in the text ("divine sound" finds "Play a sound when a Divine item drops").
pub fn words_in(query: &str, text: &str) -> bool {
    let t = text.to_lowercase();
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    !words.is_empty() && words.iter().all(|w| t.contains(w.as_str()))
}

/// The pages and their tabs, as the sidebar and switches name them.
fn pages() -> Vec<(Page, &'static str, Vec<&'static str>)> {
    vec![
        (Page::Home, "Home", vec!["Watch"]),
        (Page::Settings, "Home", vec!["Settings"]),
        (Page::Loot, "Loot", crate::pages::LOOT_TABS.to_vec()),
        (
            Page::Fights,
            "Fights",
            vec!["DPS", "History", "Boss Kills", "DPS Calc"],
        ),
        (
            Page::Me,
            "Me",
            vec![
                "This character",
                "All characters",
                "Vault",
                "Badges",
                "Titles",
                "Wardrobe",
            ],
        ),
        (Page::Chat, "Chat", vec!["Chat", "Trades", "Players"]),
        (Page::Alerts, "Alerts", crate::alerts::TABS.to_vec()),
        (Page::Upe, "UPE", vec![]),
    ]
}

fn set_tab(app: &mut PupApp, page: Page, tab: usize) {
    let s = &mut app.ui_state;
    match page {
        Page::Fights => s.fights_tab = tab,
        Page::Me => s.me_tab = tab,
        Page::Chat => s.chat_tab = tab,
        Page::Alerts => s.alerts_tab = tab,
        Page::Loot => s.loot_tab = tab,
        _ => {}
    }
}

fn tab_of(app: &PupApp, page: Page) -> usize {
    let s = &app.ui_state;
    match page {
        Page::Fights => s.fights_tab,
        Page::Me => s.me_tab,
        Page::Chat => s.chat_tab,
        Page::Alerts => s.alerts_tab,
        Page::Loot => s.loot_tab,
        _ => 0,
    }
}

/// Every page's titles and switches, read by drawing each one unseen (the page you're on is put back after).
pub fn index(app: &mut PupApp, ui: &mut egui::Ui) -> Vec<Hit> {
    let (was_page, was_tabs): (Page, Vec<usize>) = (
        app.page,
        pages().iter().map(|(p, _, _)| tab_of(app, *p)).collect(),
    );
    let mut out = Vec::new();
    for (page, name, tabs) in pages() {
        let n = tabs.len().max(1);
        for tab in 0..n {
            app.page = page;
            set_tab(app, page, tab);
            SEEN.with(|s| *s.borrow_mut() = Some(Vec::new()));
            let area = Rect::from_min_size(ui.max_rect().min, ui.max_rect().size());
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(area)
                    .invisible()
                    .id_salt(("search", name, tab)),
            );
            crate::pages::body(app, &mut child);
            let seen = SEEN.with(|s| s.borrow_mut().take()).unwrap_or_default();
            let place = match tabs.get(tab) {
                Some(t) if *t != name => format!("{name} › {t}"),
                _ => name.to_string(),
            };
            if let Some(t) = tabs.get(tab) {
                out.push(Hit {
                    text: t.to_string(),
                    place: place.clone(),
                    page,
                    tab,
                    title: true,
                });
            }
            for (text, title) in seen {
                out.push(Hit {
                    text,
                    place: place.clone(),
                    page,
                    tab,
                    title,
                });
            }
        }
    }
    app.page = was_page;
    for ((p, _, _), t) in pages().iter().zip(was_tabs) {
        set_tab(app, *p, t);
    }
    out
}

/// Settings matching the query, best first (the exact name, then ones starting with it; titles and tab names before
/// switches, in page order), at most `max`.
pub fn find(query: &str, all: &[Hit], max: usize) -> Vec<Hit> {
    if query.trim().chars().count() < 2 {
        return vec![];
    }
    let mut seen = std::collections::HashSet::new();
    let mut hits: Vec<&Hit> = all
        .iter()
        .filter(|h| {
            words_in(query, &h.text)
                && seen.insert(format!("{}@{}", h.text.to_lowercase(), h.place))
        })
        .collect();
    let q = query.trim().to_lowercase();
    hits.sort_by_key(|h| {
        let t = h.text.to_lowercase();
        (
            if t == q {
                0
            } else if t.starts_with(&q) {
                1
            } else {
                2
            },
            !h.title,
        )
    });
    hits.into_iter().take(max).cloned().collect()
}

/// Goes to a hit: its page and tab, and the setting glows (and is scrolled to) for a moment.
pub fn go(app: &mut PupApp, h: &Hit) {
    app.go(h.page);
    set_tab(app, h.page, h.tab);
    FLASH.with(|f| *f.borrow_mut() = Some((h.text.clone(), Instant::now())));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finding() {
        assert!(words_in(
            "divine sound",
            "Play a sound when a Divine item drops"
        ));
        assert!(!words_in(
            "divine pup",
            "Play a sound when a Divine item drops"
        ));
        assert!(!words_in("  ", "x"));
        let h = |t: &str, title: bool| Hit {
            text: t.into(),
            place: "Alerts".into(),
            page: Page::Alerts,
            tab: 0,
            title,
        };
        let all = vec![
            h("Play a sound when a shiny item drops", false),
            h("Sounds", true),
            h("Sounds", true),
        ];
        let got = find("sound", &all, 8);
        assert_eq!(got.len(), 2, "each once");
        assert_eq!(got[0].text, "Sounds", "a title starting with it first");
    }
}
