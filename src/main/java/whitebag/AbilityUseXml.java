package whitebag;

import org.w3c.dom.Element;
import org.w3c.dom.Node;

/**
 * Conservative per-activation damage readout for supported ability effects.
 * This is deliberately separate from weapon DPS: no cooldown is guessed.
 */
final class AbilityUseXml {
    private AbilityUseXml() {}

    static final class Burst {
        final int minHex, maxHex;
        final int minDamage, maxDamage, baseShots;
        final float statMin, statModDamage, statModNumShots;
        final String scalingStat;
        final boolean armorPiercing;

        Burst(int minHex, int maxHex, int minDamage, int maxDamage, int baseShots,
              String scalingStat, float statMin, float statModDamage,
              float statModNumShots, boolean armorPiercing) {
            this.minHex = minHex;
            this.maxHex = maxHex;
            this.minDamage = minDamage;
            this.maxDamage = maxDamage;
            this.baseShots = Math.max(0, baseShots);
            this.scalingStat = scalingStat == null ? "" : scalingStat;
            this.statMin = statMin;
            this.statModDamage = statModDamage;
            this.statModNumShots = statModNumShots;
            this.armorPiercing = armorPiercing;
        }

        private float bonus(int stat) { return Math.max(0, stat - statMin); }
        int min(int stat) { return Math.max(0, Math.round(minDamage + statModDamage * bonus(stat))); }
        int max(int stat) { return Math.max(0, Math.round(maxDamage + statModDamage * bonus(stat))); }
        int shots(int stat) {
            return Math.max(0, baseShots + (int) Math.floor(statModNumShots * bonus(stat)));
        }
        boolean hexGated() { return minHex > 0 || maxHex < 100; }
    }

    /** Damage caused by an equipment trigger; frequency is intentionally not inferred. */
    static final class TriggeredBurst {
        final String trigger;
        final Burst burst;
        TriggeredBurst(String trigger, Burst burst) {
            this.trigger = trigger;
            this.burst = burst;
        }
    }

    /** Armor-piercing poison damage from an equipment trigger; never converted to DPS. */
    static final class TriggeredPoison {
        final String trigger, scalingStat;
        final int statMin;
        final float impact, total, duration, statModDamage, statModImpact;
        TriggeredPoison(String trigger, String scalingStat, int statMin, float impact, float total,
                        float duration, float statModDamage, float statModImpact) {
            this.trigger = trigger;
            this.scalingStat = scalingStat == null ? "" : scalingStat;
            this.statMin = statMin;
            this.impact = impact;
            this.total = total;
            this.duration = duration;
            this.statModDamage = statModDamage;
            this.statModImpact = statModImpact;
        }
        private float bonus(int stat) { return Math.max(0, stat - statMin); }
        int impact(int stat) { return Math.max(0, Math.round(impact + statModImpact / 10f * bonus(stat))); }
        int total(int stat) { return Math.max(0, Math.round(total + statModDamage / 10f * bonus(stat))); }
        int delivered(int stat) {
            int hit = impact(stat), dot = Math.max(0, total(stat) - hit);
            if (duration <= 0 || dot == 0) return hit + dot;
            int ticks = Math.max(0, (int) Math.floor(duration / 0.2f - 0.0001f));
            return hit + Math.max(0, Math.round(dot * (0.2f * ticks / duration)));
        }
    }

    /** DamageNova damage caused by an equipment trigger; no proc rate is assumed. */
    /** VampireBlast damage caused by an equipment trigger; no proc rate is assumed. */
    static final class TriggeredVampireBlast {
        final String trigger;
        final VampireBlast blast;
        TriggeredVampireBlast(String trigger, VampireBlast blast) {
            this.trigger = trigger;
            this.blast = blast;
        }
    }

    static final class TriggeredDamageNova {
        final String trigger;
        final DamageNova nova;
        TriggeredDamageNova(String trigger, DamageNova nova) {
            this.trigger = trigger;
            this.nova = nova;
        }
    }

    static final class Lightning {
        final float totalDamage, decrDamage, wisDamageBase, wisMin, wisPerTarget;
        final float aoeDamage, aoeRange, statMin, statModDamage, statModPerTarget, statModRadius;
        final int maxTargets, aoeActivationCount, aoeMaxTargets;
        final String scalingStat;

        Lightning(float totalDamage, float decrDamage, int maxTargets, float wisDamageBase,
                  float wisMin, float wisPerTarget, float aoeDamage, int aoeActivationCount,
                  int aoeMaxTargets, float aoeRange, String scalingStat, float statMin,
                  float statModDamage, float statModPerTarget, float statModRadius) {
            this.totalDamage = totalDamage; this.decrDamage = decrDamage; this.maxTargets = maxTargets;
            this.wisDamageBase = wisDamageBase; this.wisMin = wisMin; this.wisPerTarget = wisPerTarget;
            this.aoeDamage = aoeDamage; this.aoeActivationCount = aoeActivationCount;
            this.aoeMaxTargets = aoeMaxTargets; this.aoeRange = aoeRange;
            this.scalingStat = scalingStat == null ? "" : scalingStat; this.statMin = statMin;
            this.statModDamage = statModDamage; this.statModPerTarget = statModPerTarget;
            this.statModRadius = statModRadius;
        }

        private float wisBonus(int wis) { return Math.max(0, wis - (wisMin > 0 ? wisMin : statMin)); }
        int chainDamage(int wis) {
            return Math.max(0, Math.round(totalDamage) + (int) Math.floor(wisDamageBase / 10.0f * wisBonus(wis)));
        }
        int chainTargets(int wis) {
            return Math.max(0, maxTargets) + (wisPerTarget > 0 ? (int) Math.floor(wisBonus(wis) / wisPerTarget) : 0);
        }
        int chainTotal(int wis) {
            int damage = chainDamage(wis), targets = chainTargets(wis);
            int falloff = Math.max(0, (int) decrDamage), total = 0;
            for (int i = 0; i < targets; i++) total += Math.max(0, damage - falloff * i);
            return total;
        }
        boolean hasShockblast() { return aoeDamage > 0 && aoeActivationCount > 0; }
        int shockPerTrigger(int stat) {
            return Math.max(0, (int) Math.floor(aoeDamage + statModDamage / 10.0f * Math.max(0, stat - statMin)));
        }
        int shockPerEnemy(int stat) { return shockPerTrigger(stat) * Math.max(0, aoeActivationCount); }
        int shockTargets(int wis) {
            return Math.max(0, aoeMaxTargets) + (statModPerTarget > 0
                    ? (int) Math.floor(wisBonus(wis) * statModPerTarget / 100.0f) : 0);
        }
        int shockTotal(int stat, int wis) { return shockPerEnemy(stat) * shockTargets(wis); }
        float shockRadius(int wis) { return aoeRange + statModRadius * wisBonus(wis); }
    }

    static final class Trap {
        final float totalDamage, bombDamage, statMin, statModTrapDamage, statModBombDamage;
        final String scalingStat;
        Trap(float totalDamage, float bombDamage, String scalingStat, float statMin,
             float statModTrapDamage, float statModBombDamage) {
            this.totalDamage = totalDamage; this.bombDamage = bombDamage;
            this.scalingStat = scalingStat == null ? "" : scalingStat; this.statMin = statMin;
            this.statModTrapDamage = statModTrapDamage; this.statModBombDamage = statModBombDamage;
        }
        private float bonus(int stat) { return Math.max(0, stat - statMin); }
        int trapDamage(int stat) { return Math.max(0, Math.round(totalDamage + statModTrapDamage * bonus(stat))); }
        int bombDamage(int stat) { return Math.max(0, Math.round(bombDamage + statModBombDamage * bonus(stat))); }
        boolean hasDamage() { return totalDamage > 0 || bombDamage > 0; }
    }

    static final class SummonProjectile {
        final String summonName, projectileName, scalingStat;
        final float statMin, statModDamage;
        final int minDamage, maxDamage;
        final boolean armorPiercing;
        SummonProjectile(String summonName, String projectileName, String scalingStat, float statMin,
                         float statModDamage, int minDamage, int maxDamage, boolean armorPiercing) {
            this.summonName = summonName; this.projectileName = projectileName;
            this.scalingStat = scalingStat == null ? "" : scalingStat;
            this.statMin = statMin; this.statModDamage = statModDamage;
            this.minDamage = minDamage; this.maxDamage = maxDamage; this.armorPiercing = armorPiercing;
        }
        private float bonus(int stat) { return Math.max(0, stat - statMin); }
        int min(int stat) { return Math.max(0, Math.round(minDamage + statModDamage * bonus(stat))); }
        int max(int stat) { return Math.max(0, Math.round(maxDamage + statModDamage * bonus(stat))); }
    }

    /** Summon projectile damage caused by an equipment trigger; no proc rate is assumed. */
    static final class TriggeredSummonProjectile {
        final String trigger;
        final SummonProjectile summon;
        TriggeredSummonProjectile(String trigger, SummonProjectile summon) {
            this.trigger = trigger;
            this.summon = summon;
        }
    }

    static final class VampireBlast {
        final float totalDamage, heal, ignoreDef, radius, wisDamageBase, wisMin;
        VampireBlast(float totalDamage, float heal, float ignoreDef, float radius, float wisDamageBase, float wisMin) {
            this.totalDamage = totalDamage; this.heal = heal; this.ignoreDef = ignoreDef;
            this.radius = radius; this.wisDamageBase = wisDamageBase; this.wisMin = wisMin;
        }
        int damage(int wis) {
            return Math.max(0, Math.round(totalDamage + wisDamageBase * Math.max(0, wis - wisMin)));
        }
    }

    static final class DamageNova {
        final float activationCount, minDamage, maxDamage, radius, statMin;
        final float statModDamage, statModActivationCount, statModRadius;
        final String scalingStat;
        DamageNova(float activationCount, float minDamage, float maxDamage, float radius,
                   String scalingStat, float statMin, float statModDamage,
                   float statModActivationCount, float statModRadius) {
            this.activationCount = activationCount; this.minDamage = minDamage; this.maxDamage = maxDamage;
            this.radius = radius; this.scalingStat = scalingStat == null ? "" : scalingStat;
            this.statMin = statMin; this.statModDamage = statModDamage;
            this.statModActivationCount = statModActivationCount; this.statModRadius = statModRadius;
        }
        private float bonus(int stat) { return Math.max(0, stat - statMin); }
        int perHit(int stat) {
            return Math.max(0, Math.round((minDamage + maxDamage) / 2f + statModDamage * bonus(stat)));
        }
        int waves(int stat) {
            return Math.max(0, (int) (activationCount + (float) Math.floor(statModActivationCount * bonus(stat))));
        }
        float range(int stat) { return radius + statModRadius * bonus(stat); }
        int total(int stat) { return perHit(stat) * waves(stat); }
    }

    /** Tooltip-declared attack for named bee summons whose entity XML has no projectile block. */
    static final class BeeAttack {
        final int beeCount, damage, range;
        final float interval, duration;
        final String utilityEffect;
        BeeAttack(int beeCount, int damage, float interval, int range, float duration, String utilityEffect) {
            this.beeCount = beeCount; this.damage = damage; this.interval = interval;
            this.range = range; this.duration = duration;
            this.utilityEffect = utilityEffect == null ? "" : utilityEffect;
        }
    }

    static final class Damage {
        final String scalingStat;
        final int statMin;
        final float impact, total, duration, statModDamage, statModImpact;
        final float hexBase, hexPerStack, hexStackMultiplier, hexStatModBase, hexStatModStack;
        final java.util.List<Burst> bursts = new java.util.ArrayList<>();
        final java.util.List<TriggeredBurst> triggeredBursts = new java.util.ArrayList<>();
        final java.util.List<TriggeredPoison> triggeredPoisons = new java.util.ArrayList<>();
        final java.util.List<TriggeredDamageNova> triggeredDamageNovas = new java.util.ArrayList<>();
        final java.util.List<TriggeredVampireBlast> triggeredVampireBlasts = new java.util.ArrayList<>();
        final java.util.List<Lightning> lightning = new java.util.ArrayList<>();
        final java.util.List<Trap> traps = new java.util.ArrayList<>();
        final java.util.List<SummonProjectile> summons = new java.util.ArrayList<>();
        final java.util.List<TriggeredSummonProjectile> triggeredSummons = new java.util.ArrayList<>();
        final java.util.List<VampireBlast> vampireBlasts = new java.util.ArrayList<>();
        final java.util.List<DamageNova> damageNovas = new java.util.ArrayList<>();
        BeeAttack beeAttack;
        int dashTrailDamage;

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
        return fromXml(xml, ItemXml::objectXml);
    }

    static Damage fromXml(String xml, java.util.function.IntFunction<String> objectLookup) {
        return fromXml(xml, objectLookup, ItemXml::objectXml);
    }

    static Damage fromXml(String xml, java.util.function.IntFunction<String> objectLookup,
                          java.util.function.Function<String, String> summonLookup) {
        Element item = ItemXml.parseOne(xml);
        if (item == null) return null;
        Damage found = null;
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element trigger = (Element) n;
            String tag = trigger.getTagName();
            if (!"OnPlayerAbilityActivate".equals(tag) && !"OnDetonateHexActivate".equals(tag)) continue;
            if (conditional(trigger)) continue;
            java.util.List<Element> effects = new java.util.ArrayList<>();
            if ("PoisonGrenade".equals(trigger.getTextContent().trim())
                    || "DetonateHex".equals(trigger.getTextContent().trim())) effects.add(trigger);
            org.w3c.dom.NodeList activates = trigger.getElementsByTagName("Activate");
            for (int i = 0; i < activates.getLength(); i++) {
                Node a = activates.item(i);
                if (a instanceof Element) effects.add((Element) a);
            }
            for (Element effect : effects) {
                if (conditional(effect)) continue;
                String kind = effect.getTextContent().trim();
                String stat = attr(effect, "scalingStat", attr(trigger, "scalingStat", ""));
                int floor = (int) number(effect, "statModScalingMin", number(trigger, "statModScalingMin", 0));
                if ("PoisonGrenade".equals(kind)) {
                    float impact = number(effect, "impactDamage", number(trigger, "impactDamage", 0));
                    float total = number(effect, "totalDamage", number(trigger, "totalDamage", 0));
                    float duration = number(effect, "duration", number(trigger, "duration", 0));
                    float mod = number(effect, "statModDamage", number(trigger, "statModDamage", 0));
                    float modImpact = number(effect, "statModImpactDamage", number(trigger, "statModImpactDamage", 0));
                    if (impact > 0 || total > 0)
                        found = merge(found, new Damage(stat, floor, impact, total, duration, mod, modImpact, 0, 0, 0, 0, 0));
                } else if ("DetonateHex".equals(kind)) {
                    float base = number(effect, "baseDamage", number(trigger, "baseDamage", 0));
                    float per = number(effect, "stackDamage", number(trigger, "stackDamage", 0));
                    float multiplier = number(effect, "stackMultiplier", number(trigger, "stackMultiplier", 0));
                    float modBase = number(effect, "statModBaseDamage", number(trigger, "statModBaseDamage", 0));
                    float modPer = number(effect, "statModStackDamage", number(trigger, "statModStackDamage", 0));
                    if (base > 0 || per > 0)
                        found = merge(found, new Damage(stat, floor, 0, 0, 0, 0, 0, base, per, multiplier, modBase, modPer));
                }
            }
        }

        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element e = (Element) n;
            if (!"Activate".equals(e.getTagName()) || conditional(e)) continue;
            String kind = e.getTextContent().trim();
            if ("Lightning".equals(kind)) {
                found = found == null ? new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) : found;
                found.lightning.add(new Lightning(
                        number(e, "totalDamage", 0), number(e, "decrDamage", 0),
                        (int) number(e, "maxTargets", 1), number(e, "wisDamageBase", 0),
                        number(e, "wisMin", 0), number(e, "wisPerTarget", 0),
                        number(e, "aoeDamage", 0), (int) number(e, "aoeActivationCount", 0),
                        (int) number(e, "aoeMaxTargets", 0), number(e, "aoeRange", 0),
                        attr(e, "scalingStat", ""), number(e, "statModScalingMin", 0),
                        number(e, "statModDamage", 0), number(e, "statModPerTarget", 0),
                        number(e, "statModRadius", 0)));
            } else if ("Trap".equals(kind)) {
                Trap trap = new Trap(number(e, "totalDamage", 0), number(e, "bombDamage", 0),
                        attr(e, "scalingStat", ""), number(e, "statModScalingMin", 0),
                        number(e, "statModTrapDamage", 0), number(e, "statModBombDamage", 0));
                if (trap.hasDamage()) {
                    found = found == null ? new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) : found;
                    found.traps.add(trap);
                }
            }
        }

        // These are direct per-use damage actives in RealmHound's ability model.
        // Accept nested Ability blocks too, while excluding any condition-gated parent.
        org.w3c.dom.NodeList damageActivates = item.getElementsByTagName("Activate");
        for (int i = 0; i < damageActivates.getLength(); i++) {
            Node n = damageActivates.item(i);
            if (!(n instanceof Element)) continue;
            Element effect = (Element) n;
            if (conditionalInTree(effect) || insideProcTrigger(effect)) continue;
            String kind = effect.getTextContent().trim();
            if ("VampireBlast".equals(kind)) {
                VampireBlast blast = new VampireBlast(
                        number(effect, "totalDamage", 0), number(effect, "heal", 0),
                        number(effect, "ignoreDef", 0), number(effect, "radius", 0),
                        number(effect, "wisDamageBase", 0), number(effect, "wisMin", 0));
                if (blast.totalDamage > 0) {
                    found = found == null ? new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) : found;
                    found.vampireBlasts.add(blast);
                }
            } else if ("DamageNova".equals(kind)) {
                DamageNova nova = new DamageNova(
                        number(effect, "activationCount", 1), number(effect, "minDamage", 0),
                        number(effect, "maxDamage", 0), number(effect, "radius", 0),
                        attr(effect, "scalingStat", ""), number(effect, "statModScalingMin", 0),
                        number(effect, "statModDamage", 0), number(effect, "statModActivationCount", 0),
                        number(effect, "statModRadius", 0));
                if (nova.minDamage > 0 || nova.maxDamage > 0) {
                    found = found == null ? new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) : found;
                    found.damageNovas.add(nova);
                }
            }
        }

        // Resolve named summon entities separately from numeric projectile objects.
        // RealmHound accepts activations both at the object root and inside Ability
        // blocks, so inspect all descendant Activate nodes (not just direct children).
        // A summon persists and attacks over time: report per-projectile hits only.
        org.w3c.dom.NodeList summonActivates = item.getElementsByTagName("Activate");
        java.util.Set<String> seenSummons = new java.util.HashSet<>();
        int hiveBeeCount = 0;
        for (int ai = 0; ai < summonActivates.getLength(); ai++) {
            Node an = summonActivates.item(ai);
            if (!(an instanceof Element)) continue;
            Element effect = (Element) an;
            if (conditionalInTree(effect) || insideProcTrigger(effect)) continue;
            String kind = effect.getTextContent().trim();
            if (!"SpawnCreep".equals(kind) && !"RaiseDead".equals(kind)) continue;
            String name = attr(effect, "SpawnCreep".equals(kind) ? "objectId" : "undeadId", "").trim();
            if (name.isEmpty() || !seenSummons.add(name)) continue;
            if (name.matches("EH Ability Bee [123]( Shiny)?")) hiveBeeCount++;
            if (summonLookup == null) continue;
            String summonXml = summonLookup.apply(name);
            Element creature = summonXml == null ? null : ItemXml.parseOne(summonXml);
            if (creature == null) continue;
            org.w3c.dom.NodeList projectiles = creature.getElementsByTagName("Projectile");
            boolean hasDisplayIds = false;
            for (int i = 0; i < projectiles.getLength(); i++) {
                Node pn = projectiles.item(i);
                if (pn instanceof Element && !attr((Element) pn, "displayId", text((Element) pn, "DisplayId")).isEmpty()) hasDisplayIds = true;
            }
            String stat = attr(effect, "scalingStat", "");
            float statMin = number(effect, "statModScalingMin", 0);
            float statMod = number(effect, "statModDamage", 0);
            String summonName = text(creature, "DisplayId");
            if (summonName.isEmpty()) summonName = name;
            for (int i = 0; i < projectiles.getLength(); i++) {
                Node pn = projectiles.item(i);
                if (!(pn instanceof Element)) continue;
                Element projectile = (Element) pn;
                if ("true".equalsIgnoreCase(attr(projectile, "ignoreOnTooltip", "false"))
                        || "1".equals(attr(projectile, "ignoreOnTooltip", "0"))) continue;
                String projectileName = attr(projectile, "displayId", text(projectile, "DisplayId"));
                // RealmHound enriches summon projectile display metadata from allies.xml.
                // When display metadata exists, only named variants are tooltip-visible.
                // When none exists, RealmHound retains every non-hidden damaging projectile.
                if (hasDisplayIds && projectileName.isEmpty()) continue;
                int min = childNumber(projectile, "MinDamage", -1);
                int max = childNumber(projectile, "MaxDamage", -1);
                if (min < 0 || max < 0) {
                    int fixed = childNumber(projectile, "Damage", -1);
                    if (fixed < 0) continue;
                    min = max = fixed;
                }
                if (min <= 0 && max <= 0) continue;
                found = found == null ? new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) : found;
                found.summons.add(new SummonProjectile(summonName, projectileName, stat, statMin,
                        statMod, min, max, firstChild(projectile, "ArmorPiercing") != null));
            }
        }
        // Triggered summons are displayed separately: their proc frequency and attack
        // cadence are not known, so they must never be folded into guaranteed ability damage or DPS.
        java.util.Set<String> seenTriggeredSummons = new java.util.HashSet<>();
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element trigger = (Element) n;
            String tag = trigger.getTagName();
            if (!"OnPlayerAbilityActivate".equals(tag) && !"OnPlayerHitActivate".equals(tag)
                    && !"OnEnemyHitActivate".equals(tag) && !"OnSwitchAbilityActivate".equals(tag)
                    && !"OnDetonateHexActivate".equals(tag)) continue;
            if (conditionalInTree(trigger)) continue;
            org.w3c.dom.NodeList activates = trigger.getElementsByTagName("Activate");
            for (int ai = 0; ai < activates.getLength(); ai++) {
                Node an = activates.item(ai);
                if (!(an instanceof Element)) continue;
                Element effect = (Element) an;
                String kind = effect.getTextContent().trim();
                if (!"SpawnCreep".equals(kind) && !"RaiseDead".equals(kind)) continue;
                String name = attr(effect, "SpawnCreep".equals(kind) ? "objectId" : "undeadId", "").trim();
                if (name.isEmpty() || !seenTriggeredSummons.add(tag + "|" + name)) continue;
                if (summonLookup == null) continue;
                String summonXml = summonLookup.apply(name);
                Element creature = summonXml == null ? null : ItemXml.parseOne(summonXml);
                if (creature == null) continue;
                org.w3c.dom.NodeList projectiles = creature.getElementsByTagName("Projectile");
                boolean hasDisplayIds = false;
                for (int pi = 0; pi < projectiles.getLength(); pi++) {
                    Node pn = projectiles.item(pi);
                    if (pn instanceof Element && !attr((Element) pn, "displayId",
                            text((Element) pn, "DisplayId")).isEmpty()) hasDisplayIds = true;
                }
                String stat = attr(effect, "scalingStat", attr(trigger, "scalingStat", ""));
                float statMin = number(effect, "statModScalingMin", number(trigger, "statModScalingMin", 0));
                float statMod = number(effect, "statModDamage", number(trigger, "statModDamage", 0));
                String summonName = text(creature, "DisplayId");
                if (summonName.isEmpty()) summonName = name;
                for (int pi = 0; pi < projectiles.getLength(); pi++) {
                    Node pn = projectiles.item(pi);
                    if (!(pn instanceof Element)) continue;
                    Element projectile = (Element) pn;
                    if ("true".equalsIgnoreCase(attr(projectile, "ignoreOnTooltip", "false"))
                            || "1".equals(attr(projectile, "ignoreOnTooltip", "0"))) continue;
                    String projectileName = attr(projectile, "displayId", text(projectile, "DisplayId"));
                    if (hasDisplayIds && projectileName.isEmpty()) continue;
                    int min = childNumber(projectile, "MinDamage", -1);
                    int max = childNumber(projectile, "MaxDamage", -1);
                    if (min < 0 || max < 0) {
                        int fixed = childNumber(projectile, "Damage", -1);
                        if (fixed < 0) continue;
                        min = max = fixed;
                    }
                    if (min <= 0 && max <= 0) continue;
                    found = found == null ? new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) : found;
                    found.triggeredSummons.add(new TriggeredSummonProjectile(tag,
                            new SummonProjectile(summonName, projectileName, stat, statMin,
                                    statMod, min, max, firstChild(projectile, "ArmorPiercing") != null)));
                }
            }
        }
        // Hivemaster's bee entities intentionally contain no Projectile nodes in the
        // supplied game XML. Their attack is explicitly declared in ExtraTooltipData,
        // so preserve that tooltip value as a separate special case rather than
        // borrowing the unrelated "Summon Bee" projectile or inventing a cadence.
        if (hiveBeeCount > 0) {
            Element tooltip = firstChild(item, "ExtraTooltipData");
            String attackDescription = "", rangeDescription = "", utilityDescription = "";
            String summonDescription = "";
            if (tooltip != null) {
                org.w3c.dom.NodeList infos = tooltip.getElementsByTagName("EffectInfo");
                for (int i = 0; i < infos.getLength(); i++) {
                    Node infoNode = infos.item(i);
                    if (!(infoNode instanceof Element)) continue;
                    Element info = (Element) infoNode;
                    String label = attr(info, "name", "");
                    String description = attr(info, "description", "");
                    if ("Bee Attack".equalsIgnoreCase(label)) attackDescription = description;
                    else if ("Bee Range".equalsIgnoreCase(label)) rangeDescription = description;
                    else if ("Red Bee Effect".equalsIgnoreCase(label)) utilityDescription = description;
                    else if (label.isEmpty() && description.toLowerCase(java.util.Locale.ROOT).contains("summon 3 bees"))
                        summonDescription = description;
                }
            }
            java.util.regex.Matcher attack = java.util.regex.Pattern
                    .compile("(?i)(\\d+)\\s+damage\\s+every\\s+([0-9.]+)\\s+seconds")
                    .matcher(attackDescription);
            if (attack.find()) {
                int damage = Integer.parseInt(attack.group(1));
                float interval = Float.parseFloat(attack.group(2));
                java.util.regex.Matcher rangeMatch = java.util.regex.Pattern
                        .compile("(?i)([0-9.]+)\\s+sqrs").matcher(rangeDescription);
                int range = rangeMatch.find() ? Math.round(Float.parseFloat(rangeMatch.group(1))) : 0;
                java.util.regex.Matcher durationMatch = java.util.regex.Pattern
                        .compile("(?i)for\\s+([0-9.]+)\\s+seconds").matcher(summonDescription);
                float duration = durationMatch.find() ? Float.parseFloat(durationMatch.group(1)) : 0;
                found = found == null ? new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) : found;
                found.beeAttack = new BeeAttack(hiveBeeCount, damage, interval, range, duration, utilityDescription);
            }
        }

        // Kensei Dash trail is declared only under StartUse; do not treat an
        // unrelated Dash activation elsewhere in the item XML as damage.
        Element startUse = firstChild(item, "StartUse");
        Element dash = startUse == null ? null : firstChild(startUse, "Activate");
        if (dash != null && "Dash".equals(dash.getTextContent().trim())) {
            int damage = (int) number(dash, "damage", 0);
            if (damage > 0) {
                found = found == null ? new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0) : found;
                found.dashTrailDamage = Math.max(found.dashTrailDamage, damage);
            }
        }

        Element ownProjectile = firstChild(item, "Projectile");
        int defaultShots = Math.max(1, childNumber(item, "NumProjectiles", 1));
        java.util.List<Burst> bursts = new java.util.ArrayList<>();
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element e = (Element) n;
            if ("Activate".equals(e.getTagName())) {
                addProjectileEffect(e, 0, 100, ownProjectile, defaultShots, objectLookup, bursts);
            } else if ("OnDetonateHexActivate".equals(e.getTagName())) {
                if (conditional(e)) continue;
                if ("BulletNova".equals(e.getTextContent().trim()))
                    addProjectileEffect(e, (int) number(e, "minHex", 0), (int) number(e, "maxHex", 100),
                            ownProjectile, defaultShots, objectLookup, bursts);
                org.w3c.dom.NodeList activates = e.getElementsByTagName("Activate");
                for (int i = 0; i < activates.getLength(); i++) {
                    Node an = activates.item(i);
                    if (an instanceof Element) {
                        Element effect = (Element) an;
                        if ("BulletNova".equals(effect.getTextContent().trim()))
                            addProjectileEffect(effect, (int) number(effect, "minHex", number(e, "minHex", 0)),
                                    (int) number(effect, "maxHex", number(e, "maxHex", 100)),
                                    ownProjectile, defaultShots, objectLookup, bursts);
                    }
                }
            }
        }
        if (!bursts.isEmpty()) {
            if (found == null) found = new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
            found.bursts.addAll(bursts);
        }

        // Keep equipment-triggered projectile damage separate from guaranteed
        // ability-use damage. No proc frequency is available here, so this is
        // a per-trigger amount and must never feed steady-state DPS.
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element trigger = (Element) n;
            String tag = trigger.getTagName();
            if (!"OnPlayerHitActivate".equals(tag) && !"OnPlayerAbilityActivate".equals(tag)
                    && !"OnPlayerShootActivate".equals(tag) && !"OnEnemyHitActivate".equals(tag)
                    && !"OnDetonateHexActivate".equals(tag)) continue;
            if (conditionalInTree(trigger)) continue;
            org.w3c.dom.NodeList activates = trigger.getElementsByTagName("Activate");
            for (int i = 0; i < activates.getLength(); i++) {
                Node an = activates.item(i);
                if (!(an instanceof Element)) continue;
                java.util.List<Burst> triggered = new java.util.ArrayList<>();
                int minHex = "OnDetonateHexActivate".equals(tag) ? (int) number(trigger, "minHex", 0) : 0;
                int maxHex = "OnDetonateHexActivate".equals(tag) ? (int) number(trigger, "maxHex", 100) : 100;
                addProjectileEffect((Element) an, minHex, maxHex, ownProjectile, defaultShots, objectLookup, triggered);
                for (Burst burst : triggered) {
                    if (found == null) found = new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
                    found.triggeredBursts.add(new TriggeredBurst(tag, burst));
                }
            }
        }
        // On-hit / on-ability PoisonGrenade procs are per-trigger effects. Their
        // trigger rate depends on combat events, so show damage per proc only.
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element trigger = (Element) n;
            String tag = trigger.getTagName();
            if (!"OnPlayerHitActivate".equals(tag) && !"OnPlayerAbilityActivate".equals(tag)) continue;
            if (conditionalInTree(trigger)) continue;
            java.util.List<Element> effects = new java.util.ArrayList<>();
            if ("PoisonGrenade".equals(trigger.getTextContent().trim()) && trigger.getElementsByTagName("Activate").getLength() == 0) effects.add(trigger);
            org.w3c.dom.NodeList activates = trigger.getElementsByTagName("Activate");
            for (int i = 0; i < activates.getLength(); i++) {
                Node an = activates.item(i);
                if (an instanceof Element && "PoisonGrenade".equals(an.getTextContent().trim()))
                    effects.add((Element) an);
            }
            for (Element effect : effects) {
                if (conditionalInTree(effect)) continue;
                String stat = attr(effect, "scalingStat", attr(trigger, "scalingStat", ""));
                int floor = (int) number(effect, "statModScalingMin", number(trigger, "statModScalingMin", 0));
                float impact = number(effect, "impactDamage", number(trigger, "impactDamage", 0));
                float total = number(effect, "totalDamage", number(trigger, "totalDamage", 0));
                float duration = number(effect, "duration", number(trigger, "duration", 0));
                float mod = number(effect, "statModDamage", number(trigger, "statModDamage", 0));
                float modImpact = number(effect, "statModImpactDamage", number(trigger, "statModImpactDamage", 0));
                if (impact <= 0 && total <= 0) continue;
                if (found == null) found = new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
                found.triggeredPoisons.add(new TriggeredPoison(tag, stat, floor, impact, total,
                        duration, mod, modImpact));
            }
        }
                // DamageNova and VampireBlast have explicit damage values and are parsed as separate procs.
        // EffectBlast only applies a condition; GenericActivate in the audited proc records
        // applies status effects; DamageMultAura modifies damage taken. None is a standalone
        // damage packet, so do not manufacture a damage row from these activation tags.
        // DamageNova equipment procs are damage per trigger, not guaranteed ability-use damage.
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element trigger = (Element) n;
            String tag = trigger.getTagName();
            if (!"OnPlayerHitActivate".equals(tag) && !"OnPlayerAbilityActivate".equals(tag)) continue;
            if (conditionalInTree(trigger)) continue;
            java.util.List<Element> effects = new java.util.ArrayList<>();
            if ("DamageNova".equals(trigger.getTextContent().trim()) && trigger.getElementsByTagName("Activate").getLength() == 0) effects.add(trigger);
            org.w3c.dom.NodeList activates = trigger.getElementsByTagName("Activate");
            for (int i = 0; i < activates.getLength(); i++) {
                Node an = activates.item(i);
                if (an instanceof Element && "DamageNova".equals(an.getTextContent().trim()))
                    effects.add((Element) an);
            }
            for (Element effect : effects) {
                if (conditionalInTree(effect)) continue;
                DamageNova nova = new DamageNova(
                        number(effect, "activationCount", number(trigger, "activationCount", 1)),
                        number(effect, "minDamage", number(trigger, "minDamage", 0)),
                        number(effect, "maxDamage", number(trigger, "maxDamage", 0)),
                        number(effect, "radius", number(trigger, "radius", 0)),
                        attr(effect, "scalingStat", attr(trigger, "scalingStat", "")),
                        number(effect, "statModScalingMin", number(trigger, "statModScalingMin", 0)),
                        number(effect, "statModDamage", number(trigger, "statModDamage", 0)),
                        number(effect, "statModActivationCount", number(trigger, "statModActivationCount", 0)),
                        number(effect, "statModRadius", number(trigger, "statModRadius", 0)));
                if (nova.minDamage <= 0 && nova.maxDamage <= 0) continue;
                if (found == null) found = new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
                found.triggeredDamageNovas.add(new TriggeredDamageNova(tag, nova));
            }
        }
        // VampireBlast gear procs are per-trigger effects, not guaranteed ability damage.
        for (Node n = item.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element trigger = (Element) n;
            String tag = trigger.getTagName();
            if (!"OnPlayerHitActivate".equals(tag) && !"OnPlayerAbilityActivate".equals(tag)) continue;
            if (conditionalInTree(trigger)) continue;
            java.util.List<Element> effects = new java.util.ArrayList<>();
            if ("VampireBlast".equals(trigger.getTextContent().trim())
                    && trigger.getElementsByTagName("Activate").getLength() == 0) effects.add(trigger);
            org.w3c.dom.NodeList activates = trigger.getElementsByTagName("Activate");
            for (int i = 0; i < activates.getLength(); i++) {
                Node an = activates.item(i);
                if (an instanceof Element && "VampireBlast".equals(an.getTextContent().trim()))
                    effects.add((Element) an);
            }
            for (Element effect : effects) {
                if (conditionalInTree(effect)) continue;
                VampireBlast blast = new VampireBlast(
                        number(effect, "totalDamage", number(trigger, "totalDamage", 0)),
                        number(effect, "heal", number(trigger, "heal", 0)),
                        number(effect, "ignoreDef", number(trigger, "ignoreDef", 0)),
                        number(effect, "radius", number(trigger, "radius", 0)),
                        number(effect, "wisDamageBase", number(trigger, "wisDamageBase", 0)),
                        number(effect, "wisMin", number(trigger, "wisMin", 0)));
                if (blast.totalDamage <= 0) continue;
                if (found == null) found = new Damage("", 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
                found.triggeredVampireBlasts.add(new TriggeredVampireBlast(tag, blast));
            }
        }
        return found != null && (found.hasPoison() || found.hasHex() || !found.bursts.isEmpty() || !found.triggeredBursts.isEmpty() || !found.triggeredPoisons.isEmpty() || !found.triggeredDamageNovas.isEmpty() || !found.triggeredVampireBlasts.isEmpty() || !found.lightning.isEmpty() || !found.traps.isEmpty() || !found.summons.isEmpty() || !found.triggeredSummons.isEmpty() || !found.vampireBlasts.isEmpty() || !found.damageNovas.isEmpty() || found.beeAttack != null || found.dashTrailDamage > 0) ? found : null;
    }

    private static void addProjectileEffect(Element effect, int minHex, int maxHex,
                                            Element ownProjectile, int defaultShots,
                                            java.util.function.IntFunction<String> objectLookup,
                                            java.util.List<Burst> out) {
        if (conditional(effect)) return;
        String kind = effect.getTextContent().trim();
        if (!"Shoot".equals(kind) && !"BulletNova".equals(kind) && !"BulletCreate".equals(kind) && !"ShurikenAbility".equals(kind)) return;
        Element projectile = ownProjectile;
        if ("BulletCreate".equals(kind) && !effect.getAttribute("type").trim().isEmpty()) {
            try {
                String external = objectLookup.apply(Integer.decode(effect.getAttribute("type").trim()));
                Element object = ItemXml.parseOne(external);
                projectile = object == null ? null : firstChild(object, "Projectile");
            } catch (RuntimeException ignored) { projectile = null; }
        }
        if (projectile == null) return;
        int min = childNumber(projectile, "MinDamage", -1);
        int max = childNumber(projectile, "MaxDamage", -1);
        if (min < 0 || max < 0) {
            int fixed = childNumber(projectile, "Damage", -1);
            if (fixed < 0) return;
            min = max = fixed;
        }
        // ShurikenAbility can also be a hold-state/condition mechanic with no
        // damaging projectile. Do not invent a zero-damage DPS entry for those.
        if ("ShurikenAbility".equals(kind) && max <= 0) return;
        String stat = attr(effect, "scalingStat", "");
        float statMin = number(effect, "statModScalingMin", 0);
        int shots = (int) number(effect, "numShots", defaultShots);
        out.add(new Burst(minHex, maxHex, min, max, shots, stat, statMin,
                number(effect, "statModDamage", 0), number(effect, "statModNumShots", 0),
                firstChild(projectile, "ArmorPiercing") != null));
    }

    private static boolean conditional(Element e) {
        return !e.getAttribute("requiredConditions").trim().isEmpty()
                || !e.getAttribute("mustWear").trim().isEmpty();
    }

    private static boolean conditionalInTree(Element e) {
        for (Node n = e; n instanceof Element; n = n.getParentNode()) {
            if (conditional((Element) n)) return true;
        }
        return false;
    }

    /** A triggered gear proc is not guaranteed damage from using the equipped ability. */
    private static boolean insideProcTrigger(Element e) {
        for (Node n = e.getParentNode(); n instanceof Element; n = n.getParentNode()) {
            String tag = ((Element) n).getTagName();
            if (tag.startsWith("OnPlayer") || "OnDetonateHexActivate".equals(tag)
                    || "OnConditionEndActivate".equals(tag) || "OnSwitchAbilityActivate".equals(tag)) return true;
        }
        return false;
    }

    private static Element firstChild(Element parent, String tag) {
        for (Node n = parent.getFirstChild(); n != null; n = n.getNextSibling())
            if (n instanceof Element && tag.equals(n.getNodeName())) return (Element) n;
        return null;
    }

    private static int childNumber(Element parent, String tag, int fallback) {
        Element child = firstChild(parent, tag);
        if (child == null) return fallback;
        try { return Integer.parseInt(child.getTextContent().trim()); }
        catch (RuntimeException ignored) { return fallback; }
    }

    private static Damage merge(Damage a, Damage b) {
        if (a == null) return b;
        if (!a.scalingStat.equalsIgnoreCase(b.scalingStat) || a.statMin != b.statMin) return a;
        Damage merged = new Damage(a.scalingStat, a.statMin, a.impact + b.impact, a.total + b.total,
                Math.max(a.duration, b.duration), a.statModDamage + b.statModDamage,
                a.statModImpact + b.statModImpact, a.hexBase + b.hexBase, a.hexPerStack + b.hexPerStack,
                Math.max(a.hexStackMultiplier, b.hexStackMultiplier), a.hexStatModBase + b.hexStatModBase,
                a.hexStatModStack + b.hexStatModStack);
        merged.bursts.addAll(a.bursts);
        merged.bursts.addAll(b.bursts);
        merged.triggeredBursts.addAll(a.triggeredBursts);
        merged.triggeredBursts.addAll(b.triggeredBursts);
        merged.lightning.addAll(a.lightning);
        merged.lightning.addAll(b.lightning);
        merged.traps.addAll(a.traps);
        merged.traps.addAll(b.traps);
        merged.summons.addAll(a.summons);
        merged.summons.addAll(b.summons);
        merged.triggeredSummons.addAll(a.triggeredSummons);
        merged.triggeredSummons.addAll(b.triggeredSummons);
        merged.vampireBlasts.addAll(a.vampireBlasts);
        merged.vampireBlasts.addAll(b.vampireBlasts);
        merged.damageNovas.addAll(a.damageNovas);
        merged.damageNovas.addAll(b.damageNovas);
        if (merged.beeAttack == null) merged.beeAttack = b.beeAttack;
        merged.dashTrailDamage = Math.max(a.dashTrailDamage, b.dashTrailDamage);
        return merged;
    }

    private static String text(Element parent, String tag) {
        Element child = firstChild(parent, tag);
        return child == null ? "" : child.getTextContent().trim();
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
