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
 *   <li>2.34.70: Coral Juice Refinery, an endless drink with a 15 second cooldown: it starts when you drink from it
 *   (your game says which item you used). Taking a portal doesn't reset this one.</li>
 *   <li>Miniature Alien Generator, a quick slot item you can use again and again, with a 45 second cooldown (its
 *   Cooldown in equip.xml): it works like the refinery, started when you use it and kept through portals.</li>
 * </ul>
 * Each version is its own item in the game, so the sprite and the cooldown come from the item you wear. The cooldown
 * is read from the game files (the longest one the item lists), with the known numbers as a fallback. Cooldowns are
 * kept per character and item family (the game shares the cooldown between versions). The game resets them when you
 * change area or take a portal, and so does this. The pup only sees procs that happen while it's running.
 */
final class ProcWatch {

    enum Family {
        MATRIX("Protective Matrix", 180, 0.50, false),
        AMULET("Amulet of Restoration", 1800, 0.20, false),
        REFINERY("Coral Juice Refinery", 15, 0, true),
        // "Miniature Alien Generator" (the patch notes also called it "Miniaturized")
        ALIEN("Alien Generator", 45, 0, true);

        final String nameHas;
        final int fallbackSeconds;
        final double belowHp;
        /** Started by using the item (not by a status effect), carried anywhere, and kept through portals. */
        final boolean used;

        Family(String nameHas, int fallbackSeconds, double belowHp, boolean used) {
            this.nameHas = nameHas;
            this.fallbackSeconds = fallbackSeconds;
            this.belowHp = belowHp;
            this.used = used;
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

    /** Where cooldowns are kept. */
    interface Store {
        long until(String key);

        long procAt(String key);

        void put(String key, long procAt, long until);
    }

    static final int DAZED = 0x20, INVULNERABLE = 0x1000000;
    private static final int CONDITION_STAT = 29;
    private static final StatType[] GEAR = {StatType.INVENTORY_0_STAT, StatType.INVENTORY_1_STAT, StatType.INVENTORY_2_STAT, StatType.INVENTORY_3_STAT};

    /** Told when an item procs (plays the proc sound, when that's on). */
    static volatile java.util.function.Consumer<Family> onProc = f -> { };
    /**
     * Told when a cooldown runs out by itself (plays the ready sound, when that's on). Never for the reset you get from
     * changing area or taking a portal: that clears the cooldown instead of letting it run out.
     */
    static volatile java.util.function.Consumer<Family> onReady = f -> { };
    /** Cooldown key -> the ready time already told about, so each cooldown is told once. */
    private final java.util.Map<String, Long> toldReady = new java.util.HashMap<>();
    /** Clock, swappable for tests. */
    static java.util.function.LongSupplier clock = System::currentTimeMillis;

    /** Where cooldowns are kept (memory: they reset with the area, so there's nothing worth saving). */
    static volatile Store store = new MemoryStore();
    private final java.util.function.Supplier<String> character;
    /** Names items (swappable for tests). */
    java.util.function.IntFunction<String> names = ProcWatch::itemName;
    /** Cooldown in seconds for an item (swappable for tests). */
    java.util.function.ToIntBiFunction<Integer, Family> cooldowns = ProcWatch::cooldownSeconds;

    private int myId = -1, hp = -1, maxHp = -1, cond = -1;
    private final int[] gear = {-1, -1, -1, -1};
    /** 2.34.70: your inventory and backpack (an item you use, like the refinery, can be anywhere you carry it). */
    private static final StatType[] CARRIED = carriedSlots();
    private final int[] carried = new int[CARRIED.length];

    private static StatType[] carriedSlots() {
        List<StatType> out = new ArrayList<>();
        for (int i = 4; i <= 11; i++) out.add(StatType.valueOf("INVENTORY_" + i + "_STAT"));
        for (int i = 0; i <= 15; i++) out.add(StatType.valueOf("BACKPACK_" + i + "_STAT"));
        return out.toArray(new StatType[0]);
    }
    /** Recent HP readings {time, hp, maxHp}: the amulet heals as it procs, so the low point can be a tick earlier. */
    private final ArrayDeque<long[]> recentHp = new ArrayDeque<>();
    private volatile long lastSeen;

    ProcWatch(java.util.function.Supplier<String> character) {
        this.character = character;
    }

    /** Keeps cooldowns in memory. */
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

    void register(Bus bus) {
        bus.register(PacketType.CREATE_SUCCESS, p -> {
            synchronized (this) {
                myId = ((packets.incoming.CreateSuccessPacket) p).objectId;
                resetReadings();
            }
        });
        bus.register(PacketType.MAPINFO, p -> areaChanged());
        bus.register(PacketType.USEITEM, this::onUseItem);
        bus.register(PacketType.UPDATE, this::onUpdate);
        bus.register(PacketType.NEWTICK, this::onNewTick);
    }

    /** A new area or a portal: the game resets proc cooldowns then, so every item is ready again. */
    synchronized void areaChanged() {
        myId = -1;
        resetReadings();
        for (Family f : Family.values()) {
            if (f.used) continue;   // a drink's cooldown carries on through portals
            String key = key(f);
            if (key != null && store.until(key) > 0) store.put(key, 0, 0);
        }
    }

    /** 2.34.70: you used an item (your game says which): starts its cooldown if it's one the overlay keeps. */
    void onUseItem(Packet packet) {
        packets.outgoing.UseItemPacket p = (packets.outgoing.UseItemPacket) packet;
        if (p.slotObject == null) return;
        used(p.slotObject.objectType);
    }

    /** An item was used: starts the cooldown of its family (only families started by use). */
    synchronized void used(int itemId) {
        if (itemId <= 0) return;
        Family f = familyOf(names.apply(itemId));
        if (f == null || !f.used) return;
        long now = clock.getAsLong();
        lastSeen = now;
        lastUsed.put(f, itemId);
        String key = key(f);
        if (key == null || store.until(key) > now) return;
        int secs = Math.max(1, cooldowns.applyAsInt(itemId, f));
        store.put(key, now, now + secs * 1000L);
        // you pressed it yourself, so no proc sound; the ready sound still comes when it's back
    }

    /** The last item used of each used-family, so it shows even if the pup hasn't seen your inventory yet. */
    private final java.util.Map<Family, Integer> lastUsed = new java.util.EnumMap<>(Family.class);

    private void resetReadings() {
        java.util.Arrays.fill(carried, -1);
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
        // the game sends a tick several times a second in every area, even when nothing about you changed (standing
        // still at full HP sends nothing about you): any tick means you're still playing, so the box stays up
        if (myId != -1) {
            long now = clock.getAsLong();
            lastSeen = now;
            synchronized (this) {
                checkReady(now);   // on every tick, so the ready sound is on time even while you stand still
            }
        }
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
        checkReady(now);
        int newCond = cond;
        boolean hpChanged = false;
        for (StatData d : stats) {
            for (int k = 0; k < 4; k++) if (d.statType == GEAR[k]) gear[k] = d.statValue;
            for (int k = 0; k < CARRIED.length; k++) if (d.statType == CARRIED[k]) carried[k] = d.statValue;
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

    /** A cooldown you're still wearing the item for ran out while you stayed in the area: say so once. */
    private void checkReady(long now) {
        for (Family f : Family.values()) {
            String key = key(f);
            if (key == null) continue;
            long until = store.until(key);
            if (until <= 0 || now < until || Long.valueOf(until).equals(toldReady.get(key))) continue;
            toldReady.put(key, until);
            if (worn(f) <= 0) continue;
            try {
                onReady.accept(f);
            } catch (Throwable ignored) {
            }
        }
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
        try {
            onProc.accept(f);
        } catch (Throwable ignored) {
        }
        return true;
    }

    /** The item of this family you have on (or, for one you use, carry), or -1. */
    private int worn(Family f) {
        for (int id : gear) if (id > 0 && familyOf(names.apply(id)) == f) return id;
        if (f.used) {
            for (int id : carried) if (id > 0 && familyOf(names.apply(id)) == f) return id;
            Integer last = lastUsed.get(f);
            if (last != null) return last;
        }
        return -1;
    }

    private String key(Family f) {
        String c = character.get();
        return c == null || c.isEmpty() ? null : c + "." + f.name();
    }

    /** How long without hearing about you before the overlay hides (the game's closed, or you logged out). */
    static final long QUIET_MS = 8000;

    /** True while the game is still telling the pup about you. */
    static boolean live(long lastSeen, long now) {
        return lastSeen > 0 && now - lastSeen <= QUIET_MS;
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
            if (x != null && x.element() != null) return x.element().getAttribute("id");
        } catch (Throwable ignored) {
        }
        return "";
    }

    /** The item's cooldown in seconds from the game files (its longest one), or the known number for its family. */
    static int cooldownSeconds(Integer id, Family f) {
        try {
            ItemXml.Info x = ItemXml.of(id);
            if (x != null && x.element() != null) {
                int s = longestCooldown(x.element());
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
