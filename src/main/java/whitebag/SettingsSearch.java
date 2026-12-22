package whitebag;

import javax.swing.*;
import java.awt.*;
import java.util.*;
import java.util.List;

/**
 * 2.34.64: the top search finds settings too. It reads the pup's own pages (section titles, switches and the names of
 * the pages in each group), so anything new is found without a list to keep up to date, and jumps straight there.
 */
final class SettingsSearch {
    private SettingsSearch() {
    }

    /** A setting that matches: its words, where it is ("Alerts › Dungeon callout"), and the thing itself. */
    static final class Hit {
        final String text, where;
        final int tab;
        final JComponent target;

        Hit(String text, String where, int tab, JComponent target) {
            this.text = text;
            this.where = where;
            this.tab = tab;
            this.target = target;
        }
    }

    /** True if every word you typed is in the text ("divine sound" finds "Play a sound when a Divine item drops"). */
    static boolean wordsIn(String query, String text) {
        String t = text.toLowerCase(Locale.ROOT);
        String[] words = query.toLowerCase(Locale.ROOT).trim().split("\\s+");
        if (words.length == 0 || words[0].isEmpty()) return false;
        for (String w : words) if (!t.contains(w)) return false;
        return true;
    }

    /**
     * Settings matching the query, best first (titles and page names before switches), at most max.
     * roots: one per tab, {tab index (Integer), tab title (String), its page (JComponent)}.
     */
    static List<Hit> find(String query, List<Object[]> roots, int max) {
        List<Hit> titles = new ArrayList<>(), switches = new ArrayList<>();
        Set<String> seen = new HashSet<>();
        if (query == null || query.trim().length() < 2) return titles;
        for (Object[] r : roots) {
            int tab = (Integer) r[0];
            String title = (String) r[1];
            walk((JComponent) r[2], (JComponent) r[2], tab, title, query, titles, switches, seen);
        }
        titles.addAll(switches);
        // the exact name first, then ones that start with it; otherwise titles and pages before switches, in page order
        String ql = query.trim().toLowerCase(Locale.ROOT);
        List<Hit> ranked = new ArrayList<>(titles);
        ranked.sort(Comparator.comparingInt(h -> {
            String t = h.text.toLowerCase(Locale.ROOT);
            return t.equals(ql) ? 0 : t.startsWith(ql) ? 1 : 2;
        }));
        return ranked.size() > max ? new ArrayList<>(ranked.subList(0, max)) : ranked;
    }

    private static void walk(JComponent root, Component c, int tab, String title, String q, List<Hit> titles, List<Hit> switches,
                             Set<String> seen) {
        // pages that aren't on show are hidden by their CardLayout: still look in those; skip anything else hidden
        if (!c.isVisible() && c != root && !(c.getParent() != null && c.getParent().getLayout() instanceof CardLayout)) return;
        if (c instanceof GroupPage) {
            GroupPage gp = (GroupPage) c;
            String[] names = gp.names();
            for (int i = 0; i < names.length; i++) {
                if (wordsIn(q, names[i])) add(titles, seen, names[i], where(root, gp, title) + " \u203A " + names[i], tab, gp, i);
            }
        }
        String text = c instanceof Pixel.Heading ? ((Pixel.Heading) c).words()
                : c instanceof Pixel.Check ? ((Pixel.Check) c).getText() : null;
        if (text != null && !text.trim().isEmpty() && wordsIn(q, text)) {
            add(c instanceof Pixel.Heading ? titles : switches, seen, nice(text), where(root, c, title), tab, (JComponent) c, -1);
        }
        if (c instanceof Container) for (Component k : ((Container) c).getComponents()) walk(root, k, tab, title, q, titles, switches, seen);
    }

    private static void add(List<Hit> to, Set<String> seen, String text, String where, int tab, JComponent target, int page) {
        if (!seen.add(text.toLowerCase(Locale.ROOT) + "@" + where)) return;
        to.add(new Hit(text, where, tab, page < 0 ? target : pageMarker(target, page)));
    }

    /** A page of a group, as a target: jumping there shows that page. */
    private static JComponent pageMarker(JComponent group, int page) {
        JComponent m = new JPanel();
        m.putClientProperty("group", group);
        m.putClientProperty("page", page);
        return m;
    }

    /** "Home › Settings": the tab, then each group page on the way to c. */
    static String where(JComponent root, Component c, String title) {
        List<String> parts = new ArrayList<>();
        for (Component p = c.getParent(); p != null && p != root.getParent(); p = p.getParent()) {
            if (p instanceof GroupPage && p != c) {
                GroupPage gp = (GroupPage) p;
                int i = gp.pageOf(c);
                if (i >= 0) parts.add(0, gp.names()[i]);
            }
        }
        if (parts.size() > 0 && parts.get(0).equalsIgnoreCase(title)) parts.remove(0);
        parts.add(0, title);
        return String.join(" \u203A ", parts);
    }

    /** Goes to a hit: the right page of every group on the way, then scrolls it into view. */
    static void go(Hit h) {
        JComponent t = h.target;
        Object group = t.getClientProperty("group");
        if (group instanceof GroupPage) {
            open((GroupPage) group);
            ((GroupPage) group).jump((Integer) t.getClientProperty("page"));
            return;
        }
        open(t);
        SwingUtilities.invokeLater(() -> SwingUtilities.invokeLater(() -> {
            Rectangle r = new Rectangle(0, -40, Math.max(1, t.getWidth()), t.getHeight() + 80);
            t.scrollRectToVisible(r);
            flash(t);
        }));
    }

    /** Shows the pages c sits on, outermost first. */
    private static void open(Component c) {
        List<GroupPage> groups = new ArrayList<>();
        List<Integer> at = new ArrayList<>();
        for (Component p = c.getParent(); p != null; p = p.getParent()) {
            if (p instanceof GroupPage) {
                int i = ((GroupPage) p).pageOf(c);
                if (i >= 0) {
                    groups.add(0, (GroupPage) p);
                    at.add(0, i);
                }
            }
        }
        for (int k = 0; k < groups.size(); k++) groups.get(k).jump(at.get(k));
    }

    /** A soft pink glow around the setting for a moment, so your eye finds it. */
    private static void flash(JComponent t) {
        JRootPane rp = SwingUtilities.getRootPane(t);
        if (rp == null) return;
        JComponent glass = new JComponent() {
            @Override
            protected void paintComponent(Graphics g0) {
                if (!t.isShowing()) return;
                Point p = SwingUtilities.convertPoint(t, 0, 0, this);
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                float a = ((Number) getClientProperty("a")).floatValue();
                g.setColor(new Color(Pixel.PINK.getRed(), Pixel.PINK.getGreen(), Pixel.PINK.getBlue(), Math.round(70 * a)));
                g.fill(Pixel.round(p.x - 6, p.y - 4, t.getWidth() + 12, t.getHeight() + 8, 12));
                g.setColor(new Color(Pixel.PINK.getRed(), Pixel.PINK.getGreen(), Pixel.PINK.getBlue(), Math.round(220 * a)));
                g.setStroke(new BasicStroke(2f));
                g.draw(Pixel.round(p.x - 6, p.y - 4, t.getWidth() + 12, t.getHeight() + 8, 12));
                g.dispose();
            }
        };
        glass.putClientProperty("a", 1f);
        Component old = rp.getGlassPane();
        rp.setGlassPane(glass);
        glass.setVisible(true);
        final int[] step = {0};
        javax.swing.Timer timer = new javax.swing.Timer(40, null);
        timer.addActionListener(e -> {
            step[0]++;
            float a = step[0] < 25 ? 1f : Math.max(0f, 1f - (step[0] - 25) / 15f);
            glass.putClientProperty("a", a);
            glass.repaint();
            if (a <= 0f) {
                timer.stop();
                glass.setVisible(false);
                rp.setGlassPane(old);
            }
        });
        timer.start();
    }

    /** "realm events" is "Realm events". */
    private static String nice(String s) {
        String t = s.trim();
        return t.isEmpty() ? t : Character.toUpperCase(t.charAt(0)) + t.substring(1);
    }
}
