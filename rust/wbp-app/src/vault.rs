//! What's in your vault, potion storage, gift chest and seasonal spoils (Java `VaultStore`). The game sends this in
//! pieces when you go into your vault; the last copy is kept in vault.txt (or vault-<hash>.txt for a second account)
//! so the Vault page still shows it later. Seasonal characters have a vault of their own: two copies.

use std::path::Path;

/// One vault as last seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub vault: Vec<i32>,
    pub potions: Vec<i32>,
    pub gifts: Vec<i32>,
    pub spoils: Vec<i32>,
    pub potion_max: i32,
    /// when, ms (0: never)
    pub at: i64,
}

impl Default for Copy {
    fn default() -> Copy {
        Copy {
            vault: vec![],
            potions: vec![],
            gifts: vec![],
            spoils: vec![],
            potion_max: -1,
            at: 0,
        }
    }
}

/// How many slots hold something.
pub fn count(a: &[i32]) -> usize {
    a.iter().filter(|v| **v > 0).count()
}

/// Both vaults, and the pieces of one being read.
#[derive(Debug, Default)]
pub struct Store {
    pub regular: Copy,
    pub seasonal: Copy,
    collecting: bool,
    pieces: Copy,
}

/// The file the account's vault is kept in: vault.txt for the pup's first account, else vault-<Java hashCode>.txt.
pub fn file_name(account: &str, legacy_owner: &str) -> String {
    if account == legacy_owner {
        return "vault.txt".into();
    }
    let mut h: i32 = 0;
    for u in account.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as i32);
    }
    format!("vault-{:x}.txt", h as u32)
}

fn join(a: &[i32]) -> String {
    a.iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn split(s: &str) -> Vec<i32> {
    s.split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

impl Store {
    /// One VAULT_UPDATE piece. With the last piece, the vault as it is now if it changed (and whether it's the seasonal one).
    pub fn piece(
        &mut self,
        p: &wbp_proto::game::VaultContent,
        seasonal: bool,
        now_ms: i64,
    ) -> Option<(Copy, bool)> {
        if !self.collecting {
            self.pieces = Copy::default();
        }
        self.pieces.vault.extend(&p.vault_contents);
        self.pieces.potions.extend(&p.potion_contents);
        self.pieces.gifts.extend(&p.gift_contents);
        self.pieces.spoils.extend(&p.seasonal_spoil_content);
        if p.current_potion_max > 0 {
            self.pieces.potion_max = p.current_potion_max as i32;
        }
        self.collecting = !p.last_vault_packet;
        if !p.last_vault_packet {
            return None;
        }
        let mut into = std::mem::take(&mut self.pieces);
        let previous = if seasonal {
            &self.seasonal
        } else {
            &self.regular
        };
        if into.potion_max <= 0 {
            into.potion_max = previous.potion_max;
        }
        // an update while you're in the vault can leave a chest out (no slots at all): it didn't change
        if previous.at > 0 {
            for (n, o) in [
                (&mut into.vault, &previous.vault),
                (&mut into.potions, &previous.potions),
                (&mut into.gifts, &previous.gifts),
                (&mut into.spoils, &previous.spoils),
            ] {
                if n.is_empty() {
                    n.clone_from(o);
                }
            }
        }
        // the server can send the same vault several times: only a change counts
        let same = previous.at > 0
            && previous.vault == into.vault
            && previous.potions == into.potions
            && previous.gifts == into.gifts
            && previous.spoils == into.spoils
            && previous.potion_max == into.potion_max;
        if same {
            return None;
        }
        into.at = now_ms;
        if seasonal {
            self.seasonal = into.clone();
        } else {
            self.regular = into.clone();
        }
        Some((into, seasonal))
    }

    /// When either vault was last seen (0: never).
    pub fn updated_at(&self) -> i64 {
        self.regular.at.max(self.seasonal.at)
    }

    pub fn save(&self, path: &Path) {
        let mut lines = Vec::new();
        for (c, pre) in [(&self.regular, ""), (&self.seasonal, "seasonal.")] {
            if !pre.is_empty() && c.at == 0 {
                break;
            }
            lines.push(format!("{pre}at|{}", c.at));
            lines.push(format!("{pre}potionMax|{}", c.potion_max));
            lines.push(format!("{pre}vault|{}", join(&c.vault)));
            lines.push(format!("{pre}potions|{}", join(&c.potions)));
            lines.push(format!("{pre}gifts|{}", join(&c.gifts)));
            lines.push(format!("{pre}spoils|{}", join(&c.spoils)));
        }
        let mut s = lines.join("\n");
        s.push('\n');
        let _ = std::fs::write(path, s);
    }

    pub fn load(path: &Path) -> Store {
        let mut s = Store::default();
        for l in std::fs::read_to_string(path).unwrap_or_default().lines() {
            let Some((k, v)) = l.split_once('|') else {
                continue;
            };
            let (c, k) = match k.strip_prefix("seasonal.") {
                Some(k) => (&mut s.seasonal, k),
                None => (&mut s.regular, k),
            };
            match k {
                "at" => c.at = v.trim().parse().unwrap_or(0),
                "potionMax" => c.potion_max = v.trim().parse().unwrap_or(-1),
                "vault" => c.vault = split(v),
                "potions" => c.potions = split(v),
                "gifts" => c.gifts = split(v),
                "spoils" => c.spoils = split(v),
                _ => {}
            }
        }
        s
    }
}

/// "*sniff sniff* read your vault: ..." for the log.
pub fn read_note(c: &Copy, seasonal: bool) -> String {
    let all = count(&c.vault) + count(&c.potions) + count(&c.gifts) + count(&c.spoils);
    format!(
        "*sniff sniff* read your {}vault: {} in the vault, {} in the gift chest, {} in the seasonal spoils ({all} items in all). It's on Me > Vault!",
        if seasonal { "seasonal " } else { "" },
        count(&c.vault),
        count(&c.gifts),
        count(&c.spoils)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use wbp_proto::game::VaultContent;

    fn piece(vault: &[i32], gifts: &[i32], last: bool) -> VaultContent {
        VaultContent {
            last_vault_packet: last,
            vault_contents: vault.into(),
            gift_contents: gifts.into(),
            current_potion_max: 20,
            ..Default::default()
        }
    }

    #[test]
    fn reads_and_keeps_the_vault() {
        let mut s = Store::default();
        assert!(s.piece(&piece(&[1, -1], &[], false), false, 5).is_none());
        let (c, seasonal) = s.piece(&piece(&[3, 4], &[9], true), false, 6).unwrap();
        assert!(!seasonal);
        assert_eq!(c.vault, [1, -1, 3, 4]);
        assert_eq!((c.gifts.clone(), c.potion_max, c.at), (vec![9], 20, 6));
        // the same again: nothing new
        assert!(s
            .piece(&piece(&[1, -1, 3, 4], &[9], true), false, 7)
            .is_none());
        // a chest left out keeps what it held
        let (c, _) = s.piece(&piece(&[1, 2, 3, 4], &[], true), false, 8).unwrap();
        assert_eq!(c.gifts, [9]);
        // seasonal is its own
        s.piece(&piece(&[7], &[], true), true, 9).unwrap();
        assert_eq!(s.regular.vault, [1, 2, 3, 4]);
        let dir = std::env::temp_dir().join(format!("wbp-vault-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("vault.txt");
        s.save(&f);
        let back = Store::load(&f);
        assert_eq!(
            (back.regular, back.seasonal),
            (s.regular.clone(), s.seasonal.clone())
        );
        assert!(read_note(&s.regular, false).contains("4 in the vault, 1 in the gift chest"));
    }

    #[test]
    fn file_names_match_java() {
        assert_eq!(file_name("abc", "abc"), "vault.txt");
        // Java: Integer.toHexString("hello".hashCode())
        assert_eq!(
            file_name("hello", "x"),
            format!("vault-{:x}.txt", 99162322u32)
        );
    }
}
