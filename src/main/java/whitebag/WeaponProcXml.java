package whitebag;

import org.w3c.dom.Element;
import org.w3c.dom.Node;

/**
 * Damage-producing PoisonGrenade procs attached directly to a weapon in the
 * game's item XML. Only unconditional OnPlayerShoot/OnEnemyHit procs are
 * included in steady-state DPS; conditional and unknown effects stay excluded.
 */
final class WeaponProcXml {
    private WeaponProcXml() {}

    static final class Proc {
        final String trigger;
        final String scalingStat;
        final float scalingMin, impact, total, duration, statModDamage, statModImpact;
        final float chance, cooldown;

        Proc(String trigger, String scalingStat, float scalingMin, float impact, float total,
             float duration, float statModDamage, float statModImpact, float chance, float cooldown) {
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
        }

        int deliveredDamage(int attack, int wisdom) {
            int stat;
            if (scalingStat.isEmpty()) stat = 0;
            else if ("ATT".equals(scalingStat) || "ATTACK".equals(scalingStat)) stat = attack;
            else if ("WIS".equals(scalingStat) || "WISDOM".equals(scalingStat)) stat = wisdom;
            else return 0; // don't guess at an unsupported scaling stat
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
            return deliveredDamage(attack, wisdom) * activationsPerSecond(shotsPerSecond);
        }
    }

    static java.util.List<Proc> fromXml(String xml) {
        java.util.List<Proc> out = new java.util.ArrayList<>();
        Element item = ItemXml.parseOne(xml);
        if (item == null) return out;
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element e = (Element) n;
            String tag = e.getTagName();
            if (!"OnPlayerShootActivate".equals(tag) && !"OnEnemyHitActivate".equals(tag)) continue;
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
        return out;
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
