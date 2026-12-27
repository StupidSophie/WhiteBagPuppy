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

    /**
     * Exaltation Mastery weapon-damage multiplier from the eight raw class progress values.
     * Each stat is converted using the game's tier thresholds; mastery is the minimum
     * tier across all eight stats, capped at level 4 (2.5% per level, up to 10%).
     * Missing or incomplete data is neutral rather than guessed.
     */
    static float masteryMultiplier(int[] progress) {
        if (progress == null || progress.length < 8) return 1.0f;
        int level = 5;
        for (int i = 0; i < 8; i++) {
            int raw = Math.max(0, progress[i]);
            int statLevel = raw >= 75 ? 5 : raw >= 50 ? 4 : raw >= 30 ? 3
                    : raw >= 15 ? 2 : raw >= 5 ? 1 : 0;
            level = Math.min(level, statLevel);
        }
        return 1.0f + Math.min(4, level) * 0.025f;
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
