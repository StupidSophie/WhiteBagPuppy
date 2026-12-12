//! The game packets the pup reads, decoded from a decrypted payload.
//!
//! Layouts are RealmShark's (MIT), checked field by field against the Java parser White Bag Puppy ships (see
//! `tests/java_parity.rs`).

use crate::reader::{Reader, Result};

/// Packet type numbers (the game's, as in RealmShark's `PacketType`).
pub mod kind {
    pub const NEWTICK: u8 = 10;
    pub const UPDATE: u8 = 42;
    pub const MAPINFO: u8 = 92;
    pub const CREATE_SUCCESS: u8 = 101;
}

/// Stats whose value is a string rather than a compressed int.
pub const STRING_STATS: [u8; 16] = [
    6, 31, 38, 54, 62, 71, 72, 78, 80, 82, 115, 121, 127, 128, 147, 155,
];

pub fn is_string_stat(id: u8) -> bool {
    STRING_STATS.contains(&id)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pos {
    pub x: f32,
    pub y: f32,
}

impl Pos {
    fn read(r: &mut Reader) -> Result<Pos> {
        Ok(Pos {
            x: r.f32()?,
            y: r.f32()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatValue {
    Int(i32),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    pub id: u8,
    pub value: StatValue,
    /// The second number every stat carries (for inventory slots, the item's enchantment data id).
    pub extra: i32,
}

impl Stat {
    fn read(r: &mut Reader) -> Result<Stat> {
        let id = r.u8()?;
        let value = if is_string_stat(id) {
            StatValue::Text(r.string()?)
        } else {
            StatValue::Int(r.compressed()?)
        };
        Ok(Stat {
            id,
            value,
            extra: r.compressed()?,
        })
    }

    pub fn int(&self) -> Option<i32> {
        match self.value {
            StatValue::Int(v) => Some(v),
            StatValue::Text(_) => None,
        }
    }
}

/// An object's id, position and changed stats.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectStatus {
    pub id: i32,
    pub pos: Pos,
    pub stats: Vec<Stat>,
}

impl ObjectStatus {
    fn read(r: &mut Reader) -> Result<ObjectStatus> {
        let id = r.compressed()?;
        let pos = Pos::read(r)?;
        let n = r.len_compressed()?;
        let mut stats = Vec::with_capacity(n.min(256));
        for _ in 0..n {
            stats.push(Stat::read(r)?);
        }
        Ok(ObjectStatus { id, pos, stats })
    }
}

/// A new object coming into view: its type (what it is, e.g. which bag) and status.
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub kind: u16,
    pub status: ObjectStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub x: i16,
    pub y: i16,
    pub kind: u16,
}

/// UPDATE: tiles, objects coming into view and objects going out of view.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub pos: Pos,
    pub level_type: i8,
    pub tiles: Vec<Tile>,
    pub new_objects: Vec<Object>,
    pub drops: Vec<i32>,
}

/// NEWTICK: stat changes for objects in view.
#[derive(Debug, Clone, PartialEq)]
pub struct NewTick {
    pub tick_id: i32,
    pub tick_time: i32,
    pub server_real_time_ms: u32,
    pub server_last_rtt_ms: u16,
    pub statuses: Vec<ObjectStatus>,
}

/// MAPINFO: entering an area.
#[derive(Debug, Clone, PartialEq)]
pub struct MapInfo {
    pub width: i32,
    pub height: i32,
    pub name: String,
    pub display_name: String,
    pub realm_name: String,
    pub seed: i32,
    pub background: i32,
    pub difficulty: f32,
    pub allow_teleport: bool,
    pub no_save: bool,
    pub show_displays: bool,
    pub max_players: i16,
    pub game_opened_time: i32,
    pub version: String,
    pub unknown1: i16,
    pub view_distance: i16,
    pub unknown2: bool,
    pub unknown_int: i32,
    /// The raw modifiers field ("mods;mods;mods;mods|grade").
    pub modifiers: String,
    pub bg_color: i16,
    pub realm_score: Option<(i32, i32)>,
}

/// CREATE_SUCCESS: the player's character is in the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateSuccess {
    pub object_id: i32,
    pub char_id: i32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Packet {
    Update(Update),
    NewTick(NewTick),
    MapInfo(MapInfo),
    CreateSuccess(CreateSuccess),
    /// A packet the pup doesn't read (yet).
    Other(u8),
}

impl MapInfo {
    /// The modifiers field split the way White Bag Puppy's Java does: up to four modifier lists and the dungeon grade
    /// (after a `|`, either as a fifth `;` part or on the last list).
    pub fn modifier_parts(&self) -> ([Option<String>; 4], Option<String>) {
        let parts: Vec<&str> = self.modifiers.split(';').collect();
        let mut mods: [Option<String>; 4] = Default::default();
        for (k, m) in mods.iter_mut().enumerate() {
            *m = parts.get(k).map(|s| s.to_string());
        }
        if parts.len() > 4 && parts[4].starts_with('|') {
            return (mods, Some(parts[4][1..].to_string()));
        }
        for k in (0..4).rev() {
            if let Some(m) = &mods[k] {
                if let Some((before, after)) = m.split_once('|') {
                    let grade = after.to_string();
                    mods[k] = Some(before.to_string());
                    return (mods, Some(grade));
                }
            }
        }
        (mods, None)
    }
}

impl Packet {
    /// Decodes a decrypted payload of the given type.
    pub fn decode(kind: u8, payload: &[u8]) -> Result<Packet> {
        Ok(Packet::decode_counted(kind, payload)?.0)
    }

    /// Decodes a payload and says how many of its bytes the packet used (the rest is unread, as in the Java).
    pub fn decode_counted(kind: u8, payload: &[u8]) -> Result<(Packet, usize)> {
        let r = &mut Reader::new(payload);
        let p = match kind {
            kind::UPDATE => {
                let pos = Pos::read(r)?;
                let level_type = r.i8()?;
                let n = r.len_compressed()?;
                let mut tiles = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    tiles.push(Tile {
                        x: r.i16()?,
                        y: r.i16()?,
                        kind: r.u16()?,
                    });
                }
                let n = r.len_compressed()?;
                let mut new_objects = Vec::with_capacity(n.min(1024));
                for _ in 0..n {
                    new_objects.push(Object {
                        kind: r.u16()?,
                        status: ObjectStatus::read(r)?,
                    });
                }
                let n = r.len_compressed()?;
                let mut drops = Vec::with_capacity(n.min(1024));
                for _ in 0..n {
                    drops.push(r.compressed()?);
                }
                Packet::Update(Update {
                    pos,
                    level_type,
                    tiles,
                    new_objects,
                    drops,
                })
            }
            kind::NEWTICK => {
                let tick_id = r.i32()?;
                let tick_time = r.i32()?;
                let server_real_time_ms = r.u32()?;
                let server_last_rtt_ms = r.u16()?;
                let n = r.len16()?;
                let mut statuses = Vec::with_capacity(n.min(1024));
                for _ in 0..n {
                    statuses.push(ObjectStatus::read(r)?);
                }
                Packet::NewTick(NewTick {
                    tick_id,
                    tick_time,
                    server_real_time_ms,
                    server_last_rtt_ms,
                    statuses,
                })
            }
            kind::MAPINFO => {
                let mut m = MapInfo {
                    width: r.i32()?,
                    height: r.i32()?,
                    name: r.string()?,
                    display_name: r.string()?,
                    realm_name: r.string()?,
                    seed: r.i32()?,
                    background: r.i32()?,
                    difficulty: r.f32()?,
                    allow_teleport: r.bool()?,
                    no_save: r.bool()?,
                    show_displays: r.bool()?,
                    max_players: r.i16()?,
                    game_opened_time: r.i32()?,
                    version: r.string()?,
                    unknown1: r.i16()?,
                    view_distance: r.i16()?,
                    unknown2: r.bool()?,
                    unknown_int: r.i32()?,
                    modifiers: r.string()?,
                    bg_color: r.i16()?,
                    realm_score: None,
                };
                if r.remaining() >= 8 {
                    m.realm_score = Some((r.i32()?, r.i32()?));
                }
                Packet::MapInfo(m)
            }
            kind::CREATE_SUCCESS => Packet::CreateSuccess(CreateSuccess {
                object_id: r.i32()?,
                char_id: r.i32()?,
                text: r.string()?,
            }),
            other => Packet::Other(other),
        };
        Ok((p, r.pos()))
    }
}
