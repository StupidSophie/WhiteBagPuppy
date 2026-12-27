//! Which account each game connection belongs to (the pup's `AccountRouter`).
//!
//! - A connection is identified by the account id on your own character, which the server sends when you load into
//!   an area (or straight away by its login token, if that account has been seen before).
//! - Until then its packets go to the first account nobody has claimed, so with one game open nothing waits. If every
//!   account is taken, they're held and replayed once the connection is identified.
//! - Each account listens to one connection: the one that most recently loaded an area. When you change area the old
//!   connection can still send a few packets after the new one starts; those are dropped, so the old area's bags
//!   aren't mixed with the new one's (2.34.25).

use std::collections::{HashMap, HashSet, VecDeque};

use wbp_proto::packets::{Packet, Stat, StatValue};

use crate::deaths::clean_name;

const ACCOUNT_ID_STAT: u8 = 38;
const NAME_STAT: u8 = 31;
const MAX_HELD: usize = 4000;
/// Packets before the router gives up waiting for the account id and uses one it already knows.
const FALLBACK_AFTER: u32 = 3000;

/// One of the pup's accounts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    pub index: usize,
    /// The game's account id, once claimed.
    pub key: Option<String>,
    /// The character name it was last seen with.
    pub label: Option<String>,
    /// The game server it's on.
    pub server_ip: String,
}

/// What the router asks the app to do.
// a packet is handed on straight away: boxing it would only add an allocation per packet
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Routed {
    /// Give this packet to this account's trackers.
    Packet {
        account: usize,
        conn: u32,
        packet: Packet,
    },
    /// This account is now the one being played (show its pages).
    Playing(usize),
    /// A new account was made (another game account turned up).
    NewAccount(usize),
    /// A line for the pup's diary.
    Log(String),
}

#[derive(Default)]
struct Conn {
    account: Option<usize>,
    confirmed: bool,
    my_id: i32,
    token: Option<String>,
    key: Option<String>,
    held: VecDeque<Packet>,
    misses: u32,
    packets: u32,
    name: Option<String>,
    warned: bool,
    used_fallback: bool,
    ip: String,
    mapped: bool,
}

pub struct Router {
    pub accounts: Vec<Account>,
    conns: HashMap<u32, Conn>,
    by_key: HashMap<String, usize>,
    by_token: HashMap<String, usize>,
    key_by_token: HashMap<String, String>,
    /// the connection each account listens to
    owner: HashMap<usize, u32>,
    last_account: Option<usize>,
    /// The account ids the pup has saved data for (for when the game doesn't send yours).
    pub known_keys: HashSet<String>,
}

impl Default for Router {
    fn default() -> Self {
        Router::new()
    }
}

impl Router {
    /// A router with one account, not claimed yet.
    pub fn new() -> Router {
        Router {
            accounts: vec![Account::default()],
            conns: HashMap::new(),
            by_key: HashMap::new(),
            by_token: HashMap::new(),
            key_by_token: HashMap::new(),
            owner: HashMap::new(),
            last_account: None,
            known_keys: HashSet::new(),
        }
    }

    /// A packet from a connection (and the game server's address, if known).
    pub fn packet(&mut self, conn: u32, ip: &str, p: Packet) -> Vec<Routed> {
        let mut out = Vec::new();
        let c = self.conns.entry(conn).or_insert_with(|| Conn {
            my_id: -1,
            ..Default::default()
        });
        if !ip.is_empty() {
            c.ip = ip.to_string();
        }
        match &p {
            Packet::Hello(h) => {
                c.token = Some(h.access_token.clone());
                c.key = self.key_by_token.get(&h.access_token).cloned();
                if let Some(&a) = self.by_token.get(&h.access_token) {
                    self.bind(conn, a, true, &mut out);
                }
            }
            Packet::CreateSuccess(cs) => c.my_id = cs.object_id,
            Packet::Update(u) if !c.confirmed && c.my_id != -1 => {
                let my_id = c.my_id;
                if let Some(o) = u.new_objects.iter().find(|o| o.status.id == my_id) {
                    let stats = o.status.stats.clone();
                    self.found(conn, &stats, &mut out);
                }
            }
            Packet::NewTick(t) if c.my_id != -1 && !c.confirmed => {
                let my_id = c.my_id;
                let mine: Vec<Vec<Stat>> = t
                    .statuses
                    .iter()
                    .filter(|s| s.id == my_id)
                    .map(|s| s.stats.clone())
                    .collect();
                for stats in mine {
                    self.found(conn, &stats, &mut out);
                }
            }
            _ => {}
        }
        let c = self.conns.get_mut(&conn).unwrap();
        if !c.confirmed {
            c.packets += 1;
            if c.packets == FALLBACK_AFTER && !c.used_fallback {
                c.used_fallback = true;
                self.fallback(conn, &mut out);
            }
        }
        if self.conns[&conn].account.is_none() {
            if let Some(free) = self.free_account(conn) {
                self.bind(conn, free, false, &mut out); // with one game open, go straight to the first account
            }
        }
        let c = self.conns.get_mut(&conn).unwrap();
        match c.account {
            Some(a) => {
                if matches!(p, Packet::MapInfo(_)) {
                    c.mapped = true;
                    self.owner.insert(a, conn);
                }
                if !self.listening(conn) {
                    return out; // another connection has this account now
                }
                let c = &self.conns[&conn];
                if !c.ip.is_empty() {
                    self.accounts[a].server_ip = c.ip.clone();
                }
                out.push(Routed::Packet {
                    account: a,
                    conn,
                    packet: p,
                });
            }
            None => {
                c.held.push_back(p);
                while c.held.len() > MAX_HELD {
                    c.held.pop_front();
                }
            }
        }
        out
    }

    /// A connection closed.
    pub fn closed(&mut self, conn: u32) {
        if self.conns.remove(&conn).is_some() {
            self.owner.retain(|_, o| *o != conn);
        }
    }

    /// After 3000 packets without the account id: the account the pup was last on, or its only saved one.
    fn fallback(&mut self, conn: u32, out: &mut Vec<Routed>) {
        let known = self.known_keys.len();
        let acc = match self.last_account {
            Some(a) if self.accounts[a].key.is_some() => self.accounts[a].key.clone(),
            _ if known == 1 => self.known_keys.iter().next().cloned(),
            _ => None,
        };
        let c = &self.conns[&conn];
        match acc {
            Some(acc) => {
                out.push(Routed::Log("*sniffs* couldn't spot your account in the game's messages, so I'm using the account I already know. Your badges and stats carry on as normal.".into()));
                let name = c.name.clone();
                self.conns.get_mut(&conn).unwrap().key = Some(acc.clone());
                let a = self.account_for(&acc, conn, out);
                if let Some(n) = name {
                    self.accounts[a].label = Some(n);
                }
                self.bind(conn, a, true, out);
            }
            None => out.push(Routed::Log(format!(
                "*tilts head* I can see your game but can't tell which account it is ({}, {known} saved accounts). Load into the game once more and I'll try again.",
                if c.my_id == -1 { "no character id" } else { "no account id" }
            ))),
        }
    }

    /// True if this connection's packets go to its account: it's the account's connection, or it hasn't loaded an
    /// area yet, or the connection that had the account has closed.
    fn listening(&self, conn: u32) -> bool {
        let c = &self.conns[&conn];
        let Some(a) = c.account else {
            return false;
        };
        match self.owner.get(&a) {
            None => true,
            Some(&o) => o == conn || !c.mapped || !self.conns.contains_key(&o),
        }
    }

    /// Your own character's stats: its account id ties the connection to an account.
    fn found(&mut self, conn: u32, stats: &[Stat], out: &mut Vec<Routed>) {
        if self.conns[&conn].confirmed {
            return;
        }
        let text = |id: u8| {
            stats.iter().rev().find_map(|s| match &s.value {
                StatValue::Text(t) if s.id == id && !t.is_empty() => Some(t.clone()),
                _ => None,
            })
        };
        let mut acc = text(ACCOUNT_ID_STAT);
        let name = text(NAME_STAT).map(|n| clean_name(&n));
        let c = self.conns.get_mut(&conn).unwrap();
        if name.is_some() {
            c.name = name;
        }
        if acc.is_none() {
            // the game didn't say whose account this is: after a few tries, use the account the pup already knows
            c.misses += 1;
            if c.misses < 3 {
                return;
            }
            acc = match self.last_account {
                Some(a) if self.accounts[a].key.is_some() => self.accounts[a].key.clone(),
                _ if self.known_keys.len() == 1 => self.known_keys.iter().next().cloned(),
                _ => None,
            };
            let c = self.conns.get_mut(&conn).unwrap();
            let for_name = c
                .name
                .as_ref()
                .map(|n| format!(" for {n}"))
                .unwrap_or_default();
            if acc.is_none() {
                if !c.warned {
                    c.warned = true;
                    let nums: Vec<String> = stats
                        .iter()
                        .filter(|s| matches!(&s.value, StatValue::Text(t) if !t.is_empty()))
                        .map(|s| s.id.to_string())
                        .collect();
                    out.push(Routed::Log(format!(
                        "*tilts head* the game didn't send your account ID{for_name}, so I can't tell which account this is yet (text stats: {}).",
                        nums.join(",")
                    )));
                }
                return;
            }
            if !c.warned {
                c.warned = true;
                out.push(Routed::Log(format!(
                    "*sniffs* the game didn't send your account ID{for_name}, so I'm using the account I already know. Your badges and stats carry on as normal."
                )));
            }
        }
        let acc = acc.unwrap();
        let c = self.conns.get_mut(&conn).unwrap();
        c.key = Some(acc.clone());
        let (token, name) = (c.token.clone(), c.name.clone());
        if let Some(t) = &token {
            self.key_by_token.insert(t.clone(), acc.clone());
        }
        let a = self.account_for(&acc, conn, out);
        if let Some(n) = name {
            self.accounts[a].label = Some(n);
        }
        if let Some(t) = token {
            self.by_token.insert(t, a);
        }
        self.bind(conn, a, true, out);
    }

    fn account_for(&mut self, key: &str, asking: u32, out: &mut Vec<Routed>) -> usize {
        if let Some(&a) = self.by_key.get(key) {
            return a;
        }
        let a = match self.free_account(asking) {
            Some(a) => a,
            None => {
                let a = self.accounts.len();
                self.accounts.push(Account {
                    index: a,
                    ..Default::default()
                });
                out.push(Routed::NewAccount(a));
                a
            }
        };
        self.accounts[a].key = Some(key.to_string());
        self.by_key.insert(key.to_string(), a);
        a
    }

    /// An account nobody has claimed, and no other connection is using.
    /// The login token the game client sent on one of this account's connections (kept in memory only; the pup
    /// sends it nowhere but the game's own server, for the character list with your pets).
    pub fn token_of(&self, account: usize) -> Option<String> {
        self.conns
            .values()
            .filter(|c| c.account == Some(account))
            .find_map(|c| c.token.clone().filter(|t| !t.is_empty()))
    }

    fn free_account(&self, asking: u32) -> Option<usize> {
        self.accounts.iter().position(|x| {
            x.key.is_none()
                && !self
                    .conns
                    .iter()
                    .any(|(&id, c)| id != asking && c.account == Some(x.index))
        })
    }

    fn bind(&mut self, conn: u32, a: usize, confirmed: bool, out: &mut Vec<Routed>) {
        let c = self.conns.get_mut(&conn).unwrap();
        c.confirmed |= confirmed;
        if confirmed && self.last_account != Some(a) {
            self.last_account = Some(a);
            out.push(Routed::Playing(a)); // only one game can run at a time: show the one being played
        }
        if c.account == Some(a) {
            return;
        }
        c.account = Some(a);
        if !c.ip.is_empty() {
            self.accounts[a].server_ip = c.ip.clone();
        }
        // replay what arrived before the account was known
        let held: Vec<Packet> = c.held.drain(..).collect();
        for p in held {
            if matches!(p, Packet::MapInfo(_)) {
                self.conns.get_mut(&conn).unwrap().mapped = true;
                self.owner.insert(a, conn); // this connection loaded an area: it has the account now
            }
            out.push(Routed::Packet {
                account: a,
                conn,
                packet: p,
            });
        }
    }
}
