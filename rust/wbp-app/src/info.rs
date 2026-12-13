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
