package whitebag;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * Which server you're on (USEast2, EUWest...). The game doesn't say: it only connects to an address. So the pup
 * learns each address: in a realm it matches the realm's name ("Djinn") against atti.network's list of open realms
 * and their servers; a dungeon is always on the server you came from, and so is the Nexus you were just in.
 * What it learns is kept in server-ips.txt (addresses only, nothing about you).
 */
final class ServerNames {
    private ServerNames() {
    }

    /**
     * 2.34.78: a new file. Up to 2.34.77 a realm whose name was open on several servers took the server you came from,
     * so one wrong guess stuck to every realm and Nexus after it (one pup had 42 addresses all filed as EUWest while
     * playing on USEast2). The old server-ips.txt is left alone and not read.
     */
    static Path FILE = Paths.get("server-ips-v2.txt");
    private static Map<String, String> known;
    /** Servers a not-yet-known address could still be (narrowed with each realm seen through it). */
    private static final Map<String, Set<String>> maybe = new HashMap<>();

    /**
     * Each server's own address: the one the game connects you to first, its Nexus (Sophie's list, the same as the
     * game's server list in max-minty/RotMG-API). 2.34.79: used for the Nexus only. 2.34.78 used it everywhere, but
     * dungeons (and realms) run on shared machines, and one on USMidWest2's machine made a USWest4 call say USMW2.
     * An address that isn't here is learned the old way, or the callout leaves the server out (or uses your pick).
     */
    static final Map<String, String> SERVER_ADDRESSES = new HashMap<>();

    static {
        String[][] list = {{"EUEast", "18.184.218.174"}, {"EUSouthWest", "35.180.67.120"}, {"EUNorth", "18.159.133.120"},
                {"EUWest", "15.237.60.223"}, {"EUWest2", "52.16.86.215"}, {"USEast", "54.234.226.24"},
                {"USEast2", "54.209.152.223"}, {"USWest", "54.86.47.176"}, {"USWest3", "18.144.30.153"},
                {"USWest4", "54.235.235.140"}, {"USMidWest", "18.221.120.59"}, {"USMidWest2", "3.140.254.133"},
                {"USSouth", "3.82.126.16"}, {"USSouth3", "52.207.206.31"}, {"USSouthWest", "54.153.13.68"},
                {"USNorthWest", "34.238.176.119"}, {"Asia", "3.0.147.127"}, {"Australia", "3.107.164.237"},
                // more front addresses some servers have, from RealmHound's table (MIT, pillarzz/RealmHound)
                {"USEast2", "52.87.248.5"}, {"USEast", "34.204.7.91"}, {"USMidWest", "3.133.12.23"},
                {"Australia", "13.236.87.250"}, {"EUWest", "35.180.231.146"}, {"EUWest", "13.36.195.40"},
                {"EUWest", "13.37.234.147"}};
        for (String[] e : list) SERVER_ADDRESSES.put(e[1], e[0]);
    }

    /**
     * 2.34.79: with Save debug files on, one line per area in server-debug.txt: the time, the area, its game address
     * (and the server that address belongs to, if it's on the list), where you came from and the server the pup chose.
     * Only game server addresses and area names: nothing about you. Kept to the newest 300 lines.
     */
    static synchronized void debugLine(String area, String ip, String prevIp, String prevServer, String chosen) {
        if (!DebugFiles.on) return;
        try {
            Path f = Paths.get("server-debug.txt");
            List<String> lines = Files.exists(f) ? new ArrayList<>(Files.readAllLines(f, StandardCharsets.UTF_8)) : new ArrayList<>();
            String listed = SERVER_ADDRESSES.get(ip);
            lines.add(new java.text.SimpleDateFormat("yyyy-MM-dd HH:mm:ss").format(new java.util.Date()) + "  [" + UpdateCheck.VERSION + "]  " + area + "  " + ip
                    + (listed != null ? " (" + listed + "'s address)" : machineServer(ip) != null ? " (hosts " + machineServer(ip) + " dungeons)" : "") + "  from " + (prevIp == null || prevIp.isEmpty() ? "-" : prevIp)
                    + " (" + (prevServer == null || prevServer.isEmpty() ? "?" : prevServer) + ")  ->  " + (chosen.isEmpty() ? "no server" : chosen));
            while (lines.size() > 300) lines.remove(0);
            Files.write(f, lines, StandardCharsets.UTF_8);
        } catch (Exception ignored) {
        }
    }

    // ------------------------------------------------------------------ dungeon machines (2.34.79)
    /** Dungeon machines: which servers' dungeons each one was seen hosting, and how often (server-machines.txt). */
    static Path MACHINES = Paths.get("server-machines.txt");
    private static Map<String, Map<String, Integer>> machines;
    private static String lastAreaIp;
    private static long lastAreaAt;

    private static synchronized Map<String, Map<String, Integer>> machines() {
        if (machines == null) {
            machines = new HashMap<>();
            try {
                if (Files.exists(MACHINES)) {
                    for (String l : Files.readAllLines(MACHINES, StandardCharsets.UTF_8)) {
                        int eq = l.indexOf('=');
                        if (eq <= 0) continue;
                        Map<String, Integer> m = new HashMap<>();
                        for (String part : l.substring(eq + 1).split(",")) {
                            int c = part.lastIndexOf(':');
                            if (c > 0) m.put(part.substring(0, c).trim(), Integer.parseInt(part.substring(c + 1).trim()));
                        }
                        if (!m.isEmpty()) machines.put(l.substring(0, eq).trim(), m);
                    }
                }
            } catch (Exception ignored) {
            }
        }
        return machines;
    }

    static synchronized void sawMachine(String ip, String server) {
        Map<String, Integer> m = machines().computeIfAbsent(ip, k -> new HashMap<>());
        m.merge(server, 1, Integer::sum);
        List<String> lines = new ArrayList<>();
        for (Map.Entry<String, Map<String, Integer>> e : machines.entrySet()) {
            StringBuilder b = new StringBuilder(e.getKey()).append('=');
            boolean first = true;
            for (Map.Entry<String, Integer> s : e.getValue().entrySet()) {
                if (!first) b.append(',');
                b.append(s.getKey()).append(':').append(s.getValue());
                first = false;
            }
            lines.add(b.toString());
        }
        java.util.Collections.sort(lines);
        try {
            Files.write(MACHINES, lines, StandardCharsets.UTF_8);
        } catch (Exception ignored) {
        }
    }

    /**
     * The one server this machine's dungeons have always been on, else null. 2.34.79: once is enough. Sophie's runs
     * showed each dungeon machine hosting one server's dungeons (3.82.125.206 and 54.85.46.190 always USSouth3,
     * 52.90.84.209 USWest4); a machine seen with two servers isn't used.
     */
    static synchronized String machineServer(String ip) {
        Map<String, Integer> m = machines().get(ip);
        if (m == null || m.size() != 1) return null;
        Map.Entry<String, Integer> only = m.entrySet().iterator().next();
        return only.getValue() >= 1 ? only.getKey() : null;
    }

    // ------------------------------------------------------------------ the game's /server reply (2.34.79)
    /**
     * The server named in the game's reply to /server ("USWest4 Nexus", "USMidWest2 NexusPortal.Djinn"), or null.
     * Only a system message counts (no recipient, and no player sending it), and only a server name the pup knows,
     * so ordinary chat can't be mistaken for it. The way RealmHound reads it (MIT, pillarzz/RealmHound).
     */
    static String serverReply(String name, int objectId, String recipient, String text) {
        if (recipient != null && !recipient.trim().isEmpty()) return null;
        String n = name == null ? "" : name.trim();
        if (!(objectId < 0 || n.isEmpty() || (n.startsWith("*") && n.endsWith("*")))) return null;
        String t = text == null ? "" : text.trim();
        int sp = t.indexOf(' ');
        if (sp <= 0) return null;
        String server = t.substring(0, sp), where = t.substring(sp + 1).trim();
        if (!server.matches("[A-Za-z0-9]+") || where.isEmpty() || where.contains(" ") && !where.startsWith("NexusPortal.")) return null;
        for (String known : DungeonCallout.SERVERS) if (known.equalsIgnoreCase(server)) return known;
        for (String known : SERVER_ADDRESSES.values()) if (known.equalsIgnoreCase(server)) return known;
        return null;
    }

    /**
     * The game said which server you're on: remember it for this address. In a Nexus that isn't on the list, its
     * address is that server's; in a dungeon, its machine hosts that server's dungeons (a party join included).
     */
    static synchronized void told(String ip, String server, boolean nexus, boolean dungeon) {
        if (ip == null || ip.isEmpty() || server == null || server.isEmpty()) return;
        if (nexus && !SERVER_ADDRESSES.containsKey(ip)) learn(ip, server);
        if (dungeon) {
            Map<String, Integer> m = machines().get(ip);
            if (m != null) m.keySet().removeIf(k -> !k.equals(server));   // the game said so: other guesses go
            sawMachine(ip, server);
        }
    }

    /** Forgets what was read (tests point {@link #FILE} somewhere else). */
    static synchronized void reset() {
        known = null;
        machines = null;
        lastAreaIp = null;
        maybe.clear();
    }

    private static synchronized Map<String, String> known() {
        if (known == null) {
            known = new HashMap<>();
            try {
                if (Files.exists(FILE)) {
                    for (String l : Files.readAllLines(FILE, StandardCharsets.UTF_8)) {
                        int eq = l.indexOf('=');
                        if (eq > 0) known.put(l.substring(0, eq).trim(), l.substring(eq + 1).trim());
                    }
                }
            } catch (Exception ignored) {
            }
        }
        return known;
    }

    private static synchronized void learn(String ip, String server) {
        if (ip == null || ip.isEmpty() || server == null || server.isEmpty()) return;
        if (server.equals(known().get(ip))) return;
        known.put(ip, server);
        maybe.remove(ip);
        List<String> lines = new ArrayList<>();
        for (Map.Entry<String, String> e : known.entrySet()) lines.add(e.getKey() + "=" + e.getValue());
        java.util.Collections.sort(lines);
        try {
            Files.write(FILE, lines, StandardCharsets.UTF_8);
        } catch (Exception ignored) {
        }
    }

    private static String letters(String s) {
        return s == null ? "" : s.replaceAll("[^A-Za-z]", "").toLowerCase(Locale.ROOT);
    }

    /** The servers atti.network says have an open realm with this name. */
    static Set<String> serversWithRealm(String realmName) {
        Set<String> out = new LinkedHashSet<>();
        String want = letters(realmName);
        if (want.isEmpty()) return out;
        for (AttiFeed.Realm r : AttiFeed.realms()) if (!r.server.isEmpty() && letters(r.name).equals(want)) out.add(r.server);
        return out;
    }

    /**
     * You've just arrived somewhere: works out (and remembers) the server.
     *
     * @param ip        the game server's address now
     * @param prevIp    the address of the place before ("" if none)
     * @param prevServer the server of the place before ("" if not known)
     * @param recent    true if you came straight from there (not after a long gap)
     * @param nexus     true for the Nexus (where you land after changing servers)
     * @param realmName the realm's name ("Djinn") when this is a realm, else "" or null
     * @return the server, or "" while it isn't known yet
     */
    static synchronized String arrived(String ip, String prevIp, String prevServer, boolean recent, boolean nexus, String realmName) {
        if (ip == null || ip.isEmpty()) return "";
        if (realmName != null) realmName = DeathNotice.clean(realmName); // "{s.ogre}" -> "Ogre"
        // the Nexus first: the game gives it a realm name too, which made it look like a realm (so it was never looked up)
        if (nexus && SERVER_ADDRESSES.containsKey(ip)) {   // a server's own Nexus: certain
            String here = SERVER_ADDRESSES.get(ip);
            // you came out of a dungeon into this Nexus: that dungeon was on this server (party joins included)
            if (lastAreaIp != null && !lastAreaIp.equals(ip) && System.currentTimeMillis() - lastAreaAt < 3 * 3600_000L) {
                sawMachine(lastAreaIp, here);
            }
            lastAreaIp = null;
            return here;
        }
        boolean realm = !nexus && realmName != null && !letters(realmName).isEmpty();
        if (realm && AttiFeed.realms().isEmpty()) {
            // no realm list (it's off for now): a realm is reached from its own server's Nexus, so it's on that server
            return recent && prevServer != null ? prevServer : "";
        }
        if (!realm && !nexus) {
            // a dungeon (or the vault, guild hall...) is on the server you came from. Its address isn't looked up or
            // remembered: dungeon addresses are shared between servers, so a remembered one said USEast on EUWest.
            String from = recent && prevServer != null ? prevServer : "";
            // 2.34.79: a party join takes you to another server's dungeon. If this machine has only ever hosted one
            // server's dungeons (learned from where you came out), it's that one
            String machine = machineServer(ip);
            lastAreaIp = ip;
            lastAreaAt = System.currentTimeMillis();
            return machine != null ? machine : from;
        }
        lastAreaIp = null;
        String server = known().get(ip);
        if (realm) {
            AttiFeed.start();
            Set<String> could = serversWithRealm(realmName);
            if (!could.isEmpty()) {
                if (server != null && !could.contains(server)) {
                    known.remove(ip); // the address moved to another server
                    server = null;
                }
                // the Nexus you walked in from can't be on a server that has no realm by this name: forget that guess
                if (recent && prevIp != null && !prevIp.isEmpty() && prevServer != null && !prevServer.isEmpty()
                        && !could.contains(prevServer) && prevServer.equals(known.get(prevIp))) known.remove(prevIp);
                if (server == null) {
                    Set<String> was = maybe.get(ip);
                    if (was != null) {
                        Set<String> both = new LinkedHashSet<>(was);
                        both.retainAll(could);
                        if (!both.isEmpty()) could = both;
                    }
                    // 2.34.78: no "it's probably the server you came from" here. Realm names repeat across servers, and
                    // that guess was then remembered for this address and the Nexus, so one wrong one never went away.
                    // Only a name open on one server (or narrowed down over several visits to this address) counts.
                    if (could.size() == 1) {
                        server = could.iterator().next();
                        learn(ip, server);
                    } else {
                        maybe.put(ip, could);
                    }
                }
            }
            // the Nexus you walked in from is on the same server
            if (server != null && recent && prevIp != null && !prevIp.isEmpty() && !known.containsKey(prevIp)) learn(prevIp, server);
        }
        return server == null ? "" : server;
    }
}
