package whitebag;

import javax.swing.*;
import java.awt.*;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.image.BufferedImage;
import java.text.SimpleDateFormat;
import java.util.*;
import java.util.List;
import java.util.function.Consumer;
import java.util.function.Predicate;

import static whitebag.AboutMe.heading;
import static whitebag.AboutMe.left;
import static whitebag.AboutMe.note;

/**
 * 2.34.64, Loot > Total loot: every item you've had in a bag, as a picture with how many, shinies (with a sparkle)
 * first. From your logged bags, so it counts everything since the pup started logging them.
 */
final class TotalLootPage extends MoreTabs.Page {
    static final String[] WHEN = {"All time", "Today", "This week", "This month"};
    static final String[] BAGS = {"Any bag", "White", "Red", "Orange", "Gold", "Other"};
    static final String[] SORT = {"Most first", "Shinies first", "A to Z"};
    /** 2.34.80: only drops of one rarity (by enchantment slots). */
    static final String[] RARITY = {"Any rarity", "Divine", "Legendary", "Rare", "Uncommon", "No slots"};

    private final Predicate<String> mine;
    private int when = 0, bag = 0, sort = 1, rarity = 0;
    private final JTextField search = Pixel.field("", 16, "Find an item");
    /** Clicking an item: shows those bags (set by the window: Loot > Bags > History, searched). */
    Consumer<String> showBags = n -> { };

    TotalLootPage(Predicate<String> mine) {
        this.mine = mine;
        search.getDocument().addDocumentListener(new javax.swing.event.DocumentListener() {
            @Override
            public void insertUpdate(javax.swing.event.DocumentEvent e) {
                changed();
            }

            @Override
            public void removeUpdate(javax.swing.event.DocumentEvent e) {
                changed();
            }

            @Override
            public void changedUpdate(javax.swing.event.DocumentEvent e) {
            }
        });
        addHierarchyListener(e -> {
            if ((e.getChangeFlags() & java.awt.event.HierarchyEvent.SHOWING_CHANGED) != 0 && isShowing()) changed();
        });
    }

    /** One item, all its drops together. */
    static final class Total {
        final String name;
        final int id;
        final boolean shiny;
        int count;
        long first = Long.MAX_VALUE, last;
        /** 2.34.80: how many of each rarity (enchantment slots 0-4; 0 also for bags from before rarity was saved). */
        final int[] byRarity = new int[5];

        /** The best rarity you've had it in (0 none). */
        int best() {
            for (int r = 4; r >= 1; r--) if (byRarity[r] > 0) return r;
            return 0;
        }

        Total(String name, int id, boolean shiny) {
            this.name = name;
            this.id = id;
            this.shiny = shiny;
        }
    }

    /** True if a bag of this type is in this bag filter. */
    static boolean bagIn(int filter, BagType t) {
        if (filter == 0 || t == null) return filter == 0;
        BagType c = LootStats.colour(t);
        switch (filter) {
            case 1: return c == BagType.WHITE;
            case 2: return c == BagType.RED;
            case 3: return c == BagType.ORANGE;
            case 4: return c == BagType.GOLD;
            default: return c != BagType.WHITE && c != BagType.RED && c != BagType.ORANGE && c != BagType.GOLD;
        }
    }

    /** Since when to count (Unix seconds) for a time filter: today from midnight, the last 7 or 30 days. */
    static long since(int filter, long now) {
        if (filter == 1) {
            Calendar c = Calendar.getInstance();
            c.setTimeInMillis(now * 1000L);
            c.set(Calendar.HOUR_OF_DAY, 0);
            c.set(Calendar.MINUTE, 0);
            c.set(Calendar.SECOND, 0);
            c.set(Calendar.MILLISECOND, 0);
            return c.getTimeInMillis() / 1000L;
        }
        return filter == 2 ? now - 7 * 86400L : filter == 3 ? now - 30 * 86400L : 0;
    }

    /**
     * Adds up the bags: one total per item (by name, since the game can have two ids for one item), sorted. names and
     * shiny say what an id is (so it can be tested without game files).
     */
    static List<Total> totals(List<LootStats.Entry> bags, long since, int bagFilter, int sortBy, String find,
                              java.util.function.IntFunction<String> names, java.util.function.IntPredicate shiny) {
        return totals(bags, since, bagFilter, 0, sortBy, find, names, shiny);
    }

    /** The slot count a rarity filter wants (Divine 4 .. Uncommon 1, No slots 0); -1 for any. */
    static int slotsFor(int rarityFilter) {
        return rarityFilter <= 0 || rarityFilter > 5 ? -1 : rarityFilter == 5 ? 0 : 5 - rarityFilter;
    }

    /** The rarity (slot count) of item k of a bag; 0 if not saved. */
    static int rarityOf(LootStats.Entry e, int k) {
        int r = k < e.rarity.size() ? e.rarity.get(k) : 0;
        return r >= 0 && r <= 4 ? r : 0;
    }

    /** As above, counting only drops of one rarity (a {@link #RARITY} index; 0 any). */
    static List<Total> totals(List<LootStats.Entry> bags, long since, int bagFilter, int rarityFilter, int sortBy, String find,
                              java.util.function.IntFunction<String> names, java.util.function.IntPredicate shiny) {
        int want = slotsFor(rarityFilter);
        Map<String, Total> by = new LinkedHashMap<>();
        String q = find == null ? "" : find.trim().toLowerCase(Locale.ROOT);
        for (LootStats.Entry e : bags) {
            if (e.at < since || !bagIn(bagFilter, e.type)) continue;
            for (int k = 0; k < e.items.size(); k++) {
                int id = e.items.get(k);
                if (id <= 0) continue;
                if (want >= 0 && rarityOf(e, k) != want) continue;
                String got = names.apply(id);
                final String name = got == null || got.isEmpty() ? "Item " + id : got;
                if (!q.isEmpty() && !name.toLowerCase(Locale.ROOT).contains(q)) continue;
                boolean sh = shiny.test(id);
                Total t = by.computeIfAbsent(LootBook.norm(name) + (sh ? "*" : ""), key -> new Total(name, id, sh));
                t.count++;
                t.byRarity[rarityOf(e, k)]++;
                t.first = Math.min(t.first, e.at);
                t.last = Math.max(t.last, e.at);
            }
        }
        List<Total> out = new ArrayList<>(by.values());
        Comparator<Total> most = (a, b) -> a.count != b.count ? b.count - a.count : a.name.compareToIgnoreCase(b.name);
        if (sortBy == 2) out.sort((a, b) -> a.name.compareToIgnoreCase(b.name));
        else if (sortBy == 1) out.sort((a, b) -> a.shiny != b.shiny ? (a.shiny ? -1 : 1) : most.compare(a, b));
        else out.sort(most);
        return out;
    }

    @Override
    void fill() {
        List<LootStats.Entry> bags = new ArrayList<>();
        for (LootStats.Entry e : LootStats.all()) if (mine == null || mine.test(e.account)) bags.add(e);
        long now = System.currentTimeMillis() / 1000;
        List<Total> all = totals(bags, since(when, now), bag, rarity, sort, search.getText(), id -> ItemInfo.of(id).name, LootBook::isShiny);
        int want = slotsFor(rarity);
        int items = 0, shinies = 0, bagCount = 0;
        long from = since(when, now);
        for (LootStats.Entry e : bags) {
            if (e.at < from || !bagIn(bag, e.type)) continue;
            boolean has = want < 0;
            for (int k = 0; !has && k < e.items.size(); k++) has = e.items.get(k) > 0 && rarityOf(e, k) == want;
            if (has) bagCount++;
        }
        for (Total t : all) {
            items += t.count;
            if (t.shiny) shinies += t.count;
        }
        list.add(heading("total loot", all.isEmpty() ? null
                : String.format(Locale.ROOT, "%,d items · %,d different%s", items, all.size(), shinies > 0 ? String.format(Locale.ROOT, " · %,d shiny", shinies) : "")));
        gap(8);
        JPanel top = new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0)), under = new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0));
        top.setOpaque(false);
        under.setOpaque(false);
        top.add(new LogTabs.Segments(WHEN, when, i -> {
            when = i;
            changed();
        }));
        top.add(new LogTabs.Segments(BAGS, bag, i -> {
            bag = i;
            changed();
        }));
        JPanel rar = new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0));
        rar.setOpaque(false);
        rar.add(new LogTabs.Segments(RARITY, rarity, i -> {
            rarity = i;
            changed();
        }));
        under.add(new LogTabs.Segments(SORT, sort, i -> {
            sort = i;
            changed();
        }));
        under.add(search);
        for (JPanel row : new JPanel[]{top, rar, under}) {
            row.setMaximumSize(new Dimension(Integer.MAX_VALUE, row.getPreferredSize().height));
            list.add(left(row));
            gap(6);
        }
        gap(10);
        if (all.isEmpty()) {
            list.add(note(bags.isEmpty()
                    ? "Nothing yet. Every bag the pup sees you loot is counted here, with how many of each item you've had."
                    : search.getText().trim().isEmpty() ? rarity > 0 ? "No " + (rarity == 5 ? "items without slots" : RARITY[rarity] + " items") + " in this time or bag colour." : "No bags in this time or bag colour." : "No items with \"" + search.getText().trim() + "\" in them."));
            return;
        }
        list.add(left(new JLabel(String.format(Locale.ROOT, "From %,d bags. Hover an item for when you got it; click it to see those bags.", bagCount)) {{
            setFont(Cute.font(Font.PLAIN, 12));
            setForeground(Pixel.MUTED);
        }}));
        gap(8);
        Grid g = new Grid(all, showBags);
        g.dots = Math.max(0, want);
        list.add(left(g));
    }

    /** The items as tiles: the picture, ×count under it; shinies have a gold edge and a sparkle. */
    static final class Grid extends JComponent {
        static final int W = 58, H = 70, GAP = 6;
        private final List<Total> items;
        /** 2.34.80: slot dots to draw on every tile (the rarity picked), 0 for none. */
        int dots;
        private final Map<Integer, BufferedImage> pics = new HashMap<>();
        private int over = -1;

        Grid(List<Total> items, Consumer<String> click) {
            this.items = items;
            setToolTipText("");
            MouseAdapter m = new MouseAdapter() {
                @Override
                public void mouseMoved(MouseEvent e) {
                    int i = at(e.getPoint());
                    if (i != over) {
                        over = i;
                        setCursor(Cursor.getPredefinedCursor(i >= 0 ? Cursor.HAND_CURSOR : Cursor.DEFAULT_CURSOR));
                        repaint();
                    }
                }

                @Override
                public void mouseExited(MouseEvent e) {
                    over = -1;
                    repaint();
                }

                @Override
                public void mouseClicked(MouseEvent e) {
                    int i = at(e.getPoint());
                    if (i >= 0) click.accept(items.get(i).name);
                }
            };
            addMouseListener(m);
            addMouseMotionListener(m);
        }

        private int columns() {
            int w = getWidth() > 0 ? getWidth() : getParent() != null && getParent().getWidth() > 0 ? getParent().getWidth() - 32 : 900;
            return Math.max(1, (w + GAP) / (W + GAP));
        }

        private int at(Point p) {
            int cols = columns(), c = p.x / (W + GAP), r = p.y / (H + GAP);
            if (c >= cols || p.x % (W + GAP) >= W || p.y % (H + GAP) >= H) return -1;
            int i = r * cols + c;
            return i < items.size() ? i : -1;
        }

        @Override
        public Dimension getPreferredSize() {
            int cols = columns(), rows = (items.size() + cols - 1) / cols;
            return new Dimension(cols * (W + GAP) - GAP, rows * (H + GAP));
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
        }

        @Override
        public String getToolTipText(MouseEvent e) {
            int i = at(e.getPoint());
            if (i < 0) return null;
            Total t = items.get(i);
            SimpleDateFormat d = new SimpleDateFormat("d MMM yyyy", Locale.ROOT);
            String when = t.count == 1 ? "on " + d.format(new Date(t.last * 1000L))
                    : "first " + d.format(new Date(t.first * 1000L)) + ", last " + d.format(new Date(t.last * 1000L));
            StringBuilder rar = new StringBuilder();
            for (int r = 4; r >= 1; r--) {
                if (t.byRarity[r] == 0) continue;
                rar.append(rar.length() == 0 ? "<br>" : ", ").append(String.format(Locale.ROOT, "%,d ", t.byRarity[r])).append(Enchant.values()[r].label);
            }
            return "<html><b>" + esc(t.name) + "</b>" + (t.shiny ? " \u2728" : "") + "<br>" + String.format(Locale.ROOT, "%,d", t.count)
                    + (t.count == 1 ? " drop, " : " drops, ") + when + rar + "</html>";
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int cols = columns();
            Rectangle clip = g.getClipBounds();
            for (int i = 0; i < items.size(); i++) {
                int x = (i % cols) * (W + GAP), y = (i / cols) * (H + GAP);
                if (clip != null && !clip.intersects(x, y, W, H)) continue;
                Total t = items.get(i);
                boolean hover = i == over;
                g.setColor(hover ? Pixel.PINK_SOFT : Pixel.LAV_SOFT);
                g.fill(Pixel.round(x, y, W, H, 12));
                if (t.shiny) {
                    g.setColor(new Color(0xE8B33A));
                    g.setStroke(new BasicStroke(2f));
                    g.draw(Pixel.round(x + 1, y + 1, W - 2, H - 2, 11));
                } else if (hover) {
                    g.setColor(Pixel.PINK);
                    g.setStroke(new BasicStroke(1.5f));
                    g.draw(Pixel.round(x + 0.75, y + 0.75, W - 1.5, H - 1.5, 11));
                }
                BufferedImage pic = pics.computeIfAbsent(t.id, id -> {
                    try {
                        return AboutMe.sprite(id, 40);
                    } catch (RuntimeException ex) {
                        return null;
                    }
                });
                if (pic != null) g.drawImage(pic, x + (W - pic.getWidth()) / 2, y + 6, null);
                else {
                    g.setColor(Pixel.LINE);
                    g.fill(Pixel.round(x + 11, y + 6, 36, 36, 8));
                }
                if (t.shiny) sparkle(g, x + 9, y + 9);
                int best = dots;
                if (best > 0) {
                    // 2.34.80: with a rarity picked, its slot dots, top right (every count on the page is that rarity)
                    Color c = Enchant.values()[best].color;
                    for (int k = 0; k < best; k++) {
                        int px = x + W - 9 - k * 7;
                        g.setColor(Theme.WHITE);
                        g.fillRect(px, y + 4, 6, 6);
                        g.setColor(c);
                        g.fillRect(px + 1, y + 5, 4, 4);
                    }
                }
                String n = count(t.count);
                g.setFont(Cute.font(Font.BOLD, 12));
                FontMetrics f = g.getFontMetrics();
                g.setColor(t.shiny ? new Color(0xB9781E) : Pixel.INK);
                g.drawString(n, x + (W - f.stringWidth(n)) / 2, y + H - 9);
            }
            g.dispose();
        }

        /** ×3, ×58, ×1.2k */
        static String count(int n) {
            return n >= 10000 ? "\u00D7" + (n / 1000) + "k" : n >= 1000 ? String.format(Locale.ROOT, "\u00D7%.1fk", n / 1000.0) : "\u00D7" + n;
        }

        private static void sparkle(Graphics2D g, int cx, int cy) {
            java.awt.geom.Path2D.Double s = new java.awt.geom.Path2D.Double();
            double r = 6, k = 1.6;
            s.moveTo(cx, cy - r);
            s.lineTo(cx + k, cy - k);
            s.lineTo(cx + r, cy);
            s.lineTo(cx + k, cy + k);
            s.lineTo(cx, cy + r);
            s.lineTo(cx - k, cy + k);
            s.lineTo(cx - r, cy);
            s.lineTo(cx - k, cy - k);
            s.closePath();
            g.setColor(Color.WHITE);
            g.setStroke(new BasicStroke(2.2f));
            g.draw(s);
            g.setColor(new Color(0xF2C14E));
            g.fill(s);
        }

        private static String esc(String s) {
            return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
        }
    }
}
