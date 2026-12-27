//! Every finished trade: who with, what you gave and what you got (with each item's rarity), in the Java pup's
//! trade-log.txt (`at|account|partner|gave|got`, items as `id` or `id:rarity`). Only the trade window's packets.

use std::io::Write;
use std::path::Path;

use crate::enchant::Rarity;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trade {
    /// Unix seconds
    pub at: i64,
    pub account: String,
    pub partner: String,
    pub gave: Vec<(i32, Rarity)>,
    pub got: Vec<(i32, Rarity)>,
}

fn items(v: &[(i32, Rarity)]) -> String {
    v.iter()
        .map(|(id, r)| {
            if *r == Rarity::None {
                id.to_string()
            } else {
                format!("{id}:{}", *r as i32)
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn read_items(s: &str) -> Option<Vec<(i32, Rarity)>> {
    let mut out = Vec::new();
    for p in s.split(',').filter(|p| !p.trim().is_empty()) {
        let mut q = p.split(':');
        let id: i32 = q.next()?.trim().parse().ok()?;
        let r: i32 = match q.next() {
            Some(x) => x.trim().parse().ok()?,
            None => 0,
        };
        out.push((
            id,
            Rarity::ALL
                .get(r.max(0) as usize)
                .copied()
                .unwrap_or(Rarity::None),
        ));
    }
    Some(out)
}

impl Trade {
    pub fn line(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.at,
            self.account.replace('|', "/"),
            self.partner.replace('|', "/"),
            items(&self.gave),
            items(&self.got)
        )
    }

    pub fn parse(l: &str) -> Option<Trade> {
        let f: Vec<&str> = l.split('|').collect();
        if f.len() < 5 {
            return None;
        }
        Some(Trade {
            at: f[0].parse().ok()?,
            account: f[1].into(),
            partner: f[2].into(),
            gave: read_items(f[3])?,
            got: read_items(f[4])?,
        })
    }
}

pub fn read(path: &Path) -> Vec<Trade> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(Trade::parse)
        .collect()
}

pub fn add(path: &Path, t: &Trade) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{}", t.line());
    }
}

/// One account's trade window (Java `TradeLog`'s packet handlers).
#[derive(Debug, Default)]
pub struct Window {
    /// each side's items: (id, enchantment data)
    mine: Option<Vec<(i32, String)>>,
    theirs: Option<Vec<(i32, String)>>,
    my_offer: Option<Vec<bool>>,
    their_offer: Option<Vec<bool>>,
    partner: String,
}

impl Window {
    pub fn new() -> Window {
        Window::default()
    }

    pub fn start(&mut self, mine: Vec<(i32, String)>, theirs: Vec<(i32, String)>, partner: &str) {
        self.mine = Some(mine);
        self.theirs = Some(theirs);
        self.partner = crate::history::clean_name(partner);
        self.my_offer = None;
        self.their_offer = None;
    }

    pub fn mine_changed(&mut self, offer: Vec<bool>) {
        self.my_offer = Some(offer);
    }

    pub fn theirs_changed(&mut self, offer: Vec<bool>) {
        self.their_offer = Some(offer);
    }

    /// The partner accepted: both sides' ticks, when the game sent them.
    pub fn accepted(&mut self, mine: Vec<bool>, theirs: Vec<bool>) {
        if !mine.is_empty() {
            self.my_offer = Some(mine);
        }
        if !theirs.is_empty() {
            self.their_offer = Some(theirs);
        }
    }

    /// The trade finished (code 0) or was cancelled: the trade to log, if anything changed hands.
    pub fn done(&mut self, code: i32, account: &str, now_s: i64) -> Option<Trade> {
        let (mine, theirs) = (self.mine.take(), self.theirs.take());
        if code != 0 {
            return None;
        }
        let (mine, theirs) = (mine?, theirs?);
        let pick = |items: &[(i32, String)], offer: &Option<Vec<bool>>| -> Vec<(i32, Rarity)> {
            let Some(o) = offer else { return Vec::new() };
            items
                .iter()
                .zip(o)
                .filter(|((id, _), on)| **on && *id > 0)
                .map(|((id, data), _)| (*id, Rarity::of(data)))
                .collect()
        };
        let t = Trade {
            at: now_s,
            account: account.into(),
            partner: self.partner.clone(),
            gave: pick(&mine, &self.my_offer),
            got: pick(&theirs, &self.their_offer),
        };
        (!t.gave.is_empty() || !t.got.is_empty()).then_some(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trade() {
        let mut w = Window::new();
        w.start(
            vec![(100, String::new()), (200, String::new())],
            vec![(300, String::new())],
            "Bob,a19d",
        );
        w.mine_changed(vec![true, false]);
        w.theirs_changed(vec![true]);
        let t = w.done(0, "acc", 5).unwrap();
        assert_eq!(t.line(), "5|acc|Bob|100|300");
        assert_eq!(
            Trade::parse("5|acc|Bob|100:3,7|300").unwrap().gave,
            vec![(100, Rarity::Legendary), (7, Rarity::None)]
        );
        w.start(vec![(1, String::new())], vec![], "x");
        assert!(w.done(1, "acc", 5).is_none(), "cancelled");
        assert!(w.done(0, "acc", 5).is_none(), "no window");
    }
}
