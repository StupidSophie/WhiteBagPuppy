//! The other players in view on your map (the Java pup's `PlayersTracker`, for the Players page): what they're
//! wearing, your party first (from the game's party messages), and who left or died near you. Someone who vanishes
//! close to you died if a gravestone appears where they stood within 2.5 s, else left (nexused, went to the vault or
//! logged off); someone far off, or several at once, or around when you teleported, only went out of view.

use std::collections::{HashMap, VecDeque};

use wbp_proto::game::{IncomingPartyMemberInfo, Move, PartyMemberAdded};
use wbp_proto::packets::{CreateSuccess, MapInfo, NewTick, Update};

use crate::bags::clean_map_name;
use crate::dps::GameInfo;
use crate::players::{Thing, CLASSES};

const DECIDE_MS: i64 = 2500;
const NEAR_TILES: f32 = 12.0;
const HP: u8 = 1;
const MAX_HP: u8 = 0;

/// Someone in view.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub thing: Thing,
    pub party: bool,
    /// when they came into view (ms)
    pub seen_at: i64,
}

/// Someone who left or died near you.
#[derive(Debug, Clone, PartialEq)]
pub struct Gone {
    pub name: String,
    pub thing: Thing,
    pub party: bool,
    pub died: bool,
    pub at: i64,
    /// their HP when last seen, as a percentage (-1: unknown)
    pub hp_pct: i32,
}

#[derive(Debug, Clone)]
struct Pending {
    name: String,
    thing: Thing,
    party: bool,
    at: i64,
    dist: f32,
    died: bool,
    crowd: bool,
}

#[derive(Debug, Default)]
pub struct Roster {
    my_id: i32,
    players: HashMap<i32, (Thing, i64)>,
    party: Vec<String>,
    pub party_name: String,
    pub party_max: i32,
    pending: Vec<Pending>,
    /// x, y, when, and whose it is once matched (Java 2.34.55)
    graves: VecDeque<(f32, f32, i64, bool)>,
    gone: VecDeque<Gone>,
    me: Option<(f32, f32)>,
    /// when you last teleported, if you have
    my_jump_at: Option<i64>,
    pub map_name: String,
    /// who left or died since last taken (for the DPS boards)
    pub just_gone: Vec<Gone>,
    /// diary lines (party members only)
    pub lines: Vec<String>,
    pub changed: bool,
}

/// Gravestones (and the like) left where a player died.
pub fn is_grave(info: &dyn GameInfo, t: i32) -> bool {
    let n = info.name(t).unwrap_or_default().to_lowercase();
    let id = info.id_name(t).to_lowercase();
    n.contains("grave")
        || id.contains("grave")
        || n.contains("tombstone")
        || id.contains("tombstone")
}

fn is_player(info: &dyn GameInfo, t: i32) -> bool {
    let c = info.class(t);
    if !c.is_empty() {
        return c.eq_ignore_ascii_case("Player");
    }
    CLASSES.contains(&t) || info.class_max(t).is_some()
}

fn near(t: &Thing, g: &(f32, f32, i64)) -> bool {
    !t.x.is_nan() && (t.x - g.0).abs() <= 2.0 && (t.y - g.1).abs() <= 2.0
}

impl Roster {
    pub fn new() -> Roster {
        Roster {
            my_id: -1,
            ..Default::default()
        }
    }

    fn in_party(&self, name: &str) -> bool {
        self.party.iter().any(|p| p.eq_ignore_ascii_case(name))
    }

    /// Everyone in view: your party first, then by name.
    pub fn players(&self) -> Vec<Player> {
        let mut out: Vec<Player> = self
            .players
            .values()
            .map(|(t, at)| Player {
                party: self.in_party(&t.name()),
                thing: t.clone(),
                seen_at: *at,
            })
            .collect();
        out.sort_by(|a, b| {
            b.party.cmp(&a.party).then_with(|| {
                a.thing
                    .name()
                    .to_lowercase()
                    .cmp(&b.thing.name().to_lowercase())
            })
        });
        out
    }

    /// Who left or died on this map, newest first (up to 40).
    pub fn gone(&self) -> Vec<Gone> {
        self.gone.iter().cloned().collect()
    }

    pub fn party_size(&self) -> usize {
        self.party.len()
    }

    pub fn map_info(&mut self, m: &MapInfo) {
        self.map_name = clean_map_name(&m.name, &m.display_name);
    }

    pub fn create_success(&mut self, c: &CreateSuccess) {
        self.my_id = c.object_id;
        self.players.clear();
        self.pending.clear();
        self.graves.clear();
        self.gone.clear();
        self.me = None;
        self.changed = true;
    }

    /// Where you are (your MOVE): a big jump is you teleporting.
    pub fn moved(&mut self, m: &Move, now: i64) {
        let Some(last) = m.records.last() else { return };
        if let Some((x, y)) = self.me {
            if ((last.pos.x - x).powi(2) + (last.pos.y - y).powi(2)).sqrt() > 6.0 {
                self.my_jump_at = Some(now);
            }
        }
        self.me = Some((last.pos.x, last.pos.y));
    }

    pub fn party_member_added(&mut self, p: &PartyMemberAdded) {
        let n = p.name.trim();
        if !n.is_empty() && !self.in_party(n) {
            self.party.push(n.to_string());
            self.changed = true;
        }
    }

    pub fn party_info(&mut self, p: &IncomingPartyMemberInfo) {
        self.party_name = p.description.trim().to_string();
        self.party_max = p.max_size as u8 as i32;
        self.party = p
            .party_players
            .iter()
            .map(|d| d.name.trim().to_string())
            .filter(|n| !n.is_empty())
            .collect();
        self.changed = true;
    }

    pub fn update(&mut self, u: &Update, now: i64, info: &dyn GameInfo) {
        for o in &u.new_objects {
            if o.status.id == self.my_id {
                continue;
            }
            let t = o.kind as i32;
            if !is_player(info, t) {
                if is_grave(info, t) {
                    self.graves
                        .push_back((o.status.pos.x, o.status.pos.y, now, false));
                    while self.graves.len() > 30 {
                        self.graves.pop_front();
                    }
                }
                continue;
            }
            let mut th = Thing::new(t);
            th.apply(&o.status);
            let n = th.name();
            if !n.is_empty() {
                // back straight away: they only teleported or walked back into view
                self.pending.retain(|d| !d.name.eq_ignore_ascii_case(&n));
            }
            self.players.insert(o.status.id, (th, now));
            self.changed = true;
        }
        let drops = u
            .drops
            .iter()
            .filter(|id| self.players.contains_key(id))
            .count();
        for id in &u.drops {
            let Some((t, _)) = self.players.remove(id) else {
                continue;
            };
            self.changed = true;
            let n = t.name();
            if n.is_empty() {
                continue;
            }
            let dist = match self.me {
                Some((x, y)) if !t.x.is_nan() => ((t.x - x).powi(2) + (t.y - y).powi(2)).sqrt(),
                _ => -1.0,
            };
            self.pending.push(Pending {
                party: self.in_party(&n),
                name: n,
                thing: t,
                at: now,
                dist,
                died: false,
                crowd: drops >= 3,
            });
        }
        self.match_graves(now);
    }

    /// Java 2.34.55: one gravestone is one death: whoever vanished closest to it, not everyone standing nearby
    /// (people stand together at a boss, then nexus or take the portal together). Gravestones and people leaving can
    /// come in the same update, so this runs once both are in.
    fn match_graves(&mut self, now: i64) {
        for g in self.graves.iter_mut() {
            if g.3 || now - g.2 >= DECIDE_MS {
                continue;
            }
            let at = (g.0, g.1, g.2);
            let dist = |t: &Thing| ((t.x - at.0) as f64).hypot((t.y - at.1) as f64);
            let mut best: Option<usize> = None;
            for (k, d) in self.pending.iter().enumerate() {
                if !d.died
                    && near(&d.thing, &at)
                    && best.is_none_or(|b| dist(&d.thing) < dist(&self.pending[b].thing))
                {
                    best = Some(k);
                }
            }
            if let Some(b) = best {
                self.pending[b].died = true;
                g.3 = true;
            }
        }
    }

    pub fn new_tick(&mut self, n: &NewTick, now: i64, info: &dyn GameInfo) {
        self.decide(now, info);
        for s in &n.statuses {
            if s.stats.is_empty() {
                continue;
            }
            if let Some((t, _)) = self.players.get_mut(&s.id) {
                t.apply(s);
                self.changed = true;
            }
        }
    }

    /// Decides who vanished a moment ago: died, left, or (far off) just went out of view.
    fn decide(&mut self, now: i64, info: &dyn GameInfo) {
        let mut keep = Vec::new();
        for d in std::mem::take(&mut self.pending) {
            if now - d.at < DECIDE_MS {
                keep.push(d);
                continue;
            }
            let close = d.dist >= 0.0
                && d.dist <= NEAR_TILES
                && !d.crowd
                && !self
                    .my_jump_at
                    .is_some_and(|j| j > d.at - 1500 && j < d.at + DECIDE_MS);
            if !d.died && !close {
                continue;
            }
            let (hp, max) = (
                d.thing.int(HP).unwrap_or(-1),
                d.thing.int(MAX_HP).unwrap_or(-1),
            );
            let pct = if hp >= 0 && max > 0 {
                (100.0 * hp.max(0) as f64 / max as f64).round() as i32
            } else {
                -1
            };
            if d.party {
                let cls = info.name(d.thing.object_type).unwrap_or_default();
                let place = &self.map_name;
                self.lines.push(if d.died {
                    format!(
                        "*whimper* {}{} died{}.",
                        d.name,
                        if cls.is_empty() {
                            String::new()
                        } else {
                            format!(" ({cls})")
                        },
                        if place.is_empty() {
                            String::new()
                        } else {
                            format!(" in {place}")
                        }
                    )
                } else {
                    format!(
                        "*head tilt* {} left{}{}.",
                        d.name,
                        if place.is_empty() {
                            String::new()
                        } else {
                            format!(" {place}")
                        },
                        if (0..50).contains(&pct) {
                            format!(" at {pct}% HP (nexused?)")
                        } else {
                            String::new()
                        }
                    )
                });
            }
            let g = Gone {
                name: d.name,
                thing: d.thing,
                party: d.party,
                died: d.died,
                at: d.at,
                hp_pct: pct,
            };
            self.just_gone.push(g.clone());
            self.gone.push_front(g);
            while self.gone.len() > 40 {
                self.gone.pop_back();
            }
            self.changed = true;
        }
        self.pending = keep;
    }
}
