//! Who's on, for Biscuit's /online and femcore.gay's player pages (Java `GuildOnline`, 2.34.56-2.34.60): about once
//! a minute while you play, your name, class, fame, where you are, your gear and party, what the game shows of you
//! (stars, account fame, guild rank, skin, dyes, maxed stats, a small picture of how you look), your characters from
//! the last week, your exaltations and skins, the game's gravestones and class pictures, and the guildmates in view
//! or who walked past. When you stop playing it says so once. Only with a Biscuit link.

use std::collections::{BTreeSet, HashMap};

use serde_json::{json, Map, Value};
use wbp_core::players::{stat, Thing};
use wbp_items::GameFiles;

/// The /pup/online address for a Biscuit link (https://.../pup/post?code=X), or none.
pub fn url_for(biscuit_link: &str) -> Option<String> {
    if !wbp_post::message::is_biscuit_link(biscuit_link) {
        return None;
    }
    let t = biscuit_link.trim();
    let t = match t.rfind("&kind=") {
        Some(k)
            if t[k + 6..]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_') =>
        {
            &t[..k]
        }
        _ => t,
    };
    Some(t.replacen("/pup/post?", "/pup/online?", 1))
}

/// "In the realm", "Vault", or the map itself (Java's `RunLog.label`).
pub fn place_label(map: &str) -> String {
    let m = map.trim().to_lowercase();
    if m.contains("realm of the mad god") || m == "realm" || m == "the realm" || m == "rotmg" {
        "In the realm".into()
    } else if m == "vault" {
        "Vault".into()
    } else {
        map.to_string()
    }
}

/// The message saying someone stopped playing.
pub fn offline(name: &str) -> String {
    json!({"me": {"name": name, "offline": true}}).to_string()
}

/// Characters played in the last week show on femcore.gay; older ones drop off.
pub const CHAR_DAYS: i64 = 7;
/// Pictures in one report at most (the rest go in the next ones).
pub const LOOKS_PER_REPORT: usize = 12;
/// Pets', skins', classes' and gravestones' pictures are the same for everyone: again every 6 hours.
pub const SHARED_EVERY: i64 = 6 * 3_600_000;
/// The game's default gravestones: level 1, levels 2-19, level 20 (0/8), then 1/8 to 8/8 (tier = index).
pub const GRAVES: [i32; 11] = [
    0x723, 0x724, 0x725, 0x726, 0x727, 0x728, 0x729, 0x72a, 0x72b, 0x734, 0x735,
];

/// What the reports remember between them.
#[derive(Debug, Default)]
pub struct Online {
    /// pictures sent lately: key -> (when, which look)
    look_sent: HashMap<String, (i64, String)>,
    /// pictures in the report being built, counted as sent only once Biscuit takes it
    look_pending: Vec<(String, String)>,
    /// per account: when the exaltations and skins last went out, and what they were
    extras: HashMap<String, (i64, u64)>,
    /// classes seen, for their plain pictures (2.34.60)
    classes_seen: BTreeSet<i32>,
    /// the name each pup said was online
    pub said: HashMap<usize, String>,
    /// the pups a report was queued for in the last round (before Biscuit's answer comes)
    pub reported: std::collections::HashSet<usize>,
    /// when the next round of reports is due
    pub next_at: Option<i64>,
}

fn png_b64(s: &wbp_items::sprites::Sprite) -> Option<String> {
    if s.w == 0 || s.h == 0 || s.w > 32 || s.h > 32 || s.rgba.chunks(4).all(|p| p[3] == 0) {
        return None;
    }
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, s.w, s.h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().ok()?;
        w.write_image_data(&s.rgba).ok()?;
    }
    (out.len() <= 3000).then(|| base64(&out))
}

/// Standard base64, padded.
pub fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        out.push(A[(n >> 18) as usize & 63] as char);
        out.push(A[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            A[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            A[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

impl Online {
    pub fn new() -> Online {
        Online::default()
    }

    /// Starts a report: pictures from one that never went out are forgotten (they'll be added again).
    pub fn report_start(&mut self) {
        self.look_pending.clear();
    }

    /// Biscuit answered the report: on a yes its pictures count as sent.
    pub fn accepted(&mut self, ok: bool, now: i64) {
        if ok {
            for (k, what) in self.look_pending.drain(..) {
                self.look_sent.insert(k, (now, what));
            }
            if self.look_sent.len() > 500 {
                self.look_sent.clear();
            }
        }
        self.look_pending.clear();
    }

    fn room(&self, key: &str) -> bool {
        !self.look_pending.iter().any(|(k, _)| k == key)
            && self.look_pending.len() < LOOKS_PER_REPORT
    }

    /// A character as they look (skin and dyes), as a small PNG in base64; none when it was sent lately and hasn't
    /// changed, or the report has enough pictures.
    pub fn look_png(
        &mut self,
        files: Option<&GameFiles>,
        name: &str,
        (class, skin, tex1, tex2): (i32, i32, i32, i32),
        now: i64,
    ) -> Option<String> {
        if name.is_empty() || class <= 0 {
            return None;
        }
        let key = name.to_lowercase();
        let what = format!("{class}/{skin}/{tex1}/{tex2}");
        let every = if key.contains('#') {
            SHARED_EVERY
        } else {
            3_600_000
        };
        if self
            .look_sent
            .get(&key)
            .is_some_and(|(at, was)| now - at < every && *was == what)
        {
            return None;
        }
        if !self.room(&key) {
            return None;
        }
        let pic = png_b64(&*files?.look_sprite(class, skin, tex1, tex2)?)?;
        self.look_pending.push((key, what));
        Some(pic)
    }

    /// A sprite (a gravestone, say) as a small PNG in base64, with the same budget.
    pub fn sprite_png(
        &mut self,
        files: Option<&GameFiles>,
        key: &str,
        object_type: i32,
        now: i64,
    ) -> Option<String> {
        let key = key.to_lowercase();
        if self
            .look_sent
            .get(&key)
            .is_some_and(|(at, _)| now - at < SHARED_EVERY)
            || !self.room(&key)
        {
            return None;
        }
        let pic = png_b64(&*files?.sprite(object_type)?)?;
        self.look_pending.push((key, object_type.to_string()));
        Some(pic)
    }

    pub fn note_class(&mut self, class: i32) {
        if class > 0 && self.classes_seen.len() < 40 {
            self.classes_seen.insert(class);
        }
    }

    /// Each class's plain picture (2.34.60).
    pub fn classes(&mut self, me: &mut Map<String, Value>, files: Option<&GameFiles>, now: i64) {
        let mut out = Vec::new();
        for t in self.classes_seen.clone() {
            let name = object_name(files, t);
            if name.is_empty() {
                continue;
            }
            if let Some(pic) = self.look_png(files, &format!("class#{t}"), (t, 0, 0, 0), now) {
                out.push(json!({"cls": name, "pic": pic}));
            }
        }
        if !out.is_empty() {
            me.insert("classes".into(), Value::Array(out));
        }
    }

    /// The game's gravestones (2.34.58).
    pub fn graves(
        &mut self,
        me: &mut Map<String, Value>,
        files: Option<&GameFiles>,
        is_grave: impl Fn(i32) -> bool,
        now: i64,
    ) {
        let mut out = Vec::new();
        for (tier, &t) in GRAVES.iter().enumerate() {
            if !is_grave(t) {
                continue; // not a gravestone in this game version
            }
            if let Some(pic) = self.sprite_png(files, &format!("grave#{t}"), t, now) {
                out.push(json!({"tier": tier, "pic": pic}));
            }
        }
        if !out.is_empty() {
            me.insert("graves".into(), Value::Array(out));
        }
    }

    /// The exaltations and skins (2.34.57), when they changed or every 30 minutes (and their pictures, a few each
    /// time), and the pets this account has had out.
    #[allow(clippy::too_many_arguments)]
    pub fn extras(
        &mut self,
        me: &mut Map<String, Value>,
        files: Option<&GameFiles>,
        account: &str,
        exalts: &[(i32, [i32; 8])],
        skins: &[(i32, i32)],
        pets: &[Value],
        now: i64,
    ) {
        let mut x = Map::new();
        if !pets.is_empty() {
            x.insert("pets".into(), json!(pets));
        }
        let mut ex = Map::new();
        for (cls, v) in exalts {
            let name = object_name(files, *cls);
            if name.is_empty() {
                continue;
            }
            ex.insert(
                name,
                json!(v.iter().map(|n| (*n).clamp(0, 75)).collect::<Vec<_>>()),
            );
        }
        if !ex.is_empty() {
            x.insert("exalts".into(), Value::Object(ex));
        }
        let mut sk = Vec::new();
        for (skin, cls) in skins.iter().take(60) {
            let mut o = Map::new();
            o.insert("id".into(), json!(skin));
            o.insert("cls".into(), json!(object_name(files, *cls)));
            let n = object_name(files, *skin);
            if !n.is_empty() {
                o.insert("name".into(), json!(n));
            }
            sk.push(o);
        }
        if !sk.is_empty() {
            x.insert("skins".into(), json!(sk));
        }
        if x.is_empty() {
            return;
        }
        let hash = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            Value::Object(x.clone()).to_string().hash(&mut h);
            h.finish()
        };
        let due = self
            .extras
            .get(account)
            .is_none_or(|(at, was)| now - at >= 30 * 60_000 || *was != hash);
        // pictures are tried on every report, not only when the list goes out (2.34.59)
        let mut pics = false;
        for (k, (skin, cls)) in skins.iter().take(60).enumerate() {
            if let Some(pic) =
                self.look_png(files, &format!("skin#{skin}"), (*cls, *skin, 0, 0), now)
            {
                sk[k].insert("pic".into(), json!(pic));
                pics = true;
            }
        }
        if !due && !pics {
            return;
        }
        if !sk.is_empty() {
            x.insert("skins".into(), json!(sk));
        }
        self.extras.insert(account.to_string(), (now, hash));
        for (k, v) in x {
            me.insert(k, v);
        }
    }

    /// What the game shows of a player: stars, account fame, guild rank, skin, dyes, and a picture of their look.
    pub fn looks(
        &mut self,
        o: &mut Map<String, Value>,
        t: &Thing,
        files: Option<&GameFiles>,
        now: i64,
    ) {
        let i = |s: u8| t.int(s);
        if let Some(v) = i(stat::STARS).filter(|v| *v >= 0) {
            o.insert("stars".into(), json!(v));
        }
        if let Some(v) = i(stat::ACCOUNT_FAME).filter(|v| *v >= 0) {
            o.insert("afame".into(), json!(v));
        }
        if !t.text(stat::GUILD).trim().is_empty() {
            if let Some(v) = i(stat::GUILD_RANK).filter(|v| *v >= 0) {
                o.insert("grank".into(), json!(v));
            }
        }
        let skin = i(stat::SKIN).unwrap_or(-1);
        if skin > 0 && skin != t.object_type {
            o.insert("skin".into(), json!(skin));
        }
        let (tex1, tex2) = (i(stat::TEX1).unwrap_or(0), i(stat::TEX2).unwrap_or(0));
        if tex1 != 0 {
            o.insert("tex1".into(), json!(tex1));
        }
        if tex2 != 0 {
            o.insert("tex2".into(), json!(tex2));
        }
        let name = o
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let skin = if skin.max(0) == t.object_type {
            0
        } else {
            skin.max(0)
        };
        if let Some(pic) = self.look_png(files, &name, (t.object_type, skin, tex1, tex2), now) {
            o.insert("look".into(), json!(pic));
        }
    }
}

/// An object's name from the game files ("" when not known).
pub fn object_name(files: Option<&GameFiles>, t: i32) -> String {
    files
        .and_then(|g| g.items.object(t))
        .map(|o| {
            if o.display.is_empty() {
                o.id_name.clone()
            } else {
                o.display.clone()
            }
        })
        .unwrap_or_default()
}

/// How many of a character's 8 base stats are maxed for its class, or -1 when unknown (Java's `maxedOf`).
pub fn maxed_of(max: Option<[i32; 8]>, stats: &[i32]) -> i32 {
    let Some(max) = max else { return -1 };
    if stats.len() < 8 {
        return -1;
    }
    let mut maxed = 0;
    for k in 0..8 {
        if stats[k] < 0 || max[k] <= 0 {
            return -1;
        }
        if stats[k] >= max[k] {
            maxed += 1;
        }
    }
    maxed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn online_address_and_labels() {
        assert_eq!(
            url_for("https://femcore.gay/pup/post?code=ab-1&kind=upe").as_deref(),
            Some("https://femcore.gay/pup/online?code=ab-1")
        );
        assert_eq!(url_for("https://discord.com/api/webhooks/1/x"), None);
        assert_eq!(place_label("Realm of the Mad God"), "In the realm");
        assert_eq!(place_label("vault"), "Vault");
        assert_eq!(place_label("Shatters"), "Shatters");
        assert_eq!(
            offline("Sophie"),
            r#"{"me":{"name":"Sophie","offline":true}}"#
        );
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"Man!"), "TWFuIQ==");
        assert_eq!(maxed_of(Some([10; 8]), &[10, 10, 9, 10, 10, 10, 10, 11]), 7);
        assert_eq!(
            maxed_of(Some([10; 8]), &[10, -1, 9, 10, 10, 10, 10, 11]),
            -1
        );
        assert_eq!(maxed_of(None, &[10; 8]), -1);
    }
}
