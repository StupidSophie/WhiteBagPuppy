//! The rest of the packets White Bag Puppy reads: chat, notifications, deaths, damage, trades, the vault, the forge,
//! reward chests, quests, parties and shots.
//!
//! Layouts are RealmShark's (MIT) as built into the pup's Puppy library, and checked against it field by field (see
//! `tests/java_parity.rs`). Each field is listed once, in the order it's read, with its Java name.

use crate::packets::Pos;
use crate::reader::{Reader, Result};
use crate::show::{record, Show};

impl Show for Pos {
    fn show(&self) -> String {
        record(vec![("x", self.x.show()), ("y", self.y.show())])
    }
}

/// A struct read field by field in the order listed, each with the name the Java gives it.
macro_rules! record {
    (
        $(#[$m:meta])*
        $name:ident {
            $( $(#[$fm:meta])* $field:ident : $ty:ty = $java:literal, $read:expr; )*
        }
    ) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Default)]
        pub struct $name {
            $( $(#[$fm])* pub $field: $ty, )*
        }

        impl $name {
            pub fn read(r: &mut Reader) -> Result<$name> {
                Ok($name {
                    $( $field: {
                        let read: fn(&mut Reader) -> Result<$ty> = $read;
                        read(r)?
                    }, )*
                })
            }
        }

        impl Show for $name {
            fn show(&self) -> String {
                record(vec![$( ($java, self.$field.show()), )*])
            }
        }
    };
}

// ------------------------------------------------------------------------------------------------ shared records

record! {
    /// An item in a container slot.
    SlotObject {
        object_id: i32 = "objectId", |r| r.i32();
        slot_id: i32 = "slotId", |r| r.i32();
        object_type: i32 = "objectType", |r| r.i32();
    }
}

record! {
    /// Your game dropping an item from your inventory (outgoing).
    InvDrop {
        slot_object: SlotObject = "slotObject", SlotObject::read;
        quick_slot: i8 = "quickSlot", |r| r.i8();
    }
}

record! {
    /// Your game using an item (outgoing): which item in which slot, where, and how.
    UseItem {
        time: i32 = "time", |r| r.i32();
        slot_object: SlotObject = "slotObject", SlotObject::read;
        use_item_position: Pos = "useItemPosition", |r| Pos::read(r);
        use_item_type: i8 = "useItemType", |r| r.i8();
        use_item_flag: i32 = "useItemFlag", |r| r.i32();
    }
}

record! {
    /// A fame bonus on the death screen.
    FameBonus {
        achievement: String = "achievement", |r| r.string();
        fame_level: i32 = "fameLevel", |r| r.compressed();
        fame_added: i32 = "fameAdded", |r| r.compressed();
    }
}

record! {
    TradeItem {
        item: i32 = "item", |r| r.i32();
        slot_type: i32 = "slotType", |r| r.i32();
        tradeable: bool = "tradeable", |r| r.bool();
        included: bool = "included", |r| r.bool();
        unique_data: String = "uniqueData", |r| r.string();
    }
}

record! {
    Quest {
        id: String = "id", |r| r.string();
        name: String = "name", |r| r.string();
        description: String = "description", |r| r.string();
        expiration: String = "expiration", |r| r.string();
        category: i32 = "category", |r| r.i32();
        unknown_int: i32 = "unknownInt", |r| r.i32();
        requirements: Vec<i32> = "requirements", |r| { let n = r.len16()?; r.list(n, |r| r.i32()) };
        rewards: Vec<i32> = "rewards", |r| { let n = r.len16()?; r.list(n, |r| r.i32()) };
        completed: bool = "completed", |r| r.bool();
        item_of_choice: bool = "itemOfChoice", |r| r.bool();
        repeatable: bool = "repeatable", |r| r.bool();
    }
}

record! {
    PartyPlayer {
        id: i16 = "id", |r| r.i16();
        name: String = "name", |r| r.string();
        object_id: i16 = "objectId", |r| r.i16();
        unknown: i16 = "unknown", |r| r.i16();
    }
}

record! {
    MoveRecord {
        time: i32 = "time", |r| r.i32();
        pos: Pos = "pos", |r| Pos::read(r);
    }
}

fn bools16(r: &mut Reader) -> Result<Vec<bool>> {
    let n = r.len16()?;
    r.list(n, |r| r.bool())
}

fn ints16(r: &mut Reader) -> Result<Vec<i32>> {
    let n = r.len16()?;
    r.list(n, |r| r.i32())
}

// ------------------------------------------------------------------------------------------------ from the server

record! {
    /// TEXT: a chat line (or a speech bubble).
    Text {
        name: String = "name", |r| r.string();
        object_id: i32 = "objectId", |r| r.i32();
        num_stars: i16 = "numStars", |r| r.i16();
        bubble_time: u8 = "bubbleTime", |r| r.u8();
        recipient: String = "recipient", |r| r.string();
        text: String = "text", |r| r.string();
        clean_text: String = "cleanText", |r| r.string();
        is_supporter: bool = "isSupporter", |r| r.bool();
        star_background: i32 = "starBackground", |r| r.i32();
    }
}

record! {
    /// FORGE_RESULT: what the forge made.
    ForgeResult {
        success: bool = "success", |r| r.bool();
        results: Vec<SlotObject> = "results", |r| { let n = r.len8()?; r.list(n, SlotObject::read) };
    }
}

record! {
    /// DEATH: a character died.
    Death {
        account_id: String = "accountId", |r| r.string();
        char_id: i32 = "charId", |r| r.compressed();
        killed_by: String = "killedBy", |r| r.string();
        gravestone_type: i32 = "gravestoneType", |r| r.i32();
        total_fame: i32 = "totalFame", |r| r.compressed();
        fame_data: Vec<FameBonus> = "fameData", |r| { let n = r.len_compressed()?; r.list(n, FameBonus::read) };
        stats: String = "stats", |r| r.string();
    }
}

record! {
    /// DAMAGE: something took damage.
    Damage {
        target_id: i32 = "targetId", |r| r.i32();
        effects: Vec<u8> = "effects", |r| { let n = r.u8()? as usize; r.list(n, |r| r.u8()) };
        damage_amount: u16 = "damageAmount", |r| r.u16();
        damage_properties: bool = "damageProperties", |r| r.bool();
        bullet_id: u16 = "bulletId", |r| r.u16();
        object_id: i32 = "objectId", |r| r.i32();
    }
}

record! {
    /// TRADESTART: a trade window opened, with both sides' items.
    TradeStart {
        client_items: Vec<TradeItem> = "clientItems", |r| { let n = r.len16()?; r.list(n, TradeItem::read) };
        partner_name: String = "partnerName", |r| r.string();
        partner_items: Vec<TradeItem> = "partnerItems", |r| { let n = r.len16()?; r.list(n, TradeItem::read) };
        object_id: i32 = "objectId", |r| r.i32();
        unknown: i8 = "unknown", |r| r.i8();
    }
}

/// TRADEDONE's result codes, as the Java's `TradeResult`.
pub const TRADE_RESULTS: [&str; 2] = ["Successful", "PlayerCancelled"];

/// TRADEDONE: a trade finished (or was cancelled).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TradeDone {
    /// 0 done, 1 cancelled
    pub code: i32,
    pub description: String,
}

impl TradeDone {
    pub fn read(r: &mut Reader) -> Result<TradeDone> {
        Ok(TradeDone {
            code: r.i32()?,
            description: r.string()?,
        })
    }
}

impl Show for TradeDone {
    fn show(&self) -> String {
        let code = usize::try_from(self.code)
            .ok()
            .and_then(|c| TRADE_RESULTS.get(c))
            .map_or("-".to_string(), |s| s.to_string());
        record(vec![
            ("code", code),
            ("description", self.description.show()),
        ])
    }
}

record! {
    /// TRADEACCEPTED: both sides' ticked items when the partner accepted.
    TradeAccepted {
        client_offer: Vec<bool> = "clientOffer", bools16;
        partner_offer: Vec<bool> = "partnerOffer", bools16;
    }
}

record! {
    /// TRADECHANGED: the partner changed what they offer.
    TradeChanged {
        offer: Vec<bool> = "offer", bools16;
    }
}

/// SERVERPLAYERSHOOT: a player's shot, as the server tells it. The last three fields are only there sometimes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ServerPlayerShoot {
    pub bullet_id: i16,
    pub owner_id: i32,
    pub container_type: i32,
    pub starting_pos: Pos,
    pub angle: f32,
    pub damage: i16,
    pub summoner_id: i32,
    pub bullet_type: i8,
    pub bullet_count: i8,
    pub angles_between_bullets: f32,
}

impl ServerPlayerShoot {
    pub fn read(r: &mut Reader) -> Result<ServerPlayerShoot> {
        let mut s = ServerPlayerShoot {
            bullet_id: r.i16()?,
            owner_id: r.i32()?,
            container_type: r.i32()?,
            starting_pos: Pos::read(r)?,
            angle: r.f32()?,
            damage: r.i16()?,
            summoner_id: r.i32()?,
            ..Default::default()
        };
        if r.remaining() > 0 {
            s.bullet_type = r.i8()?;
            if r.remaining() > 0 {
                s.bullet_count = r.i8()?;
                if r.remaining() > 0 {
                    s.angles_between_bullets = r.f32()?;
                }
            }
        }
        Ok(s)
    }
}

impl Show for ServerPlayerShoot {
    fn show(&self) -> String {
        record(vec![
            ("bulletId", self.bullet_id.show()),
            ("ownerId", self.owner_id.show()),
            ("containerType", self.container_type.show()),
            ("startingPos", self.starting_pos.show()),
            ("angle", self.angle.show()),
            ("damage", self.damage.show()),
            ("summonerId", self.summoner_id.show()),
            ("bulletType", self.bullet_type.show()),
            ("bulletCount", self.bullet_count.show()),
            ("anglesBetweenBullets", self.angles_between_bullets.show()),
        ])
    }
}

record! {
    /// QUEST_FETCH_RESPONSE: the daily quests.
    QuestFetchResponse {
        quests: Vec<Quest> = "quests", |r| { let n = r.len16()?; r.list(n, Quest::read) };
        next_refresh_price: i16 = "nextRefreshPrice", |r| r.i16();
    }
}

record! {
    /// GLOBAL_NOTIFICATION
    GlobalNotification {
        notification_type: i32 = "notificationType", |r| r.i32();
        text: String = "text", |r| r.string();
    }
}

record! {
    /// CLAIM_REWARDS_INFO_PROMPT: a reward chest's contents, before choosing. The game's layout as of December 2026
    /// (a real session's prompts all read exactly): the Java library still reads an older one (a byte, then the
    /// list), fails on these, and only logs them.
    ClaimRewardsInfoPrompt {
        /// the chest, as an item type
        chest: i32 = "chest", |r| r.i32();
        /// 2 or 3 in the prompts seen; what it means isn't known yet
        unknown: u8 = "unknown", |r| r.u8();
        contents: Vec<i32> = "contents", ints16;
    }
}

record! {
    /// CLAIM_CHEST_REWARD
    ClaimChestReward {
        accepted: bool = "accepted", |r| r.bool();
        slot_object_data: SlotObject = "slotObjectData", SlotObject::read;
        selected_idx: i8 = "selectedIdx", |r| r.i8();
    }
}

record! {
    /// CHEST_REWARD_RESULT: what a reward chest gave.
    ChestRewardResult {
        contents: Vec<i32> = "contents", ints16;
    }
}

record! {
    /// QUESTOBJID: the current quest target.
    QuestObjectId {
        object_id: i32 = "objectId", |r| r.i32();
        list: Vec<i32> = "list", |r| { let n = r.len_compressed()?; r.list(n, |r| r.compressed()) };
    }
}

record! {
    /// PARTY_MEMBER_ADDED
    PartyMemberAdded {
        player_id: i16 = "playerId", |r| r.i16();
        name: String = "name", |r| r.string();
        class_id: i16 = "classId", |r| r.i16();
        skin_id: i16 = "skinId", |r| r.i16();
    }
}

record! {
    /// INCOMING_PARTY_MEMBER_INFO: the party and its members.
    IncomingPartyMemberInfo {
        party_id: i32 = "partyId", |r| r.i32();
        unknown: i16 = "unknown", |r| r.i16();
        max_size: i8 = "maxSize", |r| r.i8();
        party_players: Vec<PartyPlayer> = "partyPlayers", |r| { let n = r.len16()?; r.list(n, PartyPlayer::read) };
        description: String = "description", |r| r.string();
    }
}

record! {
    /// GOTO: an object moved (teleported).
    Goto {
        object_id: i32 = "objectId", |r| r.i32();
        position: Pos = "position", |r| Pos::read(r);
        unknown_int: i32 = "unknownInt", |r| r.i32();
    }
}

record! {
    /// EXALTATION_BONUS_CHANGED: a class's exaltation progress.
    ExaltationUpdate {
        obj_type: i16 = "objType", |r| r.i16();
        dexterity_progress: i32 = "dexterityProgress", |r| r.compressed();
        speed_progress: i32 = "speedProgress", |r| r.compressed();
        vitality_progress: i32 = "vitalityProgress", |r| r.compressed();
        wisdom_progress: i32 = "wisdomProgress", |r| r.compressed();
        defense_progress: i32 = "defenseProgress", |r| r.compressed();
        attack_progress: i32 = "attackProgress", |r| r.compressed();
        mana_progress: i32 = "manaProgress", |r| r.compressed();
        health_progress: i32 = "healthProgress", |r| r.compressed();
    }
}

record! {
    /// ACTIVEPETUPDATE: the pet that's out.
    ActivePet {
        instance_id: i32 = "instanceId", |r| r.i32();
    }
}

record! {
    /// AOE: an area attack.
    Aoe {
        pos: Pos = "pos", |r| Pos::read(r);
        radius: f32 = "radius", |r| r.f32();
        damage: u16 = "damage", |r| r.u16();
        effect: u8 = "effect", |r| r.u8();
        duration: f32 = "duration", |r| r.f32();
        orig_type: u16 = "origType", |r| r.u16();
        color: i32 = "color", |r| r.i32();
        armor_piercing: bool = "armorPiercing", |r| r.bool();
    }
}

/// NOTIFICATION's kinds, by number, as the Java's `NotificationEffectType`.
pub const NOTIFICATION_KINDS: [(i8, &str); 21] = [
    (0, "StatIncrease"),
    (1, "ServerMessage"),
    (2, "ErrorMessage"),
    (3, "StickyMessage"),
    (4, "Global"),
    (5, "Queue"),
    (6, "ObjectText"),
    (7, "PlayerDeath"),
    (8, "PortalOpened"),
    (9, "TeleportationError"),
    (10, "PlayerCallout"),
    (11, "ProgressBar"),
    (12, "Behavior"),
    (13, "Emote"),
    (14, "Victory"),
    (15, "MissionRefresh"),
    (16, "MissionsProgressOnlyRefresh"),
    (20, "BlueprintUnlock"),
    (21, "WithIcon"),
    (22, "FameBonus"),
    (23, "ForgeFire"),
];

/// NOTIFICATION: messages over players and on screen (deaths, portals, progress bars...). Which fields are there
/// depends on its kind; the rest stay 0 or none.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Notification {
    pub effect: i8,
    pub extra: i8,
    pub object_id: i32,
    pub message: Option<String>,
    pub ui_extra: i16,
    pub realm_queue_message_type: i32,
    pub queue_pos: i16,
    pub color: i32,
    pub picture_type: i32,
    pub sender_object_id: i32,
    pub number_of_stars: i16,
    pub progress_max: i32,
    pub progress_value: i16,
    pub emote_type: i32,
}

impl Notification {
    /// The kind's name, if it's one the pup knows.
    pub fn kind_name(&self) -> Option<&'static str> {
        NOTIFICATION_KINDS
            .iter()
            .find(|(k, _)| *k == self.effect)
            .map(|(_, n)| *n)
    }

    pub fn read(r: &mut Reader) -> Result<Notification> {
        let mut n = Notification {
            effect: r.i8()?,
            extra: r.i8()?,
            ..Default::default()
        };
        let at = r.pos();
        match n.effect {
            0 | 1 | 2 | 3 | 9 => n.message = Some(r.string()?),
            4 => {
                n.message = Some(r.string()?);
                n.ui_extra = r.i16()?;
            }
            5 => {
                n.realm_queue_message_type = r.i32()?;
                n.queue_pos = r.i16()?;
            }
            6 => {
                n.message = Some(r.string()?);
                n.object_id = r.i32()?;
                n.color = r.i32()?;
            }
            7 | 8 => {
                n.message = Some(r.string()?);
                n.picture_type = r.i32()?;
            }
            10 => {
                n.message = Some(r.string()?);
                n.sender_object_id = r.i32()?;
                n.number_of_stars = r.i16()?;
            }
            11 => {
                if n.extra != 0 {
                    if n.extra & 3 != 0 {
                        n.message = Some(r.string()?);
                    }
                    n.progress_max = r.i32()?;
                    n.progress_value = r.i16()?;
                }
            }
            12 => {
                n.message = Some(r.string()?);
                n.picture_type = r.i32()?;
                n.color = r.i32()?;
            }
            13 => {
                n.object_id = r.i32()?;
                n.emote_type = r.i32()?;
            }
            14..=16 | 20..=23 => {}
            other => {
                // the Java can't read a kind it doesn't know (it stops on it), so neither does this
                return Err(crate::reader::Error::BadLength {
                    at: at - 2,
                    len: other as i64,
                });
            }
        }
        Ok(n)
    }
}

impl Show for Notification {
    fn show(&self) -> String {
        record(vec![
            ("effect", self.kind_name().unwrap_or("-").to_string()),
            ("extra", self.extra.show()),
            ("objectId", self.object_id.show()),
            ("message", self.message.show()),
            ("uiExtra", self.ui_extra.show()),
            (
                "realmQueueMessageType",
                self.realm_queue_message_type.show(),
            ),
            ("queuePos", self.queue_pos.show()),
            ("color", self.color.show()),
            ("pictureType", self.picture_type.show()),
            ("senderObjectId", self.sender_object_id.show()),
            ("numberOfStars", self.number_of_stars.show()),
            ("progressMax", self.progress_max.show()),
            ("progressValue", self.progress_value.show()),
            ("emoteType", self.emote_type.show()),
        ])
    }
}

/// VAULT_UPDATE: what's in the vault, gift, potion and spoils chests. Read the way White Bag Puppy's own reader does:
/// it never fails, keeping what it read before anything it couldn't, and skips bytes the game added at the end.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VaultContent {
    pub last_vault_packet: bool,
    pub vault_chest_object_id: i32,
    pub material_chest_object_id: i32,
    pub gift_chest_object_id: i32,
    pub potion_storage_object_id: i32,
    pub seasonal_spoil_chest_object_id: i32,
    pub vault_contents: Vec<i32>,
    pub material_contents: Vec<i32>,
    pub gift_contents: Vec<i32>,
    pub potion_contents: Vec<i32>,
    pub seasonal_spoil_content: Vec<i32>,
    pub vault_upgrade_cost: i16,
    pub material_upgrade_cost: i16,
    pub potion_upgrade_cost: i16,
    pub current_potion_max: i16,
    pub next_potion_max: i16,
    pub vault_chest_enchants: String,
    pub gift_chest_enchants: String,
    pub spoils_chest_enchants: String,
    /// It stopped early: at the "containers" or the "extras".
    pub stopped: Option<&'static str>,
}

fn vault_list(r: &mut Reader) -> Result<Vec<i32>> {
    let at = r.pos();
    let n = r.compressed()?;
    if n < 0 || n as usize > r.remaining() {
        return Err(crate::reader::Error::BadLength { at, len: n as i64 });
    }
    r.list(n as usize, |r| r.compressed())
}

impl VaultContent {
    pub fn read(r: &mut Reader) -> VaultContent {
        let mut v = VaultContent::default();
        let containers = (|| -> Result<()> {
            v.last_vault_packet = r.bool()?;
            v.vault_chest_object_id = r.compressed()?;
            v.material_chest_object_id = r.compressed()?;
            v.gift_chest_object_id = r.compressed()?;
            v.potion_storage_object_id = r.compressed()?;
            v.seasonal_spoil_chest_object_id = r.compressed()?;
            v.vault_contents = vault_list(r)?;
            v.material_contents = vault_list(r)?;
            v.gift_contents = vault_list(r)?;
            v.potion_contents = vault_list(r)?;
            v.seasonal_spoil_content = vault_list(r)?;
            Ok(())
        })();
        if containers.is_err() {
            v.stopped = Some("containers");
        } else {
            let extras = (|| -> Result<()> {
                v.vault_upgrade_cost = r.i16()?;
                v.material_upgrade_cost = r.i16()?;
                v.potion_upgrade_cost = r.i16()?;
                v.current_potion_max = r.i16()?;
                v.next_potion_max = r.i16()?;
                v.vault_chest_enchants = r.string()?;
                v.gift_chest_enchants = r.string()?;
                v.spoils_chest_enchants = r.string()?;
                Ok(())
            })();
            if extras.is_err() {
                v.stopped = Some("extras");
            }
        }
        // anything after (or not read) is skipped, as the Java does
        let left = r.remaining();
        let _ = r.bytes(left);
        v
    }
}

impl Show for VaultContent {
    fn show(&self) -> String {
        record(vec![
            ("lastVaultPacket", self.last_vault_packet.show()),
            ("vaultChestObjectId", self.vault_chest_object_id.show()),
            (
                "materialChestObjectId",
                self.material_chest_object_id.show(),
            ),
            ("giftChestObjectId", self.gift_chest_object_id.show()),
            (
                "potionStorageObjectId",
                self.potion_storage_object_id.show(),
            ),
            (
                "seasonalSpoilChestObjectId",
                self.seasonal_spoil_chest_object_id.show(),
            ),
            ("vaultContents", self.vault_contents.show()),
            ("materialContents", self.material_contents.show()),
            ("giftContents", self.gift_contents.show()),
            ("potionContents", self.potion_contents.show()),
            ("seasonalSpoilContent", self.seasonal_spoil_content.show()),
            ("vaultUpgradeCost", self.vault_upgrade_cost.show()),
            ("materialUpgradeCost", self.material_upgrade_cost.show()),
            ("potionUpgradeCost", self.potion_upgrade_cost.show()),
            ("currentPotionMax", self.current_potion_max.show()),
            ("nextPotionMax", self.next_potion_max.show()),
            ("vaultChestEnchants", self.vault_chest_enchants.show()),
            ("giftChestEnchants", self.gift_chest_enchants.show()),
            ("spoilsChestEnchants", self.spoils_chest_enchants.show()),
        ])
    }
}

// ------------------------------------------------------------------------------------------------ from the client

record! {
    /// HELLO: the client's first packet (with the login).
    Hello {
        game_id: i32 = "gameId", |r| r.i32();
        build_version: String = "buildVersion", |r| r.string();
        access_token: String = "accessToken", |r| r.string();
        key_time: i32 = "keyTime", |r| r.i32();
        key: Vec<i8> = "key", |r| { let n = r.len16()?; r.list(n, |r| r.i8()) };
        user_platform: String = "userPlatform", |r| r.string();
        play_platform: String = "playPlatform", |r| r.string();
        platform_token: String = "platformToken", |r| r.string();
        client_token: String = "clientToken", |r| r.string();
        user_token: String = "userToken", |r| r.string();
    }
}

record! {
    /// MOVE: the client's positions since the last tick.
    Move {
        tick_id: i32 = "tickId", |r| r.i32();
        time: i32 = "time", |r| r.i32();
        records: Vec<MoveRecord> = "records", |r| { let n = r.len16()?; r.list(n, MoveRecord::read) };
    }
}

record! {
    /// FORGE_REQUEST: what the player put in the forge.
    ForgeRequest {
        result_item_type: i32 = "resultItemType", |r| r.i32();
        dismantled_items: Vec<SlotObject> = "dismantledItems", |r| { let n = r.len32()?; r.list(n, SlotObject::read) };
    }
}

record! {
    /// PLAYERSHOOT: the player fired.
    PlayerShoot {
        time: i32 = "time", |r| r.i32();
        bullet_id: i16 = "bulletId", |r| r.i16();
        weapon_id: u16 = "weaponId", |r| r.u16();
        projectile_id: i8 = "projectileId", |r| r.i8();
        starting_pos: Pos = "startingPos", |r| Pos::read(r);
        angle: f32 = "angle", |r| r.f32();
        is_burst: bool = "isBurst", |r| r.bool();
        pattern_idx: i8 = "patternIdx", |r| r.i8();
        attack_type: i8 = "attackType", |r| r.i8();
        player_position: Pos = "playerPosition", |r| Pos::read(r);
    }
}

record! {
    /// ENEMYHIT: the player's shot hit an enemy.
    EnemyHit {
        time: i32 = "time", |r| r.i32();
        bullet_id: i16 = "bulletId", |r| r.i16();
        shooter_id: i32 = "shooterID", |r| r.i32();
        target_id: i32 = "targetId", |r| r.i32();
        kill: bool = "kill", |r| r.bool();
        main_id: i32 = "mainID", |r| r.i32();
    }
}

record! {
    /// CHANGETRADE: the player changed what they offer.
    ChangeTrade {
        offer: Vec<bool> = "offer", bools16;
    }
}

record! {
    /// GROUNDDAMAGE: the ground you're standing on hurt you (lava, say).
    GroundDamage {
        time: i32 = "time", |r| r.i32();
        position: Pos = "position", |r| Pos::read(r);
    }
}

record! {
    /// PLAYERHIT: the player was hit.
    PlayerHit {
        bullet_id: i16 = "bulletId", |r| r.i16();
        object_id: i32 = "objectId", |r| r.i32();
    }
}
