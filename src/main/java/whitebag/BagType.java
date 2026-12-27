package whitebag;

/**
 * Loot bag object types. IDs match Puppy's LootBags enum.
 */
public enum BagType {
    WHITE(1292, "White", "⚪", 0xF5F5F5, true),
    BOOSTED_WHITE(1296, "Boosted White", "⚪", 0xF5F5F5, true),
    RED(1708, "Red", "🔴", 0xE53935, false),
    BOOSTED_RED(1728, "Boosted Red", "🔴", 0xE53935, false),
    ORANGE(1295, "Orange", "🟠", 0xFB8C00, false),
    BOOSTED_ORANGE(1727, "Boosted Orange", "🟠", 0xFB8C00, false),
    GOLD(1294, "Gold", "🟡", 0xFDD835, false),
    BOOSTED_GOLD(1724, "Boosted Gold", "🟡", 0xFDD835, false),
    EGG(1288, "Egg Basket", "🥚", 0xF8BBD0, false),
    BOOSTED_EGG(1723, "Boosted Egg Basket", "🥚", 0xF8BBD0, false),
    BLUE(1291, "Blue", "🔵", 0x1E88E5, false),
    BOOSTED_BLUE(1726, "Boosted Blue", "🔵", 0x1E88E5, false),
    // the cyan bag (RealmShark calls it "Teal")
    CYAN(1289, "Cyan", "🩵", 0x26C6DA, false),
    BOOSTED_CYAN(1725, "Boosted Cyan", "🩵", 0x26C6DA, false);

    public final int objectType;
    public final String displayName;
    public final String emoji;
    public final int color;
    public final boolean defaultOn;

    BagType(int objectType, String displayName, String emoji, int color, boolean defaultOn) {
        this.objectType = objectType;
        this.displayName = displayName;
        this.emoji = emoji;
        this.color = color;
        this.defaultOn = defaultOn;
    }

    public String settingKey() {
        return "notify." + name().toLowerCase();
    }

    /** Setting for whether this bag's built-in sound plays. */
    public String soundKey() {
        return "sound." + name().toLowerCase();
    }

    /**
     * 2.34.66: bags the pup doesn't post or log (brown, pink, purple, soulbound and their boosted ones; IDs as in
     * RealmHound's LootBagType), but still looks inside for a Divine item, an enchant you want, or a shiny. Not bag
     * types of their own, so nothing else in the pup ever meets them.
     */
    private static final java.util.Map<Integer, String> QUIET = new java.util.HashMap<>();

    static {
        QUIET.put(1280, "Brown");
        QUIET.put(1709, "Boosted Brown");
        QUIET.put(1286, "Pink");
        QUIET.put(1710, "Boosted Pink");
        QUIET.put(1287, "Purple");
        QUIET.put(1722, "Boosted Purple");
        QUIET.put(1283, "Soulbound");
    }

    /** The quiet bag's name (like "Purple"), or null if it isn't one. */
    static String quietName(int objectType) {
        return QUIET.get(objectType);
    }

    public static BagType byObjectType(int objectType) {
        for (BagType b : values()) if (b.objectType == objectType) return b;
        return null;
    }

    /** The game object to draw this bag with. */
    public int spriteType() {
        return objectType;
    }
}
