package whitebag;

import org.w3c.dom.Element;
import org.w3c.dom.Node;

/**
 * Damage-producing weapon procs parsed from the game's item XML. Only unconditional OnPlayerShoot/OnEnemyHit procs are
 * included in steady-state DPS; conditional and unknown effects stay excluded.
 */
final class WeaponProcXml {
    private WeaponProcXml() {}

    /** A proc-created projectile burst with a separately resolved projectile object. */
    static final class Burst {
        final int minDamage, maxDamage, shots;
        final boolean armorPiercing;
        final float chance, cooldown, statMin, statModDamage, statModNumShots;
        final String scalingStat;

        Burst(int minDamage, int maxDamage, int shots, boolean armorPiercing, float chance, float cooldown) {
            this(minDamage, maxDamage, shots, armorPiercing, chance, cooldown, "", 0, 0, 0);
        }

        Burst(int minDamage, int maxDamage, int shots, boolean armorPiercing, float chance, float cooldown,
              String scalingStat, float statMin, float statModDamage, float statModNumShots) {
            this.minDamage = minDamage;
            this.maxDamage = maxDamage;
            this.shots = Math.max(1, shots);
            this.armorPiercing = armorPiercing;
            this.chance = chance;
            this.cooldown = cooldown;
            this.scalingStat = scalingStat == null ? "" : scalingStat;
            this.statMin = statMin;
            this.statModDamage = statModDamage;
            this.statModNumShots = statModNumShots;
        }

        int min(int statValue) {
            return Math.max(0, Math.round(minDamage + statModDamage * Math.max(0, statValue - statMin)));
        }

        int max(int statValue) {
            return Math.max(0, Math.round(maxDamage + statModDamage * Math.max(0, statValue - statMin)));
        }

        int shotCount(int statValue) {
            return Math.max(0, shots + (int) Math.floor(statModNumShots
                    * Math.max(0, statValue - statMin) + 0.000001));
        }

        // Compatibility helpers for the earlier ATT/WIS-only API.
        int min(int attack, int wisdom) { return min(statValue(attack, wisdom)); }
        int max(int attack, int wisdom) { return max(statValue(attack, wisdom)); }
        int shotCount(int attack, int wisdom) { return shotCount(statValue(attack, wisdom)); }

        private int statValue(int attack, int wisdom) {
            if ("ATT".equals(scalingStat) || "ATTACK".equals(scalingStat)) return attack;
            if ("WIS".equals(scalingStat) || "WISDOM".equals(scalingStat)) return wisdom;
            return 0;
        }

        double dps(double attackMultiplier, float masteryMultiplier, double shotsPerSecond, int def) {
            return dps(attackMultiplier, masteryMultiplier, shotsPerSecond, def, 0, 0);
        }

        double dps(double attackMultiplier, float masteryMultiplier, double shotsPerSecond, int def,
                   int attack, int wisdom) {
            return dps(attackMultiplier, masteryMultiplier, shotsPerSecond, def, statValue(attack, wisdom));
        }

        double dps(double attackMultiplier, float masteryMultiplier, double shotsPerSecond, int def,
                   int statValue) {
            double rate = activationRate(chance, cooldown, shotsPerSecond);
            int min = Math.max(0, (int) (min(statValue) * masteryMultiplier));
            int max = Math.max(0, (int) (max(statValue) * masteryMultiplier));
            WeaponDps.Shot shot = new WeaponDps.Shot(min, max, armorPiercing);
            return WeaponDps.avgHit(shot, attackMultiplier, def) * shotCount(statValue) * rate;
        }
    }

    static double activationRate(float chance, float cooldown, double triggerRate) {
        double p = Math.max(0, Math.min(1, chance));
        if (p <= 0 || triggerRate <= 0) return 0;
        if (cooldown <= 0) return triggerRate * p;
        double locked = Math.max(1, Math.ceil(cooldown * triggerRate));
        return triggerRate / (locked + (1.0 - p) / p);
    }

    static final class Proc {
        final String trigger;
        final String scalingStat;
        final float scalingMin, impact, total, duration, statModDamage, statModImpact;
        final float chance, cooldown;
        final boolean bleeding;
        final float bleedDamagePerSecond;

        Proc(String trigger, String scalingStat, float scalingMin, float impact, float total,
             float duration, float statModDamage, float statModImpact, float chance, float cooldown) {
            this(trigger, scalingStat, scalingMin, impact, total, duration, statModDamage,
                    statModImpact, chance, cooldown, false, 0);
        }

        private Proc(String trigger, String scalingStat, float scalingMin, float impact, float total,
                     float duration, float statModDamage, float statModImpact, float chance, float cooldown,
                     boolean bleeding, float bleedDamagePerSecond) {
            this.trigger = trigger;
            this.scalingStat = scalingStat;
            this.scalingMin = scalingMin;
            this.impact = impact;
            this.total = total;
            this.duration = duration;
            this.statModDamage = statModDamage;
            this.statModImpact = statModImpact;
            this.chance = chance;
            this.cooldown = cooldown;
            this.bleeding = bleeding;
            this.bleedDamagePerSecond = bleedDamagePerSecond;
        }

        static Proc bleeding(float damagePerSecond, float duration) {
            return new Proc("OnEnemyHitActivate", "", 0, 0, 0, duration, 0, 0,
                    1, 0, true, damagePerSecond);
        }

        int deliveredDamage(int attack, int wisdom) {
            return deliveredDamage(s -> ("ATT".equals(s) || "ATTACK".equals(s)) ? attack
                    : ("WIS".equals(s) || "WISDOM".equals(s)) ? wisdom : -1);
        }

        /** Any scaling stat the game uses (DEX, DEF, VIT, SPD, MAXMP...); a stat the lookup doesn't know (-1) isn't guessed. */
        int deliveredDamage(java.util.function.ToIntFunction<String> statValue) {
            if (bleeding) return 0;
            int stat;
            if (scalingStat.isEmpty()) stat = 0;
            else {
                stat = statValue.applyAsInt(scalingStat);
                if (stat < 0) return 0; // don't guess at an unsupported scaling stat
            }
            float bonus = Math.max(0, stat - scalingMin);
            int impactDamage = Math.max(0, Math.round(impact + statModImpact / 10.0f * bonus));
            int totalDamage = Math.max(0, Math.round(total + statModDamage / 10.0f * bonus));
            int dot = Math.max(0, totalDamage - impactDamage);
            if (duration <= 0 || dot == 0) return impactDamage + dot;
            // RotMG poison ticks every 0.2s and the final expiry tick does not land.
            int ticks = Math.max(0, (int) Math.floor(duration / 0.2f - 0.0001f));
            int deliveredDot = Math.max(0, Math.round(dot * (0.2f * ticks / duration)));
            return impactDamage + deliveredDot;
        }

        double activationsPerSecond(double shotsPerSecond) {
            double p = Math.max(0, Math.min(1, chance));
            if (p <= 0 || shotsPerSecond <= 0) return 0;
            if (cooldown <= 0) return shotsPerSecond * p;
            double locked = Math.max(1, Math.ceil(cooldown * shotsPerSecond));
            double waiting = (1.0 - p) / p;
            return shotsPerSecond / (locked + waiting);
        }

        double dps(int attack, int wisdom, double shotsPerSecond) {
            if (bleeding) return bleedDamagePerSecond * duration * Math.max(0, shotsPerSecond);
            return deliveredDamage(attack, wisdom) * activationsPerSecond(shotsPerSecond);
        }

        double dps(java.util.function.ToIntFunction<String> statValue, double shotsPerSecond) {
            if (bleeding) return bleedDamagePerSecond * duration * Math.max(0, shotsPerSecond);
            return deliveredDamage(statValue) * activationsPerSecond(shotsPerSecond);
        }

        String label() {
            return bleeding ? "Bleeding" : "Poison";
        }
    }

    static java.util.List<Proc> fromXml(String xml) {
        return fromXml(xml, ItemXml::objectXml).procs;
    }

    static final class Parsed {
        final java.util.List<Proc> procs = new java.util.ArrayList<>();
        final java.util.List<Burst> bursts = new java.util.ArrayList<>();
    }

    static Parsed fromXml(String xml, java.util.function.IntFunction<String> objectLookup) {
        Parsed parsed = new Parsed();
        java.util.List<Proc> out = parsed.procs;
        Element item = ItemXml.parseOne(xml);
        if (item == null) return parsed;
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element e = (Element) n;
            String tag = e.getTagName();
            if (!"OnPlayerShootActivate".equals(tag) && !"OnEnemyHitActivate".equals(tag)) continue;
            parseBulletCreates(e, objectLookup, parsed.bursts);
            if (!"PoisonGrenade".equals(e.getTextContent().trim())) continue;
            // These require a condition or a particular worn item; they are not
            // reliable steady-state contributions, so deliberately omit them.
            if (!e.getAttribute("requiredConditions").trim().isEmpty()
                    || !e.getAttribute("mustWear").trim().isEmpty()) continue;
            String scaling = e.getAttribute("scalingStat").trim().toUpperCase(java.util.Locale.ROOT);
            float chance = number(e, "proc", 1.0f);
            float cooldown = Math.max(0, number(e, "cooldown", 0));
            float duration = Math.max(0, number(e, "duration", 0));
            float impact = number(e, "impactDamage", 0);
            float total = number(e, "totalDamage", 0);
            float statMin = number(e, "statModScalingMin", 0);
            float modDamage = number(e, "statModDamage", 0);
            float modImpact = number(e, "statModImpactDamage", 0);
            if (total <= 0 && impact <= 0) continue;
            out.add(new Proc(tag, scaling, statMin, impact, total, duration, modDamage, modImpact,
                    Math.max(0, Math.min(1, chance)), cooldown));
        }

        // A projectile's Bleeding condition applies a stack per landed shot.
        // Multiple projectile definitions are possible; retain the one with
        // the greatest per-stack damage over its duration, matching the
        // conservative single-target steady-state model.
        float bestBleed = 0, bestDuration = 0, bestTotal = 0;
        org.w3c.dom.NodeList projectiles = item.getElementsByTagName("Projectile");
        for (int i = 0; i < projectiles.getLength(); i++) {
            Node pn = projectiles.item(i);
            if (!(pn instanceof Element)) continue;
            Element projectile = (Element) pn;
            for (Node n = projectile.getFirstChild(); n != null; n = n.getNextSibling()) {
                if (!(n instanceof Element)) continue;
                Element effect = (Element) n;
                if (!"ConditionEffect".equals(effect.getTagName())
                        || !"Bleeding".equals(effect.getTextContent().trim())) continue;
                float duration = Math.max(0, number(effect, "duration", 0));
                float damage = Math.max(0, number(effect,
                        effect.hasAttribute("bleedDamage") ? "bleedDamage" : "amount", 20));
                float total = damage * duration;
                if (duration > 0 && damage > 0 && total > bestTotal) {
                    bestBleed = damage;
                    bestDuration = duration;
                    bestTotal = total;
                }
            }
        }
        if (bestTotal > 0) out.add(Proc.bleeding(bestBleed, bestDuration));
        return parsed;
    }

    private static boolean supportedScalingStat(String stat) {
        switch (stat) {
            case "": case "ATT": case "ATTACK": case "DEX": case "DEXTERITY":
            case "WIS": case "WISDOM": case "DEF": case "DEFENSE":
            case "SPD": case "SPEED": case "VIT": case "VITALITY":
            case "MAXMP": case "MAXMANA": case "MP": case "MAHMP":
            case "MAXHP": case "MAX_HP": case "HP":
                return true;
            default:
                return false;
        }
    }

    private static void parseBulletCreates(Element trigger, java.util.function.IntFunction<String> objectLookup,
                                           java.util.List<Burst> out) {
        if (!trigger.getAttribute("requiredConditions").trim().isEmpty()
                || !trigger.getAttribute("mustWear").trim().isEmpty()) return;
        float chance = Math.max(0, Math.min(1, number(trigger, "proc", 1.0f)));
        float cooldown = Math.max(0, number(trigger, "cooldown", 0));
        org.w3c.dom.NodeList activates = trigger.getElementsByTagName("Activate");
        for (int i = 0; i < activates.getLength(); i++) {
            Node node = activates.item(i);
            if (!(node instanceof Element)) continue;
            Element activate = (Element) node;
            if (!"BulletCreate".equals(activate.getTextContent().trim())) continue;
            // Condition gates and unsupported scaling stats need separate state;
            // never silently treat them as fixed damage.
            if (activate.hasAttribute("requiredConditions") || activate.hasAttribute("mustWear")) continue;
            String scalingStat = activate.getAttribute("scalingStat").trim().toUpperCase(java.util.Locale.ROOT);
            if (!supportedScalingStat(scalingStat)) continue;
            String type = activate.getAttribute("type").trim();
            if (type.isEmpty()) continue;
            int objectId;
            try { objectId = Integer.decode(type); }
            catch (RuntimeException ignored) { continue; }
            String projectileXml = objectLookup.apply(objectId);
            Element projectileObject = ItemXml.parseOne(projectileXml);
            if (projectileObject == null) continue;
            Element projectile = firstChild(projectileObject, "Projectile");
            if (projectile == null) continue;
            // Projectile damage is stored in child elements, not attributes.
            int min = childNumber(projectile, "MinDamage", -1);
            int max = childNumber(projectile, "MaxDamage", -1);
            if (min < 0 || max < 0) {
                int fixed = childNumber(projectile, "Damage", -1);
                if (fixed < 0) continue;
                min = max = fixed;
            }
            boolean ap = firstChild(projectile, "ArmorPiercing") != null;
            int shots = Math.max(1, (int) number(activate, "numShots", 1));
            out.add(new Burst(min, max, shots, ap, chance, cooldown, scalingStat,
                    number(activate, "statModScalingMin", 0), number(activate, "statModDamage", 0),
                    number(activate, "statModNumShots", 0)));
        }
    }

    private static Element firstChild(Element parent, String tag) {
        for (Node n = parent.getFirstChild(); n != null; n = n.getNextSibling())
            if (n instanceof Element && tag.equals(((Element) n).getTagName())) return (Element) n;
        return null;
    }

    private static int childNumber(Element parent, String tag, int fallback) {
        Element child = firstChild(parent, tag);
        if (child == null) return fallback;
        try {
            return (int) Float.parseFloat(child.getTextContent().trim());
        } catch (RuntimeException ignored) {
            return fallback;
        }
    }

    private static float number(Element e, String attr, float fallback) {
        try {
            String value = e.getAttribute(attr).trim();
            return value.isEmpty() ? fallback : Float.parseFloat(value);
        } catch (RuntimeException ignored) {
            return fallback;
        }
    }
}
