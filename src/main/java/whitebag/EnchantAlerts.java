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
 * Saved in the settings as {@code enchant.alerts}: rules split by ";", each "family|min tier|sound", where the family
 * is an enchant's name without its tier ("Loot Bonus") or {@link #ANY_UNIQUE}, and min tier 0 means any tier.
 */
final class EnchantAlerts {
    private EnchantAlerts() {
    }

    /** The rule that matches every enchant that has no tier (the unique and awakened ones). */
    static final String ANY_UNIQUE = "Any unique enchant";
    static final String[] SOUNDS = {"Sparkle", "Chime", "Ding", "Bark", "Fanfare"};
    static final String[] TIERS = {"Any tier", "I or better", "II or better", "III or better", "IV or better", "V or better"};

    static final class Rule {
        final String family;
        final int minTier;
        final String sound;

        Rule(String family, int minTier, String sound) {
            this.family = family;
            this.minTier = Math.max(0, minTier);
            this.sound = sound;
        }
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
            out.add(new Rule(f[0].trim(), tier, f[2].trim()));
        }
        return out;
    }

    static String format(List<Rule> rules) {
        StringBuilder b = new StringBuilder();
        for (Rule r : rules) {
            if (b.length() > 0) b.append(';');
            b.append(r.family.replace(";", "").replace("|", "")).append('|').append(r.minTier).append('|').append(r.sound);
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
        if (rules.isEmpty()) return null;
        for (int i = 0; i < Math.min(items.size(), enchants.size()); i++) {
            for (int type : enchants.get(i)) {
                String[] d = names.get(type);
                if (d == null || d[0] == null) continue;
                for (Rule r : rules) if (matches(r, d[0])) return new Match(d[0], items.get(i).name, r);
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
        switch (s) {
            case "chime": Squeak.playDivine(); break;
            case "ding": Squeak.playPing(); break;
            case "bark": Squeak.play(BagType.WHITE); break;
            case "fanfare": Squeak.playFanfare(); break;
            default: Squeak.playShiny();
        }
    }

    static List<Rule> none() {
        return Collections.emptyList();
    }
}
