//! White Bag Puppy's posts: the message for a loot bag (Discord's webhook format, which Biscuit takes too), the rules
//! for the links posts go to, the multipart body that carries the pictures, and the pictures themselves.
//!
//! Ported from the pup's `DiscordWebhook` and `LootImage`, and checked against them (`tests/java_parity.rs`).

pub mod card;
pub mod death;
pub mod links;
pub mod message;
pub mod send;

use wbp_core::bags::BagDrop;
use wbp_items::GameFiles;

/// A bag's post as the pup's `sendBag` makes it: the message, and its pictures (the bag, the items' card and the
/// bag's small icon) when the game files have the sprites. Without them the post is text only.
pub fn bag_post(
    drop: &BagDrop,
    dropped_at: i64,
    game: Option<&GameFiles>,
    mention: Option<&str>,
    extras: &message::Extras,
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
    (
        message::bag_json(mention, drop, dropped_at, &items, extras, pics),
        files,
    )
}
