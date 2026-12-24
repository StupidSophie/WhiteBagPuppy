package whitebag;

/**
 * Shared damage multipliers used by live combat tracking and the theoretical DPS calculator.
 *
 * ExaltationBonusDamage is represented here as a bonus over the neutral 1000-per-mille value:
 * 0 means no bonus, 100 means +10%. The live packet stat is normalized by DpsTracker before use.
 */
final class DpsDamage {
    static final int WEAK = 0x4;
    static final int DAMAGING = 0x40000;

    private DpsDamage() {
    }

    /** The game's main-weapon multiplier, preserving its float and truncation behaviour. */
    static float attackMultiplier(int attack, int exaltBonus, int condition) {
        if ((condition & WEAK) != 0) return 0.5f;
        float multiplier = (Math.max(0, attack) + 25) * 0.02f;
        if ((condition & DAMAGING) != 0) multiplier *= 1.25f;
        multiplier *= (1000 + exaltBonus) / 1000f;
        return multiplier;
    }

    /** Expected per-projectile hit after the game's minimum-10%-damage defence rule. */
    static int damageWithDefense(int damage, boolean armorPiercing, int defence, int condition, int condition2) {
        if (damage == 0) return 0;
        if (armorPiercing || (condition & 0x4000000) != 0) defence = 0;
        else if ((condition & 0x2000000) != 0) defence = (int) (defence * 1.5);
        if ((condition2 & 0x20000) != 0) defence -= 20;
        int dealt = Math.max((damage * 2) / 20, damage - defence);
        if ((condition & 0x1000000) != 0) dealt = 0;
        if ((condition2 & 0x8) != 0) dealt = (int) (dealt * 0.9);
        if ((condition2 & 0x40) != 0) dealt = (int) (dealt * 1.25);
        return dealt;
    }
}
