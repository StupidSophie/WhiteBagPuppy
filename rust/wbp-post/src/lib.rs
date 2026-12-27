//! White Bag Puppy's posts: the message for a loot bag (Discord's webhook format, which Biscuit takes too), the rules
//! for the links posts go to, the multipart body that carries the pictures, and the pictures themselves.
//!
//! Ported from the pup's `DiscordWebhook` and `LootImage`, and checked against them (`tests/java_parity.rs`).

pub mod card;
pub mod death;
pub mod diary;
pub mod health;
pub mod links;
pub mod message;
pub mod send;
pub mod shot;

use wbp_core::bags::BagDrop;
use wbp_items::GameFiles;

/// A bag's post as the pup's `sendBag` makes it: the message, and its pictures (the bag, the items' card and the
/// bag's small icon) when the game files have the sprites; without them the post is text only. A picture of the
/// game (`game_shot`, a JPEG) goes under it as a second embed.
pub fn bag_post(
    drop: &BagDrop,
    dropped_at: i64,
    game: Option<&GameFiles>,
    mention: Option<&str>,
    extras: &message::Extras,
    game_shot: Option<Vec<u8>>,
) -> (String, Vec<(String, Vec<u8>)>) {
    let items = message::post_items(drop, game.map(|g| &g.items));
    let mut files = Vec::new();
    let (mut bag, mut loot, mut icon) = (None, None, None);
    if let Some(g) = game {
        let bag_sprite = g.sprite(drop.kind.object_type());
        bag = card::bag_png(bag_sprite.as_deref());
        icon = card::bag_icon_png(bag_sprite.as_deref());
        let sprites: Vec<_> = items.iter().map(|i| g.sprite(i.id)).collect();
        let cards: Vec<card::CardItem> = items
            .iter()
            .zip(&sprites)
            .map(|(i, s)| card::CardItem {
                item: i,
                rarity: g.items.info(i.id).rarity,
                sprite: s.as_deref(),
            })
            .collect();
        loot = card::loot_png(&cards);
    }
    let pics = message::Pictures {
        bag: bag.is_some(),
        loot: loot.is_some(),
        icon: icon.is_some(),
    };
    for (name, png) in [("bag.png", bag), ("loot.png", loot), ("bagicon.png", icon)] {
        if let Some(p) = png {
            files.push((name.to_string(), p));
        }
    }
    let mut json = message::bag_json(mention, drop, dropped_at, &items, extras, pics);
    if let Some(shot) = game_shot {
        json = with_game_shot(&json, drop.kind.color());
        files.push(("game.jpg".to_string(), shot));
    }
    (json, files)
}

/// A second picture under a bag post: the game when the bag dropped (as the Java adds it to the post's embeds).
pub fn with_game_shot(json: &str, color: u32) -> String {
    format!(
        "{},{{\"color\":{color},\"image\":{{\"url\":\"attachment://game.jpg\"}}}}]}}",
        &json[..json.len() - 2]
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn game_shot_embed() {
        let json =
            "{\"username\":\"White Bag Puppy\",\"embeds\":[{\"title\":\"x\",\"color\":16119285}]}";
        assert_eq!(
            super::with_game_shot(json, 16119285),
            "{\"username\":\"White Bag Puppy\",\"embeds\":[{\"title\":\"x\",\"color\":16119285},{\"color\":16119285,\"image\":{\"url\":\"attachment://game.jpg\"}}]}"
        );
    }
}
