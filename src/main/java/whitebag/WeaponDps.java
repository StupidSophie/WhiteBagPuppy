package whitebag;

import org.w3c.dom.Element;
import org.w3c.dom.Node;

import java.util.ArrayList;
import java.util.List;

/**
 * A weapon's theoretical damage per second, worked out from the game's item data:
 * shots per second = (1.5 + 6.5 × DEX / 75) × rate of fire; each shot rolls min..max-1, times
 * (ATT + 25) × 0.02 × the exaltation damage bonus, then loses the target's DEF (never below 10% of the shot).
 * Weapon damage/fire-rate enchantments and supported unconditional poison and bleeding effects are included when game data is known.
 */
final class WeaponDps {
    /** The weapon slot types: sword, dagger, bow, wand, staff, katana. */
    static final int[] WEAPON_SLOTS = {1, 2, 3, 8, 17, 24};

    static final class Shot {
        final int min, max;
        final boolean armorPiercing;

        Shot(int min, int max, boolean armorPiercing) {
            this.min = min;
            this.max = max;
            this.armorPiercing = armorPiercing;
        }
    }

    final int id, slotType, projectiles;
    final double rateOfFire;
    final List<Shot> shots;
    final List<WeaponProcXml.Proc> procs;
    final List<WeaponProcXml.Burst> bursts;

    private WeaponDps(int id, int slotType, double rateOfFire, int projectiles, List<Shot> shots,
                      List<WeaponProcXml.Proc> procs, List<WeaponProcXml.Burst> bursts) {
        this.id = id;
        this.slotType = slotType;
        this.rateOfFire = rateOfFire;
        this.projectiles = projectiles;
        this.shots = shots;
        this.procs = procs;
        this.bursts = bursts;
    }

    static boolean isWeaponSlot(int slot) {
        for (int s : WEAPON_SLOTS) if (s == slot) return true;
        return false;
    }

    /** This item as a weapon, or null if it isn't one (or the game files aren't read yet). */
    static WeaponDps of(int id) {
        ItemXml.Info info = id > 0 ? ItemXml.of(id) : null;
        if (info == null || !isWeaponSlot(info.slotType)) return null;
        Element o = info.element();
        if (o == null) return null;
        double rof = num(text(o, "RateOfFire"), 1);
        int count = (int) num(text(o, "NumProjectiles"), 1);
        List<Shot> shots = new ArrayList<>();
        for (Node n = o.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element) || !"Projectile".equals(n.getNodeName())) continue;
            Element p = (Element) n;
            int min = (int) num(text(p, "MinDamage"), -1), max = (int) num(text(p, "MaxDamage"), -1);
            if (min < 0 || max < 0) {
                int d = (int) num(text(p, "Damage"), -1);
                if (d < 0) continue;
                min = max = d;
            }
            boolean ap = child(p, "ArmorPiercing") != null;
            shots.add(new Shot(min, max, ap));
        }
        if (shots.isEmpty()) return null;
        WeaponProcXml.Parsed parsed = WeaponProcXml.fromXml(info.xml, ItemXml::objectXml);
        return new WeaponDps(id, info.slotType, rof, Math.max(1, count), shots, parsed.procs, parsed.bursts);
    }

    /** Shots per second at this DEX. */
    double shotsPerSecond(int dex) {
        return shotsPerSecond(dex, 1.0f);
    }

    double shotsPerSecond(int dex, float enchantRate) {
        return (1.5 + 6.5 * (Math.max(0, dex) / 75.0)) * rateOfFire * enchantRate;
    }

    /** The damage multiplier from ATT and the exaltation damage bonus (per thousand, from the game). */
    static double attackMultiplier(int att, int exaltBonus) {
        return attackMultiplier(att, exaltBonus, 0);
    }

    /** Includes the same Weak / Damaging conditions used by the live tracker. */
    static double attackMultiplier(int att, int exaltBonus, int condition) {
        return DpsDamage.attackMultiplier(att, exaltBonus, condition);
    }

    /** Expected damage of one projectile of this kind against this DEF. */
    static double avgHit(Shot s, double mult, int def) {
        int lo = s.min, hi = s.max > s.min ? s.max - 1 : s.min;
        double sum = 0;
        for (int d = lo; d <= hi; d++) {
            int shot = (int) (d * mult);
            int floor = shot * 2 / 20;
            sum += s.armorPiercing ? shot : Math.max(floor, shot - Math.max(0, def));
        }
        return sum / (hi - lo + 1);
    }

    /** Damage per second against an enemy with this DEF, if every projectile hits. */
    double dps(int att, int dex, int exaltBonus, int def) {
        return dps(att, dex, exaltBonus, 0, def);
    }

    double dps(int att, int dex, int exaltBonus, int condition, int def) {
        return dps(att, dex, exaltBonus, condition, 1.0f, def);
    }

    /** Includes Exaltation Mastery and the equipped weapon's verified enchantment effects. */
    double dps(int att, int dex, int exaltBonus, int condition, float masteryMultiplier, int def) {
        return dps(att, dex, exaltBonus, condition, masteryMultiplier, new EnchantXml.Bonus(), 0, def);
    }

    double dps(int att, int dex, int exaltBonus, int condition, float masteryMultiplier, int wisdom, int def) {
        return dps(att, dex, exaltBonus, condition, masteryMultiplier, new EnchantXml.Bonus(), wisdom, def);
    }

    double dps(int att, int dex, int exaltBonus, int condition, float masteryMultiplier,
               EnchantXml.Bonus enchant, int def) {
        return dps(att, dex, exaltBonus, condition, masteryMultiplier, enchant, 0, def);
    }

    /** Includes supported unconditional poison and projectile bleeding effects; both are armor-piercing. */
    double dps(int att, int dex, int exaltBonus, int condition, float masteryMultiplier,
               EnchantXml.Bonus enchant, int wisdom, int def) {
        return dps(att, dex, exaltBonus, condition, masteryMultiplier, enchant, wisdom, def,
                stat -> ("ATT".equals(stat) || "ATTACK".equals(stat)) ? att
                        : ("WIS".equals(stat) || "WISDOM".equals(stat)) ? wisdom : 0);
    }

    double dps(int att, int dex, int exaltBonus, int condition, float masteryMultiplier,
               EnchantXml.Bonus enchant, int wisdom, int def,
               java.util.function.ToIntFunction<String> scalingStatValue) {
        double mult = attackMultiplier(att, exaltBonus, condition);
        double perVolley = 0;
        for (int i = 0; i < shots.size(); i++) {
            Shot s = shots.get(i);
            int min = EnchantXml.scaleDamage(s.min, enchant.min(i), masteryMultiplier);
            int max = EnchantXml.scaleDamage(s.max, enchant.max(i), masteryMultiplier);
            perVolley += avgHit(new Shot(min, max, s.armorPiercing), mult, def) * projectiles;
        }
        double rate = shotsPerSecond(dex, enchant.rate());
        double procDps = 0;
        for (WeaponProcXml.Proc proc : procs) procDps += proc.dps(withAttWis(scalingStatValue, att, wisdom), rate);
        for (WeaponProcXml.Burst burst : bursts) {
            int statValue = scalingStatValue.applyAsInt(burst.scalingStat);
            if (!burst.scalingStat.isEmpty() && statValue < 0) continue;
            procDps += burst.dps(mult, masteryMultiplier, rate, def, statValue);
        }
        return perVolley * rate + procDps;
    }

    /** ATT and WIS from the numbers given; every other scaling stat (DEX, DEF, VIT, SPD, MAXMP...) from the lookup, like the bursts. */
    static java.util.function.ToIntFunction<String> withAttWis(java.util.function.ToIntFunction<String> lookup, int att, int wisdom) {
        return stat -> ("ATT".equals(stat) || "ATTACK".equals(stat)) ? att
                : ("WIS".equals(stat) || "WISDOM".equals(stat)) ? wisdom : lookup.applyAsInt(stat);
    }

    /** A concise note for the supported proc contribution on the equipped weapon. */
    String procText(int att, int exaltBonus, int condition, int wisdom, int dex,
                    float masteryMultiplier, EnchantXml.Bonus enchant, int def) {
        return procText(att, exaltBonus, condition, wisdom, dex, masteryMultiplier, enchant, def,
                stat -> ("ATT".equals(stat) || "ATTACK".equals(stat)) ? att
                        : ("WIS".equals(stat) || "WISDOM".equals(stat)) ? wisdom : 0);
    }

    String procText(int att, int exaltBonus, int condition, int wisdom, int dex,
                    float masteryMultiplier, EnchantXml.Bonus enchant, int def,
                    java.util.function.ToIntFunction<String> scalingStatValue) {
        double rate = shotsPerSecond(dex, enchant.rate());
        double poison = 0, bleeding = 0, projectile = 0;
        java.util.function.ToIntFunction<String> stats = withAttWis(scalingStatValue, att, wisdom);
        for (WeaponProcXml.Proc proc : procs) {
            if (proc.bleeding) bleeding += proc.dps(stats, rate);
            else poison += proc.dps(stats, rate);
        }
        for (WeaponProcXml.Burst burst : bursts) {
            int statValue = scalingStatValue.applyAsInt(burst.scalingStat);
            if (!burst.scalingStat.isEmpty() && statValue < 0) continue;
            projectile += burst.dps(attackMultiplier(att, exaltBonus, condition),
                    masteryMultiplier, rate, def, statValue);
        }
        StringBuilder out = new StringBuilder();
        if (poison > 0) out.append(String.format(java.util.Locale.ROOT, "Poison proc +%.1f DPS", poison));
        if (bleeding > 0) {
            if (out.length() > 0) out.append(" · ");
            out.append(String.format(java.util.Locale.ROOT, "Bleeding +%.1f DPS", bleeding));
        }
        if (projectile > 0) {
            if (out.length() > 0) out.append(" · ");
            out.append(String.format(java.util.Locale.ROOT, "Extra projectiles +%.1f DPS", projectile));
        }
        return out.toString();
    }

    /** "45-70 ×2" for the first kind of shot (plus "+1 more kind" when there are others). */
    String damageText() {
        Shot s = shots.get(0);
        String d = s.min == s.max ? String.valueOf(s.min) : s.min + "–" + s.max;
        return d + (projectiles > 1 ? " ×" + projectiles : "") + (s.armorPiercing ? " (armor piercing)" : "")
                + (shots.size() > 1 ? "  +" + (shots.size() - 1) + " more shot" + (shots.size() > 2 ? "s" : "") : "");
    }

    private static Element child(Element parent, String tag) {
        for (Node n = parent.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (n instanceof Element && tag.equals(n.getNodeName())) return (Element) n;
        }
        return null;
    }

    private static String text(Element parent, String tag) {
        Element c = child(parent, tag);
        return c == null ? "" : c.getTextContent().trim();
    }

    private static double num(String s, double fallback) {
        try {
            return s.isEmpty() ? fallback : Double.parseDouble(s);
        } catch (NumberFormatException e) {
            return fallback;
        }
    }
}
