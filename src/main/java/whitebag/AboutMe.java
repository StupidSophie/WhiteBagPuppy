package whitebag;

import assets.IdToAsset;
import packets.data.QuestData;
import packets.data.enums.StatType;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import java.awt.*;
import java.awt.event.MouseEvent;
import java.awt.image.BufferedImage;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** The "about me" tab: your character, your pet and your Tinkerer quests. */
final class AboutMe {
    private AboutMe() {
    }

    static class Panel extends JPanel {
        private final MeTracker tracker;
        /** The Tinker Quests tab: just the quests (About Me shows everything else). */
        private final boolean questsOnly;
        private LogTabs.WidthPanel list = newList();
        /** 2.34.73: what the page last showed (its words, in order), so a rebuild that changes nothing isn't swapped in. */
        private String shown = "";

        private static LogTabs.WidthPanel newList() {
            LogTabs.WidthPanel l = new LogTabs.WidthPanel(null);
            l.setLayout(new BoxLayout(l, BoxLayout.Y_AXIS));
            l.setBackground(Pixel.SHEET);
            l.setBorder(new EmptyBorder(14, 16, 16, 16));
            if (Pixel.glass()) l.setOpaque(false); // see-through over the Glass look's glow, like Pixel.scroll does
            return l;
        }

        /** Every word on the page, in order (labels, buttons, boxes, tooltips), to tell whether a rebuild changed it. */
        private static void words(java.awt.Component c, StringBuilder b) {
            b.append(c.getClass().getName()).append('{');
            if (c instanceof JLabel) b.append(((JLabel) c).getText());
            else if (c instanceof javax.swing.AbstractButton) b.append(((javax.swing.AbstractButton) c).getText()).append(((javax.swing.AbstractButton) c).isSelected());
            else if (c instanceof javax.swing.text.JTextComponent) b.append(((javax.swing.text.JTextComponent) c).getText());
            if (c instanceof javax.swing.JComponent) {
                String tip = ((javax.swing.JComponent) c).getToolTipText();
                if (tip != null) b.append('~').append(tip);
            }
            if (c instanceof java.awt.Container) for (java.awt.Component k : ((java.awt.Container) c).getComponents()) words(k, b);
            b.append('}');
        }
        private final Timer refresh;

        Panel(MeTracker tracker) {
            this(tracker, false);
        }

        Panel(MeTracker tracker, boolean questsOnly) {
            super(new BorderLayout());
            this.tracker = tracker;
            this.questsOnly = questsOnly;
            setOpaque(false);
            add(Pixel.scroll(list), BorderLayout.CENTER);
            refresh = new Timer(1200, e -> maybeRebuild());
            refresh.setRepeats(false);
            // keep the play time ticking along
            Timer minute = new Timer(60_000, e -> changed());
            minute.start();
            // catch up when the tab is opened
            addHierarchyListener(e -> {
                if ((e.getChangeFlags() & java.awt.event.HierarchyEvent.SHOWING_CHANGED) != 0 && isShowing() && stale) refresh.restart();
            });
            rebuild();
        }

        private boolean stale = false;
        /** 2.34.72: what the Quests tab last drew, so it only redraws when something it shows changed. */
        private String lastQuests;

        /**
         * The tracker says something changed many times a second while you play (any stat at all). The Quests tab
         * used to throw its whole list away and build it again each time, so it flickered and jumped. Now it only does
         * that when the quests, what you carry, or the minute (for "updated 3 min ago") changed. The About Me view
         * still redraws as before.
         */
        private void maybeRebuild() {
            if (questsOnly && !feedField.isFocusOwner()) {
                String sig = questSignature();
                if (sig.equals(lastQuests)) {
                    stale = false;
                    return;
                }
            }
            rebuild();
        }

        private String questSignature() {
            StringBuilder b = new StringBuilder();
            b.append(tracker.questsAt()).append('|').append(System.currentTimeMillis() / 60_000).append('|').append(tracker.accountId()).append('|');
            List<QuestData> qs = tracker.quests();
            if (qs != null) for (QuestData q : qs) {
                b.append(q.id).append(',').append(q.completed).append(',').append(q.expiration).append(',')
                        .append(java.util.Arrays.toString(q.requirements)).append(',').append(java.util.Arrays.toString(q.rewards)).append(';');
            }
            List<Integer> carried = tracker.carried();
            b.append('|').append(carried == null ? "" : carried.toString());
            return b.toString();
        }

        /** Called from the tracker (any thread). Only redraws while the tab is on screen. */
        void changed() {
            SwingUtilities.invokeLater(() -> {
                stale = true;
                if (isShowing() && !refresh.isRunning()) refresh.restart();
            });
        }


        private void rebuild() {
            if (feedField.isFocusOwner()) { // don't pull the box away while you're typing in it
                refresh.restart();
                return;
            }
            stale = false;
            if (questsOnly) lastQuests = questSignature();
            // 2.34.73: built off screen into a fresh list, then swapped in only if it shows something different, so the
            // page never blanks, blinks or shifts while it's built (and a rebuild that changes nothing isn't seen at all)
            javax.swing.JViewport port = (javax.swing.JViewport) SwingUtilities.getAncestorOfClass(javax.swing.JViewport.class, list);
            java.awt.Point keep = port == null ? null : port.getViewPosition();
            LogTabs.WidthPanel old = list;
            list = newList();
            MeTracker.Thing me = tracker.character();
            MeTracker.Thing pet = tracker.pet();
            List<QuestData> quests = tracker.quests();
            List<Integer> carried = tracker.carried();

            if (!questsOnly) {
            // ---- character
            list.add(heading("character", null));
            gap(10);
            if (me == null) {
                list.add(note("Start watching, then load into the game (or change area once) and your character shows up here."));
            } else {
                String cls = objectName(me.objectType, "Character");
                String name = Titles.titled(me.s(StatType.NAME_STAT)); // with your title, like "Sophie the Wanderer"
                int fame = me.i(StatType.CURR_FAME_STAT, -1);
                String guild = me.s(StatType.GUILD_NAME_STAT);
                String line2 = "Level " + me.i(StatType.LEVEL_STAT, 1) + " " + cls;
                String line3 = (fame >= 0 ? String.format(Locale.ROOT, "%,d fame", fame) : "")
                        + (guild.isEmpty() ? "" : (fame >= 0 ? "  ·  " : "") + "Guild: " + guild);
                list.add(new Card(me.objectType, name.isEmpty() ? cls : name, line2, line3));
                long[] fs = tracker.fameSession();
                if (fs != null && fs[1] > 60_000) {
                    double perHour = fs[0] / (fs[1] / 3_600_000.0);
                    gap(6);
                    list.add(small(String.format(Locale.ROOT, "%+,d fame this session  ·  about %,d per hour  (%s playing, more on the Fame tab)",
                            fs[0], Math.round(perHour), duration(fs[1]))));
                }
                long[] pt = tracker.playTime();
                {
                    gap(6);
                    list.add(small("Play time:  " + duration(pt[0]) + " this session  ·  " + duration(pt[1]) + " today  ·  "
                            + duration(pt[2]) + " this week  ·  " + duration(pt[3]) + " in total"));
                }
                gap(10);
                int[] max = ClassMax.of(me.objectType);
                list.add(statsGrid(me, max));
                if (max != null) {
                    gap(4);
                    list.add(note(maxSummary(me, max)));
                }
                int[] ex = tracker.exalts(me.objectType);
                if (ex != null) {
                    gap(12);
                    list.add(small("Exaltations for " + cls));
                    gap(4);
                    list.add(exaltGrid(ex));
                }
                // 2.34.63: your real stats with gear and exalts counted in, weapon DPS, regen and boosts
                for (java.awt.Component c : everythingIncluded(tracker, me, ex)) list.add(c);
                gap(12);
                list.add(small("Equipped"));
                gap(4);
                List<Integer> gear = new ArrayList<>();
                for (StatType t : new StatType[]{StatType.INVENTORY_0_STAT, StatType.INVENTORY_1_STAT, StatType.INVENTORY_2_STAT, StatType.INVENTORY_3_STAT}) {
                    gear.add(me.i(t, -1));
                }
                ItemStrip gearStrip = new ItemStrip(gear, null);
                // enchantments: the character's item data has one entry per slot (weapon, ability, armour, ring)
                String[] data = me.s(StatType.UNIQUE_DATA_STRING).split(",", -1);
                gearStrip.enchants = new Enchant[gear.size()];
                gearStrip.enchantText = new String[gear.size()];
                StringBuilder enchLines = new StringBuilder();
                for (int k = 0; k < gear.size(); k++) {
                    if (gear.get(k) <= 0) continue;
                    String entry = k < data.length ? data[k] : null;
                    java.util.List<Integer> slots = Enchant.slots(entry);
                    Enchant rarity = slots == null ? Enchant.NONE : slots.size() >= 1 && slots.size() <= 4 ? Enchant.values()[slots.size()] : Enchant.NONE;
                    gearStrip.enchants[k] = rarity;
                    if (slots == null || slots.isEmpty()) continue;
                    StringBuilder t = new StringBuilder();
                    for (int id : slots) {
                        if (t.length() > 0) t.append("\n");
                        t.append(id < 0 ? "(empty slot)" : EnchantNames.line(id));
                    }
                    gearStrip.enchantText[k] = t.toString();
                    ItemInfo it = ItemInfo.of(gear.get(k));
                    if (enchLines.length() > 0) enchLines.append("\n");
                    enchLines.append(it.name).append(" (").append(rarity.label.isEmpty() ? slots.size() + " slots" : rarity.label).append("):");
                    for (int id : slots) enchLines.append("\n   - ").append(id < 0 ? "(empty slot)" : EnchantNames.line(id));
                }
                list.add(gearStrip);
                gap(4);
                list.add(wrap(names(gear)));
                if (enchLines.length() > 0) {
                    gap(8);
                    list.add(small("Enchantments"));
                    gap(4);
                    list.add(wrap(enchLines.toString()));
                }
            }

            // ---- exaltations for every class
            for (java.awt.Component c : exaltTracker(tracker, me)) list.add(c);

            // ---- character stats (the game sends them each time you load in)
            for (java.awt.Component c : characterStats(tracker)) list.add(c);

            // ---- pet
            gap(22);
            list.add(heading("pet", null));
            gap(10);
            PetInfo info = tracker.petInfo();
            if (pet == null && info == null) {
                list.add(note(me == null ? "Your pet shows up here once your character has loaded."
                        : "Your pet shows up here when it's out and in view next to you."));
            } else {
                // what the pet looks like (its skin, e.g. "Lil' Forest Harpy"); fall back to its base type
                int skin = info != null && info.skin > 0 ? info.skin : pet != null ? pet.i(StatType.SKIN_ID, -1) : -1;
                int base = info != null && info.type > 0 ? info.type : pet != null ? pet.objectType : -1;
                int look = skin > 0 && !objectName(skin, "").isEmpty() ? skin : base;
                String kind = objectName(look, "Pet");
                // like the game's pet window: the skin's name (the stored pet name is just its base type, e.g. "Gummy Bear")
                String name = kind;
                int rarityNum = info != null && info.rarity >= 0 ? info.rarity : pet != null ? pet.i(StatType.PET_RARITY_STAT, -1) : -1;
                String rarity = rarity(rarityNum);
                String line2 = rarity.isEmpty() ? (name.equals(kind) ? "Pet" : kind) : rarity + (name.equals(kind) ? "" : " " + kind);
                int max = info != null && info.maxLevel > 0 ? info.maxLevel : pet != null ? pet.i(StatType.PET_MAX_ABILITY_POWER_STAT, -1) : -1;
                list.add(new Card(look, name, line2, max > 0 ? "Max ability level " + max : ""));

                boolean anyAbility = false;
                if (info != null && info.hasAbilities()) {
                    for (int k = 0; k < 3; k++) {
                        int lvl = info.abilityLevel[k];
                        if (lvl < 0) continue;
                        if (!anyAbility) gap(10);
                        anyAbility = true;
                        String lvlText = max > 0 && lvl >= max ? "Lvl Max" : "Lvl " + lvl + (max > 0 ? "/" + max : "");
                        list.add(new AbilityBar(abilityName(info.abilityType[k], k), lvlText, max > 0 ? Math.min(1.0, lvl / (double) max) : 0));
                        gap(6);
                    }
                    addFeedPlanner(info);
                    gap(2);
                    list.add(note("Abilities as of " + new SimpleDateFormat("d MMM, h:mm a", Locale.ROOT).format(new Date(info.learnedAt))
                            + ". They refresh when you visit the Daily Quest Room or the Pet Yard."));
                }
                if (!anyAbility) {
                    gap(8);
                    list.add(note("The game doesn't send your own pet's abilities while you play. Visit the Daily Quest Room "
                            + "(where the Tinkerer is) or the Pet Yard once and they'll show up here, and be remembered after that."));
                }
                String why = tracker.petNote();
                if (!why.isEmpty()) {
                    gap(4);
                    list.add(note(why));
                }
            }

            } // end of About Me
            if (questsOnly) {
            // ---- tinker quests
            long at = tracker.questsAt();
            boolean today = at > 0 && new SimpleDateFormat("yyyyMMdd", Locale.ROOT).format(new Date(at))
                    .equals(new SimpleDateFormat("yyyyMMdd", Locale.ROOT).format(new Date()));
            list.add(heading("tinker quests", at == 0 ? null : "Updated " + new SimpleDateFormat(today ? "h:mm a" : "d MMM, h:mm a", Locale.ROOT).format(new Date(at))));
            gap(10);
            if (at > 0) {
                // daily quests all reset together at midnight UTC
                long reset = dailyReset(at), now = System.currentTimeMillis();
                JLabel r = new JLabel();
                r.setFont(Cute.font(Font.BOLD, 13));
                if (now < reset) {
                    r.setText("Daily quests reset in " + countdown(reset - now) + "  (" + new SimpleDateFormat("EEE h:mm a", Locale.ROOT).format(new Date(reset)) + " your time)");
                    r.setForeground(Pixel.INK);
                } else {
                    r.setText("The daily reset has passed: open the Tinkerer's quest window for the new dailies.");
                    r.setForeground(new Color(0xC0392B));
                }
                list.add(left(r));
                gap(10);
            }
            if (at == 0) {
                list.add(note("Talk to the Tinkerer in the Daily Quest Room and open his quest window: your daily "
                        + "and weekly quests show up here, with what to bring and the rewards. The game only sends them when you open "
                        + "that window, and the puppy remembers them after that."));
            } else if (quests.isEmpty()) {
                list.add(note("The Tinkerer has no quests for you right now."));
            } else {
                String acc = tracker.accountId();
                // ready to hand in: everything carried or crossed off
                int ready = 0;
                for (QuestData q : quests) if (!q.completed && !Ticks.flag(acc + "/" + questKey(q) + "#hide") && questReady(q, carried, acc)) ready++;
                if (ready > 0) {
                    JLabel r = new JLabel(ready == 1 ? "1 quest is ready to hand in to the Tinkerer!" : ready + " quests are ready to hand in to the Tinkerer!");
                    r.setFont(Cute.font(Font.BOLD, 13));
                    r.setForeground(Pixel.TEAL);
                    list.add(left(r));
                    gap(10);
                }
                // grouped by kind ("Daily: Potions" -> Daily), hidden ones at the end
                Map<String, List<QuestData>> groups = new java.util.LinkedHashMap<>();
                List<QuestData> hidden = new ArrayList<>();
                List<QuestData> sorted = new ArrayList<>(quests);
                sorted.sort(java.util.Comparator.comparingInt(AboutMe::questRank)); // daily ones at the top, then weekly
                for (QuestData q : sorted) {
                    if (Ticks.flag(acc + "/" + questKey(q) + "#hide")) {
                        hidden.add(q);
                        continue;
                    }
                    groups.computeIfAbsent(questGroup(q), k -> new ArrayList<>()).add(q);
                }
                for (Map.Entry<String, List<QuestData>> g : groups.entrySet()) {
                    gap(6);
                    list.add(heading(g.getKey().toLowerCase(Locale.ROOT), String.valueOf(g.getValue().size())));
                    gap(8);
                    boolean first = true;
                    for (QuestData q : g.getValue()) {
                        if (!first) {
                            gap(10);
                            list.add(new Divider());
                            gap(10);
                        }
                        first = false;
                        addQuest(q, carried);
                    }
                    gap(10);
                }
                if (!hidden.isEmpty()) {
                    gap(10);
                    list.add(heading("hidden", String.valueOf(hidden.size())));
                    gap(6);
                    for (QuestData q : hidden) {
                        JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0));
                        row.setOpaque(false);
                        JLabel n = new JLabel(q.name == null || q.name.isEmpty() ? "Quest" : q.name);
                        n.setFont(Cute.font(Font.PLAIN, 13));
                        n.setForeground(Pixel.INK);
                        row.add(n);
                        Pixel.Button show = new Pixel.Button("Show", false);
                        String hk = acc + "/" + questKey(q) + "#hide";
                        show.addActionListener(e -> {
                            Ticks.setFlag(hk, false);
                            rebuild();
                        });
                        row.add(show);
                        row.setMaximumSize(new Dimension(Integer.MAX_VALUE, row.getPreferredSize().height));
                        list.add(left(row));
                        gap(4);
                    }
                }
            }
            }
            list.add(Box.createVerticalGlue());
            StringBuilder w = new StringBuilder();
            words(list, w);
            String now = w.toString();
            if (now.equals(shown) && port != null) { // nothing you'd see changed: keep what's on screen
                list = old;
                return;
            }
            shown = now;
            if (port != null) {
                // lay the new list out at the page's width first, so it goes in at its full height and right where you
                // were: swapped in unmeasured, it showed for a moment at the top (or without its scroll bar) and jumped
                int vw = Math.max(1, port.getExtentSize().width);
                list.setSize(vw, Math.max(1, old.getHeight()));
                list.validate();
                int h = list.getPreferredSize().height;
                list.setSize(vw, h);
                list.validate();
                port.setView(list);
                if (keep != null) port.setViewPosition(new java.awt.Point(0, Math.max(0, Math.min(keep.y, h - port.getExtentSize().height))));
                port.validate();
            } else {
                list.revalidate();
            }
            list.repaint();
        }

        private final JTextField feedField = Pixel.field(String.valueOf(PetInfo.feedPower), 5, "500");

        {
            feedField.setToolTipText("The feed power of the food you give your pet (it shows when you hover the item in game)");
            feedField.getDocument().addDocumentListener(new javax.swing.event.DocumentListener() {
                public void insertUpdate(javax.swing.event.DocumentEvent e) { feedChanged(); }
                public void removeUpdate(javax.swing.event.DocumentEvent e) { feedChanged(); }
                public void changedUpdate(javax.swing.event.DocumentEvent e) { feedChanged(); }
            });
        }

        private void feedChanged() {
            try {
                int v = Integer.parseInt(feedField.getText().trim());
                if (v > 0 && v != PetInfo.feedPower) {
                    PetInfo.setFeedPower(v);
                    changed();
                }
            } catch (NumberFormatException ignored) {
            }
        }

        /** How many feeds (and how much fame) to max each ability, like Puppy's pet tab. */
        private void addFeedPlanner(PetInfo info) {
            boolean header = false;
            int fameEach = PetInfo.feedFame(info.maxLevel);
            for (int k = 0; k < 3; k++) {
                if (!info.unlocked(k) || info.abilityLevel[k] < 0 || info.abilityLevel[k] >= info.maxLevel) continue;
                int need = info.feedPointsToMax(k);
                if (need < 0) continue;
                if (!header) {
                    gap(6);
                    list.add(small("Feeding planner"));
                    gap(4);
                    JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
                    row.setOpaque(false);
                    row.add(Pixel.label("Feed power of your food "));
                    row.add(Box.createHorizontalStrut(8));
                    row.add(feedField);
                    row.setMaximumSize(new Dimension(Integer.MAX_VALUE, row.getPreferredSize().height));
                    list.add(left(row));
                    gap(6);
                    header = true;
                }
                int feeds = (int) Math.ceil(need / (double) Math.max(1, PetInfo.feedPower));
                String fame = fameEach > 0 ? String.format(Locale.ROOT, ", %,d fame to feed", (long) feeds * fameEach) : "";
                list.add(wrap(String.format(Locale.ROOT, "%s to %d: %,d feed points, about %,d feeds%s.",
                        abilityName(info.abilityType[k], k), info.maxLevel, need, feeds, fame)));
                gap(2);
            }
        }

        private void addQuest(QuestData q, List<Integer> carried) {
            String title = q.name == null || q.name.isEmpty() ? "Quest" : q.name;
            String acc = tracker.accountId();
            String qk = acc + "/" + questKey(q);
            boolean ready = !q.completed && questReady(q, carried, acc);
            JPanel head = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
            head.setOpaque(false);
            head.setBorder(new EmptyBorder(0, -10, 0, 0)); // line the title up with the rest of the quest
            JLabel name = new JLabel(title + (q.completed ? "   (done)" : ready ? "   (ready to hand in!)" : ""));
            name.setFont(Cute.font(Font.BOLD, 14));
            name.setForeground(q.completed || ready ? Pixel.TEAL : Pixel.INK);
            head.add(name);
            boolean pinned = Ticks.flag(qk + "#pin");
            Pixel.Button pin = new Pixel.Button(pinned ? "Unpin from overlay" : "Pin to overlay", false);
            pin.setToolTipText("Pinned quests are the only ones the overlay's Tinker quests row counts");
            pin.addActionListener(e -> {
                Ticks.setFlag(qk + "#pin", !pinned);
                rebuild();
            });
            Pixel.Button hide = new Pixel.Button("Hide", false);
            hide.addActionListener(e -> {
                Ticks.setFlag(qk + "#hide", true);
                Ticks.setFlag(qk + "#pin", false);
                rebuild();
            });
            head.add(pin);
            head.add(hide);
            head.setMaximumSize(new Dimension(Integer.MAX_VALUE, head.getPreferredSize().height));
            list.add(left(head));
            long ends = questEnds(q);
            if (ends > 0 && questRank(q) > 1) {
                gap(2);
                list.add(small("Ends in " + countdown(ends - System.currentTimeMillis())));
            }
            if (q.description != null && !q.description.trim().isEmpty()) {
                gap(2);
                list.add(wrap(q.description.trim()));
            }
            List<Integer> req = ids(q.requirements);
            if (!req.isEmpty()) {
                // which requirements you're already carrying (each carried item counts once)
                Map<Integer, Integer> pool = new HashMap<>();
                for (int id : carried) pool.merge(id, 1, Integer::sum);
                boolean[] have = new boolean[req.size()];
                boolean[] crossed = new boolean[req.size()];
                String key = tracker.accountId() + "/" + questKey(q);
                int done = 0;
                for (int i = 0; i < req.size(); i++) {
                    Integer n = pool.get(req.get(i));
                    if (n != null && n > 0) {
                        have[i] = true;
                        pool.put(req.get(i), n - 1);
                    }
                    crossed[i] = Ticks.has(key, i);
                    if (have[i] || crossed[i]) done++;
                }
                gap(8);
                list.add(small("Bring  (" + done + " of " + req.size() + " done, click a box to cross it off)"));
                gap(4);
                ItemStrip strip = new ItemStrip(req, have);
                strip.crossed = crossed;
                strip.onClick = i -> {
                    Ticks.toggle(key, i);
                    rebuild();
                };
                list.add(strip);
                gap(4);
                list.add(wrap(names(req)));
                // where to farm whatever's still missing
                java.util.LinkedHashSet<Integer> missing = new java.util.LinkedHashSet<>();
                for (int i = 0; i < req.size(); i++) if (!have[i] && !crossed[i]) missing.add(req.get(i));
                if (!missing.isEmpty() && !q.completed) {
                    gap(8);
                    list.add(small("Where to farm it"));
                    gap(3);
                    for (int id : missing) {
                        JLabel l = new JLabel("<html><b>" + esc(itemName(id)) + ":</b> " + esc(farmWhere(id)) + "</html>");
                        l.setFont(Cute.font(Font.PLAIN, 12));
                        l.setForeground(Pixel.INK);
                        list.add(left(l));
                        gap(2);
                    }
                }
            }
            List<Integer> rew = ids(q.rewards);
            if (!rew.isEmpty()) {
                gap(8);
                list.add(small(q.itemOfChoice ? "Reward  (pick one)" : "Reward"));
                gap(4);
                list.add(new ItemStrip(rew, null));
                gap(4);
                list.add(wrap(names(rew)));
            }
        }

        private void gap(int h) {
            list.add(Box.createVerticalStrut(h));
        }
    }

    // ------------------------------------------------------------------ crossed-off boxes

    /**
     * Which section of the Tinkerer's window a quest belongs to, in the order they're shown: dailies first. Worked out
     * from the quest's category number, its rewards and its name.
     */
    private static final String[] QUEST_SECTIONS = {"Daily Quest Chests", "Daily Misc", "Weekly", "Permanent Account Rewards",
            "Exchange", "Skin Exchange", "Other"};

    static int questRank(QuestData q) {
        String n = (q.name == null ? "" : q.name).toLowerCase(Locale.ROOT);
        if (q.rewards != null) for (int id : q.rewards)
            if (id > 0 && objectName(id, "").toLowerCase(Locale.ROOT).contains("quest chest")) return 0;
        if (n.startsWith("daily") || n.contains("daily quest")) return 0;
        if (n.contains("weekly") || n.contains("craftsmanship")) return 2;
        int c = q.category;
        if (c == 0) {
            if (n.contains("eggs") || n.contains("scout") || n.contains("potion fusion") || n.contains("laundry")) return 1;
            return 0;
        }
        if ((c >= 999 && c <= 1001) || (c >= 6999 && c <= 7000) || (c >= 7162 && c <= 7163))
            return n.contains("ore refin") ? 4 : 3;
        if ((c >= 7010 && c <= 7012) || c == 11000) return 4;
        if (c == 9080 || (c >= 9095 && c <= 9097)) return 5;
        return 6;
    }

    /** The section heading a quest goes under (see questRank). */
    static String questGroup(QuestData q) {
        return QUEST_SECTIONS[questRank(q)];
    }

    /** The first midnight UTC after the quests were fetched (ms): when the dailies reset. */
    static long dailyReset(long fetchedMs) {
        long day = 86_400_000L;
        return (fetchedMs / day + 1) * day;
    }

    /** When a quest ends (ms), from the expiry the game sends, or 0 if it has none (or it's years away). */
    static long questEnds(QuestData q) {
        if (q.expiration == null || q.expiration.trim().isEmpty()) return 0;
        long ms;
        try {
            ms = (long) (Double.parseDouble(q.expiration.trim()) * 1000);
        } catch (NumberFormatException e) {
            try {
                ms = java.time.OffsetDateTime.parse(q.expiration.trim()).toInstant().toEpochMilli();
            } catch (Exception e2) {
                return 0;
            }
        }
        long now = System.currentTimeMillis();
        return ms <= now || ms - now > 366L * 86_400_000L ? 0 : ms;
    }

    /** "2d 4h", "3h 12m" or "8m". */
    static String countdown(long ms) {
        long s = Math.max(0, ms / 1000), d = s / 86400, h = s % 86400 / 3600, m = s % 3600 / 60;
        if (d > 0) return d + "d " + h + "h";
        if (h > 0) return h + "h " + m + "m";
        return Math.max(1, m) + "m";
    }

    private static String itemName(int id) {
        try {
            return ItemInfo.of(id).name;
        } catch (Throwable e) {
            return "Item #" + id;
        }
    }

    private static String esc(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }

    /**
     * Where an item drops: the dungeons from the loot book (UT and ST items), and where it's actually dropped for you
     * (from your loot history, most often first).
     */
    static String farmWhere(int id) {
        List<String> book = new ArrayList<>();
        try {
            LootBook.Item it = LootBook.byName(itemName(id));
            if (it != null) for (String p : it.places) if (!book.contains(p)) book.add(p);
        } catch (Throwable ignored) {
        }
        Map<String, Integer> mine = new java.util.LinkedHashMap<>();
        try {
            for (LootStats.Entry e : LootStats.all())
                if (e.items.contains(id) && !e.map.isEmpty()) mine.merge(RunLog.label(e.map), 1, Integer::sum);
        } catch (Throwable ignored) {
        }
        StringBuilder sb = new StringBuilder();
        if (!book.isEmpty()) {
            int show = Math.min(5, book.size());
            sb.append(String.join(", ", book.subList(0, show)));
            if (book.size() > show) sb.append(" and ").append(book.size() - show).append(" more");
        }
        if (!mine.isEmpty()) {
            List<Map.Entry<String, Integer>> m = new ArrayList<>(mine.entrySet());
            m.sort((a, b) -> b.getValue() - a.getValue());
            StringBuilder y = new StringBuilder();
            for (int i = 0; i < Math.min(3, m.size()); i++) {
                if (y.length() > 0) y.append(", ");
                y.append(m.get(i).getKey()).append(m.get(i).getValue() > 1 ? " ×" + m.get(i).getValue() : "");
            }
            sb.append(sb.length() > 0 ? "  ·  " : "").append("you've had it drop in ").append(y);
        }
        if (sb.length() == 0) sb.append("not a dungeon drop the puppy knows of (it may come from enemies anywhere, a shop or a chest)");
        return sb.toString();
    }

    /** True when you're carrying (or have crossed off) everything this quest wants. */
    static boolean questReady(QuestData q, List<Integer> carried, String account) {
        if (q.requirements == null || q.requirements.length == 0) return false;
        Map<Integer, Integer> pool = new HashMap<>();
        for (int id : carried) pool.merge(id, 1, Integer::sum);
        String key = account + "/" + questKey(q);
        for (int i = 0; i < q.requirements.length; i++) {
            int id = q.requirements[i];
            if (id <= 0) continue;
            Integer n = pool.get(id);
            if (n != null && n > 0) {
                pool.put(id, n - 1);
                continue;
            }
            if (!Ticks.has(key, i)) return false;
        }
        return true;
    }

    static String questKey(QuestData q) {
        String id = q.id != null && !q.id.isEmpty() ? q.id : q.name;
        return id == null ? "quest" : id.replace('\n', ' ').replace('|', '/');
    }

    /** Requirement boxes you've crossed off, kept in tinker-ticks.txt next to the jar so they survive restarts. */
    static final class Ticks {
        private static final String FILE = "tinker-ticks.txt";
        private static java.util.Set<String> set;

        private static synchronized java.util.Set<String> set() {
            if (set == null) {
                set = new java.util.LinkedHashSet<>();
                try {
                    for (String l : java.nio.file.Files.readAllLines(java.nio.file.Paths.get(FILE), java.nio.charset.StandardCharsets.UTF_8)) {
                        if (!l.trim().isEmpty()) set.add(l.trim());
                    }
                } catch (Exception ignored) {
                    // no file yet
                }
            }
            return set;
        }

        /** A yes/no note about a quest (hidden, pinned to the overlay), kept with the ticks. */
        static synchronized boolean flag(String key) {
            return set().contains(key);
        }

        static synchronized void setFlag(String key, boolean on) {
            boolean changed = on ? set().add(key) : set().remove(key);
            if (!changed) return;
            try {
                java.nio.file.Files.write(java.nio.file.Paths.get(FILE), set(), java.nio.charset.StandardCharsets.UTF_8);
            } catch (Exception ignored) {
            }
        }

        static synchronized boolean has(String quest, int index) {
            return set().contains(quest + "|" + index);
        }

        static synchronized void toggle(String quest, int index) {
            String k = quest + "|" + index;
            if (!set().remove(k)) set().add(k);
            try {
                java.nio.file.Files.write(java.nio.file.Paths.get(FILE), set(), java.nio.charset.StandardCharsets.UTF_8);
            } catch (Exception ignored) {
            }
        }
    }

    // ------------------------------------------------------------------ helpers

    /** A small table; the first row is bold. */
    static JComponent fameTable(java.util.List<String[]> rows) {
        JPanel grid = new JPanel(new GridLayout(rows.size(), rows.get(0).length, 18, 2));
        grid.setOpaque(false);
        for (int r = 0; r < rows.size(); r++) {
            for (String cell : rows.get(r)) {
                JLabel l = new JLabel(cell);
                l.setFont(Cute.font(r == 0 ? Font.BOLD : Font.PLAIN, 12));
                l.setForeground(r > 0 && cell.startsWith("+") ? Pixel.TEAL.darker() : Pixel.INK);
                grid.add(l);
            }
        }
        JPanel wrapPanel = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        wrapPanel.setOpaque(false);
        wrapPanel.add(grid);
        wrapPanel.setMaximumSize(new Dimension(Integer.MAX_VALUE, grid.getPreferredSize().height));
        return left(wrapPanel);
    }

    static Pixel.Heading heading(String text, String right) {
        Pixel.Heading h = new Pixel.Heading(text, 2);
        if (right != null) h.setRight(right);
        return h;
    }

    /** A tiny "UT" / "ST" / "T12" tag in a slot's corner, for items whose frame colour shows enchantment rarity. */
    static void rarityTag(Graphics2D g0, int x, int y, String text, Color color) {
        if (text == null || !text.matches("UT|ST|T\\d{1,2}")) return;
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        g.setFont(Cute.font(Font.BOLD, 8));
        FontMetrics fm = g.getFontMetrics();
        int w = fm.stringWidth(text) + 5, h = fm.getAscent() + 1;
        g.setColor(color);
        g.fillRoundRect(x, y, w, h, 4, 4);
        g.setColor(Cute.mix(color, Color.BLACK, 0.55));
        g.drawString(text, x + 3, y + fm.getAscent() - 1);
        g.dispose();
    }

    static <T extends JComponent> T left(T c) {
        c.setAlignmentX(Component.LEFT_ALIGNMENT);
        return c;
    }

    static JLabel small(String text) {
        JLabel l = new JLabel(text);
        l.setFont(Cute.font(Font.BOLD, 12));
        l.setForeground(Pixel.INK);
        return left(l);
    }

    static JComponent note(String text) {
        JTextArea a = wrap(text);
        a.setForeground(Pixel.MUTED);
        return a;
    }

    /** Wrapping text that sits on the card. */
    static JTextArea wrap(String text) {
        // plain text, never a cursor: it must never scroll the page to itself
        JTextArea a = new JTextArea() {
            @Override
            public void scrollRectToVisible(Rectangle r) {
            }
        };
        if (a.getCaret() instanceof javax.swing.text.DefaultCaret) {
            ((javax.swing.text.DefaultCaret) a.getCaret()).setUpdatePolicy(javax.swing.text.DefaultCaret.NEVER_UPDATE);
        }
        a.setText(text);
        a.setEditable(false);
        a.setFocusable(false);
        a.setLineWrap(true);
        a.setWrapStyleWord(true);
        a.setOpaque(false);
        a.setBorder(null);
        a.setFont(Cute.font(Font.PLAIN, 12));
        a.setForeground(Pixel.INK);
        a.setMaximumSize(new Dimension(Integer.MAX_VALUE, Integer.MAX_VALUE));
        // plain text, never a cursor: don't let it scroll the page to itself
        if (a.getCaret() instanceof javax.swing.text.DefaultCaret) {
            ((javax.swing.text.DefaultCaret) a.getCaret()).setUpdatePolicy(javax.swing.text.DefaultCaret.NEVER_UPDATE);
        }
        return left(a);
    }

    private static final StatType[][] STATS = {
            {StatType.MAX_HP_STAT, StatType.MAX_HP_BOOST_STAT}, {StatType.MAX_MP_STAT, StatType.MAX_MP_BOOST_STAT},
            {StatType.ATTACK_STAT, StatType.ATTACK_BOOST_STAT}, {StatType.DEFENSE_STAT, StatType.DEFENSE_BOOST_STAT},
            {StatType.SPEED_STAT, StatType.SPEED_BOOST_STAT}, {StatType.DEXTERITY_STAT, StatType.DEXTERITY_BOOST_STAT},
            {StatType.VITALITY_STAT, StatType.VITALITY_BOOST_STAT}, {StatType.WISDOM_STAT, StatType.WISDOM_BOOST_STAT}};
    private static final String[] STAT_NAMES = {"HP", "MP", "ATT", "DEF", "SPD", "DEX", "VIT", "WIS"};

    /** Base stat (without gear boosts), like Puppy: total minus boost. */
    private static int base(MeTracker.Thing me, int k) {
        int total = me.i(STATS[k][0], -1);
        return total < 0 ? -1 : total - me.i(STATS[k][1], 0);
    }

    private static JComponent statsGrid(MeTracker.Thing me, int[] max) {
        JPanel grid = new JPanel(new GridLayout(2, 4, 18, 4));
        grid.setOpaque(false);
        for (int k = 0; k < 8; k++) grid.add(stat(STAT_NAMES[k], base(me, k), me.i(STATS[k][1], 0), max == null ? 0 : max[k]));
        JPanel wrapPanel = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        wrapPanel.setOpaque(false);
        wrapPanel.add(grid);
        wrapPanel.setMaximumSize(new Dimension(Integer.MAX_VALUE, grid.getPreferredSize().height));
        return left(wrapPanel);
    }

    /** e.g. "DEX 60/75 (+4)", or "ATT 75 MAX" in green when maxed. */
    private static JLabel stat(String name, int base, int boost, int max) {
        String b = boost != 0 ? " <span style='color:" + Theme.hex(0x1F8A72) + "'>(" + (boost > 0 ? "+" : "") + boost + ")</span>" : "";
        String v;
        if (base < 0) v = "?";
        else if (max <= 0) v = String.valueOf(base);
        else if (base >= max) v = "<span style='color:" + Theme.hex(0x1F8A72) + "'><b>" + base + " MAX</b></span>";
        else v = base + "/" + max;
        JLabel l = new JLabel("<html><b>" + name + "</b>&nbsp; " + v + b + "</html>");
        l.setFont(Cute.font(Font.PLAIN, 13));
        l.setForeground(Pixel.INK);
        if (max > 0 && base >= 0 && base < max) {
            int pots = k(name) < 2 ? (int) Math.ceil((max - base) / 5.0) : max - base;
            l.setToolTipText(pots + (pots == 1 ? " potion" : " potions") + " to max");
        }
        return l;
    }

    private static int k(String name) {
        for (int i = 0; i < STAT_NAMES.length; i++) if (STAT_NAMES[i].equals(name)) return i;
        return -1;
    }

    /** How many of the eight stats are maxed (0-8), or -1 when it can't tell (2.34.56: for femcore.gay's player pages). */
    static int maxedCount(MeTracker.Thing me) {
        if (me == null) return -1;
        int[] max = ClassMax.of(me.objectType);
        if (max == null) return -1;
        int maxed = 0;
        for (int k = 0; k < 8; k++) {
            int b = base(me, k);
            if (b < 0 || max[k] <= 0) return -1;
            if (b >= max[k]) maxed++;
        }
        return maxed;
    }

    /** "6/8 stats maxed. Still to drink: 3 DEX, 2 WIS" (HP and MP potions give 5 each). */
    private static String maxSummary(MeTracker.Thing me, int[] max) {
        int maxed = 0;
        StringBuilder need = new StringBuilder();
        for (int k = 0; k < 8; k++) {
            int b = base(me, k);
            if (b < 0 || max[k] <= 0) continue;
            if (b >= max[k]) {
                maxed++;
                continue;
            }
            int pots = k < 2 ? (int) Math.ceil((max[k] - b) / 5.0) : max[k] - b;
            if (need.length() > 0) need.append(", ");
            need.append(pots).append(' ').append(STAT_NAMES[k]);
        }
        return maxed + "/8 stats maxed" + (need.length() == 0 ? ". Fully maxed!" : ". Potions still to drink: " + need + ".");
    }

    /** Exaltation progress per stat (counts up to 75); each level gives +1 to the stat, or +5 for HP and MP. */
    /** Out-of-combat HP regen per second from VIT (in combat it's half): 2 * (1 + 0.12 * VIT). */
    static double hpRegen(int vit) {
        return 2.0 * (1.0 + 0.12 * vit);
    }

    /** Out-of-combat MP regen per second from WIS (in combat it's half): 2 * (0.5 + 0.06 * WIS). */
    static double mpRegen(int wis) {
        return 2.0 * (0.5 + 0.06 * wis);
    }

    /**
     * Each stat as {total, gear, exalt}: the game sends the total and a boost (gear and exalts together); the exalt part
     * comes from your exaltation level for the class (+1 a level, +5 for HP and MP), and gear is the rest. Null if the
     * stats aren't known yet.
     */
    static int[][] breakdown(MeTracker.Thing me, int[] ex) {
        int[][] out = new int[8][];
        for (int k = 0; k < 8; k++) {
            int total = me.i(STATS[k][0], -1);
            if (total < 0) return null;
            int boost = me.i(STATS[k][1], 0);
            int lvl = ex == null ? 0 : exaltLevel(Math.max(0, ex[k]));
            int exalt = Math.min(Math.max(0, boost), k < 2 ? lvl * 5 : lvl);
            out[k] = new int[]{total, boost - exalt, exalt};
        }
        return out;
    }

    private static List<java.awt.Component> everythingIncluded(MeTracker tracker, MeTracker.Thing me, int[] ex) {
        List<java.awt.Component> out = new ArrayList<>();
        int[][] b = breakdown(me, ex);
        if (b == null) return out;
        WeaponDps weapon = WeaponDps.of(me.i(StatType.INVENTORY_0_STAT, -1));
        out.add(Box.createVerticalStrut(16));
        out.add(heading("with everything included", weapon == null ? null : AboutMe.objectName(weapon.id, "")));
        out.add(Box.createVerticalStrut(2));
        out.add(note("Your real stats right now. Under each: what your gear and exalts add on top."));
        out.add(Box.createVerticalStrut(10));
        JPanel grid = new JPanel(new GridLayout(2, 4, 10, 10));
        grid.setOpaque(false);
        for (int k = 0; k < 8; k++) {
            StringBuilder under = new StringBuilder();
            if (b[k][1] != 0) under.append("gear ").append(b[k][1] > 0 ? "+" : "").append(b[k][1]);
            if (b[k][2] != 0) under.append(under.length() > 0 ? " · " : "").append("exalt +").append(b[k][2]);
            if (under.length() == 0) under.append("no bonus");
            grid.add(Pixel.statTile(STAT_NAMES[k], String.format(Locale.ROOT, "%,d", b[k][0]), under.toString(), Pixel.TONE_LAV));
        }
        out.add(fit(grid, 210));
        out.add(Box.createVerticalStrut(10));
        JPanel more = new JPanel(new GridLayout(1, 3, 10, 0));
        more.setOpaque(false);
        int att = b[2][0], dex = b[5][0], vit = b[6][0], wis = b[7][0];
        int exaltDmg = Math.max(0, me.i(StatType.EXALTATION_BONUS_DAMAGE, 0));
        if (weapon != null) {
            more.add(Pixel.statTile("Weapon DPS", String.format(Locale.ROOT, "%,d", Math.round(weapon.dps(att, dex, exaltDmg, 0))),
                    String.format(Locale.ROOT, "vs 0 DEF · %,d vs 50", Math.round(weapon.dps(att, dex, exaltDmg, 50))), Pixel.TONE_PINK));
        } else {
            more.add(Pixel.statTile("Weapon DPS", "?", "no weapon read yet", Pixel.TONE_PINK));
        }
        more.add(Pixel.statTile("HP regen", String.format(Locale.ROOT, "%.1f/s", hpRegen(vit)),
                String.format(Locale.ROOT, "out of combat · %.1f in", hpRegen(vit) / 2), Pixel.TONE_MINT));
        more.add(Pixel.statTile("MP regen", String.format(Locale.ROOT, "%.1f/s", mpRegen(wis)),
                String.format(Locale.ROOT, "out of combat · %.1f in", mpRegen(wis) / 2), Pixel.TONE_PEACH));
        out.add(fit(more, 104));
        long drop = tracker.lootDropLeft(), tier = tracker.lootTierLeft();
        if (drop > 0 || tier > 0) {
            out.add(Box.createVerticalStrut(10));
            JPanel chips = new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0));
            chips.setOpaque(false);
            if (drop > 0) chips.add(pill("Loot drop boost · " + duration(drop) + " left"));
            if (tier > 0) chips.add(pill("Loot tier boost · " + duration(tier) + " left"));
            out.add(fit(chips, chips.getPreferredSize().height));
        }
        out.add(Box.createVerticalStrut(4));
        out.add(note("Enchant regen bonuses, ability buffs and status effects aren't counted. Weapon DPS is the same as on the DPS calculator."));
        return out;
    }

    private static JComponent fit(JComponent c, int h) {
        c.setAlignmentX(Component.LEFT_ALIGNMENT);
        c.setMaximumSize(new Dimension(Integer.MAX_VALUE, h));
        return c;
    }

    /** A small lavender pill ("Loot drop boost · 12m left"). */
    private static JComponent pill(String text) {
        JLabel l = new JLabel(text);
        l.setFont(Cute.font(Font.BOLD, 12));
        l.setForeground(Pixel.PRIMARY_DEEP);
        JPanel p = new JPanel(new FlowLayout(FlowLayout.CENTER, 12, 5)) {
            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                g.setColor(Pixel.LAV_SOFT);
                g.fill(Pixel.round(0, 0, getWidth(), getHeight(), getHeight()));
                g.setColor(Pixel.LAV);
                g.draw(Pixel.round(0.5, 0.5, getWidth() - 1, getHeight() - 1, getHeight()));
                g.dispose();
            }
        };
        p.setOpaque(false);
        p.add(l);
        return p;
    }

    private static JComponent exaltGrid(int[] ex) {
        JPanel grid = new JPanel(new GridLayout(2, 4, 18, 4));
        grid.setOpaque(false);
        for (int k = 0; k < 8; k++) {
            int v = Math.max(0, ex[k]);
            int lvl = exaltLevel(v);
            int bonus = k < 2 ? lvl * 5 : lvl;
            String col = v >= 75 ? "#1F8A72" : "#000000";
            JLabel l = new JLabel("<html><b>" + STAT_NAMES[k] + "</b>&nbsp; <span style='color:" + col + "'>+" + bonus + "</span>"
                    + "&nbsp;<span style='font-size:90%'>(" + Math.min(v, 75) + "/75)</span></html>");
            l.setFont(Cute.font(Font.PLAIN, 13));
            l.setForeground(Pixel.INK);
            l.setToolTipText("Exaltation level " + lvl + " of 5" + (v < 75 ? ", " + (nextExalt(v) - v) + " more to the next level" : ", fully exalted"));
            grid.add(l);
        }
        JPanel wrapPanel = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        wrapPanel.setOpaque(false);
        wrapPanel.add(grid);
        wrapPanel.setMaximumSize(new Dimension(Integer.MAX_VALUE, grid.getPreferredSize().height));
        return left(wrapPanel);
    }

    /**
     * Every class you've loaded with exaltation progress: how far along it is, which stat is closest to its next
     * level, and roughly how many dungeon runs that is at your pace (from exalt-log.txt and runs-log.txt).
     */
    private static List<java.awt.Component> exaltTracker(MeTracker tracker, MeTracker.Thing me) {
        List<java.awt.Component> out = new ArrayList<>();
        String acc = tracker.accountId();
        Map<Integer, int[]> latest = new java.util.LinkedHashMap<>();
        List<History.Exalt> mine = new ArrayList<>();
        for (History.Exalt e : History.exalts()) {
            if (!e.account.equals(acc)) continue;
            mine.add(e);
            latest.put(e.cls, e.v);
        }
        if (me != null) {
            int[] now = tracker.exalts(me.objectType);
            if (now != null) latest.put(me.objectType, now);
        }
        if (latest.isEmpty()) return out;
        out.add(Box.createVerticalStrut(22));
        out.add(heading("exalt tracker", null));
        out.add(Box.createVerticalStrut(8));

        // your pace: exalt potions gained (all classes) per dungeon run, over the last 30 days
        long since = System.currentTimeMillis() / 1000 - 30 * 86_400L;
        Map<Integer, Integer> lastTotal = new java.util.HashMap<>();
        long gained = 0, firstAt = Long.MAX_VALUE;
        for (History.Exalt e : mine) {
            Integer before = lastTotal.put(e.cls, e.total());
            if (before != null && e.at >= since && e.total() > before) {
                gained += e.total() - before;
                firstAt = Math.min(firstAt, e.at);
            }
        }
        long runs = 0;
        long from = Long.MAX_VALUE;
        for (History.Exalt e : mine) if (e.at >= since) from = Math.min(from, e.at);
        for (RunLog.Run r : RunLog.all()) {
            if (r.account.equals(acc) && r.at >= from && RunLog.isDungeon(r.map)) runs++;
        }
        double perRun = gained > 0 && runs >= 5 ? gained / (double) runs : 0;
        if (perRun > 0) {
            double every = 1 / perRun;
            out.add(note(every >= 1.5 ? String.format(Locale.ROOT, "Your pace: about 1 exalt potion every %.0f dungeon runs (last 30 days).", every)
                    : String.format(Locale.ROOT, "Your pace: about %.1f exalt potions per dungeon run (last 30 days).", perRun)));
        } else {
            out.add(note("Your pace shows up here once the pup has seen a few exaltations go up (drink potions on a maxed stat)."));
        }
        out.add(Box.createVerticalStrut(8));

        List<Map.Entry<Integer, int[]>> classes = new ArrayList<>(latest.entrySet());
        classes.sort((a, b) -> exaltLevels(b.getValue()) - exaltLevels(a.getValue()));
        for (Map.Entry<Integer, int[]> c : classes) {
            int[] v = c.getValue();
            int levels = exaltLevels(v);
            String name = objectName(c.getKey(), "Class " + c.getKey());
            // the stat closest to its next level
            int best = -1, bestLeft = Integer.MAX_VALUE;
            for (int k = 0; k < 8; k++) {
                int x = Math.max(0, v[k]);
                if (x >= 75) continue;
                int left = nextExalt(x) - x;
                if (left < bestLeft) {
                    bestLeft = left;
                    best = k;
                }
            }
            String next;
            if (best < 0) {
                next = "Fully exalted!";
            } else {
                next = "Next: " + STAT_NAMES[best] + " in " + bestLeft + (bestLeft == 1 ? " potion" : " potions")
                        + (perRun > 0 ? "  (about " + (long) Math.ceil(bestLeft / perRun) + " dungeon runs)" : "");
            }
            out.add(new AbilityBar(name, levels + " / 40 levels", Math.min(1, levels / 40.0)));
            JLabel l = new JLabel(next);
            l.setFont(Cute.font(Font.PLAIN, 12));
            l.setForeground(Pixel.INK);
            out.add(left(l));
            out.add(Box.createVerticalStrut(8));
        }
        out.add(note("Exaltation progress counts potions drunk on a maxed stat: levels at 5, 15, 30, 50 and 75. The run "
                + "estimate assumes the potions go to that class."));
        return out;
    }

    private static int exaltLevels(int[] v) {
        int t = 0;
        for (int k = 0; k < 8 && k < v.length; k++) t += exaltLevel(Math.max(0, v[k]));
        return t;
    }

    static final int[] EXALT_STEPS = {5, 15, 30, 50, 75};

    private static int exaltLevel(int v) {
        int l = 0;
        for (int step : EXALT_STEPS) if (v >= step) l++;
        return l;
    }

    private static int nextExalt(int v) {
        for (int step : EXALT_STEPS) if (v < step) return step;
        return 75;
    }

    static String duration(long ms) {
        long m = ms / 60_000;
        return m < 60 ? m + " min" : (m / 60) + " h " + (m % 60) + " min";
    }

    private static List<Integer> ids(int[] a) {
        List<Integer> out = new ArrayList<>();
        if (a != null) for (int i : a) if (i > 0) out.add(i);
        return out;
    }

    static String names(List<Integer> ids) {
        StringBuilder sb = new StringBuilder();
        for (int id : ids) {
            if (sb.length() > 0) sb.append(", ");
            if (id <= 0) {
                sb.append("(empty)");
            } else {
                ItemInfo i = ItemInfo.of(id);
                sb.append(i.name).append(i.rarity.isEmpty() ? "" : " (" + i.rarity + ")");
            }
        }
        return sb.toString();
    }

    static String objectName(int type, String fallback) {
        if (type < 0) return fallback;
        try {
            String n = IdToAsset.objectName(type);
            if (n != null && !n.isEmpty()) return n;
        } catch (Throwable ignored) {
        }
        return fallback;
    }

    /** Pet ability names by id (ids as used by Puppy). */
    static String abilityName(int type, int slot) {
        switch (type) {
            case 402: return "Attack Close";
            case 404: return "Attack Mid";
            case 405: return "Attack Far";
            case 406: return "Electric";
            case 407: return "Heal";
            case 408: return "Magic Heal";
            case 409: return "Savage";
            case 410: return "Decoy";
            case 411: return "Rising Fury";
            default: return "Ability " + (slot + 1);
        }
    }

    static String rarity(int r) {
        switch (r) {
            case 0: return "Common";
            case 1: return "Uncommon";
            case 2: return "Rare";
            case 3: return "Legendary";
            case 4: return "Divine";
            default: return "";
        }
    }

    static BufferedImage sprite(int type, int box) {
        if (type <= 0) return null;
        try {
            return Sharp.make(LootImage.sprites.sprite(type), box);
        } catch (Throwable e) {
            return null;
        }
    }

    // ------------------------------------------------------------------ painted bits

    /** A picture in a slot with up to three lines of text beside it. */
    static class Card extends JComponent {
        private final BufferedImage icon;
        private final String title, line2, line3;

        Card(int objectType, String title, String line2, String line3) {
            this.icon = sprite(objectType, 48);
            this.title = title;
            this.line2 = line2;
            this.line3 = line3;
            setAlignmentX(LEFT_ALIGNMENT);
        }

        @Override public Dimension getPreferredSize() { return new Dimension(300, 64); }
        @Override public Dimension getMaximumSize() { return new Dimension(Integer.MAX_VALUE, 64); }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Pixel.frame(g, 0, 0, 64, 64, Pixel.PINK_SOFT, Pixel.LINE, 2);
            Sharp.draw(g, icon, 32, 32);
            Cute.smooth(g);
            int tx = 80;
            g.setColor(Pixel.INK);
            g.setFont(Cute.font(Font.BOLD, 16));
            g.drawString(title, tx, 18);
            g.setFont(Cute.font(Font.PLAIN, 13));
            g.drawString(line2, tx, 38);
            if (line3 != null && !line3.isEmpty()) g.drawString(line3, tx, 56);
            g.dispose();
        }
    }

    /** A row of item slots; with {@code have}, each slot gets a tick or a cross. */
    static class ItemStrip extends JComponent {
        private static final int SLOT = 44, GAP = 6;
        private final List<Integer> ids;
        private final boolean[] have;
        private final List<BufferedImage> icons = new ArrayList<>();
        private final List<ItemInfo> infos = new ArrayList<>();
        /** Boxes you've crossed off by clicking (optional). */
        boolean[] crossed;
        /** Called with the box index when clicked (optional; makes the boxes clickable). */
        java.util.function.IntConsumer onClick;
        /** Each item's rarity from its enchantment slots (optional). */
        Enchant[] enchants;
        /** Tooltip lines for each item's enchantments (optional). */
        String[] enchantText;

        /**
         * 2.34.80: a strip with each item's rarity and enchantments (Loot > Bags > History). rarity is the slot count
         * (0-4) per item and slots each item's enchantments (-1 empty); either can be shorter, for older bags.
         */
        static ItemStrip withEnchants(List<Integer> ids, List<Integer> rarity, java.util.function.IntFunction<List<Integer>> slots) {
            ItemStrip s = new ItemStrip(ids, null);
            s.enchants = new Enchant[ids.size()];
            s.enchantText = new String[ids.size()];
            for (int i = 0; i < ids.size(); i++) {
                int r = i < rarity.size() ? rarity.get(i) : 0;
                s.enchants[i] = r >= 1 && r <= 4 ? Enchant.values()[r] : Enchant.NONE;
                s.enchantText[i] = enchantLines(slots.apply(i));
            }
            return s;
        }

        /** "Life Boost III\n(empty slot)" for an item's slots; "" if it has none or they weren't saved. */
        static String enchantLines(List<Integer> slots) {
            if (slots == null || slots.isEmpty()) return "";
            StringBuilder t = new StringBuilder();
            for (int id : slots) {
                if (t.length() > 0) t.append("\n");
                t.append(id < 0 ? "(empty slot)" : EnchantNames.line(id));
            }
            return t.toString();
        }

        ItemStrip(List<Integer> ids, boolean[] have) {
            this.ids = ids;
            this.have = have;
            for (int id : ids) {
                icons.add(Sharp.make(LootImage.sprites.sprite(id), 32));
                infos.add(id > 0 ? ItemInfo.of(id) : null);
            }
            setAlignmentX(LEFT_ALIGNMENT);
            setToolTipText(""); // per-slot tooltips below
            addMouseListener(new java.awt.event.MouseAdapter() {
                @Override
                public void mousePressed(MouseEvent e) {
                    int i = hit(e);
                    if (onClick != null && i >= 0) {
                        Squeak.boop();
                        onClick.accept(i);
                    } else if (i >= 0 && infos.get(i) != null) {
                        RealmEye.open(infos.get(i).name);
                    }
                }
            });
            addMouseMotionListener(new java.awt.event.MouseMotionAdapter() {
                @Override
                public void mouseMoved(MouseEvent e) {
                    setCursor(hit(e) >= 0 ? Cursor.getPredefinedCursor(Cursor.HAND_CURSOR) : Cursor.getDefaultCursor());
                }
            });
        }

        private int hit(MouseEvent e) {
            int i = e.getX() / (SLOT + GAP);
            boolean inSlot = e.getX() - i * (SLOT + GAP) < SLOT && e.getY() < SLOT;
            return inSlot && i >= 0 && i < ids.size() ? i : -1;
        }

        private boolean isCrossed(int i) {
            return crossed != null && i < crossed.length && crossed[i];
        }

        @Override public Dimension getPreferredSize() { return new Dimension(Math.max(1, ids.size() * (SLOT + GAP)), SLOT + 4); }
        @Override public Dimension getMaximumSize() { return new Dimension(Integer.MAX_VALUE, SLOT + 4); }

        @Override
        public String getToolTipText(MouseEvent e) {
            int i = e.getX() / (SLOT + GAP);
            if (i < 0 || i >= infos.size() || infos.get(i) == null) return null;
            ItemInfo info = infos.get(i);
            Enchant en = enchants != null && i < enchants.length ? enchants[i] : null;
            String extra = enchantText != null && i < enchantText.length && enchantText[i] != null && !enchantText[i].isEmpty()
                    ? "<br>" + enchantText[i].replace("&", "&amp;").replace("<", "&lt;").replace("\n", "<br>") : "";
            if (en != null && en != Enchant.NONE || !extra.isEmpty()) {
                return "<html><b>" + info.name.replace("<", "&lt;") + "</b>" + (info.rarity.isEmpty() ? "" : " (" + info.rarity + ")")
                        + (en != null && en != Enchant.NONE ? " &middot; " + en.label : "") + extra
                        + (onClick == null ? "<br><i>" + RealmEye.HINT + "</i>" : "") + "</html>";
            }
            return info.name + (info.rarity.isEmpty() ? "" : " (" + info.rarity + ")")
                    + (have == null ? "" : have[i] ? " - you're carrying it" : " - not in your inventory")
                    + (onClick == null ? " - " + RealmEye.HINT.toLowerCase(java.util.Locale.ROOT) : isCrossed(i) ? " (crossed off, click to undo)" : " (click to cross off)");
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            int x = 0;
            for (int i = 0; i < ids.size(); i++) {
                ItemInfo item = infos.get(i);
                boolean special = item != null && !item.rarity.isEmpty();
                boolean cross = isCrossed(i);
                boolean done = cross || (have != null && have[i]);
                Color fill = done ? Theme.c(0xDDF5EC) : Pixel.SHEET;
                Enchant en = enchants != null && i < enchants.length && enchants[i] != null ? enchants[i] : Enchant.NONE;
                // where rarity is known (trades, gear), the frame's colour is the rarity: an item with no
                // enchantment slots gets a plain frame and a small UT/ST tag, so a UT isn't mistaken for a Legendary
                boolean tagged = enchants != null && special;
                if (tagged) special = false;
                Color edge = en != Enchant.NONE ? en.color : item != null ? item.rarityColor : Pixel.LINE;
                boolean tinted = (special || en != Enchant.NONE) && !done;
                Pixel.frame(g, x, 0, SLOT, SLOT, tinted ? Cute.mix(Theme.WHITE, edge, 0.14) : fill,
                        (special || en != Enchant.NONE) && !cross ? edge : Pixel.LINE, 2);
                BufferedImage ic = icons.get(i);
                if (ic != null) {
                    Composite old = g.getComposite();
                    if (cross) g.setComposite(AlphaComposite.getInstance(AlphaComposite.SRC_OVER, 0.35f)); // faded when crossed off
                    Sharp.draw(g, ic, x + SLOT / 2.0, SLOT / 2.0);
                    g.setComposite(old);
                } else if (item != null) {
                    Cute.smooth(g);
                    g.setFont(Cute.font(Font.BOLD, 9));
                    g.setColor(Pixel.INK);
                    g.drawString(item.name.length() > 7 ? item.name.substring(0, 7) : item.name, x + 4, SLOT / 2 + 3);
                }
                // the tier tag and enchantment dots go on top of the picture, so it can't hide them
                if (en != Enchant.NONE) {
                    // one dot per enchantment slot, like the game's slot icon
                    for (int k = 0; k < en.ordinal(); k++) {
                        g.setColor(Theme.WHITE);
                        g.fillRect(x + 3 + k * 7, SLOT - 9, 6, 6);
                        g.setColor(en.color);
                        g.fillRect(x + 4 + k * 7, SLOT - 8, 4, 4);
                    }
                }
                if (tagged) rarityTag(g, x + 3, 3, item.rarity, item.rarityColor);
                if (cross) {
                    // a thick pixel line through the box
                    g.setColor(Pixel.INK);
                    for (int k = 4; k < SLOT - 4; k += 2) g.fillRect(x + k, SLOT - 2 - k, 3, 3);
                }
                if (have != null) {
                    // tick or cross in the corner
                    Pixel.frame(g, x + SLOT - 16, 2, 14, 14, done ? Pixel.TEAL : Pixel.PINK, null, 0);
                    g.setColor(Theme.WHITE);
                    if (done) {
                        int[][] tick = {{4, 7}, {5, 8}, {6, 9}, {7, 8}, {8, 7}, {9, 6}, {10, 5}};
                        for (int[] t : tick) g.fillRect(x + SLOT - 16 + t[0] - 1, 2 + t[1] - 1, 2, 2);
                    } else {
                        for (int k = 0; k < 6; k++) {
                            g.fillRect(x + SLOT - 16 + 4 + k, 2 + 4 + k, 2, 2);
                            g.fillRect(x + SLOT - 16 + 9 - k, 2 + 4 + k, 2, 2);
                        }
                    }
                }
                x += SLOT + GAP;
            }
            g.dispose();
        }
    }

    /** One pet ability: name and level, with a stepped bar like the game's pet window. */
    static class AbilityBar extends JComponent {
        private final String name, level;
        private final double fill;

        AbilityBar(String name, String level, double fill) {
            this.name = name;
            this.level = level;
            this.fill = fill;
            setAlignmentX(LEFT_ALIGNMENT);
        }

        @Override public Dimension getPreferredSize() { return new Dimension(300, 30); }
        @Override public Dimension getMaximumSize() { return new Dimension(420, 30); }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            int w = getWidth();
            Cute.smooth(g);
            g.setFont(Cute.font(Font.BOLD, 13));
            g.setColor(Pixel.INK);
            g.drawString(name, 0, 13);
            FontMetrics fm = g.getFontMetrics();
            g.drawString(level, w - fm.stringWidth(level), 13);
            Pixel.frame(g, 0, 18, w, 10, Pixel.TRACK, Pixel.LINE, 2);
            int fw = (int) Math.round((w - 4) * fill);
            if (fw > 0) {
                g.setColor(fill >= 1 ? Pixel.PINK : Theme.c(0xFF9EC4));
                g.fillRect(2, 20, fw, 6);
            }
            g.dispose();
        }
    }

    static class Divider extends JComponent {
        Divider() {
            setAlignmentX(LEFT_ALIGNMENT);
        }

        @Override public Dimension getPreferredSize() { return new Dimension(10, 2); }
        @Override public Dimension getMaximumSize() { return new Dimension(Integer.MAX_VALUE, 2); }

        @Override
        protected void paintComponent(Graphics g) {
            g.setColor(Pixel.LINE);
            g.fillRect(0, 0, getWidth(), 2);
        }
    }

    // ------------------------------------------------------------------ character stats

    /** Shots, kills, quests and the rest for this character, from the stats the game sends when you load in. */
    private static List<java.awt.Component> characterStats(MeTracker tracker) {
        List<java.awt.Component> out = new ArrayList<>();
        out.add(Box.createVerticalStrut(22));
        String str = tracker.pcStats;
        out.add(heading("character stats", str == null ? null
                : "As of " + new SimpleDateFormat("h:mm a", Locale.ROOT).format(new Date(tracker.pcStatsAt))));
        out.add(Box.createVerticalStrut(10));
        if (str == null) {
            out.add(note("Your character's lifetime stats show up here once you load into a map."));
            return out;
        }
        tomato.realmshark.RealmCharacterStats st = new tomato.realmshark.RealmCharacterStats();
        try {
            st.decode(str);
        } catch (Throwable e) {
            out.add(note("Couldn't read this character's stats."));
            return out;
        }
        String acc = st.shots_fired > 0 ? String.format(Locale.ROOT, "%.1f%%", 100.0 * st.hits / st.shots_fired) : "-";
        int mins = st.minutes_active;
        String played = mins >= 60 ? (mins / 60) + "h " + (mins % 60) + "m" : mins + "m";
        String[][] pairs = {
                {"Time played", played}, {"Quests done", n(st.quests_completed)},
                {"Shots fired", n(st.shots_fired)}, {"Shots hit", n(st.hits)},
                {"Accuracy", acc}, {"Abilities used", n(st.ability_used)},
                {"Kills", n(st.kills)}, {"Assists", n(st.assists)},
                {"God kills", n(st.god_kills)}, {"Lesser god kills", n(st.lesser_gods_kills)},
                {"Hero kills", n(st.hero_kills)}, {"Encounter kills", n(st.encounter_kills)},
                {"Cube kills", n(st.cube_kills)}, {"Oryx kills", n(st.oryx_kills)},
                {"Potions drunk", n(st.potions_drunk)}, {"Stat potions", n(st.stat_potion_consumed)},
                {"Tiles explored", n(st.tiles_discovered)}, {"Teleports", n(st.teleports)},
                {"Dungeon types done", n(st.dungeon_types_completed)}, {"Party level-ups", n(st.party_level_ups)},
        };
        List<String[]> rows = new ArrayList<>();
        for (int i = 0; i < pairs.length; i += 2)
            rows.add(new String[]{pairs[i][0], pairs[i][1], pairs[i + 1][0], pairs[i + 1][1]});
        out.add(table(rows, false));
        out.add(Box.createVerticalStrut(4));
        out.add(note("Lifetime totals for this character, straight from the game. They update each time you load into a map."));
        return out;
    }

    private static String n(int v) {
        return String.format(Locale.ROOT, "%,d", v);
    }

    /** A grid of text, each column only as wide as it needs; the first row is bold when {@code header} is on. */
    static JComponent table(List<String[]> rows, boolean header) {
        JPanel grid = new JPanel(new java.awt.GridBagLayout());
        grid.setOpaque(false);
        java.awt.GridBagConstraints c = new java.awt.GridBagConstraints();
        c.anchor = java.awt.GridBagConstraints.WEST;
        for (int r = 0; r < rows.size(); r++) {
            String[] cells = rows.get(r);
            for (int k = 0; k < cells.length; k++) {
                JLabel l = new JLabel(cells[k]);
                boolean bold = header ? r == 0 : k % 2 == 1;
                l.setFont(Cute.font(bold ? Font.BOLD : Font.PLAIN, 13));
                l.setForeground(header || k % 2 == 1 ? Pixel.INK : Pixel.MUTED);
                c.gridx = k;
                c.gridy = r;
                c.insets = new java.awt.Insets(0, 0, 4, k == cells.length - 1 ? 0 : (header ? 20 : k % 2 == 0 ? 12 : 34));
                grid.add(l, c);
            }
        }
        JPanel wrapPanel = new JPanel(new java.awt.FlowLayout(java.awt.FlowLayout.LEFT, 0, 0));
        wrapPanel.setOpaque(false);
        wrapPanel.add(grid);
        wrapPanel.setMaximumSize(new Dimension(Integer.MAX_VALUE, grid.getPreferredSize().height));
        return left(wrapPanel);
    }
}
