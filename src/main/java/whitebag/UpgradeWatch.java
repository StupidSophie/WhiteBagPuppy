package whitebag;

import packets.data.StatData;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;

/**
 * Watches your character's slots (equipment, inventory, backpack) for an item going up in rarity where it sits:
 * the same item in the same slot, with more enchantment slots than before. Used by the UPE contest to add the
 * difference when you upgrade an item you already scored. A different item arriving in a slot (a trade, a pick-up)
 * is never an upgrade.
 *
 * <p>2.34.18: an upgrade is only reported once it has held for {@link #SETTLE_MS}, because the game can send a slot's
 * new rarity data a tick before the new item itself (which looked like the old item upgrading). It also isn't one
 * when the item's enchantments changed (a different copy) or when another copy of the same item went down by as much
 * at the same moment (two copies swapping places). After a gap in the packets it starts over ({@link #forget()}),
 * since changes made during the gap were never seen.
 */
final class UpgradeWatch {
    /** One upgrade: the item, its slot, and its rarity before and after. */
    static final class Upgrade {
        final int item, slot;
        final Enchant from, to;

        Upgrade(int item, int slot, Enchant from, Enchant to) {
            this.item = item;
            this.slot = slot;
            this.from = from;
            this.to = to;
        }
    }

    static final int SLOTS = 20;
    /** How long an upgrade must hold (same item, same slot, still that rarity) before it counts. */
    static final long SETTLE_MS = 2500;
    private static final int UNIQUE_DATA = 80;
    private final int[] items = new int[SLOTS];
    private final Enchant[] rarity = new Enchant[SLOTS];
    /** Each slot's raw rarity data entry, to tell an upgrade (its enchantments kept) from a different copy. */
    private final String[] entry = new String[SLOTS];
    private final List<Pending> pending = new ArrayList<>();
    private int charId = -1;

    private static final class Pending {
        final Upgrade up;
        final long due;

        Pending(Upgrade up, long due) {
            this.up = up;
            this.due = due;
        }
    }

    UpgradeWatch() {
        Arrays.fill(items, -2);
    }

    /** The stat for a slot: equipment and inventory 8-19, backpack 131-138. -1 if it isn't a slot stat. */
    static int slotOf(int statTypeNum) {
        if (statTypeNum >= 8 && statTypeNum <= 19) return statTypeNum - 8;
        if (statTypeNum >= 131 && statTypeNum <= 138) return 12 + statTypeNum - 131;
        return -1;
    }

    /** A new character: start over (the old one's slots mean nothing now). */
    synchronized void character(int charId) {
        if (charId == this.charId) return;
        this.charId = charId;
        Arrays.fill(items, -2);
        Arrays.fill(rarity, null);
        Arrays.fill(entry, null);
        pending.clear();
    }

    /**
     * Forgets what's in each slot, keeping the character: after a gap in the packets (the capture restarting, the PC
     * sleeping) changes were missed, so the old picture can't be compared with new data. It fills in again as slots
     * change, and fully on the next area.
     */
    synchronized void forget() {
        Arrays.fill(items, -2);
        Arrays.fill(rarity, null);
        Arrays.fill(entry, null);
        pending.clear();
    }

    /** Takes one stats update for your character; returns any upgrades that have now held long enough. */
    synchronized List<Upgrade> update(StatData[] stats) {
        return update(stats, System.currentTimeMillis());
    }

    synchronized List<Upgrade> update(StatData[] stats, long now) {
        if (stats == null) return due(now);
        int[] before = items.clone();
        String unique = null;
        for (StatData s : stats) {
            if (s == null) continue;
            int slot = slotOf(s.statTypeNum);
            if (slot >= 0) items[slot] = s.statValue;
            else if (s.statTypeNum == UNIQUE_DATA && s.stringStatValue != null) unique = s.stringStatValue;
        }
        if (unique == null) {
            // an item moved without new rarity data: forget that slot's rarity so it isn't compared wrongly later
            for (int i = 0; i < SLOTS; i++) {
                if (items[i] != before[i]) {
                    rarity[i] = null;
                    entry[i] = null;
                }
            }
            return due(now);
        }
        String[] parts = unique.split(",", -1);
        List<Upgrade> ups = new ArrayList<>();
        List<Upgrade> downs = new ArrayList<>();
        for (int i = 0; i < SLOTS; i++) {
            String part = i < parts.length ? parts[i] : "";
            Enchant now2 = Enchant.of(part);
            Enchant was = rarity[i];
            boolean sameItem = items[i] > 0 && items[i] == before[i];
            if (sameItem && was != null) {
                if (now2.ordinal() > was.ordinal() && keepsEnchants(entry[i], part)) ups.add(new Upgrade(items[i], i, was, now2));
                else if (now2.ordinal() < was.ordinal()) downs.add(new Upgrade(items[i], i, was, now2));
            }
            rarity[i] = items[i] > 0 ? now2 : null;
            entry[i] = items[i] > 0 ? part : null;
        }
        for (Upgrade u : ups) {
            boolean swapped = false;
            for (Upgrade d : downs) {
                if (d.item == u.item && d.from == u.to && d.to == u.from) {
                    swapped = true;
                    break;
                }
            }
            if (!swapped) pending.add(new Pending(u, now + SETTLE_MS));
        }
        return due(now);
    }

    /** Upgrades that have held long enough (call it every tick too, so they come even when nothing else changes). */
    synchronized List<Upgrade> due(long now) {
        if (pending.isEmpty()) return java.util.Collections.emptyList();
        List<Upgrade> out = new ArrayList<>();
        for (Iterator<Pending> it = pending.iterator(); it.hasNext(); ) {
            Pending p = it.next();
            Upgrade u = p.up;
            boolean holds = items[u.slot] == u.item && rarity[u.slot] != null && rarity[u.slot].ordinal() >= u.to.ordinal();
            if (!holds) {
                it.remove(); // the item moved on, or the data was for whatever came next: not an upgrade
            } else if (now >= p.due) {
                it.remove();
                out.add(u);
            }
        }
        return out;
    }

    /**
     * True if the new data keeps every enchantment the old had, in its place: an upgrade adds slots, it doesn't swap
     * the enchantments (that's another copy of the item). Unreadable data is given the benefit of the doubt.
     */
    static boolean keepsEnchants(String oldEntry, String newEntry) {
        List<Integer> a = Enchant.slots(oldEntry), b = Enchant.slots(newEntry);
        if (a == null || b == null) return true;
        for (int k = 0; k < a.size(); k++) {
            int id = a.get(k);
            if (id < 0) continue; // an empty slot can be filled
            if (k >= b.size() || b.get(k) != id) return false;
        }
        return true;
    }
}
