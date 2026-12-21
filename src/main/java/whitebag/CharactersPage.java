package whitebag;

import javax.swing.*;
import java.awt.*;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.function.Predicate;

import static whitebag.AboutMe.heading;
import static whitebag.AboutMe.left;
import static whitebag.AboutMe.note;
import static whitebag.AboutMe.small;

/**
 * Characters (under Me): every character the puppy has seen, Regular and Seasonal, with gear, inventory, stats and
 * how close each is to maxed.
 */
final class CharactersPage extends MoreTabs.Page {
    private static final String[] NAMES = {"HP", "MP", "ATT", "DEF", "SPD", "DEX", "VIT", "WIS"};
    private final Predicate<String> mine;

    /** 0 = your characters, 1 = the graveyard. */
    private int mode = 0;

    CharactersPage(Predicate<String> mine) {
        this.mine = mine;
        JPanel top = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        top.setOpaque(false);
        top.setBorder(new javax.swing.border.EmptyBorder(0, 0, 10, 0));
        top.add(new LogTabs.Segments(new String[]{"Characters", "Graveyard", "Close calls"}, 0, i -> {
            mode = i;
            changed();
        }));
        add(top, BorderLayout.NORTH);
        addHierarchyListener(e -> {
            if ((e.getChangeFlags() & java.awt.event.HierarchyEvent.SHOWING_CHANGED) != 0 && isShowing()) changed();
        });
    }

    @Override
    void fill() {
        if (mode == 1) {
            graveyard();
            return;
        }
        if (mode == 2) {
            closeCalls();
            return;
        }
        List<CharacterBags.Char> all = CharacterBags.of(mine);
        List<CharacterBags.Char> regular = new ArrayList<>(), seasonal = new ArrayList<>();
        for (CharacterBags.Char c : all) (c.seasonal ? seasonal : regular).add(c);
        list.add(heading("characters", all.isEmpty() ? null : all.size() + (all.size() == 1 ? " character" : " characters")));
        gap(8);
        if (all.isEmpty()) {
            list.add(note("Load in on each of your characters once while the puppy is watching and they all show up here, "
                    + "with their gear, inventory and how close they are to maxed."));
            return;
        }
        list.add(note("Each character as the puppy last saw it. Characters that die while the puppy is watching move to the Graveyard by themselves; if you deleted one, press Forget on its card."));
        section("regular", regular);
        section("seasonal", seasonal);
    }

    /** Two columns of character cards when the page is wide enough, else one. */
    private int cols() {
        return width() >= 760 ? 2 : 1;
    }

    @Override
    int layoutKey() {
        return cols();
    }

    private void section(String title, List<CharacterBags.Char> chars) {
        if (chars.isEmpty()) return;
        gap(18);
        list.add(heading(title, String.valueOf(chars.size())));
        gap(10);
        int cols = cols();
        int blockW = (width() - (cols - 1) * 14) / cols;
        List<JComponent> cards = new ArrayList<>();
        for (CharacterBags.Char c : chars) cards.add(card(c, MeCards.perRow(blockW)));
        list.add(MeCards.columns(cards, cols));
    }

    /** One character: picture, name, level and class, fame; maxed dots and stats; gear and inventory. */
    private JComponent card(CharacterBags.Char c, int perRow) {
        MeCards.Block b = new MeCards.Block();
        String cls = AboutMe.objectName(c.classType, "Character");
        int[] max = ClassMax.of(c.classType);
        int maxed = 0;
        boolean known = c.stats.length == 8 && c.stats[0] >= 0;
        if (known && max != null) for (int k = 0; k < 8; k++) if (max[k] > 0 && c.stats[k] >= max[k]) maxed++;
        String line = (c.level > 0 ? "Level " + c.level + " " : "") + cls + "  ·  #" + c.charId;
        String seen = "seen " + new SimpleDateFormat("d MMM", Locale.ROOT).format(new Date(c.at * 1000L));
        b.add(MeCards.header(CharacterBags.picture(c, 48), c.name.isEmpty() ? cls : c.name, c.seasonal ? "Seasonal" : null, line,
                c.fame >= 0 ? String.format(Locale.ROOT, "%,d", c.fame) : "", c.fame >= 0 ? "fame  ·  " + seen : seen));
        if (known) {
            b.add(Box.createVerticalStrut(12));
            if (max != null) {
                JComponent dots = MeCards.maxedDots(maxed);
                if (maxed == 8) {
                    String[] names = {"HP", "MP", "ATT", "DEF", "SPD", "DEX", "VIT", "WIS"};
                    StringBuilder tip = new StringBuilder("<html>");
                    for (int k = 0; k < 8; k++) tip.append(k == 0 ? "" : k == 4 ? "<br>" : " · ").append(names[k]).append(' ').append(c.stats[k]);
                    dots.setToolTipText(tip.append("</html>").toString());
                }
                b.add(dots);
                b.add(Box.createVerticalStrut(8));
            }
            // 2.34.62: a maxed character's stats are all MAX, which the dots already say: the grid only when there's
            // something to see (the numbers are still on the dots' tooltip)
            if (max == null || maxed < 8) b.add(MeCards.stats(c.stats, max));
        }
        b.add(Box.createVerticalStrut(12));
        b.add(MeCards.label("Equipped"));
        List<Integer> gear = new ArrayList<>();
        for (int id : c.gear) gear.add(id);
        MeCards.items(b, gear, perRow);
        List<Integer> bag = new ArrayList<>();
        for (int id : c.bags) if (id > 0) bag.add(id);
        if (!bag.isEmpty()) {
            b.add(Box.createVerticalStrut(10));
            b.add(MeCards.label("Inventory and backpack  (" + bag.size() + ")"));
            MeCards.items(b, bag, perRow);
        }
        // fame if it died now (with the dungeon bonuses the puppy knows about), and the next bonus to get
        if (c.fame >= 0) {
            FameDungeons.Char fd = FameDungeons.get(c.account, c.charId);
            double[] got = FameDungeons.earned(fd);
            long total = Math.round(c.fame * (1 + got[0] / 100.0) + got[1]);
            b.add(Box.createVerticalStrut(10));
            JLabel fame = new JLabel("<html><b>If it died now:</b> about " + String.format(Locale.ROOT, "%,d", total) + " fame"
                    + (got[0] > 0 || got[1] > 0 ? " (with dungeon bonuses)" : "") + "</html>");
            fame.setFont(Cute.font(Font.PLAIN, 12.5f));
            fame.setForeground(Pixel.INK);
            fame.setToolTipText(String.format(Locale.ROOT, "%,d base fame", c.fame) + (got[0] > 0 || got[1] > 0
                    ? String.format(Locale.ROOT, " + %s%% and %,d from the dungeon bonuses on Me > Fame > Fame Bonuses",
                    got[0] == Math.rint(got[0]) ? String.valueOf((int) got[0]) : String.valueOf(got[0]), Math.round(got[1])) : "")
                    + ". Other death bonuses (like Well Equipped or Thirsty) aren't counted.");
            b.add(left(fame));
            String next = FameDungeons.nextBonus(fd);
            if (next != null) {
                b.add(Box.createVerticalStrut(2));
                b.add(left(note("Next bonus: " + next)));
            }
        }
        b.add(Box.createVerticalStrut(8));
        b.add(MeCards.forgetLink("Take this character off the list (if you deleted it)", () -> {
            CharacterBags.forget(c.account, c.charId);
            changed();
        }));
        return b;
    }

    /** Every time your HP got really low but you lived. */
    private void closeCalls() {
        List<CloseCalls.Call> all = CloseCalls.of(mine);
        list.add(heading("close calls", all.isEmpty() ? null : all.size() + (all.size() == 1 ? " close call" : " close calls")));
        gap(8);
        if (all.isEmpty()) {
            list.add(note("No close calls yet. When your HP drops to " + Math.round(CloseCalls.LOW * 100) + "% or less and you live "
                    + "(you heal up, or get out to the Nexus), it's noted here with what hit you. Danger warnings then warn you about "
                    + "those enemies too, not just the ones that killed you."));
            return;
        }
        java.util.Map<String, Integer> by = new java.util.HashMap<>();
        for (CloseCalls.Call c : all) if (c.by != null && !c.by.isEmpty()) by.merge(c.by, 1, Integer::sum);
        if (!by.isEmpty() && all.size() > 1) {
            List<java.util.Map.Entry<String, Integer>> k = new ArrayList<>(by.entrySet());
            k.sort((a, b) -> b.getValue() - a.getValue());
            StringBuilder sb = new StringBuilder("Nearly got you the most: ");
            for (int i = 0; i < Math.min(3, k.size()); i++)
                sb.append(i == 0 ? "" : ", ").append(k.get(i).getKey()).append(" ×").append(k.get(i).getValue());
            list.add(note(sb.toString()));
            gap(10);
        }
        SimpleDateFormat date = new SimpleDateFormat("d MMM yyyy, h:mm a", Locale.ROOT);
        for (CloseCalls.Call c : all) {
            String cls = AboutMe.objectName(c.classType, "Character");
            String title = (c.name == null || c.name.isEmpty() ? cls : c.name) + "  ·  " + c.percent() + "% HP";
            String line2 = (c.hp >= 0 && c.maxHp > 0 ? String.format(Locale.ROOT, "%,d of %,d HP", c.hp, c.maxHp) : "")
                    + (c.by == null || c.by.isEmpty() ? "" : "  ·  hit by " + c.by)
                    + (c.escaped ? "  ·  got out of there" : "  ·  healed up");
            String line3 = (c.where.isEmpty() ? "" : "in " + c.where + ", ") + date.format(new Date(c.at * 1000L));
            list.add(new AboutMe.Card(c.classType, title, line2, line3));
            gap(4);
            Pixel.Button rm = new Pixel.Button("Remove", false);
            rm.addActionListener(e -> {
                CloseCalls.remove(c);
                changed();
            });
            JPanel fr = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
            fr.setOpaque(false);
            fr.add(rm);
            fr.setMaximumSize(new Dimension(Integer.MAX_VALUE, fr.getPreferredSize().height));
            list.add(left(fr));
            gap(14);
        }
    }

    /** Every character that died while the puppy was watching. */
    private void graveyard() {
        List<DeathLog.Death> all = DeathLog.of(mine);
        long fame = 0;
        for (DeathLog.Death d : all) fame += Math.max(0, d.totalFame);
        list.add(heading("graveyard", all.isEmpty() ? null : all.size() + (all.size() == 1 ? " death" : " deaths")
                + (fame > 0 ? String.format(Locale.ROOT, "  ·  %,d fame", fame) : "")));
        gap(8);
        if (all.isEmpty()) {
            list.add(note("No deaths yet. If a character dies while the puppy is watching, it's remembered here: what killed it, "
                    + "where, its fame and the gear it had on. It also comes off your Characters list by itself."));
            return;
        }
        // who's killed you the most
        java.util.Map<String, Integer> killers = new java.util.HashMap<>();
        for (DeathLog.Death d : all) if (!d.killedBy.isEmpty()) killers.merge(d.killedBy, 1, Integer::sum);
        if (killers.size() > 0 && all.size() > 1) {
            List<java.util.Map.Entry<String, Integer>> k = new ArrayList<>(killers.entrySet());
            k.sort((a, b) -> b.getValue() - a.getValue());
            StringBuilder sb = new StringBuilder("Killed you the most: ");
            for (int i = 0; i < Math.min(3, k.size()); i++)
                sb.append(i == 0 ? "" : ", ").append(k.get(i).getKey()).append(" ×").append(k.get(i).getValue());
            list.add(note(sb.toString()));
            gap(10);
        }
        SimpleDateFormat date = new SimpleDateFormat("d MMM yyyy, h:mm a", Locale.ROOT);
        int cols = cols();
        int perRow = MeCards.perRow((width() - (cols - 1) * 14) / cols);
        List<JComponent> cards = new ArrayList<>();
        for (DeathLog.Death d : all) {
            MeCards.Block b = new MeCards.Block();
            String cls = AboutMe.objectName(d.classType, "Character");
            int[] max = ClassMax.of(d.classType);
            int maxed = 0;
            boolean known = d.stats != null && d.stats.length == 8 && d.stats[0] >= 0;
            if (known && max != null) for (int k = 0; k < 8; k++) if (max[k] > 0 && d.stats[k] >= max[k]) maxed++;
            String line = (d.level > 0 ? "Level " + d.level + " " : "") + cls + (known && max != null ? "  ·  " + maxed + "/8 maxed" : "");
            long dFame = Math.max(d.totalFame, d.baseFame);
            b.add(MeCards.header(AboutMe.sprite(d.classType, 48), d.name == null || d.name.isEmpty() ? cls : d.name,
                    d.seasonal ? "Seasonal" : null, line, dFame >= 0 ? String.format(Locale.ROOT, "%,d", dFame) : "", dFame >= 0 ? "fame" : null));
            b.add(Box.createVerticalStrut(10));
            JLabel how = new JLabel("<html>" + (d.killedBy.isEmpty() ? "" : "<b>Killed by " + esc(d.killedBy) + "</b><br>")
                    + esc((d.where.isEmpty() ? "" : "in " + d.where + ", ") + date.format(new Date(d.at * 1000L)))
                    + (d.lastHits == null || d.lastHits.isEmpty() ? "" : "<br>Last hits: " + esc(d.lastHits)) + "</html>");
            how.setFont(Cute.font(Font.PLAIN, 12.5f));
            how.setForeground(Pixel.INK);
            b.add(left(how));
            if (d.totalFame >= 0 && d.baseFame >= 0 && d.totalFame != d.baseFame) {
                b.add(Box.createVerticalStrut(4));
                b.add(left(note(String.format(Locale.ROOT, "%,d base + %,d from death bonuses", d.baseFame, d.totalFame - d.baseFame)
                        + (d.bonuses != null && !d.bonuses.isEmpty() ? ": " + String.join(", ", d.bonuses) : ""))));
            }
            List<Integer> gear = new ArrayList<>();
            if (d.gear != null) for (int id : d.gear) gear.add(id);
            if (d.bags != null) for (int id : d.bags) if (id > 0) gear.add(id);
            if (!gear.isEmpty()) {
                b.add(Box.createVerticalStrut(10));
                b.add(MeCards.label("Lost with it"));
                MeCards.items(b, gear, perRow);
            }
            b.add(Box.createVerticalStrut(12));
            Pixel.Button rm = new Pixel.Button("Remove", false);
            rm.setToolTipText("Take this one out of the graveyard");
            rm.addActionListener(e -> {
                DeathLog.remove(d);
                changed();
            });
            JPanel fr = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
            fr.setOpaque(false);
            fr.add(rm);
            fr.setMaximumSize(new Dimension(Integer.MAX_VALUE, fr.getPreferredSize().height));
            b.add(left(fr));
            cards.add(b);
        }
        list.add(MeCards.columns(cards, cols));
    }

    private static String esc(String s) {
        return s == null ? "" : s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }
}
