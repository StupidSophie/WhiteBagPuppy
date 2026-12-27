//! Which server you're on (Java `ServerNames`, 2.34.78/79): the game doesn't say, it only connects to an address.
//! A server's own Nexus is known by its address; a dungeon is on the server you came from (or, after a party join,
//! the one its machine has always hosted); the game's reply to /server says it for sure. What it learns is kept in
//! server-ips-v2.txt and server-machines.txt beside the settings (addresses only, nothing about you). The realm list
//! that let the Java pup place realms is off (as `Features.REALM_FEEDS`), so a realm takes the server you came from.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::callout::SERVERS;

/// Each server's own address (its Nexus), Sophie's list and more from RealmHound's table (MIT, pillarzz/RealmHound).
pub const SERVER_ADDRESSES: [(&str, &str); 25] = [
    ("18.184.218.174", "EUEast"),
    ("35.180.67.120", "EUSouthWest"),
    ("18.159.133.120", "EUNorth"),
    ("15.237.60.223", "EUWest"),
    ("52.16.86.215", "EUWest2"),
    ("54.234.226.24", "USEast"),
    ("54.209.152.223", "USEast2"),
    ("54.86.47.176", "USWest"),
    ("18.144.30.153", "USWest3"),
    ("54.235.235.140", "USWest4"),
    ("18.221.120.59", "USMidWest"),
    ("3.140.254.133", "USMidWest2"),
    ("3.82.126.16", "USSouth"),
    ("52.207.206.31", "USSouth3"),
    ("54.153.13.68", "USSouthWest"),
    ("34.238.176.119", "USNorthWest"),
    ("3.0.147.127", "Asia"),
    ("3.107.164.237", "Australia"),
    ("52.87.248.5", "USEast2"),
    ("34.204.7.91", "USEast"),
    ("3.133.12.23", "USMidWest"),
    ("13.236.87.250", "Australia"),
    ("35.180.231.146", "EUWest"),
    ("13.36.195.40", "EUWest"),
    ("13.37.234.147", "EUWest"),
];

pub fn listed(ip: &str) -> Option<&'static str> {
    SERVER_ADDRESSES
        .iter()
        .find(|(a, _)| *a == ip)
        .map(|(_, s)| *s)
}

/// The server named in the game's reply to /server ("USWest4 Nexus", "USMidWest2 NexusPortal.Djinn"), or none. Only
/// a system message counts (no recipient, and no player sending it), and only a server name the pup knows.
pub fn server_reply(name: &str, object_id: i32, recipient: &str, text: &str) -> Option<String> {
    if !recipient.trim().is_empty() {
        return None;
    }
    let n = name.trim();
    if !(object_id < 0 || n.is_empty() || (n.starts_with('*') && n.ends_with('*'))) {
        return None;
    }
    let t = text.trim();
    let sp = t.find(' ').filter(|sp| *sp > 0)?;
    let (server, place) = (&t[..sp], t[sp + 1..].trim());
    if !server.chars().all(|c| c.is_ascii_alphanumeric())
        || place.is_empty()
        || (place.contains(' ') && !place.starts_with("NexusPortal."))
    {
        return None;
    }
    SERVERS
        .iter()
        .copied()
        .chain(SERVER_ADDRESSES.iter().map(|(_, s)| *s))
        .find(|k| k.eq_ignore_ascii_case(server))
        .map(String::from)
}

/// What the pup has learned of the game's addresses.
#[derive(Debug, Default)]
pub struct Servers {
    dir: Option<PathBuf>,
    known: Option<HashMap<String, String>>,
    machines: Option<HashMap<String, HashMap<String, i32>>>,
    /// the last dungeon's address, and when (ms)
    last_area: Option<(String, i64)>,
}

fn read_lines(f: &Option<PathBuf>) -> Vec<String> {
    f.as_ref()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| t.lines().map(String::from).collect())
        .unwrap_or_default()
}

impl Servers {
    /// Learning into files in this folder (none: only for this session).
    pub fn new(dir: Option<PathBuf>) -> Servers {
        Servers {
            dir,
            ..Default::default()
        }
    }

    fn file(&self, name: &str) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(name))
    }

    fn known(&mut self) -> &mut HashMap<String, String> {
        if self.known.is_none() {
            let mut k = HashMap::new();
            for l in read_lines(&self.file("server-ips-v2.txt")) {
                if let Some(eq) = l.find('=').filter(|e| *e > 0) {
                    k.insert(l[..eq].trim().to_string(), l[eq + 1..].trim().to_string());
                }
            }
            self.known = Some(k);
        }
        self.known.as_mut().unwrap()
    }

    fn machines(&mut self) -> &mut HashMap<String, HashMap<String, i32>> {
        if self.machines.is_none() {
            let mut all = HashMap::new();
            for l in read_lines(&self.file("server-machines.txt")) {
                let Some(eq) = l.find('=').filter(|e| *e > 0) else {
                    continue;
                };
                let mut m = HashMap::new();
                for part in l[eq + 1..].split(',') {
                    if let Some(c) = part.rfind(':').filter(|c| *c > 0) {
                        if let Ok(n) = part[c + 1..].trim().parse() {
                            m.insert(part[..c].trim().to_string(), n);
                        }
                    }
                }
                if !m.is_empty() {
                    all.insert(l[..eq].trim().to_string(), m);
                }
            }
            self.machines = Some(all);
        }
        self.machines.as_mut().unwrap()
    }

    fn save_machines(&mut self) {
        let mut lines: Vec<String> = self
            .machines()
            .iter()
            .map(|(ip, m)| {
                let parts: Vec<String> = m.iter().map(|(s, n)| format!("{s}:{n}")).collect();
                format!("{ip}={}", parts.join(","))
            })
            .collect();
        lines.sort();
        if let Some(f) = self.file("server-machines.txt") {
            let _ = std::fs::write(f, lines.join("\n") + "\n");
        }
    }

    fn saw_machine(&mut self, ip: &str, server: &str) {
        *self
            .machines()
            .entry(ip.to_string())
            .or_default()
            .entry(server.to_string())
            .or_insert(0) += 1;
        self.save_machines();
    }

    /// The one server this machine's dungeons have always been on, else none.
    pub fn machine_server(&mut self, ip: &str) -> Option<String> {
        let m = self.machines().get(ip)?;
        if m.len() != 1 {
            return None;
        }
        m.keys().next().cloned()
    }

    fn learn(&mut self, ip: &str, server: &str) {
        if ip.is_empty() || server.is_empty() || self.known().get(ip).is_some_and(|s| s == server) {
            return;
        }
        self.known().insert(ip.to_string(), server.to_string());
        let mut lines: Vec<String> = self
            .known()
            .iter()
            .map(|(i, s)| format!("{i}={s}"))
            .collect();
        lines.sort();
        if let Some(f) = self.file("server-ips-v2.txt") {
            let _ = std::fs::write(f, lines.join("\n") + "\n");
        }
    }

    /// The game said which server you're on: in a Nexus that isn't on the list, its address is that server's; in a
    /// dungeon, its machine hosts that server's dungeons.
    pub fn told(&mut self, ip: &str, server: &str, nexus: bool, dungeon: bool) {
        if ip.is_empty() || server.is_empty() {
            return;
        }
        if nexus && listed(ip).is_none() {
            self.learn(ip, server);
        }
        if dungeon {
            if let Some(m) = self.machines().get_mut(ip) {
                m.retain(|k, _| k == server); // the game said so: other guesses go
            }
            self.saw_machine(ip, server);
        }
    }

    /// You've just arrived somewhere: works out the server ("" while it isn't known). `recent`: you came straight
    /// from the place before (not after a long gap). `now` is the wall clock (ms).
    pub fn arrived(
        &mut self,
        ip: &str,
        prev_server: &str,
        recent: bool,
        nexus: bool,
        realm: bool,
        now: i64,
    ) -> String {
        if ip.is_empty() {
            return String::new();
        }
        if nexus {
            if let Some(here) = listed(ip) {
                // you came out of a dungeon into this Nexus: that dungeon was on this server (party joins too)
                if let Some((last, at)) = self.last_area.take() {
                    if last != ip && now - at < 3 * 3_600_000 {
                        self.saw_machine(&last, here);
                    }
                }
                return here.to_string();
            }
        }
        let from = if recent {
            prev_server.to_string()
        } else {
            String::new()
        };
        if realm {
            // no realm list: a realm is reached from its own server's Nexus, so it's on that server
            self.last_area = None;
            return from;
        }
        if !nexus {
            // a dungeon (or the vault, guild hall...) is on the server you came from, unless its machine has only
            // ever hosted one server's dungeons (a party join takes you to another server's)
            self.last_area = Some((ip.to_string(), now));
            return self.machine_server(ip).unwrap_or(from);
        }
        self.last_area = None;
        self.known().get(ip).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_you_are() {
        let dir = std::env::temp_dir().join(format!("wbp-servers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Servers::new(Some(dir.clone()));
        assert_eq!(
            s.arrived("54.209.152.223", "", false, true, false, 0),
            "USEast2"
        );
        // a dungeon from there, then out into another server's Nexus: that machine hosts its dungeons
        assert_eq!(
            s.arrived("1.2.3.4", "USEast2", true, false, false, 1000),
            "USEast2"
        );
        assert_eq!(
            s.arrived("54.235.235.140", "USEast2", true, true, false, 2000),
            "USWest4"
        );
        assert_eq!(
            s.arrived("1.2.3.4", "USEast2", true, false, false, 3000),
            "USWest4"
        );
        // /server in a Nexus that isn't listed
        s.told("9.9.9.9", "EUNorth", true, false);
        let mut again = Servers::new(Some(dir.clone()));
        assert_eq!(
            again.arrived("9.9.9.9", "", false, true, false, 0),
            "EUNorth"
        );
        assert_eq!(again.machine_server("1.2.3.4").as_deref(), Some("USWest4"));
        assert_eq!(
            server_reply("", -1, "", "USWest4 Nexus").as_deref(),
            Some("USWest4")
        );
        assert_eq!(
            server_reply("", -1, "", "usmidwest2 NexusPortal.Djinn").as_deref(),
            Some("USMidWest2")
        );
        assert_eq!(
            server_reply("Sophie", 5, "", "USWest4 Nexus"),
            None,
            "a player"
        );
        assert_eq!(server_reply("", -1, "", "Hello there friend"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
