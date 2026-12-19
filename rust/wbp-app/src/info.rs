//! The game files, as the trackers in `wbp-core` ask for them.

use wbp_core::dps::GameInfo;
use wbp_items::GameFiles;

/// The game files (none: not read yet).
pub struct Info<'a>(pub Option<&'a GameFiles>);

impl Info<'_> {
    fn obj(&self, t: i32) -> Option<&wbp_items::xml::Object> {
        self.0.and_then(|g| g.items.object(t))
    }
}

impl GameInfo for Info<'_> {
    fn name(&self, t: i32) -> Option<String> {
        let o = self.obj(t)?;
        let d = o.display.trim();
        Some(if d.is_empty() || d.starts_with('{') {
            o.id_name.clone()
        } else {
            d.to_string()
        })
    }
    fn labels(&self, t: i32) -> String {
        self.obj(t).map(|o| o.labels.clone()).unwrap_or_default()
    }
    fn class(&self, t: i32) -> String {
        self.obj(t).map(|o| o.class.clone()).unwrap_or_default()
    }
    fn projectile(&self, weapon: i32, id: i32) -> Option<(i32, i32, bool)> {
        let p = self.obj(weapon)?.projectile(id)?;
        Some((p.min_damage, p.max_damage, p.armor_piercing))
    }
    fn slot_type(&self, t: i32) -> i32 {
        self.obj(t).map_or(-1, |o| o.slot())
    }
    fn id_name(&self, t: i32) -> String {
        self.obj(t).map(|o| o.id_name.clone()).unwrap_or_default()
    }
    fn class_max(&self, t: i32) -> Option<[i32; 8]> {
        self.obj(t)
            .filter(|o| o.class.eq_ignore_ascii_case("Player"))
            .map(|o| o.max_stats)
    }
}

/// Proc items' names and cooldowns, as the Java's `ProcWatch.itemName` and `cooldownSeconds`.
impl wbp_core::procs::ItemLookup for Info<'_> {
    fn name(&self, id: i32) -> String {
        let Some(g) = self.0 else {
            return String::new();
        };
        let n = g.items.info(id).name;
        if !n.is_empty() && !n.starts_with("Item #") {
            return n;
        }
        match g.items.object(id) {
            Some(o) if !o.display.is_empty() => o.display.clone(),
            Some(o) => o.id_name.clone(),
            None => String::new(),
        }
    }
    fn cooldown(&self, id: i32, f: wbp_core::procs::Family) -> i32 {
        f.cooldown(self.obj(id).map_or(0, |o| o.longest_cooldown))
    }
}
