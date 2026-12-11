package whitebag;

import packets.Packet;
import packets.data.ObjectData;
import packets.data.StatData;
import packets.incoming.CreateSuccessPacket;
import packets.incoming.UpdatePacket;
import packets.outgoing.HelloPacket;
import packets.packetcapture.ConnectionRouter;

import java.util.ArrayDeque;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Supplier;

/**
 * Sends each game connection's packets to the right account.
 * <ul>
 *   <li>A connection is identified by the account id on your own character, which the server sends when you
 *       load into an area (or straight away by its login token, if that account has been seen before).</li>
 *   <li>Until then its packets go to the first account that isn't taken yet, so with one game open nothing waits.
 *       If every account is taken, the packets are held and replayed once the connection is identified.</li>
 * </ul>
 */
final class AccountRouter implements ConnectionRouter.Handler, ConnectionRouter.Closed {
    private static final int ACCOUNT_ID_STAT = 38, NAME_STAT = 31, MAX_HELD = 4000;

    private static final class Conn {
        Account account;
        boolean confirmed;
        int myId = -1;
        String token;
        /** The game's account id for this connection, once known. */
        String key;
        final ArrayDeque<Packet> held = new ArrayDeque<>();
        /** Times your own character turned up without an account id, and its name. */
        int misses, packets;
        String name;
        boolean warned, usedFallback;
        /** The game server's address. */
        String ip = "";
        /** This connection has loaded an area (its MapInfo came). */
        boolean mapped;
    }

    private final List<Account> accounts;
    private final Supplier<Account> newAccount;
    private final Map<Integer, Conn> conns = new HashMap<>();
    private final Map<String, Account> byKey = new HashMap<>();
    private final Map<String, Account> byToken = new HashMap<>();
    private final Map<String, String> keyByToken = new HashMap<>();
    /**
     * 2.34.25: the one connection each account listens to, the one that most recently loaded an area. When you change
     * area, the old connection can still send a few messages after the new one starts; those got mixed with the new
     * area's: a bag's colour from the old area and its items from the new one, and the old area's name.
     */
    private final Map<Account, Conn> owner = new HashMap<>();
    /** The account the game was last confirmed on: when the game doesn't say whose account it is, it's still yours. */
    private Account lastAccount;
    /** Told (on the packet thread) when the game is now being played on an account, so its pages can be shown. */
    static volatile java.util.function.Consumer<Account> onPlaying = a -> {
    };
    /** Where to say what happened (the pup diary); set by the app. */
    static volatile java.util.function.Consumer<String> log = s -> System.out.println(s);
    /** The account ids the pup has saved data for; set by the app (for when the game doesn't send yours). */
    static volatile Supplier<java.util.Set<String>> knownKeys = java.util.HashSet::new;

    /**
     * @param accounts   the app's account list (the first one exists from the start, unclaimed)
     * @param newAccount makes, registers and shows another account
     */
    AccountRouter(List<Account> accounts, Supplier<Account> newAccount) {
        this.accounts = accounts;
        this.newAccount = newAccount;
    }

    /** Forget connections (the sniffer restarts its connection numbers when it restarts). */
    synchronized void reset() {
        conns.clear();
    }

    @Override
    public synchronized void packet(int connectionId, Packet p) {
        Conn c = conns.computeIfAbsent(connectionId, k -> new Conn());
        String connIp = ConnectionRouter.ipOf(connectionId);
        if (!connIp.isEmpty()) c.ip = connIp;

        if (p instanceof HelloPacket) {
            c.token = ((HelloPacket) p).accessToken;
            if (c.token != null) c.key = keyByToken.get(c.token);
            Account a = c.token == null ? null : byToken.get(c.token);
            if (a != null) bind(c, a, true);
        } else if (p instanceof CreateSuccessPacket) {
            c.myId = ((CreateSuccessPacket) p).objectId;
        } else if (p instanceof UpdatePacket && !c.confirmed) {
            UpdatePacket u = (UpdatePacket) p;
            if (c.myId != -1) identify(c, u);
        } else if (p instanceof packets.incoming.NewTickPacket && c.myId != -1 && !c.confirmed) {
            packets.incoming.NewTickPacket nt = (packets.incoming.NewTickPacket) p;
            if (nt.status != null) for (packets.data.ObjectStatusData s : nt.status)
                if (s != null && s.objectId == c.myId) found(c, s.stats);
        }

        if (!c.confirmed && ++c.packets == 3000 && !c.usedFallback) {
            c.usedFallback = true;
            java.util.Set<String> known = knownKeys.get();
            String acc = lastAccount != null && lastAccount.claimed() ? lastAccount.key() : known.size() == 1 ? known.iterator().next() : null;
            if (acc != null) {
                log.accept("*sniffs* couldn't spot your account in the game's messages, so I'm using the account I already know. Your badges and stats carry on as normal.");
                c.key = acc;
                Account a = accountFor(acc, c);
                if (c.name != null) a.setLabel(c.name);
                bind(c, a, true);
            } else {
                log.accept("*tilts head* I can see your game but can't tell which account it is (" + (c.myId == -1 ? "no character id" : "no account id")
                        + ", " + known.size() + " saved accounts). Load into the game once more and I'll try again.");
            }
        }
        if (c.account == null) {
            Account free = freeAccount(c);
            if (free != null) bind(c, free, false); // with one game open, go straight to the first account
        }
        if (c.account != null && p instanceof packets.incoming.MapInfoPacket) {
            c.mapped = true;
            owner.put(c.account, c);
        }
        if (c.account != null && !listening(c)) return; // another connection has this account now
        if (c.account != null) {
            if (c.key != null) c.account.playing = c.key;
            if (!c.ip.isEmpty()) c.account.serverIp = c.ip;
            c.account.bus.emit(p);
        } else {
            c.held.add(p);
            while (c.held.size() > MAX_HELD) c.held.poll();
        }
    }

    /** What each connection knows (for the diary, when an account can't be recognised). */
    synchronized String describe() {
        StringBuilder sb = new StringBuilder();
        for (Map.Entry<Integer, Conn> e : conns.entrySet()) {
            Conn c = e.getValue();
            sb.append(sb.length() > 0 ? "; " : "").append("connection ").append(e.getKey()).append(": ")
                    .append(c.myId == -1 ? "no character id" : "character id seen")
                    .append(c.token == null ? ", no login" : ", login seen")
                    .append(c.key == null ? ", no account id" : ", account id seen")
                    .append(c.confirmed ? ", linked" : ", not linked")
                    .append(c.account == null ? ", no page" : ", page " + (c.account.index + 1) + (c.account.claimed() ? " (known)" : " (unknown)"))
                    .append(", ").append(c.packets).append(" messages, ").append(c.misses).append(" without id");
        }
        return sb.length() == 0 ? "no game connections" : sb.toString();
    }

    @Override
    public synchronized void closed(int connectionId) {
        Conn gone = conns.remove(connectionId);
        if (gone != null) owner.values().removeIf(o -> o == gone);
    }

    /**
     * True if this connection's packets go to its account: it's the account's connection, or it hasn't loaded an area
     * yet (its login), or the connection that had the account has closed.
     */
    private boolean listening(Conn c) {
        Conn o = owner.get(c.account);
        return o == null || o == c || !c.mapped || !conns.containsValue(o);
    }

    /** Finds your own character in the update and reads its account id. */
    private void identify(Conn c, UpdatePacket u) {
        if (u.newObjects == null) return;
        for (ObjectData o : u.newObjects) {
            if (o.status == null || o.status.objectId != c.myId || o.status.stats == null) continue;
            found(c, o.status.stats);
            return;
        }
    }

    /** Your own character's stats: its account id ties the connection to an account. */
    private void found(Conn c, StatData[] stats) {
        if (stats == null || c.confirmed) return;
        String acc = null, name = null;
        for (StatData s : stats) {
            if (s.statTypeNum == ACCOUNT_ID_STAT && s.stringStatValue != null && !s.stringStatValue.isEmpty()) acc = s.stringStatValue;
            if (s.statTypeNum == NAME_STAT && s.stringStatValue != null && !s.stringStatValue.isEmpty()) name = DpsTracker.cleanName(s.stringStatValue);
        }
        if (name != null) c.name = name;
        if (acc == null) {
            // the game didn't say whose account this is: after a few tries, use the account the pup already knows
            if (++c.misses < 3) return;
            java.util.Set<String> known = knownKeys.get();
            if (lastAccount != null && lastAccount.claimed()) acc = lastAccount.key();
            else if (known.size() == 1) acc = known.iterator().next();
            if (acc == null) {
                if (!c.warned) {
                    c.warned = true;
                    StringBuilder nums = new StringBuilder();
                    for (StatData s : stats) if (s.stringStatValue != null && !s.stringStatValue.isEmpty()) nums.append(nums.length() > 0 ? "," : "").append(s.statTypeNum);
                    log.accept("*tilts head* the game didn't send your account ID" + (c.name == null ? "" : " for " + c.name)
                            + ", so I can't tell which account this is yet (text stats: " + nums + ").");
                }
                return;
            }
            if (!c.warned) {
                c.warned = true;
                log.accept("*sniffs* the game didn't send your account ID" + (c.name == null ? "" : " for " + c.name)
                        + ", so I'm using the account I already know. Your badges and stats carry on as normal.");
            }
        }
        c.key = acc;
        if (c.token != null) keyByToken.put(c.token, acc);
        if (c.account != null) c.account.playing = acc;
        Account a = accountFor(acc, c);
        if (c.name != null) a.setLabel(c.name);
        if (c.token != null) byToken.put(c.token, a);
        bind(c, a, true);
    }

    private Account accountFor(String key, Conn asking) {
        Account a = byKey.get(key);
        if (a != null) return a;
        // an account nobody has claimed, and no other connection is using
        for (Account x : accounts) {
            if (!x.claimed() && !usedByOther(x, asking)) {
                a = x;
                break;
            }
        }
        if (a == null) a = newAccount.get();
        a.claim(key);
        byKey.put(key, a);
        return a;
    }

    /** An unclaimed account no other connection is using yet. */
    private Account freeAccount(Conn asking) {
        for (Account x : accounts) if (!x.claimed() && !usedByOther(x, asking)) return x;
        return null;
    }

    private boolean usedByOther(Account a, Conn asking) {
        for (Conn o : conns.values()) if (o != asking && o.account == a) return true;
        return false;
    }

    private void bind(Conn c, Account a, boolean confirmed) {
        c.confirmed = c.confirmed || confirmed;
        if (confirmed && lastAccount != a) {
            lastAccount = a;
            onPlaying.accept(a); // the pup shows the account you're playing (only one game can run at a time)
        }
        if (c.account == a) return;
        c.account = a;
        if (!c.ip.isEmpty()) a.serverIp = c.ip;
        while (!c.held.isEmpty()) { // replay what arrived before we knew the account
            Packet p = c.held.poll();
            if (p instanceof packets.incoming.MapInfoPacket) {
                c.mapped = true;
                owner.put(a, c); // this connection loaded an area: it has the account now
            }
            a.bus.emit(p);
        }
    }
}
