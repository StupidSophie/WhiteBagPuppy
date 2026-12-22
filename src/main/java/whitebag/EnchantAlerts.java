package whitebag;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * 2.34.63: enchant alerts. You pick enchants you care about ("Loot Bonus, tier III or better", "any unique enchant"),
 * each with its own sound; when a bag drops with an item carrying one, the pup plays that sound, tags the bag in the bag
 * list and (if you like) says so in the Discord post.
 * <p>
 * Saved in the settings as {@code enchant.alerts}: rules split by ";", each "family|min tier|sound|kind", where the
 * family is an enchant's name without its tier ("Loot Bonus") or {@link #ANY_UNIQUE}, min tier 0 means any tier, and
 * kind is which items (0 any, then {@link #KINDS}; rules saved before 2.34.64 have no kind, so any item).
 */
final class EnchantAlerts {
    private EnchantAlerts() {
    }

    /** The rule that matches every enchant that has no tier (the unique and awakened ones). */
    static final String ANY_UNIQUE = "Any unique enchant";
    static final String[] SOUNDS = {"Sparkle", "Chime", "Ding", "Bark", "Fanfare"};
    static final String[] TIERS = {"Any tier", "I or better", "II or better", "III or better", "IV or better", "V or better"};
    /** 2.34.64: which items a rule is for. */
    static final String[] KINDS = {"Any item", "Weapons", "Abilities", "Armor", "Rings"};

    static final class Rule {
        final String family;
        final int minTier;
        final String sound;
        /** 0 any item, 1 weapons, 2 abilities, 3 armor, 4 rings. */
        final int kind;

        Rule(String family, int minTier, String sound) {
            this(family, minTier, sound, 0);
        }

        Rule(String family, int minTier, String sound, int kind) {
            this.family = family;
            this.minTier = Math.max(0, minTier);
            this.sound = sound;
            this.kind = kind < 0 || kind >= KINDS.length ? 0 : kind;
        }
    }

    /**
     * What kind of item a slot type is: 1 weapon, 2 ability, 3 armor, 4 ring, 0 if it can't tell. From each class's
     * four equipment slots in the game files (weapon, ability, armor, ring), so new classes' items work too.
     */
    static int kindOfSlot(int slotType) {
        if (slotType <= 0) return 0;
        try {
            for (int c : ClassMax.classTypes()) {
                int[] s = ClassMax.slots(c);
                if (s == null) continue;
                for (int k = 0; k < Math.min(4, s.length); k++) if (s[k] == slotType) return k + 1;
            }
        } catch (RuntimeException ignored) {
        }
        if (slotType == 9) return 4;                                                   // no game files yet
        if (slotType == 6 || slotType == 7 || slotType == 14) return 3;
        if (slotType == 1 || slotType == 2 || slotType == 3 || slotType == 8 || slotType == 17 || slotType == 24) return 1;
        return 0;
    }

    /** True if the rule wants this item (an item it can't place always counts, so an alert is never missed). */
    static boolean wantsItem(Rule r, int itemKind) {
        return r.kind == 0 || itemKind == 0 || r.kind == itemKind;
    }

    /** What matched in a bag: the enchant's name, the item it's on, and the rule (for its sound). */
    static final class Match {
        final String enchant, item;
        final Rule rule;

        Match(String enchant, String item, Rule rule) {
            this.enchant = enchant;
            this.item = item;
            this.rule = rule;
        }

        /** "Loot Bonus III on Doom Bow" */
        String line() {
            return enchant + " on " + item;
        }
    }

    private static final Pattern TIER = Pattern.compile("^(.*?)\\s+([IVX]+)$");

    /** An enchant's tier from the roman numeral at the end of its name (0 if it has none: a unique enchant). */
    static int tierOf(String name) {
        Matcher m = TIER.matcher(name == null ? "" : name.trim());
        return m.matches() ? roman(m.group(2)) : 0;
    }

    /** An enchant's name without its tier: "Loot Bonus III" is "Loot Bonus". */
    static String familyOf(String name) {
        Matcher m = TIER.matcher(name == null ? "" : name.trim());
        return m.matches() && roman(m.group(2)) > 0 ? m.group(1).trim() : (name == null ? "" : name.trim());
    }

    static int roman(String r) {
        int total = 0, prev = 0;
        for (int i = r.length() - 1; i >= 0; i--) {
            int v = r.charAt(i) == 'I' ? 1 : r.charAt(i) == 'V' ? 5 : r.charAt(i) == 'X' ? 10 : 0;
            if (v == 0) return 0;
            total += v < prev ? -v : v;
            prev = Math.max(prev, v);
        }
        return total;
    }

    /** The enchant families that come in tiers, A to Z, for the picker (from the game files). */
    static List<String> families() {
        TreeSet<String> out = new TreeSet<>(String.CASE_INSENSITIVE_ORDER);
        for (String[] d : EnchantNames.all().values()) {
            if (d != null && d[0] != null && tierOf(d[0]) > 0) out.add(familyOf(d[0]));
        }
        return new ArrayList<>(out);
    }

    static List<Rule> parse(String saved) {
        List<Rule> out = new ArrayList<>();
        if (saved == null) return out;
        for (String part : saved.split(";")) {
            String[] f = part.split("\\|", -1);
            if (f.length < 3 || f[0].trim().isEmpty()) continue;
            int tier;
            try {
                tier = Integer.parseInt(f[1].trim());
            } catch (NumberFormatException e) {
                tier = 0;
            }
            int kind = 0;
            if (f.length > 3) {
                try {
                    kind = Integer.parseInt(f[3].trim());
                } catch (NumberFormatException ignored) {
                }
            }
            out.add(new Rule(f[0].trim(), tier, f[2].trim(), kind));
        }
        return out;
    }

    static String format(List<Rule> rules) {
        StringBuilder b = new StringBuilder();
        for (Rule r : rules) {
            if (b.length() > 0) b.append(';');
            b.append(r.family.replace(";", "").replace("|", "")).append('|').append(r.minTier).append('|').append(r.sound).append('|').append(r.kind);
        }
        return b.toString();
    }

    /** Does this enchant (by name) set off this rule? */
    static boolean matches(Rule r, String enchantName) {
        int tier = tierOf(enchantName);
        if (ANY_UNIQUE.equals(r.family)) return tier == 0;
        return tier > 0 && familyOf(enchantName).equalsIgnoreCase(r.family) && tier >= r.minTier;
    }

    /** The first enchant in the bag that one of the rules wants, or null. Items and enchants are in bag order. */
    static Match match(List<Rule> rules, List<ItemInfo> items, List<List<Integer>> enchants, Map<Integer, String[]> names) {
        return match(rules, items, enchants, names, id -> {
            ItemXml.Info x = ItemXml.of(id);
            return x == null ? 0 : kindOfSlot(x.slotType);
        });
    }

    /** As above, with how to tell an item's kind (by id) given, so it can be tested without game files. */
    static Match match(List<Rule> rules, List<ItemInfo> items, List<List<Integer>> enchants, Map<Integer, String[]> names,
                       java.util.function.IntUnaryOperator kindOf) {
        if (rules.isEmpty()) return null;
        for (int i = 0; i < Math.min(items.size(), enchants.size()); i++) {
            int kind = -1;
            for (int type : enchants.get(i)) {
                String[] d = names.get(type);
                if (d == null || d[0] == null) continue;
                for (Rule r : rules) {
                    if (!matches(r, d[0])) continue;
                    if (r.kind != 0 && kind < 0) kind = kindOf.applyAsInt(items.get(i).id);
                    if (wantsItem(r, Math.max(0, kind))) return new Match(d[0], items.get(i).name, r);
                }
            }
        }
        return null;
    }

    static Match match(List<Rule> rules, BagDrop drop) {
        return match(rules, drop.items(), drop.itemEnchants(), EnchantNames.all());
    }

    /** Plays a rule's sound (sounds/enchant.wav, if you put one there, plays instead of any of them). */
    static void play(String sound) {
        if (Squeak.isMine(sound) && Squeak.playMine(sound)) return;
        String s = sound == null ? "" : sound.toLowerCase(Locale.ROOT);
        if (Squeak.playFileNamed("enchant")) return;
        if (!Squeak.playBuiltIn(s)) Squeak.playBuiltIn("Sparkle");
    }

    static List<Rule> none() {
        return Collections.emptyList();
    }
}
