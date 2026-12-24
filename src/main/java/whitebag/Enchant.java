package whitebag;

import java.awt.Color;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Base64;

/**
 * An item's equipment rarity (Uncommon, Rare, Legendary, Divine), which is how many enchantment slots it rolled.
 * <p>
 * The game sends a loot bag's extra item data as one comma-separated string (one entry per bag slot). Each entry is
 * Base64 (see {@link Code} for its records); the slot record has little-endian shorts, one per slot: an enchantment
 * id, -1 for an unlocked empty slot, -2 for a locked slot, and -3 for no slot. The rarity is the number of unlocked
 * slots.
 * (Format as decoded by the RealmShark community fork by DaAwesomePwner, MIT licence.)
 */
enum Enchant {
    NONE("", new Color(0xC9BBC3)),
    UNCOMMON("Uncommon", new Color(0x4FC46A)),
    RARE("Rare", new Color(0x4D9BFF)),
    LEGENDARY("Legendary", new Color(0xB063FF)),
    DIVINE("Divine", new Color(0xF0B10A));

    final String label;
    final Color color;

    Enchant(String label, Color color) {
        this.label = label;
        this.color = color;
    }

    /** The rarity for one slot's data entry; NONE when the item has no slots or the data is missing or unreadable. */
    static Enchant of(String entry) {
        int slots = unlockedSlots(entry);
        return slots >= 1 && slots <= 4 ? values()[slots] : NONE;
    }

    /**
     * The unlocked slots in order: an enchantment type, or -1 for an empty slot. Null if the data is missing
     * or unreadable; empty if the item has no slots.
     */
    static java.util.List<Integer> slots(String entry) {
        if (entry == null) return null;
        java.util.List<Integer> out = new java.util.ArrayList<>();
        if (entry.trim().isEmpty()) return out;
        Code c = read(entry);
        if (c == null) return null;
        if (c.slots == null) return out;   // a code with no slot record (a key, say): no slots
        for (int id : c.slots) if (id >= -1) out.add(id);
        return out;
    }

    /**
     * 2.34.67: everything in an item's code. It's a version byte, then records, each a type byte and its data (as
     * RealmHound reads them): 1 = a key's grade letter and its dungeon modifiers, 2 = the enchantment slots,
     * 3 = unlocked enchantments, 4 = times rerolled, 5 = meters. Before, the pup only read codes that started with
     * a 4-slot record 2.
     */
    static final class Code {
        /** Record 2: each slot (an enchantment, -1 empty, -2 locked, -3 no slot); null if the code has none. */
        java.util.List<Integer> slots;
        /** Record 1: a key's grade ('A'.., or '#') and its modifiers' numbers; 0 and empty if it isn't a key. */
        char grade;
        final java.util.List<Integer> keyMods = new java.util.ArrayList<>();
    }

    /** Reads a code; null if it's missing, broken or cut short. */
    static Code read(String entry) {
        if (entry == null || entry.length() > 4096) return null;
        byte[] b = decode(entry);
        if (b == null || b.length < 2 || b[0] != 0) return null;
        ByteBuffer buf = ByteBuffer.wrap(b, 1, b.length - 1).order(ByteOrder.LITTLE_ENDIAN);
        Code c = new Code();
        try {
            while (buf.hasRemaining()) {
                int type = buf.get() & 0xFF;
                switch (type) {
                    case 1: {
                        int g = buf.get() & 0xFF, n = buf.get() & 0xFF;
                        c.grade = Character.isLetter(g) ? (char) g : '#';
                        for (int i = 0; i < n; i++) c.keyMods.add(buf.getShort() & 0xFFFF);
                        break;
                    }
                    case 2: {
                        int n = buf.get() & 0xFF;
                        java.util.List<Integer> sl = new java.util.ArrayList<>();
                        for (int i = 0; i < n; i++) {
                            short id = buf.getShort();
                            if (id < -3) return null;
                            sl.add((int) id);
                        }
                        c.slots = sl;
                        break;
                    }
                    case 3: {
                        int n = buf.getShort();
                        for (int i = 0; i < Math.max(0, n); i++) buf.getShort();
                        break;
                    }
                    case 4:
                        buf.get();
                        break;
                    case 5: {
                        int n = buf.get() & 0xFF;
                        for (int i = 0; i < n; i++) {
                            buf.get();
                            buf.getShort();
                        }
                        break;
                    }
                    default:
                        // a record the pup doesn't know yet: keep what was read, if it had the slots
                        return c.slots != null || c.grade != 0 ? c : null;
                }
            }
        } catch (java.nio.BufferUnderflowException e) {
            return null;
        }
        return c;
    }

    /**
     * 2.34.66: the entry's bytes, whichever Base64 style it's in: web-safe (- and _) or standard (+ and /), padded or
     * not. Null if it's neither. (Only web-safe was read before, so an item whose code had a + or / in it lost its
     * rarity: a Divine drop with no Divine sound.)
     */
    static byte[] decode(String entry) {
        if (entry == null) return null;
        String t = entry.trim();
        if (t.isEmpty()) return new byte[0];
        try {
            return Base64.getUrlDecoder().decode(t);
        } catch (IllegalArgumentException ignored) {
        }
        try {
            return Base64.getDecoder().decode(t);
        } catch (IllegalArgumentException ignored) {
        }
        try {   // missing padding with the standard alphabet
            String padded = t + "===".substring(0, (4 - t.length() % 4) % 4);
            return Base64.getDecoder().decode(padded);
        } catch (IllegalArgumentException ignored) {
        }
        return null;
    }

    /** Total rolled slot count, including currently locked slots; -1 if the code is unreadable. */
    static int totalSlots(String entry) {
        Code c=read(entry);
        return c==null?-1:c.slots==null?0:c.slots.size();
    }

    /** Unlocked enchantment slots, or -1 if the data is missing or unreadable. */
    static int unlockedSlots(String entry) {
        if (entry == null) return -1;
        if (entry.isEmpty()) return 0;
        java.util.List<Integer> sl = slots(entry);
        return sl == null ? -1 : sl.size();
    }
}
