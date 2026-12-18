package whitebag;

import packets.Packet;
import packets.PacketType;
import packets.data.ObjectData;
import packets.data.ObjectStatusData;
import packets.data.StatData;
import packets.data.enums.StatType;
import packets.incoming.NewTickPacket;
import packets.incoming.UpdatePacket;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;

/**
 * Proc cooldowns (one per account): spots when your Protective Matrix armour or Amulet of Restoration procs, from the
 * status effects the game puts on you, and keeps the cooldown so {@link ProcOverlay} can show it.
 *
 * <ul>
 *   <li>Protective Matrix (all of them, Neo and shiny too): below 50% HP you get Invulnerable and Dazed together.</li>
 *   <li>Amulet of Restoration (Soul Concentration): below 20% HP you get Invulnerable (and 120 HP back).</li>
 * </ul>
 * Each version is its own item in the game, so the sprite and the cooldown come from the item you wear. The cooldown
 * is read from the game files (the longest one the item lists), with the known numbers as a fallback. Cooldowns are
 * kept per character and item family (the game shares the cooldown between versions), and saved, so they survive
 * the pup restarting. The pup only sees procs that happen while it's running.
 */
final class ProcWatch {

    enum Family {
        MATRIX("Protective Matrix", 180, 0.50),
        AMULET("Amulet of Restoration", 1800, 0.20);

        final String nameHas;
        final int fallbackSeconds;
        final double belowHp;

        Family(String nameHas, int fallbackSeconds, double belowHp) {
            this.nameHas = nameHas;
            this.fallbackSeconds = fallbackSeconds;
            this.belowHp = belowHp;
        }
    }

    /** One item on the overlay. */
    static final class Row {
        final int itemId;
        final Family family;
        final String name;
        final long procAt, until, totalMs;

        Row(int itemId, Family family, String name, long procAt, long until, long totalMs) {
            this.itemId = itemId;
            this.family = family;
            this.name = name;
            this.procAt = procAt;
            this.until = until;
            this.totalMs = totalMs;
        }

        long leftMs(long now) {
            return Math.max(0, until - now);
        }

        boolean ready(long now) {
            return leftMs(now) == 0;
        }

        /** How much of the cooldown is still to go, 1 (just procced) to 0 (ready). */
        double leftFraction(long now) {
            return totalMs <= 0 ? 0 : Math.min(1, leftMs(now) / (double) totalMs);
        }
    }

    /** Where cooldowns are kept (the settings file), so they survive a restart. */
    interface Store {
        long until(String key);

        long procAt(String key);

        void put(String key, long procAt, long until);
    }

    static final int DAZED = 0x20, INVULNERABLE = 0x1000000;
    private static final int CONDITION_STAT = 29;
    private static final StatType[] GEAR = {StatType.INVENTORY_0_STAT, StatType.INVENTORY_1_STAT, StatType.INVENTORY_2_STAT, StatType.INVENTORY_3_STAT};

    /** Clock, swappable for tests. */
    static java.util.function.LongSupplier clock = System::currentTimeMillis;

    /** Where cooldowns are kept: the settings file once the window sets it up, memory until then. */
    static volatile Store store = new MemoryStore();
    private final java.util.function.Supplier<String> character;
    /** Names items (swappable for tests). */
    java.util.function.IntFunction<String> names = ProcWatch::itemName;
    /** Cooldown in seconds for an item (swappable for tests). */
    java.util.function.ToIntBiFunction<Integer, Family> cooldowns = ProcWatch::cooldownSeconds;

    private int myId = -1, hp = -1, maxHp = -1, cond = -1;
    private final int[] gear = {-1, -1, -1, -1};
    /** Recent HP readings {time, hp, maxHp}: the amulet heals as it procs, so the low point can be a tick earlier. */
    private final ArrayDeque<long[]> recentHp = new ArrayDeque<>();
    private volatile long lastSeen;

    ProcWatch(java.util.function.Supplier<String> character) {
        this.character = character;
    }

    /** Keeps cooldowns in memory only (tests, and before the settings are read). */
    static final class MemoryStore implements Store {
        private final java.util.Map<String, long[]> m = new java.util.concurrent.ConcurrentHashMap<>();

        public long until(String key) {
            long[] v = m.get(key);
            return v == null ? 0 : v[1];
        }

        public long procAt(String key) {
            long[] v = m.get(key);
            return v == null ? 0 : v[0];
        }

        public void put(String key, long procAt, long until) {
            m.put(key, new long[]{procAt, until});
        }
    }

    /** Keeps cooldowns in the settings file ("proc.cd.&lt;account&gt;.&lt;character&gt;.&lt;FAMILY&gt;" = "proc time,ready time"). */
    static Store settingsStore(java.util.Properties settings, Runnable save) {
        return new Store() {
            private long[] get(String key) {
                String v = settings.getProperty("proc.cd." + key);
                if (v == null) return null;
                try {
                    String[] p = v.split(",", 2);
                    return new long[]{Long.parseLong(p[0].trim()), Long.parseLong(p[1].trim())};
                } catch (Exception e) {
                    return null;
                }
            }

            public long until(String key) {
                long[] v = get(key);
                return v == null ? 0 : v[1];
            }

            public long procAt(String key) {
                long[] v = get(key);
                return v == null ? 0 : v[0];
            }

            public void put(String key, long procAt, long until) {
                long now = clock.getAsLong();
                // tidy: forget cooldowns that ran out more than a day ago
                for (String k : settings.stringPropertyNames()) {
                    if (!k.startsWith("proc.cd.")) continue;
                    long[] v = get(k.substring(8));
                    if (v == null || now - v[1] > 86_400_000L) settings.remove(k);
                }
                settings.setProperty("proc.cd." + key, procAt + "," + until);
                save.run();
            }
        };
    }

    void register(Bus bus) {
        bus.register(PacketType.CREATE_SUCCESS, p -> {
            synchronized (this) {
                myId = ((packets.incoming.CreateSuccessPacket) p).objectId;
                resetReadings();
            }
        });
        bus.register(PacketType.MAPINFO, p -> {
            synchronized (this) {
                myId = -1;
                resetReadings();
            }
        });
        bus.register(PacketType.UPDATE, this::onUpdate);
        bus.register(PacketType.NEWTICK, this::onNewTick);
    }

    private void resetReadings() {
        hp = maxHp = cond = -1;
        recentHp.clear();
    }

    void onUpdate(Packet packet) {
        UpdatePacket p = (UpdatePacket) packet;
        if (p.newObjects == null) return;
        for (ObjectData o : p.newObjects) {
            if (o.status == null) continue;
            synchronized (this) {
                if (o.status.objectId != myId || myId == -1) continue;
                // the first look at you on a map is the starting point, never a proc
                cond = -1;
                read(o.status.stats, false);
            }
        }
    }

    void onNewTick(Packet packet) {
        NewTickPacket p = (NewTickPacket) packet;
        if (p.status == null) return;
        for (ObjectStatusData s : p.status) {
            synchronized (this) {
                if (s.objectId != myId || myId == -1) continue;
                read(s.stats, true);
            }
        }
    }

    /** Your own stats from the game: gear, HP and status effects; a proc when they say so. */
    synchronized void read(StatData[] stats, boolean canProc) {
        if (stats == null) return;
        long now = clock.getAsLong();
        lastSeen = now;
        int newCond = cond;
        boolean hpChanged = false;
        for (StatData d : stats) {
            for (int k = 0; k < 4; k++) if (d.statType == GEAR[k]) gear[k] = d.statValue;
            if (d.statTypeNum == 0) { maxHp = d.statValue; hpChanged = true; }
            if (d.statTypeNum == 1) { hp = d.statValue; hpChanged = true; }
            if (d.statTypeNum == CONDITION_STAT) newCond = d.statValue;
        }
        if (hpChanged && hp >= 0 && maxHp > 0) {
            recentHp.addLast(new long[]{now, hp, maxHp});
            while (recentHp.size() > 40 || (!recentHp.isEmpty() && now - recentHp.peekFirst()[0] > 2000)) recentHp.removeFirst();
        }
        int before = cond;
        cond = newCond;
        if (!canProc || before < 0 || newCond < 0) return;
        boolean invulnNow = (newCond & INVULNERABLE) != 0 && (before & INVULNERABLE) == 0;
        if (!invulnNow) return;
        boolean dazed = (newCond & DAZED) != 0;
        double low = lowestFraction(now);
        // Protective Matrix: Invulnerable and Dazed together, below half HP
        if (dazed && low <= Family.MATRIX.belowHp + 0.05) {
            if (start(Family.MATRIX, now)) return;
        }
        // Amulet of Restoration: Invulnerable below 20% HP (it heals 120 at once, so allow for that)
        double healed = maxHp > 0 ? 120.0 / maxHp : 0;
        if (low <= Family.AMULET.belowHp + healed + 0.05) start(Family.AMULET, now);
    }

    /** The lowest your HP has been in the last two seconds, as a fraction (1 when not known). */
    private double lowestFraction(long now) {
        double low = 1;
        for (long[] r : recentHp) if (now - r[0] <= 2000 && r[2] > 0) low = Math.min(low, r[1] / (double) r[2]);
        return low;
    }

    /** Starts the cooldown when you wear an item of this family and it was ready; true if it did. */
    private boolean start(Family f, long now) {
        int id = worn(f);
        if (id <= 0) return false;
        String key = key(f);
        if (key == null || store.until(key) > now) return false;
        int secs = Math.max(1, cooldowns.applyAsInt(id, f));
        store.put(key, now, now + secs * 1000L);
        return true;
    }

    /** The item of this family you have on, or -1. */
    private int worn(Family f) {
        for (int id : gear) if (id > 0 && familyOf(names.apply(id)) == f) return id;
        return -1;
    }

    private String key(Family f) {
        String c = character.get();
        return c == null || c.isEmpty() ? null : c + "." + f.name();
    }

    /** When this account last heard about you (the overlay follows the account you're playing). */
    long lastSeen() {
        return lastSeen;
    }

    /** What to show: each proc item you wear, with its cooldown. */
    synchronized List<Row> rows() {
        List<Row> out = new ArrayList<>();
        for (Family f : Family.values()) {
            int id = worn(f);
            if (id <= 0) continue;
            String key = key(f);
            long until = key == null ? 0 : store.until(key);
            long at = key == null ? 0 : store.procAt(key);
            out.add(new Row(id, f, names.apply(id), at, until, until > at ? until - at : 0));
        }
        return out;
    }

    // ------------------------------------------------------------------ items

    /** Which proc family an item is in, by its name ("Neo Heavy Protective Matrix (Shiny)" is a Matrix), or null. */
    static Family familyOf(String name) {
        if (name == null) return null;
        for (Family f : Family.values()) if (name.contains(f.nameHas)) return f;
        return null;
    }

    private static String itemName(int id) {
        try {
            String n = ItemInfo.of(id).name;
            if (n != null && !n.isEmpty() && !n.startsWith("Item #")) return n;
        } catch (Throwable ignored) {
        }
        try {
            ItemXml.Info x = ItemXml.of(id);
            if (x != null && x.display != null && !x.display.isEmpty()) return x.display;
            if (x != null && x.element != null) return x.element.getAttribute("id");
        } catch (Throwable ignored) {
        }
        return "";
    }

    /** The item's cooldown in seconds from the game files (its longest one), or the known number for its family. */
    static int cooldownSeconds(Integer id, Family f) {
        try {
            ItemXml.Info x = ItemXml.of(id);
            if (x != null && x.element != null) {
                int s = longestCooldown(x.element);
                if (s > 0) return s;
            }
        } catch (Throwable ignored) {
        }
        return f.fallbackSeconds;
    }

    /** The longest "cooldown" an item's game data lists, in seconds (0 if none looks right). */
    static int longestCooldown(org.w3c.dom.Element item) {
        double best = 0;
        org.w3c.dom.NodeList all = item.getElementsByTagName("*");
        for (int i = -1; i < all.getLength(); i++) {
            org.w3c.dom.Element e = i < 0 ? item : (org.w3c.dom.Element) all.item(i);
            org.w3c.dom.NamedNodeMap attrs = e.getAttributes();
            for (int a = 0; a < attrs.getLength(); a++) {
                org.w3c.dom.Node n = attrs.item(a);
                if (n.getNodeName().equalsIgnoreCase("cooldown")) best = Math.max(best, seconds(n.getNodeValue()));
            }
            if (i >= 0 && e.getTagName().equalsIgnoreCase("Cooldown") && e.getElementsByTagName("*").getLength() == 0)
                best = Math.max(best, seconds(e.getTextContent()));
        }
        return (int) Math.round(best);
    }

    /** A cooldown value as seconds; a number too big to be seconds is taken as milliseconds. */
    private static double seconds(String v) {
        try {
            double d = Double.parseDouble(v.trim());
            if (d > 7200 && d / 1000 <= 7200) d /= 1000;
            return d >= 5 && d <= 7200 ? d : 0;
        } catch (Exception e) {
            return 0;
        }
    }
}
