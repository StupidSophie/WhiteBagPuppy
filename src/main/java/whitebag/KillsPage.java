package whitebag;

import javax.swing.*;
import java.awt.*;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.function.Predicate;

import static whitebag.AboutMe.heading;
import static whitebag.AboutMe.left;
import static whitebag.AboutMe.note;

/** The Boss Kills tab: every boss you helped kill, with totals per boss (from dps-log.txt). */
final class KillsPage extends MoreTabs.Page {
    private final Predicate<History.Dps> mine;
    private static final boolean everyAccount = false;
    private int show = 0; // 0 bosses, 1 minibosses, 2 realm events, 3 everything
    private final JTextField search = Pixel.field("", 18, "Find a boss or dungeon");
    private boolean searching = false;
    private boolean picking = false;

    // ---- bosses you've chosen to hide (boss-filter.txt next to the app, one name per line; all accounts)

    private static final String HIDDEN_FILE = "boss-filter.txt";
    private static Set<String> hidden;

    private static synchronized Set<String> hidden() {
        if (hidden == null) {
            hidden = new java.util.TreeSet<>(String.CASE_INSENSITIVE_ORDER);
            try {
                for (String l : java.nio.file.Files.readAllLines(java.nio.file.Paths.get(HIDDEN_FILE), java.nio.charset.StandardCharsets.UTF_8)) {
                    if (!l.trim().isEmpty()) hidden.add(l.trim());
                }
            } catch (Exception ignored) {
            }
        }
        return hidden;
    }

    private static synchronized void setHidden(java.util.Collection<String> bosses, boolean hide) {
        if (hide) hidden().addAll(bosses);
        else hidden().removeAll(bosses);
        Thread t = new Thread(() -> { // saved in the background: it's clicked on the window's thread
            synchronized (KillsPage.class) { // the newest choice, whichever save runs last
                try {
                    java.nio.file.Files.write(java.nio.file.Paths.get(HIDDEN_FILE), new ArrayList<>(hidden), java.nio.charset.StandardCharsets.UTF_8);
                } catch (Exception ignored) {
                }
            }
        }, "save boss filter");
        t.setDaemon(true);
        t.start();
    }

    @Override
    void prepare() {
        hidden(); // boss-filter.txt, read before drawing
    }

    KillsPage(Predicate<History.Dps> mine) {
        this.mine = mine;
        search.getDocument().addDocumentListener(new javax.swing.event.DocumentListener() {
            public void insertUpdate(javax.swing.event.DocumentEvent e) { searching = true; changed(); }
            public void removeUpdate(javax.swing.event.DocumentEvent e) { searching = true; changed(); }
            public void changedUpdate(javax.swing.event.DocumentEvent e) { }
        });
    }

    private static final class Tally {
        final String boss;
        int kills;
        final Set<String> maps = new LinkedHashSet<>();
        double bestShare, fastest = Double.MAX_VALUE;
        int firsts; // times you did the most damage
        long last;

        Tally(String boss) {
            this.boss = boss;
        }
    }

    private boolean shows(History.Dps d) {
        boolean event = isEvent(d);
        boolean boss = d.kind.isEmpty() || d.kind.equals("BOSS") || event;
        boolean mini = d.kind.equals("MINIBOSS") && !event;
        return show == 3 || (show == 0 && boss) || (show == 1 && mini) || (show == 2 && event);
    }

    // ---- realm events, by RealmStock's event list (the Events tab's) plus the usual event bosses

    private static volatile Set<String> eventNames;
    private static volatile boolean eventsFromFeed;
    private static volatile long builtAt;
    private static final Map<String, String> eventCache = new java.util.concurrent.ConcurrentHashMap<>();

    private static Set<String> eventNames() {
        Set<String> e = eventNames;
        // RealmStock's list arrives a little after start: until then only the usual events are known, so look again
        if (e != null && !e.isEmpty() && (eventsFromFeed || System.currentTimeMillis() - builtAt < 60_000)) return e;
        Set<String> out = new java.util.HashSet<>();
        List<String> names = new ArrayList<>();
        boolean fromFeed = false;
        try {
            List<String> feed = new ArrayList<>(RealmStockFeed.eventNames());
            fromFeed = !feed.isEmpty();
            names.addAll(feed);
        } catch (Throwable ignored) {
        }
        names.addAll(EventTracker.DEFAULT_EVENTS);
        for (String n : names) {
            String k = EventTracker.norm(n);
            if (k.length() >= 4 && !k.contains("chest") && !k.contains("gift")) out.add(k);
        }
        eventCache.clear();
        eventNames = out;
        eventsFromFeed = fromFeed;
        builtAt = System.currentTimeMillis();
        return out;
    }

    /** True if this fight was a realm event: the boss is on the event list (or its name contains one, in the realm). */
    static boolean isEvent(History.Dps d) {
        return !eventOf(d).isEmpty();
    }

    /** The realm event this fight was part of (its name on the event list), or "" if it wasn't one. */
    static String eventOf(History.Dps d) {
        String key = d.boss + "|" + d.map;
        String got = eventCache.get(key);
        if (got != null) return got;
        Set<String> events = eventNames();
        String n = EventTracker.norm(d.boss);
        boolean realm = EventTracker.norm(d.map).contains("realm");
        String which = events.contains(n) ? n : "";
        if (which.isEmpty() && realm) {
            for (String e : events) {
                if (e.length() >= 6 && java.util.regex.Pattern.compile("(?<![\\p{L}\\p{N}])" + java.util.regex.Pattern.quote(e)
                        + "(?![\\p{L}\\p{N}])").matcher(n).find()) {
                    which = e;
                    break;
                }
            }
        }
        eventCache.put(key, which);
        return which;
    }

    /**
     * One entry per kill. The boss itself always counts (every Skeletal Centipede you kill is a kill). The extra parts
     * of an event (a god's tentacles, the towers around a boss: big enemies named after the event) only count when the
     * main boss wasn't killed around the same time, and then once per few minutes, so one event isn't counted several
     * times.
     */
    static List<History.Dps> oneEach(List<History.Dps> kills) {
        List<History.Dps> sorted = new ArrayList<>(kills);
        sorted.sort((a, b) -> Long.compare(a.at, b.at));
        // when each event's main boss died, per account
        Map<String, List<Long>> mains = new java.util.HashMap<>();
        for (History.Dps d : sorted) {
            String ev = eventOf(d);
            if (!ev.isEmpty() && EventTracker.norm(d.boss).equals(ev)) mains.computeIfAbsent(d.account + "|" + ev, k -> new ArrayList<>()).add(d.at);
        }
        List<History.Dps> out = new ArrayList<>();
        Map<String, Long> lastPart = new java.util.HashMap<>(), lastMain = new java.util.HashMap<>();
        for (History.Dps d : sorted) {
            String ev = eventOf(d);
            if (ev.isEmpty()) {
                out.add(d); // not a realm event
                continue;
            }
            if (EventTracker.norm(d.boss).equals(ev)) {
                // the event's boss itself. Several of the same dying within seconds (like the Pentaract's towers) are
                // one event; kills saved before 2.6 all carry the time you entered the realm, so those always count.
                String k = d.account + "|" + ev;
                Long prev = lastMain.get(k);
                if (prev != null && d.at > prev && d.at - prev <= 15) continue;
                lastMain.put(k, d.at);
                out.add(d);
                continue;
            }
            String k = d.account + "|" + ev;
            boolean mainNear = false;
            for (long t : mains.getOrDefault(k, java.util.Collections.emptyList())) if (Math.abs(t - d.at) <= 180) { mainNear = true; break; }
            if (mainNear) continue; // a part of an event whose boss is already counted
            Long prev = lastPart.get(k);
            if (prev != null && d.at - prev <= 180) continue; // another part of the same event
            lastPart.put(k, d.at);
            out.add(d);
        }
        return out;
    }

    @Override
    void fill() {
        List<History.Dps> kills = new ArrayList<>();
        boolean several = false;
        String first = null;
        for (History.Dps d : History.dps()) {
            if (!d.account.isEmpty()) {
                if (first == null) first = d.account;
                else if (!first.equals(d.account)) several = true;
            }
            if (!d.killed) continue;
            if (mine == null || everyAccount || mine.test(d)) kills.add(d);
        }
        kills = oneEach(kills);
        long now = System.currentTimeMillis() / 1000;
        long today = java.time.LocalDate.now().atStartOfDay(java.time.ZoneId.systemDefault()).toEpochSecond();
        int total = 0, session = 0, day = 0, week = 0;
        Map<String, Tally> by = new LinkedHashMap<>();
        Map<String, Integer> every = new LinkedHashMap<>(); // every boss in this category, hidden or not
        Set<String> hide = new java.util.TreeSet<>(String.CASE_INSENSITIVE_ORDER);
        hide.addAll(hidden());
        int hiddenHere = 0;
        String q = LootBook.norm(search.getText());
        for (History.Dps d : kills) {
            if (!shows(d)) continue;
            every.merge(d.boss, 1, Integer::sum);
            if (hide.contains(d.boss)) continue;
            total++;
            if (d.at * 1000L >= LootStats.SESSION_START * 1000L) session++;
            if (d.at >= today) day++;
            if (d.at >= now - 7 * 86_400L) week++;
            if (!q.isEmpty() && !LootBook.norm(d.boss).contains(q) && !LootBook.norm(d.map).contains(q)) continue;
            Tally t = by.computeIfAbsent(d.boss, Tally::new);
            t.kills++;
            if (!d.map.isEmpty()) t.maps.add(d.map);
            t.bestShare = Math.max(t.bestShare, d.share);
            if (d.seconds >= 1) t.fastest = Math.min(t.fastest, d.seconds);
            if (d.rank == 1 && d.players > 1) t.firsts++;
            t.last = Math.max(t.last, d.at);
        }

        String what = show == 0 ? "boss kills" : show == 1 ? "miniboss kills" : show == 2 ? "event kills" : "kills";
        list.add(heading("boss kills", null));
        gap(10);
        JPanel controls = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        controls.setOpaque(false);
        controls.add(new LogTabs.Segments(new String[]{"Bosses", "Minibosses", "Realm events", "Everything"}, show, i -> {
            show = i;
            changed();
        }));
        list.add(fit(controls));
        gap(10);

        if (kills.isEmpty()) {
            list.add(note("Every boss you help kill is counted here (you need to have hit it), with how often, where, your best "
                    + "share of the damage and your fastest kill. Kills are saved when you leave the dungeon."));
            return;
        }
        // the numbers at a glance (2.34.61: tiles, rather than a big line and a small one repeating the heading)
        String busiest = null;
        int most = 0;
        for (Map.Entry<String, Integer> e : every.entrySet())
            if (!hide.contains(e.getKey()) && e.getValue() > most) {
                most = e.getValue();
                busiest = e.getKey();
            }
        JPanel tiles = new JPanel(new GridLayout(1, 4, 12, 0));
        tiles.setOpaque(false);
        tiles.add(Pixel.statTile("All time", String.format(Locale.ROOT, "%,d", total), busiest == null ? what : "most: " + busiest, Pixel.TONE_PINK));
        tiles.add(Pixel.statTile("This session", String.format(Locale.ROOT, "%,d", session), "since the pup opened", Pixel.TONE_LAV));
        tiles.add(Pixel.statTile("Today", String.format(Locale.ROOT, "%,d", day), "since midnight", Pixel.TONE_PEACH));
        tiles.add(Pixel.statTile("Last 7 days", String.format(Locale.ROOT, "%,d", week), "this week", Pixel.TONE_MINT));
        tiles.setAlignmentX(LEFT_ALIGNMENT);
        tiles.setMaximumSize(new Dimension(Integer.MAX_VALUE, 104));
        list.add(tiles);
        gap(16);
        JPanel find = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        find.setOpaque(false);
        find.add(search);
        find.add(Box.createHorizontalStrut(10));
        Pixel.Button pick = new Pixel.Button(picking ? "Done" : "Pick bosses", picking);
        pick.addActionListener(e -> {
            picking = !picking;
            changed();
        });
        find.add(pick);
        for (String b : every.keySet()) if (hide.contains(b)) hiddenHere++;
        if (hiddenHere > 0 && !picking) {
            find.add(Box.createHorizontalStrut(10));
            find.add(Pixel.label("Hiding " + hiddenHere + (hiddenHere == 1 ? " boss" : " bosses")));
        }
        list.add(fit(find));
        if (searching) SwingUtilities.invokeLater(() -> {
            search.requestFocusInWindow();
            searching = false;
        });
        gap(10);

        if (picking && !every.isEmpty()) {
            List<String> names = new ArrayList<>(every.keySet());
            names.sort((a, b) -> !every.get(a).equals(every.get(b)) ? every.get(b) - every.get(a) : a.compareToIgnoreCase(b));
            JPanel quick = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
            quick.setOpaque(false);
            Pixel.Button all = new Pixel.Button("Show all", false);
            all.addActionListener(e -> {
                setHidden(names, false);
                changed();
            });
            Pixel.Button none = new Pixel.Button("Hide all", false);
            none.addActionListener(e -> {
                setHidden(names, true);
                changed();
            });
            quick.add(Pixel.label("Tick the bosses to show.  "));
            quick.add(all);
            quick.add(Box.createHorizontalStrut(8));
            quick.add(none);
            list.add(fit(quick));
            gap(6);
            JPanel boxes = new JPanel(new GridLayout(0, 3, 8, 0));
            boxes.setOpaque(false);
            for (String b : names) {
                Pixel.Check c = new Pixel.Check(b + " (" + every.get(b) + ")", !hide.contains(b));
                c.addActionListener(e -> {
                    setHidden(java.util.Collections.singletonList(b), !c.isSelected());
                    changed();
                });
                boxes.add(c);
            }
            list.add(fit(boxes));
            gap(12);
        }

        List<Tally> rows = new ArrayList<>(by.values());
        rows.sort((a, b) -> a.kills != b.kills ? b.kills - a.kills : a.boss.compareToIgnoreCase(b.boss));
        if (rows.isEmpty()) {
            list.add(note(!q.isEmpty() ? "Nothing matches \"" + search.getText().trim() + "\"."
                    : hiddenHere > 0 ? "Every boss here is hidden. Press Pick bosses to show some." : "None of these yet."));
            return;
        }
        List<String[]> table = new ArrayList<>();
        table.add(new String[]{"Boss", "Kills", "Where", "Best share", "Top damage", "Fastest", "Last kill"});
        for (int i = 0; i < Math.min(60, rows.size()); i++) {
            Tally t = rows.get(i);
            String where = t.maps.isEmpty() ? "-" : t.maps.iterator().next() + (t.maps.size() > 1 ? " +" + (t.maps.size() - 1) : "");
            table.add(new String[]{t.boss, String.format(Locale.ROOT, "%,d", t.kills), where,
                    String.format(Locale.ROOT, "%.0f%%", t.bestShare), t.firsts == 0 ? "-" : t.firsts + "×",
                    t.fastest == Double.MAX_VALUE ? "-" : time(t.fastest),
                    new SimpleDateFormat("d MMM", Locale.ROOT).format(new Date(t.last * 1000L))});
        }
        list.add(new Table(table, width()));
        if (rows.size() > 60) {
            gap(6);
            list.add(note("And " + (rows.size() - 60) + " more. Search to find one."));
        }
        gap(12);
        list.add(note("Bosses you hit that died, realm events included. Hover a column name to see what it means. Saved in dps-log.txt."));
    }

    private static String time(double secs) {
        long s = Math.round(secs);
        return s >= 60 ? (s / 60) + ":" + String.format(Locale.ROOT, "%02d", s % 60) : s + "s";
    }

    /**
     * 2.34.61: the kills table, drawn as one piece: a muted header, soft stripes, the boss in bold, numbers lined up on the
     * right and the dungeon quieter. Columns are as wide as they need; spare room goes to "Where", and when it's narrow the
     * boss and dungeon names are shortened with "…". Column names explain themselves on hover.
     */
    private static final class Table extends JComponent {
        private static final int HEAD = 30, ROW = 30, PAD = 12, GAP = 18;
        private static final boolean[] RIGHT = {false, true, false, true, true, true, true};
        private static final String[] TIPS = {"The boss, miniboss or event", "How many you've helped kill",
                "Where you killed it (+N: and N other places)", "The most of its damage you've done in one kill",
                "How often you did the most damage of your group", "The shortest fight, first hit to kill", "When you last killed it"};
        private final List<String[]> rows;
        private final int startWidth;

        Table(List<String[]> rows, int width) {
            this.rows = rows;
            this.startWidth = width;
            setAlignmentX(LEFT_ALIGNMENT);
            setToolTipText("");
        }

        @Override
        public Dimension getPreferredSize() {
            return new Dimension(startWidth, HEAD + (rows.size() - 1) * ROW + 2);
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
        }

        private int[] widths(FontMetrics bold, FontMetrics plain, FontMetrics head, int room) {
            int n = rows.get(0).length;
            int[] w = new int[n];
            for (int k = 0; k < n; k++) {
                w[k] = head.stringWidth(rows.get(0)[k]);
                for (int r = 1; r < rows.size(); r++) w[k] = Math.max(w[k], (k <= 1 ? bold : plain).stringWidth(rows.get(r)[k]));
            }
            int used = 2 * PAD + GAP * (n - 1);
            for (int x : w) used += x;
            if (used < room) w[2] += room - used;           // spare room: the dungeon column
            else {                                          // too narrow: shorten the dungeon, then the boss
                int over = used - room;
                int cut = Math.min(over, Math.max(0, w[2] - 70));
                w[2] -= cut;
                over -= cut;
                w[0] -= Math.min(over, Math.max(0, w[0] - 90));
            }
            return w;
        }

        private static String fitText(String t, FontMetrics fm, int w) {
            if (fm.stringWidth(t) <= w) return t;
            while (t.length() > 1 && fm.stringWidth(t + "…") > w) t = t.substring(0, t.length() - 1);
            return t + "…";
        }

        @Override
        public String getToolTipText(java.awt.event.MouseEvent e) {
            if (e.getY() > HEAD) return null;   // only the column names explain themselves
            Graphics g = getGraphics();
            if (g == null) return null;
            int[] w = widths(g.getFontMetrics(Cute.font(Font.BOLD, 13)), g.getFontMetrics(Cute.font(Font.PLAIN, 13)),
                    g.getFontMetrics(Cute.font(Font.BOLD, 11)), getWidth());
            g.dispose();
            int x = PAD;
            for (int k = 0; k < w.length; k++) {
                if (e.getX() < x + w[k] + GAP / 2) return TIPS[k];
                x += w[k] + GAP;
            }
            return null;
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            Font bold = Cute.font(Font.BOLD, 13), plain = Cute.font(Font.PLAIN, 13), head = Cute.font(Font.BOLD, 11);
            FontMetrics fb = g.getFontMetrics(bold), fp = g.getFontMetrics(plain), fh = g.getFontMetrics(head);
            int[] w = widths(fb, fp, fh, getWidth());
            // header
            g.setFont(head);
            g.setColor(Pixel.MUTED);
            int x = PAD;
            for (int k = 0; k < w.length; k++) {
                String t = rows.get(0)[k].toUpperCase(Locale.ROOT);
                g.drawString(t, RIGHT[k] ? x + w[k] - fh.stringWidth(t) : x, HEAD - 11);
                x += w[k] + GAP;
            }
            g.setColor(Pixel.LINE);
            g.fillRect(0, HEAD - 2, getWidth(), 2);
            // rows
            for (int r = 1; r < rows.size(); r++) {
                int y = HEAD + (r - 1) * ROW;
                if (r % 2 == 0) {
                    g.setColor(Pixel.LAV_SOFT);
                    g.fill(Pixel.round(0, y + 1, getWidth(), ROW - 2, 12));
                }
                x = PAD;
                for (int k = 0; k < w.length; k++) {
                    boolean b = k <= 1;
                    FontMetrics fm = b ? fb : fp;
                    g.setFont(b ? bold : plain);
                    String raw = rows.get(r)[k];
                    g.setColor("-".equals(raw) || k == 2 || k == 6 ? Pixel.MUTED : Pixel.INK);
                    String t = fitText(raw, fm, w[k]);
                    g.drawString(t, RIGHT[k] ? x + w[k] - fm.stringWidth(t) : x, y + ROW / 2 + fm.getAscent() / 2 - 2);
                    x += w[k] + GAP;
                }
            }
            g.dispose();
        }
    }

    private static JComponent fit(JComponent c) {
        c.setMaximumSize(new Dimension(Integer.MAX_VALUE, c.getPreferredSize().height));
        return left(c);
    }
}
