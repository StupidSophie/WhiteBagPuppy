//! Item names and tiers from Realm of the Mad God's own files.
//!
//! The game keeps its object list as XML text assets inside `resources.assets` (a Unity file). [`unity`] reads them
//! out, [`xml`] reads each object, and [`info`] gives an item its name and badge (UT, ST, T12, Potion...) by White
//! Bag Puppy's rules. Unlike the Java, nothing is written to disk: reading the game's file takes well under a second.

pub mod dom;
pub mod enchants;
pub mod info;
pub mod mods;
pub mod sprites;
pub mod unity;
pub mod xml;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

pub use info::{ItemInfo, Rarity};
pub use sprites::{Sprite, Sprites};
pub use xml::Object;

/// Every game object, by its id.
#[derive(Debug, Default, Clone)]
pub struct Items {
    objects: HashMap<i32, Object>,
    /// XML files read
    pub files: usize,
}

impl Items {
    /// The objects in these XML files; for an id in more than one, the last one counts.
    pub fn from_xml<'a>(files: impl IntoIterator<Item = &'a [u8]>) -> Items {
        let mut items = Items::default();
        for f in files {
            items.files += 1;
            for o in xml::objects(f) {
                items.objects.insert(o.id, o);
            }
        }
        items
    }

    /// The objects in the game's `resources.assets`.
    pub fn from_game(assets: &Path) -> io::Result<Items> {
        let texts = unity::text_assets(assets)?;
        Ok(Items::from_xml(
            texts
                .iter()
                .filter(|t| unity::is_xml(t))
                .map(|t| &t.data[..]),
        ))
    }

    /// The objects in a folder of XML files (such as the Java pup's `assets/xml`), in name order.
    pub fn from_xml_dir(dir: &Path) -> io::Result<Items> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")))
            .collect();
        paths.sort();
        let data: Vec<Vec<u8>> = paths.iter().map(std::fs::read).collect::<io::Result<_>>()?;
        Ok(Items::from_xml(data.iter().map(|d| &d[..])))
    }

    pub fn object(&self, id: i32) -> Option<&Object> {
        self.objects.get(&id)
    }

    /// An item's name and badge. An id the game files don't have gets "Item #id".
    pub fn info(&self, id: i32) -> ItemInfo {
        info::item_info(id, self.object(id))
    }

    /// A shiny item: "SHINY" in its labels, or a name (or internal name) ending " Shiny" (as the pup's
    /// `LootBook.isShiny`).
    pub fn is_shiny(&self, id: i32) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let labelled = o
            .labels
            .to_uppercase()
            .split(|c: char| c == ',' || c == ';' || c.is_ascii_whitespace())
            .any(|l| l.trim() == "SHINY");
        labelled || self.info(id).name.ends_with(" Shiny") || o.id_name.ends_with(" Shiny")
    }

    /// The ids of every item (objects with a slot), in order.
    pub fn item_ids(&self) -> Vec<i32> {
        let mut ids: Vec<i32> = self
            .objects
            .values()
            .filter(|o| o.is_item())
            .map(|o| o.id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// An object by its internal name (`id`, like "EH Ability Bee 1"), for summons named by it.
    pub fn by_name(&self, name: &str) -> Option<&Object> {
        let n = name.trim();
        let mut best: Option<&Object> = None;
        for o in self.objects.values().filter(|o| o.id_name == n) {
            // the same name twice: the lowest type, so it's always the same one
            if best.is_none_or(|b| o.id < b.id) {
                best = Some(o);
            }
        }
        best
    }

    /// The ids of every object of this class ("Character" for monsters), in order.
    pub fn ids_of_class(&self, class: &str) -> Vec<i32> {
        let mut ids: Vec<i32> = self
            .objects
            .values()
            .filter(|o| o.class.trim().eq_ignore_ascii_case(class))
            .map(|o| o.id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// Every class (objects of class Player that list their slots), in game order.
    pub fn class_types(&self) -> Vec<i32> {
        let mut ids: Vec<i32> = self
            .objects
            .values()
            .filter(|o| o.class.eq_ignore_ascii_case("Player") && o.slot_types.is_some())
            .map(|o| o.id)
            .collect();
        ids.sort_unstable();
        ids
    }

    pub fn len(&self) -> usize {
        self.objects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }
}

/// Everything the pup reads from the game file: its items and its sprites.
pub struct GameFiles {
    pub items: Items,
    pub sprites: Sprites,
    /// weapon damage and fire-rate mutators, by enchantment (Java 2.34.76, from enchantments.xml)
    pub enchants: std::collections::HashMap<i32, enchants::Mutators>,
    /// dungeon modifiers: names and bonuses by token, names by number for keys (Java 2.34.67, from mods.xml)
    pub mods: mods::Mods,
    /// enchantments' names and descriptions, by type (Java's `EnchantNames`)
    pub enchant_names: std::collections::HashMap<i32, (String, String)>,
    /// text files read
    pub texts: usize,
}

impl GameFiles {
    /// Reads `resources.assets` once: the object XML, the sprite sheets' places, and spritesheetf.
    pub fn open(assets: &Path) -> io::Result<GameFiles> {
        if assets.is_dir() {
            return GameFiles::from_xml_dir(assets);
        }
        let mut f = std::io::BufReader::with_capacity(1 << 16, std::fs::File::open(assets)?);
        let data = unity::game_data_in(&mut f)?;
        let items = Items::from_xml(
            data.texts
                .iter()
                .filter(|t| unity::is_xml(t))
                .map(|t| &t.data[..]),
        );
        let flat = data
            .texts
            .iter()
            .rev()
            .find(|t| t.name == "spritesheetf")
            .map(|t| &t.data[..])
            .unwrap_or_default();
        let sprites = Sprites::new(assets, &data.sheets, flat);
        let enchants = data
            .texts
            .iter()
            .rev()
            .find(|t| t.name == "enchantments")
            .map(|t| enchants::parse(&String::from_utf8_lossy(&t.data)))
            .unwrap_or_default();
        let mut enchant_names = data
            .texts
            .iter()
            .rev()
            .find(|t| t.name == "enchantments")
            .map(|t| enchants::names(&String::from_utf8_lossy(&t.data)))
            .unwrap_or_default();
        if enchant_names.is_empty() {
            for t in &data.texts {
                if t.data.len() <= 50_000_000 && memchr_has(&t.data, b"<Enchantment") {
                    enchant_names.extend(enchants::names(&String::from_utf8_lossy(&t.data)));
                }
            }
        }
        // mods.xml, under whatever name: any text listing dungeon modifiers
        let mut mods = mods::Mods::default();
        for t in data.texts.iter().filter(|t| t.name == "mods") {
            mods::parse(&String::from_utf8_lossy(&t.data), &mut mods);
        }
        if mods.is_empty() {
            for t in &data.texts {
                if t.data.len() <= 20_000_000 && memchr_has(&t.data, b"<DungeonModifier ") {
                    mods::parse(&String::from_utf8_lossy(&t.data), &mut mods);
                }
            }
        }
        Ok(GameFiles {
            items,
            sprites,
            enchants,
            mods,
            enchant_names,
            texts: data.texts.len(),
        })
    }

    /// The game's XML files in a folder (objects.xml, enchantments.xml and so on), without pictures: for tests and
    /// screenshots, where there's no game installed.
    pub fn from_xml_dir(dir: &Path) -> io::Result<GameFiles> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")))
            .collect();
        paths.sort();
        let data: Vec<(String, String)> = paths
            .iter()
            .map(|p| {
                let name = p
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                Ok((
                    name,
                    String::from_utf8_lossy(&std::fs::read(p)?).into_owned(),
                ))
            })
            .collect::<io::Result<_>>()?;
        let items = Items::from_xml(data.iter().map(|(_, d)| d.as_bytes()));
        let mut enchants = std::collections::HashMap::new();
        let mut enchant_names = std::collections::HashMap::new();
        let mut mods = mods::Mods::default();
        for (_, d) in &data {
            if d.contains("<Enchantment") {
                enchants.extend(enchants::parse(d));
                enchant_names.extend(enchants::names(d));
            }
            if d.contains("<DungeonModifier ") {
                mods::parse(d, &mut mods);
            }
        }
        Ok(GameFiles {
            items,
            sprites: Sprites::new(dir, &[], &[]),
            enchants,
            mods,
            enchant_names,
            texts: data.len(),
        })
    }

    /// An object's picture (an item, a bag, a character), if the game files have one.
    pub fn sprite(&self, id: i32) -> Option<std::sync::Arc<Sprite>> {
        self.sprites.of(self.items.object(id)?)
    }

    /// A player as they look (Java 2.34.54): their skin (0 for none) else their class, with their dyes (the TEX1 and
    /// TEX2 stats) when they can be drawn.
    pub fn look_sprite(
        &self,
        class: i32,
        skin: i32,
        tex1: i32,
        tex2: i32,
    ) -> Option<std::sync::Arc<Sprite>> {
        let dye_of = |id: i32| self.items.object(id).and_then(|o| o.dye);
        sprites::look_sprite(class, skin, tex1, tex2, &|t| self.sprite(t), &|t, a, b| {
            self.sprites.dyed(self.items.object(t)?, t, a, b, &dye_of)
        })
    }
}

/// Where the game keeps `resources.assets` on this computer, if it's there.
pub fn find_game() -> Option<PathBuf> {
    let mut tries = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(local)
            .join("RealmOfTheMadGod")
            .join("Production");
        tries.push(base.join("RotMG Exalt_Data").join("resources.assets"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        tries.push(PathBuf::from(home).join(
            ".local/share/RealmOfTheMadGod/Production/RotMGExalt.app/Contents/Resources/Data/resources.assets",
        ));
    }
    tries.into_iter().find(|p| p.is_file())
}

/// `resources.assets` from a path someone gave: the file itself, or a folder it's somewhere inside (up to 5 deep,
/// as the Java's folder chooser).
pub fn game_file(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    fn walk(dir: &Path, depth: usize) -> Option<PathBuf> {
        let mut entries: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in &entries {
            let p = e.path();
            if p.is_file()
                && e.file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("resources.assets")
            {
                return Some(p);
            }
        }
        if depth == 0 {
            return None;
        }
        entries
            .iter()
            .filter(|e| e.path().is_dir())
            .find_map(|e| walk(&e.path(), depth - 1))
    }
    walk(path, 5)
}

/// True if `needle` is in `hay`.
fn memchr_has(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}
