//! The sidebar's health chip (Java 2.34.29, `Health`): green while the pup keeps up and the PC has memory to spare;
//! amber when it's reading the game late; red when the PC's memory is nearly full (the worse one wins).

use crate::state::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Behind,
    Memory,
}

/// Amber from this far behind; it stays amber until the pup has been on time for `CALM_MS`.
pub const LATE_MS: i64 = 3000;
pub const CALM_MS: u64 = 15_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Health {
    pub level: Level,
    /// how far behind the game right now (ms), or -1 when not in game
    pub behind_ms: i64,
    /// the PC's memory in use (0-100) and "12.4 of 15.7 GB", if known
    pub memory: Option<(i32, String)>,
}

pub fn now(state: &State) -> Health {
    let behind = state
        .behind
        .filter(|(_, at)| at.elapsed().as_secs() < 10)
        .map_or(-1, |(ms, _)| ms);
    let late = behind >= 0
        && state
            .late_at
            .is_some_and(|t| t.elapsed().as_millis() < CALM_MS as u128);
    let level = match &state.memory {
        Some((m, _)) if *m >= wbp_app::doctor::MEMORY_HIGH => Level::Memory,
        _ if late => Level::Behind,
        _ => Level::Ok,
    };
    Health {
        level,
        behind_ms: behind,
        memory: state.memory.clone(),
    }
}

impl Health {
    /// The chip's line: "On time", "6 s behind", "RAM 94%".
    pub fn short_text(&self) -> String {
        match self.level {
            Level::Memory => format!("RAM {}%", self.memory.as_ref().map_or(0, |m| m.0)),
            Level::Behind => format!(
                "{} s behind",
                ((self.behind_ms.max(LATE_MS) as f64 / 1000.0).round() as i64).max(1)
            ),
            Level::Ok => "On time".into(),
        }
    }

    pub fn title(&self) -> &'static str {
        match self.level {
            Level::Memory => "Your PC is low on memory",
            Level::Behind => "Falling behind the game",
            Level::Ok => "All good",
        }
    }

    pub fn game_line(&self) -> String {
        if self.behind_ms < 0 {
            "not in game right now".into()
        } else if self.behind_ms < 1000 {
            "on time".into()
        } else {
            format!(
                "{} s behind{}",
                (self.behind_ms as f64 / 1000.0).round() as i64,
                if self.behind_ms >= LATE_MS {
                    " (bags and sounds may be late)"
                } else {
                    ""
                }
            )
        }
    }

    pub fn memory_line(&self) -> String {
        match &self.memory {
            Some((m, t)) => format!("{m}% used ({t})"),
            None => "unknown".into(),
        }
    }

    pub fn tip(&self) -> &'static str {
        match self.level {
            Level::Ok => "",
            Level::Behind => "Close Chrome and apps you're not using.",
            Level::Memory => {
                "Close Chrome and apps you're not using, and restart the game every few hours."
            }
        }
    }
}
