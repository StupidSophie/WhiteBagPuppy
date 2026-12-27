//! "I can't see the game" (Java `NetCheck`): works out why, from Windows' own lists of programs and connections
//! (tasklist and netstat), never from what the game sends. Where the game is connected (address and port), and
//! whether a VPN or game booster is running, which can hide the game's traffic from the pup.

/// Programs that route the game's traffic somewhere the pup can't see it: how their program names start, and names.
const TUNNELS: [(&str, &str); 21] = [
    ("exitlag", "ExitLag"),
    ("noping", "NoPing"),
    ("warp-svc", "Cloudflare WARP"),
    ("openvpn", "OpenVPN"),
    ("wireguard", "WireGuard"),
    ("nordvpn", "NordVPN"),
    ("expressvpn", "ExpressVPN"),
    ("protonvpn", "Proton VPN"),
    ("surfshark", "Surfshark"),
    ("mullvad", "Mullvad"),
    ("windscribe", "Windscribe"),
    ("pia-service", "Private Internet Access"),
    ("hotspotshield", "Hotspot Shield"),
    ("cyberghost", "CyberGhost"),
    ("gearup", "GearUP Booster"),
    ("wtfast", "WTFast"),
    ("haste", "Haste"),
    ("outfox", "Outfox"),
    ("mudfish", "Mudfish"),
    ("lagofast", "LagoFast"),
    ("gpn", "GPN"),
];

fn push_once(v: &mut Vec<String>, s: String) {
    if !v.contains(&s) {
        v.push(s);
    }
}

/// The findings, one line each, from `tasklist /FO CSV /NH` and `netstat -ano -p TCP` output.
pub fn findings(tasklist: &str, netstat: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut pids, mut tunnels, mut exes) = (Vec::new(), Vec::new(), Vec::new());
    for l in tasklist.lines() {
        let f: Vec<&str> = l.split("\",\"").collect();
        if f.len() < 2 {
            continue;
        }
        let exe = f[0].replace('"', "").to_lowercase();
        if exe.starts_with("rotmg exalt") || exe.starts_with("rotmgexalt") {
            push_once(&mut pids, f[1].replace('"', "").trim().to_string());
        }
        // only a program whose name starts with the VPN's (a word inside another program's name isn't a VPN)
        for (start, name) in TUNNELS {
            if exe.starts_with(start) {
                push_once(&mut tunnels, name.to_string());
                push_once(&mut exes, f[0].replace('"', ""));
            }
        }
    }
    let mut on_2050 = false;
    if pids.is_empty() {
        out.push("I can't find the game running (RotMG Exalt). Start the game and log in, then try again.".into());
    } else {
        // where it's connected
        let mut remotes: Vec<String> = Vec::new();
        for l in netstat.lines() {
            let f: Vec<&str> = l.split_whitespace().collect();
            if f.len() < 5 || !f[0].eq_ignore_ascii_case("TCP") || !pids.iter().any(|p| p == f[4]) {
                continue;
            }
            if !f[3].to_uppercase().starts_with("ESTAB")
                || f[2].starts_with("127.")
                || f[2].starts_with("[::1]")
            {
                continue;
            }
            push_once(&mut remotes, f[2].to_string());
        }
        // web connections (logins, news, analytics) use 443 and 80; anything else could be a game server
        let mut other = Vec::new();
        for r in &remotes {
            if r.ends_with(":2050") {
                on_2050 = true;
            } else if !r.ends_with(":443") && !r.ends_with(":80") {
                other.push(r.clone());
            }
        }
        if on_2050 {
            let first = remotes.iter().find(|r| r.ends_with(":2050")).unwrap();
            out.push(format!("the game is connected to a server on the usual port ({first}), but none of your network adapters is showing me that traffic."));
        } else if !other.is_empty() {
            out.push(format!("the game is connected to {}, not on the usual port 2050. If you're in game on a character right now, the game may have changed how it connects: send this line to Sophie so the pup can be updated.", other.join(", ")));
        } else {
            out.push(format!(
                "the game is running but isn't connected to a game server right now{}. Log in to a character, then press Start watching again.",
                if remotes.is_empty() { "" } else { " (its only connections are to web services, which is normal)" }
            ));
        }
        if on_2050 && tunnels.is_empty() {
            out.push("Try: reinstall Npcap from npcap.com with \"WinPcap API-compatible mode\" ticked, restart your PC, then press Start watching again.".into());
        }
    }
    if !tunnels.is_empty() {
        out.push(format!(
            "I can see {} running ({} in Task Manager). If it's connected, it sends the game's traffic through its own tunnel, where the pup can't see it: disconnect it (or exclude RotMG from it), restart the game, then press Start watching again. If it isn't connected (or you don't use it), ignore this line.",
            tunnels.join(", "),
            exes.join(", ")
        ));
    }
    out
}

/// A Windows command's output ("" if it couldn't run), without a console window flashing up.
fn output(cmd: &str, args: &[&str]) -> String {
    let mut c = std::process::Command::new(cmd);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// The check (slow: it runs two programs). Off Windows it can't look.
pub fn run() -> Vec<String> {
    if !cfg!(windows) {
        return vec!["this check only works on Windows.".into()];
    }
    findings(
        &output("tasklist", &["/FO", "CSV", "/NH"]),
        &output("netstat", &["-ano", "-p", "TCP"]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASKS: &str = "\"RotMG Exalt.exe\",\"4242\",\"Console\",\"1\",\"900,000 K\"\n\"chrome.exe\",\"11\",\"Console\",\"1\",\"1 K\"\n";

    #[test]
    fn why_the_game_cant_be_seen() {
        let net = "  TCP    192.168.1.5:50000    54.1.2.3:2050    ESTABLISHED     4242\n  TCP    192.168.1.5:50001    1.1.1.1:443    ESTABLISHED     4242\n";
        let f = findings(TASKS, net);
        assert!(f[0].contains("usual port (54.1.2.3:2050)"));
        assert!(f[1].starts_with("Try: reinstall Npcap"));
        let web = findings(TASKS, "  TCP 1:1 1.1.1.1:443 ESTABLISHED 4242\n");
        assert!(web[0].contains("only connections are to web services"));
        let odd = findings(TASKS, "  TCP 1:1 9.9.9.9:7777 ESTABLISHED 4242\n");
        assert!(odd[0].contains("9.9.9.9:7777, not on the usual port"));
        let vpn = findings(
            &format!("{TASKS}\"ExitLag.exe\",\"77\",\"x\",\"1\",\"1 K\"\n"),
            net,
        );
        assert_eq!(vpn.len(), 2);
        assert!(vpn[1].starts_with("I can see ExitLag running (ExitLag.exe in Task Manager)"));
        assert!(findings("", "")[0].starts_with("I can't find the game running"));
    }
}
