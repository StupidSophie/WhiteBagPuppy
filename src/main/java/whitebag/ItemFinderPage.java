package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import java.awt.*;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.geom.RoundRectangle2D;
import java.awt.image.BufferedImage;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;

import static whitebag.AboutMe.heading;
import static whitebag.AboutMe.left;
import static whitebag.AboutMe.note;

/**
 * Loot > Item finder (2.34.0): every UT and ST item by what it is. Category is a nested menu (Weapon, Ability and Armor
 * each open their types, like Robe or Quiver; Ring is one list), with Tier, Class and a search box beside it. Click an
 * item for a big picture, who can wear it, every dungeon it drops in (with your runs and dry streak there) and your own
 * finds. Where items drop comes from the Collection's list (the RealmEye wiki); what each item is comes from the game
 * files.
 */
final class ItemFinderPage extends MoreTabs.Page {
    /** Opens the Collection on this search (an item or dungeon). Set by the main window. */
    Consumer<String> showInCollection = q -> { };

    private static final int[] WEAPONS = {1, 2, 3, 8, 17, 24};
    private static final int[] ARMOR = {6, 7, 14};
    private static final int RING = 9;

    /** What the game's slot type numbers are. */
    static String slotName(int slot) {
        switch (slot) {
            case 1: return "Sword";
            case 2: return "Dagger";
            case 3: return "Bow";
            case 4: return "Tome";
            case 5: return "Shield";
            case 6: return "Leather armor";
            case 7: return "Heavy armor";
            case 8: return "Wand";
            case 9: return "Ring";
            case 11: return "Spell";
            case 12: return "Seal";
            case 13: return "Cloak";
            case 14: return "Robe";
            case 15: return "Quiver";
            case 16: return "Helm";
            case 17: return "Staff";
            case 18: return "Poison";
            case 19: return "Skull";
            case 20: return "Trap";
            case 21: return "Orb";
            case 22: return "Prism";
            case 23: return "Scepter";
            case 24: return "Katana";
            case 25: return "Star";
            case 27: return "Wakizashi";
            case 28: return "Lute";
            case 29: return "Mace";
            case 30: return "Sheath";
            case 31: return "Sigil";
            default: return "Type " + slot;
        }
    }

    /** "weapon", "ability", "armor", "ring", or "" for things that aren't gear. */
    static String group(int slot) {
        if (slot <= 0 || slot == 10) return "";
        if (slot == RING) return "ring";
        for (int s : WEAPONS) if (s == slot) return "weapon";
        for (int s : ARMOR) if (s == slot) return "armor";
        return "ability";
    }

    private String cat = "";      // "" everything, else a group
    private int slot = -1;        // a slot type inside the group, or -1 for the whole group
    private int tier = 0;         // 0 both, 1 UT, 2 ST
    private int classType = -1;   // -1 any class
    private LootBook.Item selected;
    private final JTextField search = Pixel.field("", 13, "Item or dungeon");
    private Tiles tiles;
    private final JPanel detail = new JPanel();

    ItemFinderPage() {
        addHierarchyListener(e -> {
            if ((e.getChangeFlags() & java.awt.event.HierarchyEvent.SHOWING_CHANGED) != 0 && isShowing()) changed();
        });
        search.getDocument().addDocumentListener(new javax.swing.event.DocumentListener() {
            public void insertUpdate(javax.swing.event.DocumentEvent e) { refilter(); }
            public void removeUpdate(javax.swing.event.DocumentEvent e) { refilter(); }
            public void changedUpdate(javax.swing.event.DocumentEvent e) { }
        });
        detail.setOpaque(false);
        detail.setLayout(new BoxLayout(detail, BoxLayout.Y_AXIS));
        results.setOpaque(false);
        results.setLayout(new BoxLayout(results, BoxLayout.Y_AXIS));
        typing.setRepeats(false);
    }

    @Override
    int layoutKey() {
        return width() < 760 ? 0 : 1;
    }

    /** Every item in the list, once (items can drop in several places). */
    private static List<LootBook.Item> everything() {
        LinkedHashSet<LootBook.Item> all = new LinkedHashSet<>();
        for (LootBook.Place p : LootBook.places()) all.addAll(p.items);
        return LootBook.sorted(new ArrayList<>(all));
    }

    private static int slotOf(LootBook.Item it) {
        if (it.id <= 0) return -1;
        try {
            ItemXml.Info x = ItemXml.of(it.id);
            return x == null ? -1 : x.slotType;
        } catch (RuntimeException e) {
            return -1;
        }
    }

    private boolean matches(LootBook.Item it, String q) {
        int s = slotOf(it);
        if (!cat.isEmpty()) {
            if (!group(s).equals(cat)) return false;
            if (slot > 0 && s != slot) return false;
        }
        if (tier == 1 && !it.tier.equals("UT") || tier == 2 && !it.tier.equals("ST")) return false;
        if (classType > 0 && s > 0 && s != RING && !ClassMax.canEquip(classType, s)) return false;
        if (q.isEmpty()) return true;
        if (LootBook.norm(it.name).contains(q)) return true;
        for (String p : it.places) if (LootBook.norm(p).contains(q)) return true;
        return false;
    }

    private String catLabel() {
        if (cat.isEmpty()) return "Everything";
        String g = Character.toUpperCase(cat.charAt(0)) + cat.substring(1);
        return slot > 0 && !cat.equals("ring") ? g + ": " + slotName(slot) : g;
    }

    @Override
    void fill() {
        List<LootBook.Item> all = everything();
        list.add(heading("item finder", all.size() + " UT and ST items"));
        gap(4);
        list.add(note("Pick a category to see every item of that kind, then click one to see where it drops and what you've found."));
        gap(8);
        if (all.isEmpty()) {
            list.add(note("The item list is missing from the app."));
            return;
        }
        boolean known = false;
        for (LootBook.Item it : all) if (slotOf(it) > 0) {
            known = true;
            break;
        }

        // Category (a nested menu), Tier, Class, search
        JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        row.setOpaque(false);
        row.add(Pixel.label("Category  "));
        Pixel.Button pick = new Pixel.Button(catLabel() + "      ", true) {
            @Override
            protected void paintComponent(Graphics g0) {
                super.paintComponent(g0);
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                g.setColor(isEnabled() ? getForeground() : Pixel.MUTED);
                int cx = getWidth() - 20, cy = getHeight() / 2 - 2; // a little down arrow: it opens a menu
                java.awt.geom.Path2D t = new java.awt.geom.Path2D.Double();
                t.moveTo(cx - 5, cy - 2);
                t.lineTo(cx + 5, cy - 2);
                t.lineTo(cx, cy + 4);
                t.closePath();
                g.fill(t);
                g.dispose();
            }
        };
        pick.addActionListener(e -> categoryMenu(all).show(pick, 0, pick.getHeight() + 2));
        pick.setEnabled(known);
        row.add(pick);
        row.add(Box.createHorizontalStrut(14));
        row.add(new LogTabs.Segments(new String[]{"UT and ST", "UT", "ST"}, tier, i -> {
            tier = i;
            changed();
        }));
        JPanel row2 = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        row2.setOpaque(false);
        List<Integer> types = ClassMax.classTypes();
        String[] names = new String[types.size() + 1];
        names[0] = "Any class";
        for (int i = 0; i < types.size(); i++) names[i + 1] = AboutMe.objectName(types.get(i), "Class " + types.get(i));
        JComboBox<String> cls = new JComboBox<>(names);
        cls.setFont(Cute.font(Font.PLAIN, 13));
        cls.setToolTipText("Only items this class can wear");
        cls.setSelectedIndex(Math.max(0, types.indexOf(classType) + 1));
        cls.addActionListener(e -> {
            int i = cls.getSelectedIndex();
            classType = i <= 0 ? -1 : types.get(i - 1);
            changed();
        });
        cls.setEnabled(!types.isEmpty());
        row2.add(cls);
        row2.add(Box.createHorizontalStrut(14));
        row2.add(search);
        // everything on one line when it fits, so more of the grid shows
        if (row.getPreferredSize().width + 14 + row2.getPreferredSize().width <= width()) {
            row.add(Box.createHorizontalStrut(14));
            for (Component c : row2.getComponents()) row.add(c);
            list.add(fit(row));
        } else {
            list.add(fit(row));
            gap(8);
            list.add(fit(row2));
        }
        gap(4);
        if (!known) {
            gap(4);
            list.add(note("Categories and classes work once the pup has read the game files (Settings > Re-read game files). "
                    + "Searching works already."));
        }
        gap(10);

        allItems = all;
        results.removeAll();
        list.add(left(results));
        buildResults();
    }

    /** The items and the details: rebuilt on their own while you type, so the search box keeps your typing. */
    private final JPanel results = new JPanel();
    private List<LootBook.Item> allItems = new ArrayList<>();
    private final Timer typing = new Timer(250, e -> {
        buildResults();
        results.revalidate();
        results.repaint();
    });

    private void buildResults() {
        results.removeAll();
        List<LootBook.Item> all = allItems;
        String q = LootBook.norm(search.getText());
        List<LootBook.Item> shown = new ArrayList<>();
        for (LootBook.Item it : all) if (matches(it, q)) shown.add(it);
        if (selected != null && !shown.contains(selected)) selected = null;
        if (selected == null && !shown.isEmpty() && (!cat.isEmpty() || !q.isEmpty())) selected = shown.get(0);

        Map<LootBook.Item, LootBook.Found> found = LootBook.found(LootStats.all(), a -> true);
        boolean wide = width() >= 760;
        int detailW = wide ? 360 : width();
        int gridW = wide ? width() - detailW - 18 : width();
        tiles = new Tiles(shown, found, gridW, it -> {
            selected = it;
            tiles.repaint();
            showDetail(found);
        });
        JComponent gridBox = box(heading(catLabel(), shown.size() + (shown.size() == 1 ? " item" : " items")), tiles,
                shown.isEmpty() ? note(q.isEmpty() ? "Nothing in this category with these filters." : "Nothing matches \"" + search.getText().trim() + "\".") : null);
        showDetail(found);
        if (wide) {
            JPanel two = new JPanel();
            two.setOpaque(false);
            two.setLayout(new BoxLayout(two, BoxLayout.X_AXIS));
            gridBox.setAlignmentY(Component.TOP_ALIGNMENT);
            detail.setAlignmentY(Component.TOP_ALIGNMENT);
            // its height follows the grid's rows (never fixed here: a narrower grid needs more rows)
            gridBox.setMaximumSize(new Dimension(gridW, Integer.MAX_VALUE));
            detail.setPreferredSize(null);
            detail.setMaximumSize(new Dimension(detailW, Integer.MAX_VALUE));
            two.add(gridBox);
            two.add(Box.createHorizontalStrut(18));
            two.add(detail);
            results.add(left(two));
        } else {
            results.add(left(gridBox));
            results.add(Box.createVerticalStrut(14));
            results.add(left(detail));
        }
    }

    /** Only the search changed: refresh the items after a short pause, leaving the box (and your typing) alone. */
    private void refilter() {
        typing.restart();
    }

    private JComponent box(JComponent head, JComponent body, JComponent empty) {
        JPanel p = new JPanel() {
            @Override
            public Dimension getPreferredSize() { // as wide as it's allowed, as tall as its rows
                Dimension d = super.getPreferredSize();
                Dimension max = getMaximumSize();
                return new Dimension(Math.min(d.width, max.width), d.height);
            }
        };
        p.setOpaque(false);
        p.setLayout(new BoxLayout(p, BoxLayout.Y_AXIS));
        p.add(left(head));
        p.add(Box.createVerticalStrut(8));
        p.add(left(empty != null ? empty : body));
        return p;
    }

    /** The nested Category menu, with how many items each kind has. */
    private JPopupMenu categoryMenu(List<LootBook.Item> all) {
        Map<Integer, Integer> perSlot = new LinkedHashMap<>();
        for (LootBook.Item it : all) {
            int s = slotOf(it);
            if (s > 0) perSlot.merge(s, 1, Integer::sum);
        }
        JPopupMenu m = new JPopupMenu();
        m.add(item("Everything", all.size(), () -> setCat("", -1)));
        m.addSeparator();
        for (String g : new String[]{"weapon", "ability", "armor"}) {
            JMenu sub = new JMenu(Character.toUpperCase(g.charAt(0)) + g.substring(1));
            sub.setFont(Cute.font(Font.PLAIN, 14));
            int total = 0;
            List<Map.Entry<Integer, Integer>> kinds = new ArrayList<>();
            for (Map.Entry<Integer, Integer> e : perSlot.entrySet()) if (group(e.getKey()).equals(g)) {
                kinds.add(e);
                total += e.getValue();
            }
            kinds.sort((a, b) -> slotName(a.getKey()).compareToIgnoreCase(slotName(b.getKey())));
            sub.add(item("All " + (g.equals("armor") ? "armor" : g + "s"), total, () -> setCat(g, -1)));
            sub.addSeparator();
            for (Map.Entry<Integer, Integer> e : kinds) {
                int s = e.getKey();
                sub.add(item(slotName(s), e.getValue(), () -> setCat(g, s)));
            }
            m.add(sub);
        }
        m.add(item("Ring", perSlot.getOrDefault(RING, 0), () -> setCat("ring", -1)));
        return m;
    }

    private static JMenuItem item(String text, int count, Runnable r) {
        JMenuItem i = new JMenuItem(text + "   (" + count + ")");
        i.setFont(Cute.font(Font.PLAIN, 14));
        i.addActionListener(e -> r.run());
        return i;
    }

    private void setCat(String g, int s) {
        cat = g;
        slot = s;
        selected = null;
        changed();
    }

    // ---------------------------------------------------------------- the item you clicked

    private void showDetail(Map<LootBook.Item, LootBook.Found> found) {
        detail.removeAll();
        LootBook.Item it = selected;
        if (it == null) {
            detail.add(left(text("Click an item to see where it drops.")));
            detail.revalidate();
            detail.repaint();
            return;
        }
        int s = slotOf(it);
        JPanel top = new JPanel();
        top.setLayout(new BoxLayout(top, BoxLayout.X_AXIS)); // picture and name side by side, never wrapped away
        top.setOpaque(false);
        BufferedImage pic = it.id > 0 ? AboutMe.sprite(it.id, 64) : null;
        JLabel picture = new JLabel(pic != null ? new ImageIcon(pic) : null);
        if (pic == null) {
            picture.setText(it.tier);
            picture.setFont(Cute.heavy(20));
            picture.setForeground(Pixel.MUTED);
        }
        picture.setPreferredSize(new Dimension(76, 76));
        picture.setHorizontalAlignment(SwingConstants.CENTER);
        picture.setBorder(new EmptyBorder(0, 0, 0, 12));
        top.add(picture);
        JLabel title = new JLabel("<html><div style='width:230px'><span style='color:" + Theme.hex(it.tier.equals("ST") ? 0xC98A00 : 0x8A4FE0) + "'><b>"
                + it.tier + (s > 0 ? " · " + slotName(s) : "") + "</b></span><br><span style='font-size:15px'><b>" + esc(it.name) + "</b></span></div></html>");
        title.setFont(Cute.font(Font.PLAIN, 13));
        title.setForeground(Pixel.INK);
        top.add(title);
        detail.add(fit(top));
        detail.add(Box.createVerticalStrut(8));

        String who = wearers(s);
        if (!who.isEmpty()) {
            detail.add(left(AboutMe.small("Who can wear it")));
            detail.add(Box.createVerticalStrut(2));
            detail.add(left(text(who)));
            detail.add(Box.createVerticalStrut(8));
        }

        detail.add(left(AboutMe.small(it.places.size() == 1 ? "Drops in" : "Drops in " + it.places.size() + " places")));
        Map<String, DryStreak.Streak> streaks = streaks();
        int max = Math.min(it.places.size(), 12);
        for (int i = 0; i < max; i++) {
            String place = it.places.get(i);
            String yours = "";
            for (Map.Entry<String, DryStreak.Streak> e : streaks.entrySet()) {
                if (e.getKey().isEmpty() || !LootBook.samePlace(e.getKey(), place)) continue;
                DryStreak.Streak st = e.getValue();
                yours = "  ·  you've run it " + st.runs + (st.runs == 1 ? " time" : " times")
                        + (DryStreak.noWhites(e.getKey()) ? "" : ", " + st.current + " dry");
                break;
            }
            JLabel l = new JLabel("<html><div style='width:300px'>• <b>" + esc(place) + "</b><span style='color:" + Theme.hex(0x8A7F99) + "'>"
                    + esc(yours) + "</span></div></html>");
            l.setFont(Cute.font(Font.PLAIN, 13));
            l.setForeground(Pixel.INK);
            detail.add(left(l));
        }
        if (it.places.size() > max) detail.add(left(text("and " + (it.places.size() - max) + " more places")));
        detail.add(Box.createVerticalStrut(8));

        detail.add(left(AboutMe.small("Your finds")));
        LootBook.Found f = found.get(it);
        detail.add(left(text(f == null ? "Not found yet." : LootBook.describe(f).replaceAll("<[^>]+>", "").replace("&amp;", "&"))));
        detail.add(Box.createVerticalStrut(12));

        JPanel buttons = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        buttons.setOpaque(false);
        Pixel.Button re = new Pixel.Button("Open on RealmEye", true);
        re.addActionListener(e -> RealmEye.open(it.name));
        buttons.add(re);
        buttons.add(Box.createHorizontalStrut(8));
        Pixel.Button col = new Pixel.Button("Show in Collection", false);
        col.addActionListener(e -> showInCollection.accept(it.name));
        buttons.add(col);
        detail.add(fit(buttons));
        detail.revalidate();
        detail.repaint();
    }

    /** Your dry streaks by dungeon (all accounts, like the Collection). */
    private static Map<String, DryStreak.Streak> streaks() {
        try {
            return DryStreak.compute(RunLog.all(), LootStats.all());
        } catch (RuntimeException e) {
            return new LinkedHashMap<>();
        }
    }

    /** "Wizard, Necromancer, ..." or "Every class" for rings. */
    private static String wearers(int s) {
        if (s == RING) return "Every class";
        if (s <= 0) return "";
        List<String> who = new ArrayList<>();
        for (int t : ClassMax.classTypes()) {
            int[] slots = ClassMax.slots(t);
            if (slots == null) continue;
            for (int x : slots) if (x == s) {
                who.add(AboutMe.objectName(t, "Class " + t));
                break;
            }
        }
        return String.join(", ", who);
    }

    /** Muted wrapping text for the details, only as tall as it needs. */
    private static JLabel text(String s) {
        JLabel l = new JLabel("<html><div style='width:320px'>" + esc(s) + "</div></html>");
        l.setFont(Cute.font(Font.PLAIN, 13));
        l.setForeground(Pixel.MUTED);
        l.setMaximumSize(l.getPreferredSize());
        return l;
    }

    private static JComponent fit(JComponent c) {
        c.setMaximumSize(new Dimension(Integer.MAX_VALUE, c.getPreferredSize().height));
        return left(c);
    }

    private static String esc(String s) {
        return s == null ? "" : s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }

    // ---------------------------------------------------------------- the grid of items

    /** The items as tiles with their pictures and names; click one to see it. */
    final class Tiles extends JComponent {
        private static final int TILE = 50, CELL_W = 86, CELL_H = 90;
        private final List<LootBook.Item> items;
        private final Map<LootBook.Item, LootBook.Found> found;
        private final int startWidth;

        Tiles(List<LootBook.Item> items, Map<LootBook.Item, LootBook.Found> found, int width, Consumer<LootBook.Item> onPick) {
            this.items = items;
            this.found = found;
            this.startWidth = width;
            setOpaque(false);
            setToolTipText("");
            setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
            addMouseListener(new MouseAdapter() {
                @Override
                public void mouseClicked(MouseEvent e) {
                    int i = hit(e);
                    if (i >= 0) onPick.accept(items.get(i));
                }
            });
        }

        /** Columns that fit the width it really has (the page's guess until it's laid out). */
        private int per() {
            return Math.max(1, (getWidth() > 0 ? getWidth() : startWidth) / CELL_W);
        }

        @Override
        public void setBounds(int x, int y, int w, int h) {
            int before = getWidth();
            super.setBounds(x, y, w, h);
            if (before != w) SwingUtilities.invokeLater(() -> { // more or fewer columns: a new height, all the way up
                invalidate();
                Container top = SwingUtilities.getAncestorOfClass(JScrollPane.class, this);
                if (top != null) top.revalidate(); else revalidate();
            });
        }

        private int hit(MouseEvent e) {
            int per = per();
            int col = e.getX() / CELL_W, row = e.getY() / CELL_H;
            if (col >= per) return -1;
            int i = row * per + col;
            return i < items.size() ? i : -1;
        }

        @Override
        public String getToolTipText(MouseEvent e) {
            int i = hit(e);
            return i < 0 ? null : items.get(i).name;
        }

        @Override
        public Dimension getPreferredSize() {
            int per = per();
            int rows = (items.size() + per - 1) / per;
            return new Dimension(Math.max(CELL_W, getWidth() > 0 ? getWidth() : startWidth), Math.max(1, rows) * CELL_H);
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            Rectangle clip = g.getClipBounds();
            int per = per();
            for (int i = 0; i < items.size(); i++) {
                int cx = (i % per) * CELL_W, cy = (i / per) * CELL_H;
                if (clip != null && (cy > clip.y + clip.height || cy + CELL_H < clip.y)) continue;
                LootBook.Item it = items.get(i);
                boolean sel = it == selected, got = found.containsKey(it);
                int x = cx + (CELL_W - TILE) / 2, y = cy + 3;
                Color accent = it.tier.equals("ST") ? Theme.c(0xE0A100) : Theme.c(0xA35BFF);
                g.setColor(sel ? Theme.WHITE : Cute.mix(Theme.WHITE, accent, got ? 0.12 : 0.05));
                g.fill(new RoundRectangle2D.Double(x, y, TILE, TILE, 16, 16));
                g.setColor(sel ? Pixel.PINK : got ? accent : Theme.c(0xDDD8E4));
                g.setStroke(new BasicStroke(sel ? 3f : got ? 2f : 1.3f));
                g.draw(new RoundRectangle2D.Double(x + 1, y + 1, TILE - 2, TILE - 2, 15, 15));
                BufferedImage pic = it.id > 0 ? AboutMe.sprite(it.id, 36) : null;
                if (pic != null) {
                    g.drawImage(pic, x + (TILE - pic.getWidth()) / 2, y + (TILE - pic.getHeight()) / 2, null);
                } else {
                    g.setColor(Pixel.MUTED);
                    g.setFont(Cute.font(Font.BOLD, 12));
                    FontMetrics fm = g.getFontMetrics();
                    g.drawString(it.tier, x + (TILE - fm.stringWidth(it.tier)) / 2, y + (TILE + fm.getAscent()) / 2 - 2);
                }
                if (got) Cute.drawHeart(g, x + TILE - 14, y + 4, 10, Pixel.PINK);
                // the name, on up to two lines
                g.setFont(Cute.font(sel ? Font.BOLD : Font.PLAIN, 11));
                g.setColor(Pixel.INK);
                FontMetrics fm = g.getFontMetrics();
                List<String> lines = wrapName(it.name, fm, CELL_W - 6);
                int ty = y + TILE + fm.getAscent() + 3;
                for (int k = 0; k < Math.min(2, lines.size()); k++) {
                    String t = lines.get(k);
                    if (k == 1 && lines.size() > 2) t = clip(t + "…", fm, CELL_W - 6);
                    g.drawString(t, cx + (CELL_W - fm.stringWidth(t)) / 2, ty + k * (fm.getHeight() - 1));
                }
            }
            g.dispose();
        }
    }

    private static List<String> wrapName(String s, FontMetrics fm, int w) {
        List<String> out = new ArrayList<>();
        StringBuilder line = new StringBuilder();
        for (String word : s.split(" ")) {
            String next = line.length() == 0 ? word : line + " " + word;
            if (fm.stringWidth(next) <= w || line.length() == 0) {
                line.setLength(0);
                line.append(next);
            } else {
                out.add(line.toString());
                line.setLength(0);
                line.append(word);
            }
        }
        if (line.length() > 0) out.add(line.toString());
        for (int i = 0; i < out.size(); i++) out.set(i, clip(out.get(i), fm, w));
        return out;
    }

    private static String clip(String s, FontMetrics fm, int w) {
        if (fm.stringWidth(s) <= w) return s;
        while (s.length() > 1 && fm.stringWidth(s + "…") > w) s = s.substring(0, s.length() - 1);
        return s.endsWith("…") ? s : s + "…";
    }
}
