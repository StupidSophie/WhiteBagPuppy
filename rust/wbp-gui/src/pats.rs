//! Puppy pats (Java 2.34.43 to 2.34.45): clicking Biscuit in the sidebar pets her. The lifetime count is saved as
//! `pup.pets` (shared with the Java pup) and sent to Biscuit through your `/pup` link as a running total, so a retry
//! can't count twice; the guild's total comes from femcore.gay every minute while Home shows it. Home's switches:
//! `home.showPats` and `home.patsSessionOnly` (only this session's pats, not saved).

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use wbp_app::Settings;

const GUILD: &str = "https://femcore.gay/pup/pets";

pub struct Pats {
    /// pats since the window opened (not saved)
    session: u64,
    /// the guild's total, or -1 until it has come
    guild: Arc<AtomicI64>,
    asked: Option<Instant>,
}

impl Default for Pats {
    fn default() -> Pats {
        Pats {
            session: 0,
            guild: Arc::new(AtomicI64::new(-1)),
            asked: None,
        }
    }
}

/// Your lifetime pats, as saved.
pub fn mine(s: &Settings) -> u64 {
    s.get("pup.pets")
        .and_then(|v| v.trim().parse::<i64>().ok())
        .map_or(0, |v| v.max(0) as u64)
}

/// "1,234"
pub fn grouped(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The `/pup/pets` address for this Biscuit link and total (the Java's `petBiscuit`).
pub fn sync_url(link: &str, total: u64) -> String {
    let endpoint = link.replace("/pup/post", "/pup/pets");
    let sep = if endpoint.contains('?') { '&' } else { '?' };
    format!("{endpoint}{sep}total={total}")
}

/// The guild total from femcore.gay's answer (`{"total": 123, ...}`).
pub fn guild_total(body: &str) -> Option<i64> {
    let at = body.find("\"total\"")? + "\"total\"".len();
    let rest = body[at..].trim_start().strip_prefix(':')?.trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5))
        .user_agent("WhiteBagPuppy")
        .build()
}

impl Pats {
    /// A pat: one more for the lifetime count (saved by the caller) and this session, sent on to Biscuit.
    pub fn pet(&mut self, s: &mut Settings) {
        let total = mine(s).saturating_add(1);
        self.session = self.session.saturating_add(1);
        s.set("pup.pets", total.to_string());
        let link = wbp_post::links::biscuit_link_in(&crate::live::link_boxes(s));
        if let Some(link) = link {
            let url = sync_url(&link, total);
            std::thread::Builder::new()
                .name("biscuit pat sync".into())
                .spawn(move || {
                    // the total is kept here; a later pat sends the newest one if this fails
                    let _ = agent().post(&url).send_string("");
                })
                .ok();
        }
    }

    /// Asks femcore.gay for the guild's total, at most once a minute.
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if self
            .asked
            .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
        {
            return;
        }
        self.asked = Some(Instant::now());
        let (guild, ctx) = (self.guild.clone(), ctx.clone());
        std::thread::Builder::new()
            .name("guild puppy pats".into())
            .spawn(move || {
                let body = agent()
                    .get(GUILD)
                    .timeout(Duration::from_secs(4))
                    .call()
                    .ok()
                    .and_then(|r| r.into_string().ok());
                // a failure keeps the last good total; the next minute tries again
                if let Some(t) = body.as_deref().and_then(guild_total) {
                    guild.store(t.max(0), Ordering::Relaxed);
                    ctx.request_repaint();
                }
            })
            .ok();
    }

    /// The line on Home, or none when it's turned off.
    pub fn line(&self, s: &Settings) -> Option<String> {
        if !s.flag("home.showPats", false) {
            return None;
        }
        if s.flag("home.patsSessionOnly", false) {
            return Some(format!("This session: {}", grouped(self.session)));
        }
        let g = self.guild.load(Ordering::Relaxed);
        let guild = if g < 0 {
            "loading\u{2026}".to_string()
        } else {
            grouped(g as u64)
        };
        Some(format!(
            "Your pats: {}   |   Guild total: {guild}",
            grouped(mine(s))
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_the_java() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(1234567), "1,234,567");
        assert_eq!(
            sync_url("https://biscuit.example/pup/post?code=abc", 7),
            "https://biscuit.example/pup/pets?code=abc&total=7"
        );
        assert_eq!(guild_total(r#"{"ok":true,"total" : 4521}"#), Some(4521));
        assert_eq!(guild_total(r#"{"total":"x"}"#), None);
        assert_eq!(guild_total("nope"), None);
    }
}
