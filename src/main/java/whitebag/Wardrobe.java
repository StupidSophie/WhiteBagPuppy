package whitebag;

import java.util.EnumMap;
import java.util.Map;

/** Which badge unlocks each of the pup's hats and outfits, and what the pup is wearing. */
final class Wardrobe {
    private Wardrobe() {
    }

    /** Hat -> the badge that unlocks it (none: always there). */
    static final Map<PixelPup.Hat, String> HATS = new EnumMap<>(PixelPup.Hat.class);
    static final Map<PixelPup.Outfit, String> OUTFITS = new EnumMap<>(PixelPup.Outfit.class);
    /** Fur colours, and the colours for the collar and outfits -> the badge that unlocks them (none: always there). */
    static final Map<PixelPup.Fur, String> FURS = new EnumMap<>(PixelPup.Fur.class);
    static final Map<PixelPup.Colour, String> COLOURS = new EnumMap<>(PixelPup.Colour.class);

    static {
        HATS.put(PixelPup.Hat.NONE, null);
        HATS.put(PixelPup.Hat.WITCH, null);
        HATS.put(PixelPup.Hat.SANTA, null);
        HATS.put(PixelPup.Hat.PARTY, "runs10");
        HATS.put(PixelPup.Hat.BOW, "bellyrubs");
        HATS.put(PixelPup.Hat.FLOWERS, "walkies");
        HATS.put(PixelPup.Hat.TOPHAT, "fame10k");
        HATS.put(PixelPup.Hat.VIKING, "boss500");
        HATS.put(PixelPup.Hat.HALO, "blessed");
        HATS.put(PixelPup.Hat.CROWN, "dungeonmaster");
        HATS.put(PixelPup.Hat.NIGHTCAP, null);
        HATS.put(PixelPup.Hat.HEART_BAND, null);   // seasonal: February
        HATS.put(PixelPup.Hat.BUNNY_EARS, null);   // seasonal: April
        HATS.put(PixelPup.Hat.CAT_EARS, "pets1");
        HATS.put(PixelPup.Hat.BEANIE, "time50");
        HATS.put(PixelPup.Hat.CHEF, "trades25");
        HATS.put(PixelPup.Hat.PIRATE, "runs250");
        HATS.put(PixelPup.Hat.WIZARD, "practice1000");
        HATS.put(PixelPup.Hat.ANTLERS, "festive");
        HATS.put(PixelPup.Hat.TIARA, "fame50k");
        OUTFITS.put(PixelPup.Outfit.NONE, null);
        OUTFITS.put(PixelPup.Outfit.BOWTIE, "white10");
        OUTFITS.put(PixelPup.Outfit.BANDANA, "fetch");
        OUTFITS.put(PixelPup.Outfit.SCARF, "loyal");
        OUTFITS.put(PixelPup.Outfit.CAPE, "solo");
        OUTFITS.put(PixelPup.Outfit.GOLD_COLLAR, "white100");
        OUTFITS.put(PixelPup.Outfit.ROYAL_CAPE, "mythic");
        OUTFITS.put(PixelPup.Outfit.PYJAMAS, null);
        OUTFITS.put(PixelPup.Outfit.HOODIE, "days7");
        OUTFITS.put(PixelPup.Outfit.BELL_COLLAR, "partners5");
        OUTFITS.put(PixelPup.Outfit.PEARLS, "legendary10");
        OUTFITS.put(PixelPup.Outfit.TUTU, "sweetheart");
        OUTFITS.put(PixelPup.Outfit.SWEATER, "days60");
        OUTFITS.put(PixelPup.Outfit.ARMOR, "boss1000");
        OUTFITS.put(PixelPup.Outfit.RAINBOW_SCARF, "doublerainbow");
        FURS.put(PixelPup.Fur.WHITE, null);
        FURS.put(PixelPup.Fur.CREAM, null);
        FURS.put(PixelPup.Fur.GREY, null);
        FURS.put(PixelPup.Fur.CHOCOLATE, null);
        FURS.put(PixelPup.Fur.GOLDEN, "gold25");        // Golden Retriever
        FURS.put(PixelPup.Fur.GINGER, "orange100");     // Tangerine Dream
        FURS.put(PixelPup.Fur.CHARCOAL, "midnight");    // Midnight Walkies
        FURS.put(PixelPup.Fur.LAVENDER, "divine");      // Divine Intervention
        FURS.put(PixelPup.Fur.PINK, "spoiled");         // Spoiled Rotten
        FURS.put(PixelPup.Fur.MINT, "sniffer");         // Sniffer Dog
        COLOURS.put(PixelPup.Colour.RED, null);
        COLOURS.put(PixelPup.Colour.PINK, null);
        COLOURS.put(PixelPup.Colour.BLUE, null);
        COLOURS.put(PixelPup.Colour.BLACK, null);
        COLOURS.put(PixelPup.Colour.WHITE, null);
        COLOURS.put(PixelPup.Colour.TEAL, "cyan1");      // Cyan Sighting
        COLOURS.put(PixelPup.Colour.GREEN, "egg10");     // Egg Hunt
        COLOURS.put(PixelPup.Colour.YELLOW, "earlybird"); // Early Bird
        COLOURS.put(PixelPup.Colour.ORANGE, "orange10"); // Orange You Glad
        COLOURS.put(PixelPup.Colour.PURPLE, "legendary"); // Ooh, Shiny
    }

    static boolean has(PixelPup.Fur f) {
        String b = FURS.get(f);
        return b == null || Badges.anyUnlocked(b);
    }

    static boolean has(PixelPup.Colour c) {
        String b = COLOURS.get(c);
        return b == null || Badges.anyUnlocked(b);
    }

    static boolean has(PixelPup.Hat h) {
        String b = HATS.get(h);
        return b == null || Badges.anyUnlocked(b);
    }

    static boolean has(PixelPup.Outfit o) {
        String b = OUTFITS.get(o);
        return b == null || Badges.anyUnlocked(b);
    }

    /** "the Crown" / "the Hero cape" this badge unlocks, or null. */
    static String unlockedBy(String badgeId) {
        for (Map.Entry<PixelPup.Hat, String> e : HATS.entrySet()) if (badgeId.equals(e.getValue())) return e.getKey().label;
        for (Map.Entry<PixelPup.Outfit, String> e : OUTFITS.entrySet()) if (badgeId.equals(e.getValue())) return e.getKey().label;
        for (Map.Entry<PixelPup.Fur, String> e : FURS.entrySet()) if (badgeId.equals(e.getValue())) return e.getKey().label + " fur";
        for (Map.Entry<PixelPup.Colour, String> e : COLOURS.entrySet())
            if (badgeId.equals(e.getValue())) return e.getKey().label.toLowerCase(java.util.Locale.ROOT) + " for the collar and outfits";
        return null;
    }

    static int total() {
        return HATS.size() + OUTFITS.size() + FURS.size() + COLOURS.size();
    }

    static int owned() {
        int n = 0;
        for (PixelPup.Hat h : HATS.keySet()) if (has(h)) n++;
        for (PixelPup.Outfit o : OUTFITS.keySet()) if (has(o)) n++;
        for (PixelPup.Fur f : FURS.keySet()) if (has(f)) n++;
        for (PixelPup.Colour c : COLOURS.keySet()) if (has(c)) n++;
        return n;
    }

    /** Saves what the pup wears (set by the main window: key, value). */
    static volatile java.util.function.BiConsumer<String, String> save = (k, v) -> { };

    /** Reads what the pup wears from the settings ("pup.hat" is SEASONAL or a hat; "pup.outfit" an outfit). */
    static void load(java.util.Properties settings) {
        String h = settings.getProperty("pup.hat", "SEASONAL");
        try {
            PixelPup.wornHat = h.equals("SEASONAL") ? null : PixelPup.Hat.valueOf(h);
        } catch (IllegalArgumentException e) {
            PixelPup.wornHat = null;
        }
        PixelPup.outfitPicked = settings.getProperty("pup.outfit") != null;
        try {
            PixelPup.wornOutfit = PixelPup.Outfit.valueOf(settings.getProperty("pup.outfit", "NONE"));
        } catch (IllegalArgumentException e) {
            PixelPup.wornOutfit = PixelPup.Outfit.NONE;
        }
        try {
            PixelPup.wornFur = PixelPup.Fur.valueOf(settings.getProperty("pup.fur", "WHITE"));
        } catch (IllegalArgumentException e) {
            PixelPup.wornFur = PixelPup.Fur.WHITE;
        }
        PixelPup.collarColour = colour(settings.getProperty("pup.collar"));
        PixelPup.outfitColours.clear();
        for (PixelPup.Outfit o : PixelPup.Outfit.values()) {
            PixelPup.Colour c = colour(settings.getProperty("pup.colour." + o.name()));
            if (c != null) PixelPup.outfitColours.put(o, c);
        }
    }

    private static PixelPup.Colour colour(String s) {
        if (s == null || s.isEmpty()) return null;
        try {
            return PixelPup.Colour.valueOf(s);
        } catch (IllegalArgumentException e) {
            return null;
        }
    }

    static void wear(PixelPup.Fur f) {
        PixelPup.wornFur = f == null ? PixelPup.Fur.WHITE : f;
        save.accept("pup.fur", PixelPup.wornFur.name());
    }

    /** The collar's colour (null: the usual pink). */
    static void collar(PixelPup.Colour c) {
        PixelPup.collarColour = c;
        save.accept("pup.collar", c == null ? "" : c.name());
    }

    /** An outfit's colour (null: its usual one); each outfit keeps its own. */
    static void colour(PixelPup.Outfit o, PixelPup.Colour c) {
        if (c == null) PixelPup.outfitColours.remove(o);
        else PixelPup.outfitColours.put(o, c);
        save.accept("pup.colour." + o.name(), c == null ? "" : c.name());
    }

    static void wear(PixelPup.Hat h) {
        PixelPup.wornHat = h;
        save.accept("pup.hat", h == null ? "SEASONAL" : h.name());
    }

    static void wear(PixelPup.Outfit o) {
        PixelPup.wornOutfit = o;
        PixelPup.outfitPicked = true;
        save.accept("pup.outfit", o.name());
    }
}
