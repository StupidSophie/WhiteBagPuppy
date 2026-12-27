package whitebag;

import packets.data.enums.StatType;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;
import java.awt.*;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

import static whitebag.AboutMe.heading;
import static whitebag.AboutMe.left;
import static whitebag.AboutMe.note;
import static whitebag.AboutMe.small;

/**
 * DPS Calc (under Fights): your weapon's theoretical damage per second from your ATT and DEX against enemies with
 * different DEF, how your other weapons compare, and any weapon in the game by name.
 */
final class DpsCalcPage extends MoreTabs.Page {
    private static final int[] DEFS = {0, 10, 25, 50, 75};
    private final MeTracker me;
    private final VaultStore vault;
    private final java.util.function.Predicate<String> mine;
    private final JTextField att = Pixel.field("", 3, "ATT"), dex = Pixel.field("", 3, "DEX"), def = Pixel.field("0", 3, "DEF");
    private final JTextField compare = Pixel.field("", 18, "Compare any weapon by name");
    /** True while the ATT/DEX boxes follow your character (until you type in them). */
    private boolean auto = true, filling;

    DpsCalcPage(MeTracker me, VaultStore vault, java.util.function.Predicate<String> mine) {
        this.me = me;
        this.vault = vault;
        this.mine = mine;
        JPanel top = new JPanel();
        top.setLayout(new BoxLayout(top, BoxLayout.Y_AXIS));
        top.setOpaque(false);
        top.setBorder(new EmptyBorder(0, 0, 10, 0));
        JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 6, 0));
        row.setOpaque(false);
        row.add(label("ATT"));
        row.add(att);
        row.add(Box.createHorizontalStrut(6));
        row.add(label("DEX"));
        row.add(dex);
        row.add(Box.createHorizontalStrut(6));
        row.add(label("Enemy DEF"));
        row.add(def);
        row.add(Box.createHorizontalStrut(6));
        Pixel.Button useMine = new Pixel.Button("Use my character", false);
        useMine.addActionListener(e -> {
            auto = true;
            changed();
        });
        row.add(useMine);
        row.setAlignmentX(LEFT_ALIGNMENT);
        JPanel row2 = new JPanel(new FlowLayout(FlowLayout.LEFT, 6, 0));
        row2.setOpaque(false);
        row2.add(compare);
        row2.setAlignmentX(LEFT_ALIGNMENT);
        top.add(row);
        top.add(Box.createVerticalStrut(8));
        top.add(row2);
        add(top, BorderLayout.NORTH);
        DocumentListener typed = new DocumentListener() {
            public void insertUpdate(DocumentEvent e) { typed(); }
            public void removeUpdate(DocumentEvent e) { typed(); }
            public void changedUpdate(DocumentEvent e) { typed(); }
        };
        att.getDocument().addDocumentListener(typed);
        dex.getDocument().addDocumentListener(typed);
        DocumentListener refresh = new DocumentListener() {
            public void insertUpdate(DocumentEvent e) { changed(); }
            public void removeUpdate(DocumentEvent e) { changed(); }
            public void changedUpdate(DocumentEvent e) { changed(); }
        };
        def.getDocument().addDocumentListener(refresh);
        compare.getDocument().addDocumentListener(refresh);
        addHierarchyListener(e -> {
            if ((e.getChangeFlags() & java.awt.event.HierarchyEvent.SHOWING_CHANGED) != 0 && isShowing()) changed();
        });
    }

    private void typed() {
        if (filling) return;
        auto = false;
        changed();
    }

    private static JLabel label(String s) {
        JLabel l = new JLabel(s);
        l.setFont(Cute.font(Font.BOLD, 13));
        l.setForeground(Pixel.INK);
        return l;
    }

    private static int num(JTextField f, int fallback) {
        try {
            return Integer.parseInt(f.getText().trim());
        } catch (NumberFormatException e) {
            return fallback;
        }
    }

    private static String fmt(double v) {
        return String.format(Locale.ROOT, "%,.0f", v);
    }

    private static String name(int id) {
        try {
            return ItemInfo.of(id).name;
        } catch (Throwable e) {
            return "Item #" + id;
        }
    }

    @Override
    void fill() {
        MeTracker.Thing c = me.character();
        if (auto && c != null) {
            filling = true;
            att.setText(String.valueOf(Math.max(0, c.i(StatType.ATTACK_STAT, 0))));
            dex.setText(String.valueOf(Math.max(0, c.i(StatType.DEXTERITY_STAT, 0))));
            filling = false;
        }
        int a = num(att, 50), d = num(dex, 50), enemy = Math.max(0, num(def, 0));
        int exalt = c == null ? 0 : Math.max(0, c.i(StatType.EXALTATION_BONUS_DAMAGE, 0));
        int wisdom = c == null ? 0 : Math.max(0, c.i(StatType.WISDOM_STAT, 0));
        int condition = c == null ? 0 : c.i(StatType.CONDITION_STAT, 0);
        float mastery = c == null ? 1.0f : DpsDamage.masteryMultiplier(me.exalts(c.objectType));
        WeaponDps weapon = c == null ? null : WeaponDps.of(c.i(StatType.INVENTORY_0_STAT, -1));
        String[] equippedData = c == null ? null : me.equippedData();
        EnchantXml.Bonus weaponEnchant = EnchantXml.of(equippedData == null ? null : equippedData[0]);

        // ---- your weapon
        list.add(heading("your weapon", c == null ? null : AboutMe.objectName(c.objectType, "")));
        gap(8);
        if (weapon == null) {
            list.add(note(c == null ? "Load in on a character and your weapon's damage shows up here. You can still compare weapons below."
                    : "No weapon equipped, or the pup couldn't read its stats from the game files yet."));
        } else {
            JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
            row.setOpaque(false);
            List<Integer> one = new ArrayList<>();
            one.add(weapon.id);
            row.add(new AboutMe.ItemStrip(one, null));
            JLabel l = new JLabel("<html><b>" + esc(name(weapon.id)) + "</b><br>" + esc(weapon.damageText()) + "  ·  "
                    + String.format(Locale.ROOT, "%.2f", weapon.shotsPerSecond(d, weaponEnchant.rate())) + " shots a second"
                    + (weapon.procText(a, exalt, condition, wisdom, d, mastery, weaponEnchant, enemy,
                    stat -> weaponProcStat(c, stat)).isEmpty() ? "" : "<br>" + esc(weapon.procText(a, exalt, condition, wisdom, d, mastery, weaponEnchant, enemy, stat -> weaponProcStat(c, stat)))) + "</html>");
            l.setFont(Cute.font(Font.PLAIN, 13));
            l.setForeground(Pixel.INK);
            row.add(l);
            row.setMaximumSize(new Dimension(Integer.MAX_VALUE, row.getPreferredSize().height));
            list.add(left(row));
            gap(8);
            List<String[]> rows = new ArrayList<>();
            rows.add(new String[]{"Enemy DEF", "DPS"});
            boolean mineShown = false;
            for (int x : DEFS) {
                if (x == enemy) mineShown = true;
                rows.add(new String[]{x == enemy ? x + "  (yours)" : String.valueOf(x), fmt(weapon.dps(a, d, exalt, condition, mastery, weaponEnchant, wisdom, x, stat -> weaponProcStat(c, stat)))});
            }
            if (!mineShown) rows.add(new String[]{enemy + "  (yours)", fmt(weapon.dps(a, d, exalt, condition, mastery, weaponEnchant, wisdom, enemy, stat -> weaponProcStat(c, stat)))});
            list.add(table(rows));
        }
        // Equipped ability: damage per activation, never guessed DPS.
        int abilityId = c == null ? -1 : c.i(StatType.INVENTORY_1_STAT, -1);
        ItemXml.Info abilityInfo = abilityId > 0 ? ItemXml.of(abilityId) : null;
        AbilityUseXml.Damage abilityDamage = abilityInfo == null ? null : AbilityUseXml.fromXml(abilityInfo.xml, ItemXml::objectXml, ItemXml::objectXml);
        if (abilityDamage != null) {
            gap(16);
            list.add(heading("your ability", name(abilityId)));
            gap(6);
            if (abilityDamage.dashTrailDamage > 0)
                list.add(note("Dash trail: " + fmt(abilityDamage.dashTrailDamage) + " damage per dash activation, before enemy DEF."));
            if (abilityDamage.beeAttack != null) {
                AbilityUseXml.BeeAttack bees = abilityDamage.beeAttack;
                String attack = "Hivemaster bee attack: " + fmt(bees.damage) + " damage every "
                        + String.format(Locale.ROOT, "%.1f", bees.interval) + " seconds; "
                        + bees.beeCount + " bees summoned";
                if (bees.duration > 0) attack += " for " + String.format(Locale.ROOT, "%.0f", bees.duration) + " seconds";
                if (bees.range > 0) attack += " · " + bees.range + " tile range";
                list.add(note(attack + ". Read directly from the item's tooltip; not converted into DPS."));
                if (!bees.utilityEffect.isEmpty())
                    list.add(note("Red bee utility effect: " + bees.utilityEffect));
            }
            int abilityStat = abilityStat(c, abilityDamage.scalingStat);
            if (abilityStat < 0) {
                list.add(note("This ability has a damage effect, but its scaling stat is not supported yet. The pup is leaving the number out rather than guessing."));
            } else {
                if (abilityDamage.hasPoison()) {
                    list.add(note("Poison: about " + fmt(abilityDamage.poisonDelivered(abilityStat)) + " damage per use to one enemy (impact + DoT that lands before expiry). Poison is armor-piercing."));
                }
                if (abilityDamage.hasHex()) {
                    String value = "Hex blast: " + fmt(abilityDamage.hexBase(abilityStat)) + " base damage + " + fmt(abilityDamage.hexPerStack(abilityStat)) + " per consumed hex stack";
                    if (abilityDamage.hexStackMultiplier != 0) value += " (with the item stack multiplier)";
                    list.add(note(value + ". Actual damage depends on the hex stacks consumed."));
                }
                for (AbilityUseXml.Burst burst : abilityDamage.bursts) {
                    int stat = abilityStat(c, burst.scalingStat);
                    if (stat < 0) {
                        list.add(note("This ability also fires a projectile volley, but its scaling stat is not supported yet. The pup is leaving that number out rather than guessing."));
                        continue;
                    }
                    int shots = burst.shots(stat);
                    if (shots <= 0) continue;
                    int min = burst.min(stat), max = burst.max(stat);
                    String range = min == max ? fmt(min) : fmt(min) + "–" + fmt(max);
                    String value = "Projectile volley: " + range + " per projectile ×" + shots;
                    value += " (" + fmt((long) min * shots) + "–" + fmt((long) max * shots)
                            + " total if every projectile hits one enemy)";
                    if (burst.armorPiercing) value += " · armor piercing";
                    if (burst.hexGated()) value += " · when consuming " + burst.minHex + "–" + burst.maxHex + " hex stacks";
                    list.add(note(value + ". Damage is shown before enemy DEF."));
                }
                if (!abilityDamage.triggeredBursts.isEmpty()) {
                    list.add(note("Triggered projectile effects (not included in DPS; proc frequency is not established):"));
                    for (AbilityUseXml.TriggeredBurst triggered : abilityDamage.triggeredBursts) {
                        AbilityUseXml.Burst burst = triggered.burst;
                        int stat = abilityStat(c, burst.scalingStat);
                        if (stat < 0) {
                            list.add(note(triggered.trigger + ": projectile damage has an unsupported scaling stat, so its value is omitted."));
                            continue;
                        }
                        int shots = burst.shots(stat);
                        if (shots <= 0) continue;
                        int min = burst.min(stat), max = burst.max(stat);
                        String range = min == max ? fmt(min) : fmt(min) + "–" + fmt(max);
                        String value = triggered.trigger + ": " + range + " per projectile ×" + shots
                                + " (" + fmt((long) min * shots) + "–" + fmt((long) max * shots)
                                + " total if every projectile hits one enemy)";
                        if (burst.armorPiercing) value += " · armor piercing";
                        list.add(note(value + ". Damage per trigger, before enemy DEF."));
                    }
                }
                if (!abilityDamage.triggeredPoisons.isEmpty()) {
                    list.add(note("Triggered poison effects (not included in DPS; proc frequency is not established):"));
                    for (AbilityUseXml.TriggeredPoison poison : abilityDamage.triggeredPoisons) {
                        int stat = abilityStat(c, poison.scalingStat);
                        if (stat < 0) {
                            list.add(note(poison.trigger + ": poison has an unsupported scaling stat, so its value is omitted."));
                            continue;
                        }
                        int impact = poison.impact(stat), delivered = poison.delivered(stat);
                        String value = poison.trigger + ": " + fmt(impact) + " impact, "
                                + fmt(delivered) + " delivered total per enemy";
                        if (poison.duration > 0 && delivered > impact)
                            value += " (" + fmt(delivered - impact) + " DoT over " + fmt(poison.duration) + "s)";
                        list.add(note(value + " · armor piercing. Damage per trigger, before enemy DEF."));
                    }
                }
                if (!abilityDamage.triggeredDamageNovas.isEmpty()) {
                    list.add(note("Triggered Damage Nova effects (not included in DPS; proc frequency is not established):"));
                    for (AbilityUseXml.TriggeredDamageNova triggered : abilityDamage.triggeredDamageNovas) {
                        AbilityUseXml.DamageNova nova = triggered.nova;
                        int stat = abilityStat(c, nova.scalingStat);
                        if (stat < 0) {
                            list.add(note(triggered.trigger + ": Damage Nova has an unsupported scaling stat, so its value is omitted."));
                            continue;
                        }
                        int waves = nova.waves(stat), perWave = nova.perHit(stat);
                        if (waves <= 0 || perWave <= 0) continue;
                        String value = triggered.trigger + ": " + fmt(perWave) + " per wave × " + waves
                                + " = " + fmt(nova.total(stat)) + " theoretical damage to one enemy";
                        if (nova.range(stat) > 0) value += " · " + String.format(Locale.ROOT, "%.2f", nova.range(stat)) + " tile radius";
                        list.add(note(value + ". Damage per trigger if every wave hits; not DPS."));
                    }
                }
                for (AbilityUseXml.Trap trap : abilityDamage.traps) {
                    int stat = abilityStat(c, trap.scalingStat);
                    if (stat < 0) {
                        list.add(note("This trap has a damage effect, but its scaling stat is unsupported; the pup is leaving the number out rather than guessing."));
                        continue;
                    }
                    int trapHit = trap.trapDamage(stat), bombHit = trap.bombDamage(stat);
                    String value = "Trap: " + fmt(trapHit) + " damage";
                    if (bombHit > 0) value += " + " + fmt(bombHit) + " bomb damage per trigger";
                    list.add(note(value + ". Declared pre-DEF damage; actual hits depend on enemies triggering the trap."));
                }
                for (AbilityUseXml.VampireBlast blast : abilityDamage.vampireBlasts) {
                    int wis = abilityStat(c, "WIS");
                    if (wis < 0) {
                        list.add(note("Vampire Blast has damage, but the current WIS value is unavailable."));
                        continue;
                    }
                    String value = "Vampire Blast: " + fmt(blast.damage(wis)) + " damage per enemy";
                    if (blast.ignoreDef > 0) value += " · ignores " + fmt(blast.ignoreDef) + " DEF";
                    if (blast.heal > 0) value += " · heals " + fmt(blast.heal) + " HP";
                    if (blast.radius > 0) value += " · " + String.format(Locale.ROOT, "%.1f", blast.radius) + " tile radius";
                    list.add(note(value + ". Declared per activation; not converted into DPS."));
                }
                if (!abilityDamage.triggeredVampireBlasts.isEmpty()) {
                    list.add(note("Triggered Vampire Blast effects (not included in DPS; proc frequency is not established):"));
                    for (AbilityUseXml.TriggeredVampireBlast triggered : abilityDamage.triggeredVampireBlasts) {
                        AbilityUseXml.VampireBlast blast = triggered.blast;
                        int wis = abilityStat(c, "WIS");
                        if (wis < 0) {
                            list.add(note(triggered.trigger + ": Vampire Blast uses WIS scaling, but the current WIS value is unavailable."));
                            continue;
                        }
                        String value = triggered.trigger + ": " + fmt(blast.damage(wis)) + " damage per enemy";
                        if (blast.ignoreDef > 0) value += " · ignores " + fmt(blast.ignoreDef) + " DEF";
                        if (blast.heal > 0) value += " · heals " + fmt(blast.heal) + " HP";
                        if (blast.radius > 0) value += " · " + String.format(Locale.ROOT, "%.1f", blast.radius) + " tile radius";
                        list.add(note(value + ". Damage per trigger; not DPS."));
                    }
                }
                for (AbilityUseXml.DamageNova nova : abilityDamage.damageNovas) {
                    int stat = abilityStat(c, nova.scalingStat);
                    if (stat < 0) {
                        list.add(note("Damage Nova has an unsupported scaling stat; the pup is leaving the number out rather than guessing."));
                        continue;
                    }
                    int waves = nova.waves(stat), perWave = nova.perHit(stat);
                    if (waves <= 0 || perWave <= 0) continue;
                    String value = "Damage Nova: " + fmt(perWave) + " per wave × " + waves
                            + " = " + fmt(nova.total(stat)) + " theoretical damage to one enemy";
                    if (nova.range(stat) > 0) value += " · " + String.format(Locale.ROOT, "%.2f", nova.range(stat)) + " tile radius";
                    list.add(note(value + " if every wave hits. Declared per activation; not DPS."));
                }
                for (AbilityUseXml.SummonProjectile summon : abilityDamage.summons) {
                    int stat = abilityStat(c, summon.scalingStat);
                    if (stat < 0) {
                        list.add(note(summon.summonName + " summon has projectile damage, but its scaling stat is unsupported; the pup is leaving the number out rather than guessing."));
                        continue;
                    }
                    int min = summon.min(stat), max = summon.max(stat);
                    String range = min == max ? fmt(min) : fmt(min) + "–" + fmt(max);
                    String value = summon.summonName + " summon";
                    if (!summon.projectileName.isEmpty()) value += " (" + summon.projectileName + ")";
                    value += ": " + range + " damage per projectile hit";
                    if (summon.armorPiercing) value += " · armor piercing";
                    list.add(note(value + ". This is not a per-use total or DPS: the summon attacks over time, and its hit count/cadence is not declared."));
                }
                if (!abilityDamage.triggeredSummons.isEmpty()) {
                    list.add(note("Triggered summon projectile effects (not included in DPS; proc frequency and summon attack cadence are not established):"));
                    for (AbilityUseXml.TriggeredSummonProjectile triggered : abilityDamage.triggeredSummons) {
                        AbilityUseXml.SummonProjectile summon = triggered.summon;
                        int stat = abilityStat(c, summon.scalingStat);
                        if (stat < 0) {
                            list.add(note(triggered.trigger + ": " + summon.summonName
                                    + " summon projectile has an unsupported scaling stat, so its value is omitted."));
                            continue;
                        }
                        int min = summon.min(stat), max = summon.max(stat);
                        String range = min == max ? fmt(min) : fmt(min) + "–" + fmt(max);
                        String value = triggered.trigger + ": " + summon.summonName + " summon";
                        if (!summon.projectileName.isEmpty()) value += " (" + summon.projectileName + ")";
                        value += ": " + range + " damage per projectile hit";
                        if (summon.armorPiercing) value += " · armor piercing";
                        list.add(note(value + ". Damage per summon hit; not a per-trigger total or DPS."));
                    }
                }
                for (AbilityUseXml.Lightning lightning : abilityDamage.lightning) {
                    int wis = abilityStat(c, "WIS");
                    if (wis < 0) {
                        list.add(note("This lightning ability uses WIS scaling, but the current WIS value is unavailable."));
                        continue;
                    }
                    if (lightning.maxTargets > 0 || lightning.totalDamage > 0) {
                        String chain = "Lightning chain: " + fmt(lightning.chainDamage(wis))
                                + " on the first enemy; up to " + fmt(lightning.chainTargets(wis))
                                + " targets, " + fmt(lightning.chainTotal(wis))
                                + " theoretical damage across the full chain (with falloff).";
                        list.add(note(chain));
                    }
                    if (lightning.hasShockblast()) {
                        int stat = abilityStat(c, lightning.scalingStat);
                        if (stat < 0) {
                            list.add(note("The lightning shockblast has an unsupported scaling stat, so its damage is omitted."));
                        } else {
                            String shock = "Shockblast: " + fmt(lightning.shockPerEnemy(stat))
                                    + " per enemy over " + fmt(lightning.aoeActivationCount)
                                    + " pulses; up to " + fmt(lightning.shockTargets(wis))
                                    + " targets (" + fmt(lightning.shockTotal(stat, wis))
                                    + " theoretical total if every pulse hits every target)";
                            if (lightning.aoeRange > 0 || lightning.statModRadius > 0)
                                shock += "; radius " + String.format(Locale.ROOT, "%.2f", lightning.shockRadius(wis)) + " tiles";
                            list.add(note(shock + "."));
                        }
                    }
                }
            }
            gap(4);
            list.add(small("Per activation, not DPS. The pup does not invent an ability cooldown or assume every target is hit."));
        }

        gap(6);
        list.add(note("Damage per second if every shot hits, at ATT " + a + " and DEX " + d
                + (exalt > 0 ? " with your exaltation damage bonus" : "") + (mastery > 1.0f ? String.format(Locale.ROOT, " and %.1f%% Exaltation Mastery", (mastery - 1.0f) * 100.0f) : "")
                + ". Weak and Damaging are included when active. Your equipped weapon's damage and fire-rate enchantments are included when game data is available. Supported unconditional PoisonGrenade, projectile Bleeding and external BulletCreate weapon procs are estimated from item XML; equipped ability PoisonGrenade, hex, projectile volleys, Lightning, Trap, Vampire Blast, Damage Nova and Kensei Dash trail damage are shown separately per use, without guessed cooldowns; summoned creature projectile damage is shown per hit only, not converted into DPS; triggered projectile effects are shown per trigger without assuming their frequency; conditional and unsupported effects are excluded. Other-weapon comparisons use their own item proc data but no enchantment data. "
                + "Type your own ATT, DEX or enemy DEF above to try other numbers."));

        // ---- your other weapons (vault and characters), best first for this enemy
        int slot = weapon != null ? weapon.slotType : -1;
        Map<Integer, String> yours = new LinkedHashMap<>();
        for (int id : vault.vault()) if (id > 0) yours.putIfAbsent(id, "Vault");
        for (int id : vault.gifts()) if (id > 0) yours.putIfAbsent(id, "Gift chest");
        for (CharacterBags.Char ch : CharacterBags.of(mine)) {
            for (int id : ch.gear) if (id > 0) yours.putIfAbsent(id, AboutMe.objectName(ch.classType, "a character"));
            for (int id : ch.bags) if (id > 0) yours.putIfAbsent(id, AboutMe.objectName(ch.classType, "a character"));
        }
        List<Object[]> ranked = new ArrayList<>();
        for (Map.Entry<Integer, String> e : yours.entrySet()) {
            WeaponDps w = WeaponDps.of(e.getKey());
            if (w == null || (slot > 0 && w.slotType != slot) || (weapon != null && w.id == weapon.id)) continue;
            ranked.add(new Object[]{w, e.getValue(), w.dps(a, d, exalt, condition, mastery, new EnchantXml.Bonus(), wisdom, enemy,
                    stat -> weaponProcStat(c, stat))});
        }
        ranked.sort((x, y) -> Double.compare((double) y[2], (double) x[2]));
        if (!ranked.isEmpty()) {
            gap(16);
            list.add(heading("your other weapons", "vs DEF " + enemy));
            gap(8);
            List<String[]> rows = new ArrayList<>();
            rows.add(new String[]{"Weapon", "DPS", "vs yours", "Where"});
            double base = weapon == null ? 0 : weapon.dps(a, d, exalt, condition, mastery, new EnchantXml.Bonus(), wisdom, enemy,
                    stat -> weaponProcStat(c, stat));
            for (int i = 0; i < Math.min(12, ranked.size()); i++) {
                WeaponDps w = (WeaponDps) ranked.get(i)[0];
                double v = (double) ranked.get(i)[2];
                rows.add(new String[]{name(w.id), fmt(v), base > 0 ? pct(v, base) : "", (String) ranked.get(i)[1]});
            }
            list.add(table(rows));
        }

        // ---- compare any weapon by name
        String q = compare.getText().trim().toLowerCase(Locale.ROOT);
        if (!q.isEmpty()) {
            gap(16);
            list.add(heading("compare", "vs DEF " + enemy));
            gap(8);
            List<Object[]> found = new ArrayList<>();
            for (int id : ItemXml.ids()) {
                String n = name(id);
                if (!n.toLowerCase(Locale.ROOT).contains(q)) continue;
                WeaponDps w = WeaponDps.of(id);
                if (w == null) continue;
                found.add(new Object[]{w, n, w.dps(a, d, exalt, condition, mastery, new EnchantXml.Bonus(), wisdom, enemy, stat -> weaponProcStat(c, stat))});
            }
            found.sort((x, y) -> Double.compare((double) y[2], (double) x[2]));
            if (found.isEmpty()) {
                list.add(note("No weapon called \"" + compare.getText().trim() + "\" in the game files."));
            } else {
                List<String[]> rows = new ArrayList<>();
                rows.add(new String[]{"Weapon", "Damage", "DPS", "vs yours"});
                double base = weapon == null ? 0 : weapon.dps(a, d, exalt, condition, mastery, new EnchantXml.Bonus(), wisdom, enemy, stat -> weaponProcStat(c, stat));
                for (int i = 0; i < Math.min(15, found.size()); i++) {
                    WeaponDps w = (WeaponDps) found.get(i)[0];
                    double v = (double) found.get(i)[2];
                    rows.add(new String[]{(String) found.get(i)[1], w.damageText(), fmt(v), base > 0 ? pct(v, base) : ""});
                }
                list.add(table(rows));
                if (found.size() > 15) {
                    gap(4);
                    list.add(small("...and " + (found.size() - 15) + " more: type more of the name"));
                }
            }
        }
    }

    private static int weaponProcStat(MeTracker.Thing c, String stat) {
        if (stat == null || stat.trim().isEmpty()) return 0;
        return c == null ? -1 : abilityStat(c, stat);
    }

    private static int abilityStat(MeTracker.Thing c, String stat) {
        if (stat == null || stat.trim().isEmpty()) return 0;
        String key = stat.trim().toUpperCase(Locale.ROOT);
        String[] candidates;
        switch (key) {
            case "ATT": case "ATTACK": candidates = new String[]{"ATTACK_STAT"}; break;
            case "DEX": case "DEXTERITY": candidates = new String[]{"DEXTERITY_STAT"}; break;
            case "WIS": case "WISDOM": candidates = new String[]{"WISDOM_STAT"}; break;
            case "DEF": case "DEFENSE": candidates = new String[]{"DEFENSE_STAT"}; break;
            case "SPD": case "SPEED": candidates = new String[]{"SPEED_STAT"}; break;
            case "VIT": case "VITALITY": candidates = new String[]{"VITALITY_STAT"}; break;
            case "MAXMP": case "MAXMANA": case "MP": case "MAHMP":
                candidates = new String[]{"MAX_MP_STAT", "MAXMP_STAT", "MAXMP"}; break;
            case "MAXHP": case "MAX_HP": case "HP":
                candidates = new String[]{"MAX_HP_STAT", "MAXHP_STAT", "MAXHP"}; break;
            default: return -1;
        }
        for (String candidate : candidates) {
            try { return Math.max(0, c.i(StatType.valueOf(candidate), 0)); }
            catch (IllegalArgumentException ignored) { }
        }
        return -1;
    }

    private static String pct(double v, double base) {
        double p = (v / base - 1) * 100;
        return Math.abs(p) < 0.5 ? "same" : String.format(Locale.ROOT, "%+.0f%%", p);
    }

    private static String esc(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }
}
