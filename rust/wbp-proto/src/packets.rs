//! The game packets the pup reads, decoded from a decrypted payload.
//!
//! Layouts are RealmShark's (MIT), checked field by field against the Java parser White Bag Puppy ships (see
//! `tests/java_parity.rs`).

use crate::game;
use crate::reader::{Reader, Result};
use crate::show::Show;

/// Packet type numbers (the game's, as in the Puppy library's `PacketType`).
pub mod kind {
    pub const NEWTICK: u8 = 10;
    pub const UPDATE: u8 = 42;
    pub const MAPINFO: u8 = 92;
    pub const CREATE_SUCCESS: u8 = 101;
    pub const QUEST_FETCH_RESPONSE: u8 = 6;
    pub const SERVERPLAYERSHOOT: u8 = 12;
    pub const TRADEACCEPTED: u8 = 14;
    pub const GOTO: u8 = 18;
    pub const ENEMYHIT: u8 = 25;
    pub const TRADECHANGED: u8 = 28;
    pub const PLAYERSHOOT: u8 = 30;
    /// your game using an item (outgoing)
    pub const USEITEM: u8 = 13;
    /// your game dropping an item from your inventory (outgoing)
    pub const INVDROP: u8 = 19;
    pub const TRADEDONE: u8 = 34;
    pub const TEXT: u8 = 44;
    pub const DEATH: u8 = 46;
    pub const CHANGETRADE: u8 = 56;
    pub const MOVE: u8 = 62;
    pub const AOE: u8 = 64;
    pub const GLOBAL_NOTIFICATION: u8 = 66;
    pub const NOTIFICATION: u8 = 67;
    pub const HELLO: u8 = 74;
    pub const DAMAGE: u8 = 75;
    pub const ACTIVEPETUPDATE: u8 = 76;
    pub const QUESTOBJID: u8 = 82;
    pub const TRADESTART: u8 = 86;
    pub const PLAYERHIT: u8 = 90;
    pub const GROUNDDAMAGE: u8 = 103;
    pub const EXALTATION_BONUS_CHANGED: u8 = 114;
    pub const VAULT_UPDATE: u8 = 117;
    pub const FORGE_REQUEST: u8 = 118;
    pub const FORGE_RESULT: u8 = 119;
    pub const CLAIM_REWARDS_INFO_PROMPT: u8 = 170;
    pub const CLAIM_CHEST_REWARD: u8 = 171;
    pub const CHEST_REWARD_RESULT: u8 = 172;
    pub const INCOMING_PARTY_MEMBER_INFO: u8 = 210;
    pub const PARTY_MEMBER_ADDED: u8 = 212;
}

/// Stats whose value is a string rather than a compressed int.
pub const STRING_STATS: [u8; 16] = [
    6, 31, 38, 54, 62, 71, 72, 78, 80, 82, 115, 121, 127, 128, 147, 155,
];

pub fn is_string_stat(id: u8) -> bool {
    STRING_STATS.contains(&id)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pos {
    pub x: f32,
    pub y: f32,
}

impl Pos {
    pub fn read(r: &mut Reader) -> Result<Pos> {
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
    QuestFetchResponse(game::QuestFetchResponse),
    ServerPlayerShoot(game::ServerPlayerShoot),
    TradeAccepted(game::TradeAccepted),
    Goto(game::Goto),
    EnemyHit(game::EnemyHit),
    TradeChanged(game::TradeChanged),
    PlayerShoot(game::PlayerShoot),
    UseItem(game::UseItem),
    InvDrop(game::InvDrop),
    TradeDone(game::TradeDone),
    Text(game::Text),
    Death(game::Death),
    ChangeTrade(game::ChangeTrade),
    Move(game::Move),
    Aoe(game::Aoe),
    GlobalNotification(game::GlobalNotification),
    Notification(game::Notification),
    Hello(game::Hello),
    Damage(game::Damage),
    ActivePet(game::ActivePet),
    QuestObjectId(game::QuestObjectId),
    TradeStart(game::TradeStart),
    PlayerHit(game::PlayerHit),
    GroundDamage(game::GroundDamage),
    ExaltationUpdate(game::ExaltationUpdate),
    VaultContent(game::VaultContent),
    ForgeRequest(game::ForgeRequest),
    ForgeResult(game::ForgeResult),
    ClaimRewardsInfoPrompt(game::ClaimRewardsInfoPrompt),
    ClaimChestReward(game::ClaimChestReward),
    ChestRewardResult(game::ChestRewardResult),
    IncomingPartyMemberInfo(game::IncomingPartyMemberInfo),
    PartyMemberAdded(game::PartyMemberAdded),
    /// A packet the pup doesn't read.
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
            kind::QUEST_FETCH_RESPONSE => {
                Packet::QuestFetchResponse(game::QuestFetchResponse::read(r)?)
            }
            kind::SERVERPLAYERSHOOT => Packet::ServerPlayerShoot(game::ServerPlayerShoot::read(r)?),
            kind::TRADEACCEPTED => Packet::TradeAccepted(game::TradeAccepted::read(r)?),
            kind::GOTO => Packet::Goto(game::Goto::read(r)?),
            kind::ENEMYHIT => Packet::EnemyHit(game::EnemyHit::read(r)?),
            kind::TRADECHANGED => Packet::TradeChanged(game::TradeChanged::read(r)?),
            kind::PLAYERSHOOT => Packet::PlayerShoot(game::PlayerShoot::read(r)?),
            kind::USEITEM => Packet::UseItem(game::UseItem::read(r)?),
            kind::INVDROP => Packet::InvDrop(game::InvDrop::read(r)?),
            kind::TRADEDONE => Packet::TradeDone(game::TradeDone::read(r)?),
            kind::TEXT => Packet::Text(game::Text::read(r)?),
            kind::DEATH => Packet::Death(game::Death::read(r)?),
            kind::CHANGETRADE => Packet::ChangeTrade(game::ChangeTrade::read(r)?),
            kind::MOVE => Packet::Move(game::Move::read(r)?),
            kind::AOE => Packet::Aoe(game::Aoe::read(r)?),
            kind::GLOBAL_NOTIFICATION => {
                Packet::GlobalNotification(game::GlobalNotification::read(r)?)
            }
            kind::NOTIFICATION => Packet::Notification(game::Notification::read(r)?),
            kind::HELLO => Packet::Hello(game::Hello::read(r)?),
            kind::DAMAGE => Packet::Damage(game::Damage::read(r)?),
            kind::ACTIVEPETUPDATE => Packet::ActivePet(game::ActivePet::read(r)?),
            kind::QUESTOBJID => Packet::QuestObjectId(game::QuestObjectId::read(r)?),
            kind::TRADESTART => Packet::TradeStart(game::TradeStart::read(r)?),
            kind::PLAYERHIT => Packet::PlayerHit(game::PlayerHit::read(r)?),
            kind::GROUNDDAMAGE => Packet::GroundDamage(game::GroundDamage::read(r)?),
            kind::EXALTATION_BONUS_CHANGED => {
                Packet::ExaltationUpdate(game::ExaltationUpdate::read(r)?)
            }
            kind::VAULT_UPDATE => Packet::VaultContent(game::VaultContent::read(r)),
            kind::FORGE_REQUEST => Packet::ForgeRequest(game::ForgeRequest::read(r)?),
            kind::FORGE_RESULT => Packet::ForgeResult(game::ForgeResult::read(r)?),
            kind::CLAIM_REWARDS_INFO_PROMPT => {
                Packet::ClaimRewardsInfoPrompt(game::ClaimRewardsInfoPrompt::read(r)?)
            }
            kind::CLAIM_CHEST_REWARD => Packet::ClaimChestReward(game::ClaimChestReward::read(r)?),
            kind::CHEST_REWARD_RESULT => {
                Packet::ChestRewardResult(game::ChestRewardResult::read(r)?)
            }
            kind::INCOMING_PARTY_MEMBER_INFO => {
                Packet::IncomingPartyMemberInfo(game::IncomingPartyMemberInfo::read(r)?)
            }
            kind::PARTY_MEMBER_ADDED => Packet::PartyMemberAdded(game::PartyMemberAdded::read(r)?),
            other => Packet::Other(other),
        };
        Ok((p, r.pos()))
    }

    /// The Java class name and every field, for the packets added after the first four (see [`crate::show`]); none
    /// for UPDATE, NEWTICK, MAPINFO and CREATE_SUCCESS, which the parity test prints its own way, for
    /// CLAIM_REWARDS_INFO_PROMPT, which reads the game's newer layout rather than the Java's, and for others.
    pub fn fields(&self) -> Option<(&'static str, String)> {
        Some(match self {
            Packet::QuestFetchResponse(p) => ("QuestFetchResponsePacket", p.show()),
            Packet::ServerPlayerShoot(p) => ("ServerPlayerShootPacket", p.show()),
            Packet::TradeAccepted(p) => ("TradeAcceptedPacket", p.show()),
            Packet::Goto(p) => ("GotoPacket", p.show()),
            Packet::EnemyHit(p) => ("EnemyHitPacket", p.show()),
            Packet::TradeChanged(p) => ("TradeChangedPacket", p.show()),
            Packet::PlayerShoot(p) => ("PlayerShootPacket", p.show()),
            Packet::UseItem(p) => ("UseItemPacket", p.show()),
            Packet::InvDrop(p) => ("InvDropPacket", p.show()),
            Packet::TradeDone(p) => ("TradeDonePacket", p.show()),
            Packet::Text(p) => ("TextPacket", p.show()),
            Packet::Death(p) => ("DeathPacket", p.show()),
            Packet::ChangeTrade(p) => ("ChangeTradePacket", p.show()),
            Packet::Move(p) => ("MovePacket", p.show()),
            Packet::Aoe(p) => ("AoePacket", p.show()),
            Packet::GlobalNotification(p) => ("GlobalNotificationPacket", p.show()),
            Packet::Notification(p) => ("NotificationPacket", p.show()),
            Packet::Hello(p) => ("HelloPacket", p.show()),
            Packet::Damage(p) => ("DamagePacket", p.show()),
            Packet::ActivePet(p) => ("ActivePetPacket", p.show()),
            Packet::QuestObjectId(p) => ("QuestObjectIdPacket", p.show()),
            Packet::TradeStart(p) => ("TradeStartPacket", p.show()),
            Packet::PlayerHit(p) => ("PlayerHitPacket", p.show()),
            Packet::GroundDamage(p) => ("GroundDamagePacket", p.show()),
            Packet::ExaltationUpdate(p) => ("ExaltationUpdatePacket", p.show()),
            Packet::VaultContent(p) => ("VaultContentPacket", p.show()),
            Packet::ForgeRequest(p) => ("ForgeRequestPacket", p.show()),
            Packet::ForgeResult(p) => ("ForgeResultPacket", p.show()),
            Packet::ClaimChestReward(p) => ("ClaimChestRewardPacket", p.show()),
            Packet::ChestRewardResult(p) => ("ChestRewardResultPacket", p.show()),
            Packet::IncomingPartyMemberInfo(p) => ("IncomingPartyMemberInfoPacket", p.show()),
            Packet::PartyMemberAdded(p) => ("PartyMemberAddedPacket", p.show()),
            _ => return None,
        })
    }
}
