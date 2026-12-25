package whitebag;

import javax.swing.*;
import java.awt.*;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Set;
import java.util.TreeMap;
import java.util.HashSet;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Private 2.34.x Enchant planner foundation.
 *
 * Reads the live character, vault snapshot and extracted game XML to build a cautious planning view.
 * Costs and odds are shown only where the source data supports them.
 */
final class EnchantPlannerPage extends MoreTabs.Page {
    private final MeTracker me;
    private final VaultStore vault;
    private final String[] gearNames = {"Weapon", "Ability", "Armor", "Ring"};
    private int selectedItemType = -1;
    private int selectedSlotCount = 0;
    private int selectedArtifactType = -1;
    private boolean keepCurrentRolls = true;
    private final List<GoalTarget> goalTargets = new ArrayList<>();
    private String liveStatus = "Waiting for an enchantment data change in the vault.";

    private static final class GoalTarget {
        String enchantmentId = "";
        int minimumTier = 1;
        boolean have;
    }

    EnchantPlannerPage(MeTracker me, VaultStore vault) {
        this.me = me;
        this.vault = vault;
        ItemXml.whenLoaded = this::changed;
        EnchantData.whenLoaded = this::changed;
        ItemXml.startLoading();
        EnchantData.startLoading();
    }

    @Override
    void prepare() {
        ItemXml.startLoading();
        EnchantData.startLoading();
    }

    @Override
    void fill() {
        list.add(AboutMe.left(new Pixel.Heading("Enchant calculator", 3)));
        gap(2);
        list.add(AboutMe.left(Pixel.note("The cheapest way to the enchants you want, and roughly how much dust it takes. Odds come from your game files.")));
        gap(12);
        MeTracker.Thing character = me.character();
        EnchantData data = EnchantData.peek();
        list.add(AboutMe.left(gearBar(data)));
        gap(14);

        // Two equal columns (GridBag would fall back to minimum sizes and squash the number tiles when space is tight).
        JPanel cols = new JPanel(new GridLayout(1, 2, 14, 0));
        cols.setOpaque(false);
        JPanel left = column(), right = column();
        cols.add(left);
        cols.add(right);
        addPlannerControls(data, character, left, right);
        list.add(AboutMe.left(cols));
        gap(10);
        list.add(AboutMe.left(Pixel.note(data == null ? "Reading the enchant rules from your game files…"
                : data.enchantments().size() + " enchants, " + data.pools().size() + " pools and "
                + data.artifacts().size() + " artifacts read from your game files. Lock costs and the live Enchanter aren't counted yet.")));
    }

    /** A vertical stack for one side of the two columns. */
    private static JPanel column() {
        JPanel p = new JPanel();
        p.setOpaque(false);
        p.setLayout(new BoxLayout(p, BoxLayout.Y_AXIS));
        return p;
    }

    /** A soft rounded block with a small heading. */
    private static MeCards.Block block(String title) {
        MeCards.Block b = new MeCards.Block();
        if (title != null) {
            JLabel t = new JLabel(title.toUpperCase(java.util.Locale.ROOT));
            t.setFont(Cute.font(Font.BOLD, 11));
            t.setForeground(Pixel.MUTED);
            t.setAlignmentX(Component.LEFT_ALIGNMENT);
            b.add(t);
            b.add(Box.createVerticalStrut(8));
        }
        return b;
    }

    /** A quiet note that wraps instead of being cut off with "…". */
    private static JLabel wrap(String text) {
        JLabel l = new JLabel("<html><div style='width:340px'>" + escape(text) + "</div></html>");
        l.setFont(Cute.font(Font.PLAIN, 12));
        l.setForeground(Pixel.MUTED);
        return l;
    }

    private static void put(JComponent into, JComponent c) {
        c.setAlignmentX(Component.LEFT_ALIGNMENT);
        into.add(c);
    }

    /** Your four worn items in a row (click one to plan it) and the whole set's base reroll dust. */
    private JComponent gearBar(EnchantData data) {
        JPanel row = new JPanel(new GridLayout(1, 0, 10, 0));
        row.setOpaque(false);
        int[] equipped = me.equipped(), rarities = me.equippedRarity();
        Map<String, Integer> totals = new TreeMap<>();
        for (int i = 0; i < 4; i++) {
            int id = equipped == null || i >= equipped.length ? -1 : equipped[i];
            int rarity = rarities == null || i >= rarities.length ? 0 : rarities[i];
            String rarityName = rarity >= 1 && rarity <= 4 ? Enchant.values()[rarity].label : "";
            String line = id <= 0 ? "Empty" : ItemInfo.of(id).name;
            String cost = "";
            if (data != null && id > 0 && rarity >= 1 && rarity <= 4) {
                EnchantData.Equipment eq = data.equipment(id);
                Integer dust = data.baseItemDust(id, rarity);
                if (eq != null && dust != null) {
                    cost = dust + " " + dustName(eq.dustType);
                    totals.merge(eq.dustType, dust, Integer::sum);
                }
            }
            AboutMe.Card card = new AboutMe.Card(id, gearNames[i], line, (rarityName + (cost.isEmpty() ? "" : " · " + cost)).trim());
            final int pick = id;
            if (id > 0) {
                card.setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
                card.setToolTipText("Plan this item");
                card.addMouseListener(new java.awt.event.MouseAdapter() {
                    @Override public void mouseClicked(java.awt.event.MouseEvent e) {
                        selectedItemType = pick;
                        selectedSlotCount = 0;
                        changed();
                    }
                });
            }
            row.add(card);
        }
        StringBuilder total = new StringBuilder();
        for (Map.Entry<String, Integer> e : totals.entrySet()) {
            if (total.length() > 0) total.append(" + ");
            total.append(e.getValue()).append(" ").append(dustName(e.getKey()));
        }
        JPanel bar = new JPanel(new BorderLayout(12, 0));
        bar.setOpaque(false);
        bar.add(row, BorderLayout.CENTER);
        if (equipped == null) {
            bar.add(AboutMe.left(Pixel.note("Load into the game and your gear shows up here.")), BorderLayout.SOUTH);
        } else {
            JComponent tile = Pixel.statTile("WHOLE SET", total.length() == 0 ? "–" : total.toString(), "one reroll of each, no locks", Pixel.TONE_LAV);
            tile.setPreferredSize(new Dimension(230, 76));
            bar.add(tile, BorderLayout.EAST);
        }
        return bar;
    }

    /** "redDust" to "red". */
    private static String dustName(String type) {
        return type == null ? "" : type.replace("Dust", "").toLowerCase(java.util.Locale.ROOT);
    }

    private static final class ItemChoice {
        final int type; final String name;
        ItemChoice(int type,String name){this.type=type;this.name=name;}
        public String toString(){return name;}
    }
    private static final class GoalChoice {
        final String id; final String name;
        GoalChoice(String id,String name){this.id=id;this.name=name;}
        public String toString(){return name;}
    }
    private static final class ArtifactChoice {
        final int type; final String name;
        ArtifactChoice(int type,String name){this.type=type;this.name=name;}
        public String toString(){return name;}
    }
    private void addPlannerControls(EnchantData data, MeTracker.Thing character, JPanel left, JPanel right) {
        MeCards.Block item = block("Item");
        put(left, item);
        if (data == null || !ItemXml.ready()) {
            put(item, wrap("The pup is still reading the game files."));
            return;
        }
        Map<Integer, String> options = new LinkedHashMap<>();
        int[] equipped = me.equipped();
        if (equipped != null) for (int id : equipped) if (id > 0 && data.equipment(id) != null) options.put(id, ItemInfo.of(id).name + " · wearing");
        VaultStore.Copy copy = vault.copy(Owned.seasonal(character));
        for (int id : concat(copy.vault, copy.gifts)) if (id > 0 && data.equipment(id) != null) options.putIfAbsent(id, ItemInfo.of(id).name + " · vault");
        if (options.isEmpty()) {
            put(item, wrap("No gear to enchant yet. Load into the game, or visit your vault."));
            return;
        }
        List<ItemChoice> choices = new ArrayList<>();
        for (Map.Entry<Integer, String> e : options.entrySet()) choices.add(new ItemChoice(e.getKey(), e.getValue()));
        if (!options.containsKey(selectedItemType)) selectedItemType = choices.get(0).type;
        JComboBox<ItemChoice> itemBox = new JComboBox<>(choices.toArray(new ItemChoice[0]));
        for (int i = 0; i < choices.size(); i++) if (choices.get(i).type == selectedItemType) itemBox.setSelectedIndex(i);
        itemBox.addActionListener(e -> {
            ItemChoice ch = (ItemChoice) itemBox.getSelectedItem();
            if (ch != null) { selectedItemType = ch.type; selectedSlotCount = 0; changed(); }
        });
        put(item, formRow("Item", itemBox));
        item.add(Box.createVerticalStrut(4));
        put(item, wrap(dustLine(data, selectedItemType)));

        int initialSlots = selectedSlotCount > 0 ? selectedSlotCount : 1;
        if (equipped != null && selectedSlotCount == 0) {
            int[] rarities = me.equippedRarity();
            for (int i = 0; i < equipped.length; i++)
                if (equipped[i] == selectedItemType && rarities != null && i < rarities.length && rarities[i] > 0) initialSlots = rarities[i];
        }
        selectedSlotCount = Math.max(1, Math.min(4, initialSlots));
        item.add(Box.createVerticalStrut(10));
        put(item, small("Rarity · how many slots it has"));
        String[] rarityNames = new String[4];
        for (int r = 1; r <= 4; r++) {
            Integer d = data.baseItemDust(selectedItemType, r);
            rarityNames[r - 1] = Enchant.values()[r].label + (d == null ? "" : " · " + d);
        }
        JPanel rarityRow = new JPanel(new GridLayout(1, 4, 6, 0));
        rarityRow.setOpaque(false);
        for (int r = 1; r <= 4; r++) {
            final int slots = r;
            Pixel.Button b = new Pixel.Button(rarityNames[r - 1], r == selectedSlotCount);
            b.addActionListener(e -> { selectedSlotCount = slots; changed(); });
            rarityRow.add(b);
        }
        put(item, rarityRow);

        // ---- the enchants you want
        List<GoalChoice> goals = new ArrayList<>();
        for (EnchantData.Enchantment en : data.enchantments())
            if (en.id != null && !en.id.isEmpty() && en.name != null && !en.name.isEmpty() && en.labels.contains("ROLLABLE"))
                goals.add(new GoalChoice(en.id, en.name));
        goals.sort(Comparator.comparing(g -> g.name, String.CASE_INSENSITIVE_ORDER));
        Set<String> existing = keptEnchantments(selectedItemType, equipped, character);
        Set<String> kept = keepCurrentRolls ? existing : Collections.emptySet();
        List<EnchantData.Artifact> availableArtifacts = new ArrayList<>();
        Map<Integer, Integer> owned = new LinkedHashMap<>();
        for (int id : concat(copy.vault, copy.gifts)) if (id > 0) {
            EnchantData.Artifact a = data.artifact(id);
            if (a == null) continue;
            owned.merge(a.type, 1, Integer::sum);
            if (availableArtifacts.stream().noneMatch(x -> x.type == a.type)) availableArtifacts.add(a);
        }
        availableArtifacts.sort(Comparator.comparing(a -> a.name, String.CASE_INSENSITIVE_ORDER));
        if (availableArtifacts.stream().noneMatch(a -> a.type == selectedArtifactType)) selectedArtifactType = -1;
        EnchantData.Artifact selectedArtifact = data.artifact(selectedArtifactType);

        if (!goals.isEmpty()) {
            if (goalTargets.isEmpty()) goalTargets.add(new GoalTarget());
            for (GoalTarget target : goalTargets)
                if (goals.stream().noneMatch(g -> g.id.equals(target.enchantmentId))) target.enchantmentId = goals.get(0).id;
            MeCards.Block want = block("Enchants");
            left.add(Box.createVerticalStrut(12));
            put(left, want);
            put(want, wrap(liveStatus));
            want.add(Box.createVerticalStrut(6));
            for (int goalIndex = 0; goalIndex < goalTargets.size(); goalIndex++) {
                final int index = goalIndex;
                GoalTarget target = goalTargets.get(index);
                boolean automaticallyOwned = goalAlreadySatisfied(data, target, existing);
                boolean has = target.have || automaticallyOwned;
                JPanel row = new JPanel(new BorderLayout(8, 4)) {
                    @Override protected void paintComponent(Graphics g0) {
                        Graphics2D g = (Graphics2D) g0.create();
                        Cute.smooth(g);
                        g.setColor(Pixel.SHEET);
                        g.fill(Pixel.round(0, 0, getWidth(), getHeight(), 12));
                        g.setColor(has ? Pixel.MINT_INK : Pixel.PRIMARY);
                        g.fillRect(0, 6, 4, getHeight() - 12);
                        g.dispose();
                    }
                    @Override public Dimension getMaximumSize() { return new Dimension(Integer.MAX_VALUE, getPreferredSize().height); }
                };
                row.setOpaque(false);
                row.setBorder(BorderFactory.createEmptyBorder(8, 12, 8, 8));
                JComboBox<GoalChoice> goalBox = new JComboBox<>(goals.toArray(new GoalChoice[0]));
                for (int i = 0; i < goals.size(); i++) if (goals.get(i).id.equals(target.enchantmentId)) goalBox.setSelectedIndex(i);
                goalBox.addActionListener(e -> {
                    GoalChoice g = (GoalChoice) goalBox.getSelectedItem();
                    if (g != null) { target.enchantmentId = g.id; changed(); }
                });
                int maxTier = maximumTierForGoal(data, target.enchantmentId);
                if (target.minimumTier > maxTier) target.minimumTier = maxTier;
                Integer[] tierOptions = new Integer[maxTier];
                for (int tier = 1; tier <= maxTier; tier++) tierOptions[tier - 1] = tier;
                JComboBox<Integer> tierBox = new JComboBox<>(tierOptions);
                tierBox.setSelectedItem(target.minimumTier);
                tierBox.setToolTipText("This tier or better");
                tierBox.addActionListener(e -> { target.minimumTier = (Integer) tierBox.getSelectedItem(); changed(); });
                JPanel controls = new JPanel(new FlowLayout(FlowLayout.RIGHT, 6, 0));
                controls.setOpaque(false);
                JLabel tierLabel = small("tier");
                controls.add(tierLabel);
                controls.add(tierBox);
                Pixel.Button state = new Pixel.Button(has ? "HAS IT" : "WANT", !has);
                state.setToolTipText(automaticallyOwned ? "It's already on this item" : "Click to switch between has it and want");
                state.setEnabled(!automaticallyOwned);
                state.addActionListener(e -> { target.have = !target.have; changed(); });
                controls.add(state);
                if (goalTargets.size() > 1) {
                    Pixel.Button remove = new Pixel.Button("×", false);
                    remove.setToolTipText("Remove");
                    remove.addActionListener(e -> { if (goalTargets.size() > 1) { goalTargets.remove(index); changed(); } });
                    controls.add(remove);
                }
                row.add(goalBox, BorderLayout.CENTER);
                row.add(controls, BorderLayout.EAST);
                put(want, row);
                want.add(Box.createVerticalStrut(6));
            }
            Pixel.Button addGoal = new Pixel.Button("+ another enchant", false);
            addGoal.setEnabled(goalTargets.size() < 8);
            addGoal.addActionListener(e -> { if (goalTargets.size() < 8) { goalTargets.add(new GoalTarget()); changed(); } });
            put(want, addGoal);
            JCheckBox keep = new JCheckBox("Keep the other enchants already on it", keepCurrentRolls);
            keep.setOpaque(false); keep.setFont(Cute.font(Font.PLAIN, 12)); keep.setForeground(Pixel.INK);
            keep.setEnabled(!existing.isEmpty());
            keep.addActionListener(e -> { keepCurrentRolls = keep.isSelected(); changed(); });
            want.add(Box.createVerticalStrut(4));
            put(want, keep);
        }

        // ---- artifacts
        MeCards.Block arts = block("Artifact");
        left.add(Box.createVerticalStrut(12));
        put(left, arts);
        List<ArtifactChoice> artifactChoices = new ArrayList<>();
        artifactChoices.add(new ArtifactChoice(-1, "No artifact"));
        for (EnchantData.Artifact a : availableArtifacts)
            artifactChoices.add(new ArtifactChoice(a.type, a.name + " · " + a.dustAmount + " " + dustName(a.dustType)));
        JComboBox<ArtifactChoice> artifactBox = new JComboBox<>(artifactChoices.toArray(new ArtifactChoice[0]));
        for (int i = 0; i < artifactChoices.size(); i++) if (artifactChoices.get(i).type == selectedArtifactType) artifactBox.setSelectedIndex(i);
        artifactBox.addActionListener(e -> {
            ArtifactChoice a = (ArtifactChoice) artifactBox.getSelectedItem();
            if (a != null) { selectedArtifactType = a.type; changed(); }
        });
        put(arts, formRow("Use", artifactBox));
        if (owned.isEmpty()) {
            arts.add(Box.createVerticalStrut(6));
            put(arts, wrap(copy.at == 0 ? "Visit your vault so the pup can see your artifacts." : "No artifacts in your vault or gift chest."));
        } else {
            JPanel chips = new JPanel(new FlowLayout(FlowLayout.LEFT, 6, 6));
            chips.setOpaque(false);
            Map<String, Integer> charges = new LinkedHashMap<>();
            Map<String, Boolean> inUse = new HashMap<>();
            for (Map.Entry<Integer, Integer> e : owned.entrySet()) {
                EnchantData.Artifact a = data.artifact(e.getKey());
                java.util.regex.Matcher m = java.util.regex.Pattern.compile("^(.*?) x(\\d+)$").matcher(a.name);
                String base = m.matches() ? m.group(1) : a.name;
                int each = m.matches() ? Integer.parseInt(m.group(2)) : 1;
                charges.merge(base, each * e.getValue(), Integer::sum);
                if (a.type == selectedArtifactType) inUse.put(base, true);
            }
            for (Map.Entry<String, Integer> e : charges.entrySet())
                chips.add(chip(e.getKey() + " ×" + e.getValue(), inUse.containsKey(e.getKey())));
            put(arts, chips);
        }
        if (selectedArtifact != null) put(arts, wrap(selectedArtifact.dustAmount + " " + dustName(selectedArtifact.dustType)
                + " each enchant · " + Math.round(selectedArtifact.consumeProbability * 100) + "% chance it's used up"));

        // ---- the answer
        EnchantData.Equipment eq = data.equipment(selectedItemType);
        Integer dust = data.baseItemDust(selectedItemType, selectedSlotCount);
        double averageRolls = 0.0, averageArtifactDust = 0.0, expectedConsumed = 0.0;
        long luckyRolls = 0, unluckyRolls = 0;
        List<String[]> steps = new ArrayList<>();
        for (GoalTarget target : goalTargets) {
            if (target.have || goalAlreadySatisfied(data, target, existing)) continue;
            int effectiveMinimumTier = data.minimumTierForGoal(target.enchantmentId, target.minimumTier);
            Double p = data.probabilityForEquipmentGoal(selectedItemType, data.goalLabels(target.enchantmentId), effectiveMinimumTier, kept,
                    selectedArtifact == null ? null : selectedArtifact.pool);
            String name = goalName(goals, target.enchantmentId) + (effectiveMinimumTier > 0 && maximumTierForGoal(data, target.enchantmentId) > effectiveMinimumTier ? " or better" : "");
            if (p == null || p <= 0.0) {
                steps.add(new String[]{"Roll for " + name, p == null ? "No odds for this item and artifact" : "Can't roll on this item with what you're keeping"});
                continue;
            }
            int lucky = geometricRolls(p, 0.10), unlucky = geometricRolls(p, 0.90);
            double average = 1.0 / p;
            luckyRolls += lucky; unluckyRolls += unlucky; averageRolls += average;
            if (selectedArtifact != null) {
                averageArtifactDust += average * selectedArtifact.dustAmount;
                expectedConsumed += average * selectedArtifact.consumeProbability;
            }
            String each = dust == null ? "" : " · " + dust + " " + dustName(eq.dustType)
                    + (selectedArtifact == null ? "" : " + " + selectedArtifact.dustAmount + " " + dustName(selectedArtifact.dustType)) + " each";
            steps.add(new String[]{(selectedArtifact == null ? "Roll for " : "Use " + selectedArtifact.name.replaceAll(" x\\d+$", "") + ", roll for ") + name,
                    "1 in " + oneIn(p) + " per slot roll" + each + " · about " + Math.round(Math.ceil(average)) + " enchants"});
        }

        MeCards.Block answer = block("On average, this item costs");
        put(right, answer);
        if (dust == null || eq == null) {
            put(answer, wrap("The game files don't list a cost for this item."));
        } else if (averageRolls <= 0) {
            put(answer, wrap(steps.isEmpty() ? "Nothing to roll for: add an enchant you want." : "None of these can roll on this item."));
        } else {
            JPanel tiles = new JPanel(new GridLayout(1, 0, 10, 0));
            tiles.setOpaque(false);
            long avgItem = (long) Math.ceil(averageRolls * dust);
            tiles.add(Pixel.statTile(dustName(eq.dustType).toUpperCase(java.util.Locale.ROOT) + " DUST", String.format(java.util.Locale.ROOT, "%,d", avgItem),
                    String.format(java.util.Locale.ROOT, "%,d lucky · %,d unlucky", luckyRolls * dust, unluckyRolls * dust), toneFor(eq.dustType)));
            if (selectedArtifact != null) {
                long avgArt = (long) Math.ceil(averageArtifactDust);
                tiles.add(Pixel.statTile(dustName(selectedArtifact.dustType).toUpperCase(java.util.Locale.ROOT) + " DUST", String.format(java.util.Locale.ROOT, "%,d", avgArt),
                        String.format(java.util.Locale.ROOT, "%,d lucky · %,d unlucky", luckyRolls * selectedArtifact.dustAmount, unluckyRolls * selectedArtifact.dustAmount),
                        toneFor(selectedArtifact.dustType)));
            }
            put(answer, tiles);
            answer.add(Box.createVerticalStrut(8));
            put(answer, wrap(String.format(java.util.Locale.ROOT, "About %.0f enchants in all (lucky %d, unlucky %d: 1 in 10 runs is luckier or unluckier).",
                    averageRolls, luckyRolls, unluckyRolls)
                    + (selectedArtifact == null ? "" : String.format(java.util.Locale.ROOT, " About %.1f %s get used up.", expectedConsumed, selectedArtifact.name.replaceAll(" x\\d+$", "")))));
        }

        if (!steps.isEmpty()) {
            MeCards.Block route = block("Steps");
            right.add(Box.createVerticalStrut(12));
            put(right, route);
            int n = 1;
            for (String[] st : steps) {
                put(route, step(n++, st[0], st[1]));
                route.add(Box.createVerticalStrut(6));
            }
            put(route, wrap("Each step is worked out on its own, one after another. The chance of a hit on any of several open slots, and lock costs, aren't counted yet."));
        }
    }

    private static int toneFor(String dustType) {
        String d = dustName(dustType);
        return d.startsWith("green") ? Pixel.TONE_MINT : d.startsWith("red") ? Pixel.TONE_PINK : Pixel.TONE_LAV;
    }

    private static String oneIn(double p) {
        double n = 1.0 / p;
        return n < 10 ? String.format(java.util.Locale.ROOT, "%.1f", n) : String.format(java.util.Locale.ROOT, "%,d", Math.round(n));
    }

    private static String goalName(List<GoalChoice> goals, String id) {
        for (GoalChoice g : goals) if (g.id.equals(id)) return g.name;
        return id;
    }

    private static String dustLine(EnchantData data, int itemType) {
        EnchantData.Equipment eq = data.equipment(itemType);
        return eq == null ? "" : "Rolls with " + dustName(eq.dustType) + " dust";
    }

    private static JLabel small(String text) {
        JLabel l = new JLabel(text);
        l.setFont(Cute.font(Font.BOLD, 12));
        l.setForeground(Pixel.MUTED);
        return l;
    }

    /** A rounded pill, filled when it's the artifact in use. */
    private static JComponent chip(String text, boolean on) {
        JLabel l = new JLabel(text) {
            @Override protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                g.setColor(on ? Pixel.PRIMARY : Pixel.SHEET);
                g.fill(Pixel.round(0, 0, getWidth(), getHeight(), getHeight()));
                g.dispose();
                super.paintComponent(g0);
            }
        };
        l.setFont(Cute.font(Font.BOLD, 12));
        l.setForeground(on ? Pixel.CHOSEN_TEXT : Pixel.INK);
        l.setBorder(BorderFactory.createEmptyBorder(5, 11, 5, 11));
        return l;
    }

    /** One numbered step: a round number, a bold line and a quiet line under it. */
    private static JComponent step(int n, String title, String detail) {
        JPanel p = new JPanel(new BorderLayout(10, 0)) {
            @Override public Dimension getMaximumSize() { return new Dimension(Integer.MAX_VALUE, getPreferredSize().height); }
        };
        p.setOpaque(false);
        JLabel num = new JLabel(String.valueOf(n), SwingConstants.CENTER) {
            @Override protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                g.setColor(n == 1 ? Pixel.PRIMARY : Pixel.LAV);
                g.fillOval(0, 0, 28, 28);
                g.dispose();
                super.paintComponent(g0);
            }
            @Override public Dimension getPreferredSize() { return new Dimension(28, 28); }
        };
        num.setFont(Cute.font(Font.BOLD, 13));
        num.setForeground(n == 1 ? Pixel.CHOSEN_TEXT : Pixel.INK);
        num.setVerticalAlignment(SwingConstants.CENTER);
        JPanel numWrap = new JPanel(new BorderLayout());
        numWrap.setOpaque(false);
        numWrap.add(num, BorderLayout.NORTH);
        JLabel text = new JLabel("<html><b>" + escape(title) + "</b><br><span style='color:#7C7196'>" + escape(detail) + "</span></html>") {
            @Override protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                g.setColor(Pixel.SHEET);
                g.fill(Pixel.round(0, 0, getWidth(), getHeight(), 14));
                g.dispose();
                super.paintComponent(g0);
            }
        };
        text.setFont(Cute.font(Font.PLAIN, 13));
        text.setForeground(Pixel.INK);
        text.setBorder(BorderFactory.createEmptyBorder(8, 12, 8, 12));
        p.add(numWrap, BorderLayout.WEST);
        p.add(text, BorderLayout.CENTER);
        return p;
    }

    /** A vault-only item-code change was observed; match the selected worn item and tick off goals it now satisfies. */
    void liveEnchantDataChanged(String before,String after) {
        // Snapshot the selection and worn slots when the packet callback arrives. The user may
        // change the planner selection before the EDT processes this update.
        final int selectedTypeAtChange=selectedItemType;
        final int[] gearAtChange=me.equipped();
        javax.swing.SwingUtilities.invokeLater(() -> {
            int index=-1,matches=0;
            if(gearAtChange!=null)for(int i=0;i<gearAtChange.length;i++)if(gearAtChange[i]==selectedTypeAtChange){index=i;matches++;}
            if(index<0 || matches!=1){
                liveStatus=matches>1
                        ?"More than one worn item has this item type, so the pup cannot safely identify which one changed."
                        :"Enchantment data changed in the vault, but the selected item is not currently worn; automatic goal matching is unavailable.";
                changed();
                return;
            }
            String[] oldCodes=before.split(",",-1),newCodes=after.split(",",-1);
            if(index>=oldCodes.length || index>=newCodes.length || oldCodes[index].equals(newCodes[index]))return;
            EnchantData data=EnchantData.peek();
            Enchant.Code oldCode=Enchant.read(oldCodes[index]),newCode=Enchant.read(newCodes[index]);
            if(data==null || oldCode==null || newCode==null || oldCode.slots==null || newCode.slots==null){
                liveStatus="The worn item's enchantment data changed, but the new slot code could not be read safely.";
                changed();
                return;
            }
            selectedSlotCount=Math.max(1,newCode.slots.size());
            List<Integer> newlyRolled=new ArrayList<>();
            for(int slot=0;slot<newCode.slots.size();slot++){
                int next=newCode.slots.get(slot);
                int previous=slot<oldCode.slots.size()?oldCode.slots.get(slot):-3;
                if(next>=0 && next!=previous)newlyRolled.add(next);
            }
            List<String> matched=new ArrayList<>();
            for(int id:newlyRolled){
                EnchantData.Enchantment rolled=data.enchantment(id);
                if(rolled==null)continue;
                for(GoalTarget target:goalTargets)if(!target.have
                        && data.satisfiesGoal(rolled.id,target.enchantmentId,target.minimumTier)){
                    target.have=true;
                    matched.add(rolled.name);
                }
            }
            liveStatus=newlyRolled.isEmpty()
                    ?"Observed an item-data change, but no newly rolled enchantment slot could be identified."
                    :matched.isEmpty()
                    ?"Observed new enchantment roll(s) for the worn item in the vault. No current goal matched."
                    :"Observed new enchantment roll(s). Goal(s) now satisfied: "+String.join(", ",matched)+".";
            changed();
        });
    }

    /** Highest tier actually defined for this enchantment's label family in the loaded game data. */
    private static int maximumTierForGoal(EnchantData data,String enchantmentId) {
        if(data==null)return 1;
        Set<String> family=data.goalLabels(enchantmentId);
        int maximum=1;
        for(EnchantData.Enchantment enchantment:data.enchantments()) {
            if(!enchantment.labels.containsAll(family))continue;
            for(int tier=1;tier<=10;tier++)if(enchantment.labels.contains("TIER"+tier))maximum=Math.max(maximum,tier);
        }
        return maximum;
    }

    private static boolean hasTier(Set<String> labels,int minimum) {
        for(int tier=Math.max(1,minimum);tier<=10;tier++)if(labels.contains("TIER"+tier))return true;
        return minimum<=0;
    }

    private static boolean goalAlreadySatisfied(EnchantData data,GoalTarget target,Set<String> existingIds){
        if(data==null || target==null || existingIds==null || existingIds.isEmpty())return false;
        for(String id:existingIds)if(data.satisfiesGoal(id,target.enchantmentId,target.minimumTier))return true;
        return false;
    }

    private Set<String> keptEnchantments(int itemType,int[] equipped,MeTracker.Thing character){
        Set<String> kept=new HashSet<>();if(equipped==null || character==null)return kept;
        int index=-1,matches=0;for(int i=0;i<equipped.length;i++)if(equipped[i]==itemType){index=i;matches++;}
        // A type alone cannot distinguish duplicate copies in different gear slots.
        if(index<0 || matches!=1)return kept;
        String[] codes=character.s(packets.data.enums.StatType.UNIQUE_DATA_STRING).split(",",-1);if(index>=codes.length)return kept;
        List<Integer> ids=Enchant.slots(codes[index]);EnchantData data=EnchantData.peek();if(ids==null || data==null)return kept;
        for(int id:ids)if(id>=0){EnchantData.Enchantment en=data.enchantment(id);if(en!=null)kept.add(en.id);}return kept;
    }
    private static JComponent formRow(String label,JComponent control){
        JPanel row=new JPanel(new BorderLayout(10,0));row.setOpaque(false);JLabel title=new JLabel(label);
        title.setFont(Cute.font(Font.BOLD,12));title.setForeground(Pixel.MUTED);row.add(title,BorderLayout.WEST);row.add(control,BorderLayout.CENTER);
        row.setAlignmentX(Component.LEFT_ALIGNMENT);row.setMaximumSize(new Dimension(Integer.MAX_VALUE,36));return row;
    }
    /** Show equipment costs and slot chances exactly as defined in equip.xml. */
    private static String slotDetails(int itemType) {
        EnchantData data=EnchantData.peek();
        EnchantData.Equipment e=data==null?null:data.equipment(itemType);
        if(e==null)return "";
        StringBuilder out=new StringBuilder();
        if(!e.dustType.isEmpty())out.append(e.dustType.replace("Dust","").toLowerCase(java.util.Locale.ROOT)).append(" dust");
        if(e.dustAmounts.length>0)out.append(out.length()==0?"":" · ").append("base ").append(join(e.dustAmounts));
        if(e.slotChances.length>0)out.append(out.length()==0?"":" · ").append("slot chance ").append(join(e.slotChances));
        if(!e.enchantmentList.isEmpty())out.append(out.length()==0?"":" · ").append(e.enchantmentList);
        return out.toString();
    }

    /** Identify real artifact rules attached to vault items. */
    private static String artifactDetails(int itemType) {
        EnchantData data=EnchantData.peek();
        EnchantData.Artifact a=data==null?null:data.artifact(itemType);
        if(a==null)return "";
        return "Artifact · "+a.pool+" · "+a.dustAmount+" "+a.dustType+" · charge consumption chance "+String.format(java.util.Locale.ROOT,"%.1f%%",a.consumeProbability*100.0);
    }

    private static String join(int[] values) {
        StringBuilder b=new StringBuilder();
        for(int i=0;i<values.length;i++){if(i>0)b.append('/');b.append(values[i]);}
        return b.toString();
    }
    private static String join(double[] values) {
        StringBuilder b=new StringBuilder();
        for(int i=0;i<values.length;i++){if(i>0)b.append('/');b.append(Math.round(values[i]*1000.0)/1000.0);}
        return b.toString();
    }

    private static int[] concat(int[] a, int[] b) {
        int[] out = new int[(a == null ? 0 : a.length) + (b == null ? 0 : b.length)];
        int n = 0;
        if (a != null) for (int v : a) out[n++] = v;
        if (b != null) for (int v : b) out[n++] = v;
        return out;
    }

    private static JComponent card(String heading, String value) {
        JPanel panel = new JPanel();
        panel.setLayout(new BoxLayout(panel, BoxLayout.Y_AXIS));
        panel.setOpaque(true);
        panel.setBackground(Pixel.LAV_SOFT);
        panel.setBorder(BorderFactory.createCompoundBorder(
                BorderFactory.createLineBorder(Pixel.LINE),
                BorderFactory.createEmptyBorder(9, 11, 9, 11)));
        JLabel title = new JLabel(heading);
        title.setFont(Cute.font(Font.BOLD, 12));
        title.setForeground(Pixel.MUTED);
        JLabel body = new JLabel("<html>" + escape(value) + "</html>");
        body.setFont(Cute.font(Font.PLAIN, 13));
        body.setForeground(Pixel.INK);
        panel.add(title);
        panel.add(Box.createVerticalStrut(3));
        panel.add(body);
        panel.setAlignmentX(Component.LEFT_ALIGNMENT);
        panel.setMaximumSize(new Dimension(Integer.MAX_VALUE, panel.getPreferredSize().height + 4));
        return panel;
    }

    private static int geometricRolls(double chance,double probabilityOfSuccess) {
        if(chance>=1.0)return 1;
        if(chance<=0.0)return Integer.MAX_VALUE;
        return (int)Math.min(Integer.MAX_VALUE,Math.ceil(Math.log(1.0-probabilityOfSuccess)/Math.log(1.0-chance)));
    }

    private static String escape(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }
}
