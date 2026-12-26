package whitebag;

import packets.data.StatData;

import java.util.ArrayList;
import java.util.List;

/**
 * One loot bag seen in game, with the items it holds.
 */
public class BagDrop {
    /** Inventory stat types 8..15 are the 8 slots of a loot bag. */
    private static final int FIRST_SLOT_STAT = 8;
    private static final int SLOTS = 8;

    public final int objectId;
    public final BagType type;
    public final String bagName;
    public final String emoji;
    public final int color;
    /** The map it dropped in: "" when the pup didn't see you arrive, unless guessed from its items (see mapGuessed). */
    public volatile String mapName;
    /** True if mapName was worked out from the items (the pup didn't see you arrive there). */
    public volatile boolean mapGuessed;
    public final String playerName;
    /** When the bag was seen, in Unix seconds. */
    public final long droppedAt = System.currentTimeMillis() / 1000L;
    private final int bagObjectType;
    private final int[] slots = new int[SLOTS];
    boolean sent = false;
    /** A picture of the game window when the bag dropped (JPEG), if screenshots are on. */
    volatile byte[] gameShot;
    /** Optional extra line for the post, e.g. the drought tracker's celebration. */
    /** Who looted it (your class, object type) and which enemy dropped it, for Loot History. */
    volatile int charClass = -1;
    volatile int charId = -1;
    /** Whether the character that looted it is seasonal: 1 yes, 0 no, -1 not known. */
    volatile int seasonal = -1;
    volatile String enemy = "";
    volatile String note;
    /** 2.34.63: "Loot Bonus III on Doom Bow" when an item has an enchant from your enchant alerts, else null. */
    volatile String enchantAlert;
    /** Extra lines under the note (Loot Puppy's contest points), or null. */
    volatile String detail;
    /** Collection items in this bag you'd never looted before (names), worked out when the bag is logged. */
    volatile java.util.List<String> newToCollection = java.util.Collections.emptyList();

    BagDrop(int objectId, BagType type, String mapName, String playerName) {
        this.objectId = objectId;
        this.type = type;
        this.bagName = type.displayName;
        this.bagObjectType = type.spriteType();
        this.emoji = type.emoji;
        this.color = type.color;
        this.mapName = mapName;
        this.playerName = playerName;
        for (int i = 0; i < SLOTS; i++) slots[i] = -1;
    }

    /**
     * Applies inventory stats from an update or new tick packet.
     */
    private static final int UNIQUE_DATA_STAT = 80;
    private final Enchant[] enchants = {Enchant.NONE, Enchant.NONE, Enchant.NONE, Enchant.NONE,
            Enchant.NONE, Enchant.NONE, Enchant.NONE, Enchant.NONE};
    /** Each slot's raw enchantment data, for the enchants themselves (enchant alerts). */
    private final String[] uniqueData = new String[SLOTS];

    void applyStats(StatData[] stats) {
        if (stats == null) return;
        for (StatData s : stats) {
            int slot = s.statTypeNum - FIRST_SLOT_STAT;
            if (slot >= 0 && slot < SLOTS) slots[slot] = s.statValue;
            else if (s.statTypeNum == UNIQUE_DATA_STAT && s.stringStatValue != null) {
                // one entry per bag slot: the item's enchantment slots, which set its rarity
                String[] parts = s.stringStatValue.split(",", -1);
                for (int i = 0; i < SLOTS; i++) {
                    enchants[i] = i < parts.length ? Enchant.of(parts[i]) : Enchant.NONE;
                    uniqueData[i] = i < parts.length ? parts[i] : null;
                }
                noteEnchantData(s.stringStatValue);
            }
        }
    }

    /** A quiet bag's name ("Purple"): one only looked inside for Divine items, enchant alerts and shinies; else null. */
    volatile String quiet;

    /** The bag's name as shown: a quiet bag's own, else the bag type's. */
    String shownName() {
        return quiet != null ? quiet : bagName;
    }

    /** Items whose rarity code couldn't be read (shown in the diary once, so a missed Divine never goes unseen). */
    volatile String unreadable = "";

    /**
     * 2.34.66: with "Save debug files" on, keeps each bag's raw rarity codes (just the codes and item numbers) in
     * enchant-debug.txt; and notes any code that can't be read.
     */
    private void noteEnchantData(String raw) {
        StringBuilder bad = new StringBuilder();
        String[] parts = raw.split(",", -1);
        for (int i = 0; i < Math.min(SLOTS, parts.length); i++) {
            if (slots[i] > 0 && !parts[i].trim().isEmpty() && Enchant.unlockedSlots(parts[i]) < 0) {
                if (bad.length() > 0) bad.append(", ");
                bad.append(ItemInfo.of(slots[i]).name);
            }
        }
        unreadable = bad.toString();
        if (!DebugFiles.on) return;
        StringBuilder line = new StringBuilder(new java.text.SimpleDateFormat("d MMM HH:mm:ss", java.util.Locale.ROOT).format(new java.util.Date()));
        line.append("  bag ").append(quiet != null ? quiet.toUpperCase(java.util.Locale.ROOT).replace(' ', '_') : type.name()).append(" items");
        for (int id : slots) line.append(' ').append(id);
        line.append("  codes ").append(raw);
        for (int i = 0; i < Math.min(SLOTS, parts.length); i++) if (slots[i] > 0) line.append("  [").append(i).append("]=").append(Enchant.of(parts[i]));
        try {
            java.nio.file.Files.write(java.nio.file.Paths.get("enchant-debug.txt"), java.util.Collections.singletonList(line.toString()),
                    java.nio.charset.StandardCharsets.UTF_8, java.nio.file.StandardOpenOption.CREATE, java.nio.file.StandardOpenOption.APPEND);
        } catch (Exception ignored) {
        }
    }

    /** The bag's object type, used to draw its icon. */
    public int bagObjectType() {
        return bagObjectType;
    }

    /** Items from an overflow bag (the spill-over when a bag gets more than 8 items), shown with this one. */
    private final List<Integer> extra = new ArrayList<>();
    private final List<Enchant> extraEnchants = new ArrayList<>();
    private final List<String> extraData = new ArrayList<>();
    /** Where the bag landed, or NaN if unknown. */
    double x = Double.NaN, y = Double.NaN;
    /** When the bag appeared, in milliseconds. */
    final long seenMs = System.currentTimeMillis();

    /** How many items are in the bag itself (not counting overflow). */
    int filledSlots() {
        int n = 0;
        for (int id : slots) if (id > 0) n++;
        return n;
    }

    /** Takes in the items of this bag's overflow bag. */
    void absorb(BagDrop other) {
        for (int i = 0; i < SLOTS; i++) {
            if (other.slots[i] > 0) {
                extra.add(other.slots[i]);
                extraEnchants.add(other.enchants[i]);
                extraData.add(other.uniqueData[i]);
            }
        }
        extra.addAll(other.extra);
        extraEnchants.addAll(other.extraEnchants);
        extraData.addAll(other.extraData);
    }

    /** A copy with the same items, for a second post (the UPE contest's) with its own note. */
    BagDrop copy() {
        BagDrop c = new BagDrop(objectId, type, mapName, playerName);
        System.arraycopy(slots, 0, c.slots, 0, SLOTS);
        System.arraycopy(enchants, 0, c.enchants, 0, SLOTS);
        System.arraycopy(uniqueData, 0, c.uniqueData, 0, SLOTS);
        c.extra.addAll(extra);
        c.extraEnchants.addAll(extraEnchants);
        c.extraData.addAll(extraData);
        c.enchantAlert = enchantAlert;
        c.x = x;
        c.y = y;
        return c;
    }

    public List<ItemInfo> items() {
        List<ItemInfo> items = new ArrayList<>();
        for (int i = 0; i < SLOTS; i++) {
            if (slots[i] > 0) items.add(ItemInfo.of(slots[i]).withEnchant(enchants[i])); // -1 is an empty slot
        }
        for (int i = 0; i < extra.size(); i++) items.add(ItemInfo.of(extra.get(i)).withEnchant(extraEnchants.get(i)));
        return items;
    }

    /** Each item's enchantment types (empty when it has none), in the same order as {@link #items()}. */
    List<List<Integer>> itemEnchants() {
        List<List<Integer>> out = new ArrayList<>();
        for (int i = 0; i < SLOTS; i++) if (slots[i] > 0) out.add(enchantTypes(uniqueData[i]));
        for (int i = 0; i < extra.size(); i++) out.add(enchantTypes(i < extraData.size() ? extraData.get(i) : null));
        return out;
    }

    /** 2.34.80: each item's slots in order (an enchantment's number, or -1 for an empty slot); empty if not known. */
    List<List<Integer>> itemSlots() {
        List<List<Integer>> out = new ArrayList<>();
        for (int i = 0; i < SLOTS; i++) if (slots[i] > 0) out.add(slotsOf(uniqueData[i]));
        for (int i = 0; i < extra.size(); i++) out.add(slotsOf(i < extraData.size() ? extraData.get(i) : null));
        return out;
    }

    private static List<Integer> slotsOf(String entry) {
        List<Integer> sl = Enchant.slots(entry);
        List<Integer> out = new ArrayList<>();
        if (sl != null) for (int id : sl) if (id >= -1) out.add(id);
        return out;
    }

    private static List<Integer> enchantTypes(String entry) {
        List<Integer> sl = Enchant.slots(entry);
        List<Integer> out = new ArrayList<>();
        if (sl != null) for (int id : sl) if (id >= 0) out.add(id);
        return out;
    }

    public List<String> itemNames() {
        List<String> names = new ArrayList<>();
        List<ItemInfo> items = items();
        List<String> data = itemData();
        for (int i = 0; i < items.size(); i++) {
            // 2.34.67: a key shows its dungeon modifiers ("Shatters Key (grade B: Weakboss III, Loot Boost)")
            String key = i < data.size() ? DungeonMods.keyText(Enchant.read(data.get(i))) : "";
            names.add(key.isEmpty() ? items.get(i).name : items.get(i).name + " (" + key + ")");
        }
        return names;
    }

    /** Each item's code, in the same order as {@link #items()} (null where there's none). */
    List<String> itemData() {
        List<String> out = new ArrayList<>();
        for (int i = 0; i < SLOTS; i++) if (slots[i] > 0) out.add(uniqueData[i]);
        for (int i = 0; i < extra.size(); i++) out.add(i < extraData.size() ? extraData.get(i) : null);
        return out;
    }
}
