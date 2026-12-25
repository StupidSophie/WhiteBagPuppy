package whitebag;

import org.w3c.dom.Element;
import org.w3c.dom.Node;

/**
 * Conservative per-activation damage readout for supported ability effects.
 * This is deliberately separate from weapon DPS: no cooldown is guessed.
 */
final class AbilityUseXml {
    private AbilityUseXml() {}

    static final class Damage {
        final String scalingStat;
        final int statMin;
        final float impact, total, duration, statModDamage, statModImpact;
        final float hexBase, hexPerStack, hexStackMultiplier, hexStatModBase, hexStatModStack;

        Damage(String scalingStat, int statMin, float impact, float total, float duration,
               float statModDamage, float statModImpact, float hexBase, float hexPerStack,
               float hexStackMultiplier, float hexStatModBase, float hexStatModStack) {
            this.scalingStat = scalingStat;
            this.statMin = statMin;
            this.impact = impact;
            this.total = total;
            this.duration = duration;
            this.statModDamage = statModDamage;
            this.statModImpact = statModImpact;
            this.hexBase = hexBase;
            this.hexPerStack = hexPerStack;
            this.hexStackMultiplier = hexStackMultiplier;
            this.hexStatModBase = hexStatModBase;
            this.hexStatModStack = hexStatModStack;
        }

        int poisonImpact(int stat) {
            return Math.max(0, Math.round(impact + statModImpact / 10.0f * Math.max(0, stat - statMin)));
        }

        int poisonTotal(int stat) {
            return Math.max(0, Math.round(total + statModDamage / 10.0f * Math.max(0, stat - statMin)));
        }

        int poisonDelivered(int stat) {
            int hit = poisonImpact(stat);
            int dot = Math.max(0, poisonTotal(stat) - hit);
            if (duration <= 0 || dot == 0) return hit + dot;
            int ticks = Math.max(0, (int) Math.floor(duration / 0.2f - 0.0001f));
            return hit + Math.max(0, Math.round(dot * (0.2f * ticks / duration)));
        }

        int hexBase(int stat) {
            return Math.max(0, Math.round(hexBase + hexStatModBase * Math.max(0, stat - statMin)));
        }

        int hexPerStack(int stat) {
            return Math.max(0, Math.round(hexPerStack + hexStatModStack * Math.max(0, stat - statMin)));
        }

        int hexDamage(int stat, int stacks) {
            float base = hexBase + hexStatModBase * Math.max(0, stat - statMin);
            float per = hexPerStack + hexStatModStack * Math.max(0, stat - statMin);
            float n = Math.max(0, stacks);
            return Math.max(0, Math.round((base + per * n) * (1 + hexStackMultiplier * n)));
        }

        boolean hasPoison() { return total > 0 || impact > 0; }
        boolean hasHex() { return hexBase > 0 || hexPerStack > 0; }
    }

    static Damage fromXml(String xml) {
        Element item = ItemXml.parseOne(xml);
        if (item == null) return null;
        Damage found = null;
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element trigger = (Element) n;
            String tag = trigger.getTagName();
            if (!"OnPlayerAbilityActivate".equals(tag) && !"OnDetonateHexActivate".equals(tag)) continue;            if (!trigger.getAttribute("requiredConditions").trim().isEmpty()
                    || !trigger.getAttribute("mustWear").trim().isEmpty()) continue;
            java.util.List<Element> effects = new java.util.ArrayList<>();
            if ("PoisonGrenade".equals(trigger.getTextContent().trim()) || "DetonateHex".equals(trigger.getTextContent().trim())) effects.add(trigger);
            org.w3c.dom.NodeList activates = trigger.getElementsByTagName("Activate");
            for (int i = 0; i < activates.getLength(); i++) {
                Node a = activates.item(i);
                if (a instanceof Element) effects.add((Element) a);
            }
            for (Element effect : effects) {
                if (!effect.getAttribute("requiredConditions").trim().isEmpty()
                        || !effect.getAttribute("mustWear").trim().isEmpty()) continue;
                String kind = effect.getTextContent().trim();
                String stat = attr(effect, "scalingStat", attr(trigger, "scalingStat", ""));
                int floor = (int) number(effect, "statModScalingMin", number(trigger, "statModScalingMin", 0));
                if ("PoisonGrenade".equals(kind)) {
                    float impact = number(effect, "impactDamage", number(trigger, "impactDamage", 0));
                    float total = number(effect, "totalDamage", number(trigger, "totalDamage", 0));
                    float duration = number(effect, "duration", number(trigger, "duration", 0));
                    float mod = number(effect, "statModDamage", number(trigger, "statModDamage", 0));
                    float modImpact = number(effect, "statModImpactDamage", number(trigger, "statModImpactDamage", 0));
                    if (impact > 0 || total > 0) {
                        found = merge(found, new Damage(stat, floor, impact, total, duration, mod, modImpact, 0, 0, 0, 0, 0));
                    }
                } else if ("DetonateHex".equals(kind)) {
                    float base = number(effect, "baseDamage", number(trigger, "baseDamage", 0));
                    float per = number(effect, "stackDamage", number(trigger, "stackDamage", 0));
                    float multiplier = number(effect, "stackMultiplier", number(trigger, "stackMultiplier", 0));
                    float modBase = number(effect, "statModBaseDamage", number(trigger, "statModBaseDamage", 0));
                    float modPer = number(effect, "statModStackDamage", number(trigger, "statModStackDamage", 0));
                    if (base > 0 || per > 0) {
                        found = merge(found, new Damage(stat, floor, 0, 0, 0, 0, 0, base, per, multiplier, modBase, modPer));
                    }
                }
            }
        }
        return found != null && (found.hasPoison() || found.hasHex()) ? found : null;
    }

    private static Damage merge(Damage a, Damage b) {
        if (a == null) return b;
        // Multiple independently declared poison/hex effects are uncommon. Sum
        // their flat components only when they use the same scaling stat/floor;
        // otherwise omit the ambiguous combination rather than misstate it.
        if (!a.scalingStat.equalsIgnoreCase(b.scalingStat) || a.statMin != b.statMin) return a;
        return new Damage(a.scalingStat, a.statMin, a.impact + b.impact, a.total + b.total,
                Math.max(a.duration, b.duration), a.statModDamage + b.statModDamage,
                a.statModImpact + b.statModImpact, a.hexBase + b.hexBase, a.hexPerStack + b.hexPerStack,
                Math.max(a.hexStackMultiplier, b.hexStackMultiplier), a.hexStatModBase + b.hexStatModBase,
                a.hexStatModStack + b.hexStatModStack);
    }

    private static String attr(Element e, String key, String fallback) {
        String v = e.getAttribute(key).trim();
        return v.isEmpty() ? fallback : v;
    }

    private static float number(Element e, String key, float fallback) {
        try {
            String v = e.getAttribute(key).trim();
            return v.isEmpty() ? fallback : Float.parseFloat(v);
        } catch (RuntimeException ignored) { return fallback; }
    }
}
