package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;
import java.awt.*;
import java.awt.event.*;
import java.util.*;
import java.util.List;
import java.util.function.Consumer;

/**
 * Alerts > Realm events: a search box to add an event. Suggests the pup's realm events first, then any monster in
 * your game files (seasonal bosses too), and if nothing's quite right, the name you typed. Enter or a click adds it.
 */
final class EventSearch extends JPanel {
    static final String EVENT = "realm event", GAME = "in the game files", YOURS = "add your own", ON = "already on";
    private static final int MAX = 9;

    private final JTextField field = new JTextField();
    private final DefaultListModel<String[]> model = new DefaultListModel<>();
    private final JList<String[]> list = new JList<>(model);
    private final JPopupMenu popup = new JPopupMenu();
    private final Consumer<String> onAdd;

    EventSearch(Consumer<String> onAdd) {
        super(new BorderLayout());
        this.onAdd = onAdd;
        setOpaque(false);
        setBorder(new EmptyBorder(6, 34, 6, 12));
        field.setOpaque(false);
        field.setBorder(new EmptyBorder(0, 0, 0, 0));
        field.setFont(Cute.font(Font.PLAIN, 13));
        field.setForeground(Pixel.INK);
        field.setCaretColor(Pixel.PINK);
        field.setSelectionColor(Pixel.PINK_SOFT);
        field.setSelectedTextColor(Pixel.INK);
        field.setToolTipText("Type part of an event's name, like \"cube\", \"calbrik\" or a seasonal boss");
        add(field);

        list.setOpaque(false);
        list.setBackground(new Color(0, 0, 0, 0));
        list.setFocusable(false);
        list.setCellRenderer(new Suggestion());
        list.addMouseListener(new MouseAdapter() {
            @Override
            public void mouseReleased(MouseEvent e) {
                int i = list.locationToIndex(e.getPoint());
                if (i >= 0) pick(model.get(i));
            }
        });
        list.addMouseMotionListener(new MouseMotionAdapter() {
            @Override
            public void mouseMoved(MouseEvent e) {
                int i = list.locationToIndex(e.getPoint());
                if (i >= 0 && i != list.getSelectedIndex()) list.setSelectedIndex(i);
            }
        });
        JPanel card = new JPanel(new BorderLayout()) {
            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                g.setColor(Pixel.SHEET);
                g.fill(Pixel.round(0, 0, getWidth(), getHeight(), 12));
                g.setColor(Pixel.LINE);
                g.setStroke(new BasicStroke(1.5f));
                g.draw(Pixel.round(0.75, 0.75, getWidth() - 1.5, getHeight() - 1.5, 11));
                g.dispose();
            }
        };
        card.setOpaque(false);
        card.setBorder(new EmptyBorder(5, 2, 5, 2));
        card.add(list);
        popup.setOpaque(false);
        popup.setBorder(BorderFactory.createEmptyBorder());
        popup.setFocusable(false);
        popup.add(card);

        field.getDocument().addDocumentListener(new DocumentListener() {
            @Override
            public void insertUpdate(DocumentEvent e) {
                SwingUtilities.invokeLater(EventSearch.this::refresh);
            }

            @Override
            public void removeUpdate(DocumentEvent e) {
                SwingUtilities.invokeLater(EventSearch.this::refresh);
            }

            @Override
            public void changedUpdate(DocumentEvent e) {
            }
        });
        field.addKeyListener(new KeyAdapter() {
            @Override
            public void keyPressed(KeyEvent e) {
                int n = model.size();
                switch (e.getKeyCode()) {
                    case KeyEvent.VK_DOWN:
                        if (n > 0) list.setSelectedIndex(Math.min(n - 1, list.getSelectedIndex() + 1));
                        e.consume();
                        break;
                    case KeyEvent.VK_UP:
                        if (n > 0) list.setSelectedIndex(Math.max(0, list.getSelectedIndex() - 1));
                        e.consume();
                        break;
                    case KeyEvent.VK_ENTER:
                        if (n > 0) pick(model.get(Math.max(0, list.getSelectedIndex())));   // "already on" ones just close it
                        e.consume();
                        break;
                    case KeyEvent.VK_ESCAPE:
                        popup.setVisible(false);
                        break;
                    default:
                }
            }
        });
        field.addFocusListener(new FocusAdapter() {
            @Override
            public void focusGained(FocusEvent e) {
                repaint();
            }

            @Override
            public void focusLost(FocusEvent e) {
                repaint();
                popup.setVisible(false);
            }
        });
    }

    private void pick(String[] s) {
        popup.setVisible(false);
        field.setText("");
        if (!ON.equals(s[1])) onAdd.accept(YOURS.equals(s[1]) ? tidyName(s[0]) : s[0]);
        field.requestFocusInWindow();
    }

    private void refresh() {
        List<String[]> hits = suggest(field.getText(), EventTracker.DEFAULT_EVENTS, EventTracker.events(), EventTracker.gameMonsters(),
                EventTracker.enabled());
        model.clear();
        for (String[] h : hits) model.addElement(h);
        if (hits.isEmpty() || !field.isShowing()) {
            popup.setVisible(false);
            return;
        }
        list.setSelectedIndex(0);
        popup.setPopupSize(new Dimension(getWidth(), list.getPreferredSize().height + 12));
        if (!popup.isVisible()) {
            popup.show(this, 0, getHeight() + 4);
            Pixel.clearPopupCorners(list);
        }
        else popup.pack();
        popup.setPopupSize(new Dimension(getWidth(), list.getPreferredSize().height + 12));
        popup.revalidate();
        popup.repaint();
    }

    /**
     * What to suggest for what you typed: {name, kind}. The usual realm events and ones you added before first, then
     * monsters from the game files, at most {@link #MAX}; then your own words if they aren't one of those exactly.
     * Ones already on are left out.
     */
    static List<String[]> suggest(String text, List<String> usual, List<String> listed, List<String> game, List<String> on) {
        List<String[]> out = new ArrayList<>();
        String q = text == null ? "" : text.trim().replaceAll("\\s+", " ");
        if (q.isEmpty()) return out;
        Set<String> skip = new HashSet<>(), seen = new HashSet<>();   // skip: already on
        for (String e : on) skip.add(EventTracker.norm(e));
        List<String> known = new ArrayList<>(usual);
        for (String e : listed) if (!known.contains(e)) known.add(e);
        boolean exact = false;
        for (String n : SearchCombo.matches(known, q)) {
            String k = EventTracker.norm(n);
            if (k.equals(EventTracker.norm(q))) exact = true;
            if (out.size() < MAX && seen.add(k)) out.add(new String[]{n, skip.contains(k) ? ON : EVENT});
        }
        for (String n : SearchCombo.matches(game, q)) {
            String k = EventTracker.norm(n);
            if (k.equals(EventTracker.norm(q))) exact = true;
            if (out.size() < MAX && seen.add(k)) out.add(new String[]{n, skip.contains(k) ? ON : GAME});
        }
        if (!exact && !skip.contains(EventTracker.norm(q)) && q.length() >= 3 && q.length() <= 80 && !q.contains(","))
            out.add(new String[]{tidyName(q), YOURS});
        // ones you can add first, then the ones already on
        List<String[]> already = new ArrayList<>();
        for (Iterator<String[]> it = out.iterator(); it.hasNext(); ) {
            String[] x = it.next();
            if (ON.equals(x[1])) {
                already.add(x);
                it.remove();
            }
        }
        out.addAll(already);
        return out;
    }

    /** A name you typed, tidied: single spaces, and capitals if you typed it all in small letters ("hemomancer" is Hemomancer). */
    static String tidyName(String typed) {
        String t = typed.trim().replaceAll("\\s+", " ");
        if (!t.equals(t.toLowerCase(Locale.ROOT))) return t;
        StringBuilder b = new StringBuilder();
        for (String w : t.split(" ")) {
            if (b.length() > 0) b.append(' ');
            boolean small = b.length() > 0 && (w.equals("of") || w.equals("the") || w.equals("and") || w.equals("a"));
            b.append(small || w.isEmpty() ? w : Character.toUpperCase(w.charAt(0)) + w.substring(1));
        }
        return b.toString();
    }

    @Override
    public Dimension getPreferredSize() {
        return new Dimension(360, 34);
    }

    @Override
    public Dimension getMaximumSize() {
        return new Dimension(420, 34);
    }

    @Override
    protected void paintComponent(Graphics g0) {
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        int w = getWidth(), h = getHeight();
        boolean focus = field.hasFocus();
        g.setColor(Pixel.SHEET);
        g.fill(Pixel.round(0, 0, w, h, h / 2.0));
        g.setColor(focus ? Pixel.PINK : Pixel.LINE);
        g.setStroke(new BasicStroke(focus ? 2f : 1.2f));
        float o = focus ? 1f : 0.6f;
        g.draw(Pixel.round(o, o, w - 2 * o, h - 2 * o, h / 2.0 - o));
        // a little magnifying glass
        g.setColor(focus ? Pixel.PINK : Pixel.MUTED);
        g.setStroke(new BasicStroke(1.8f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
        g.drawOval(13, h / 2 - 7, 11, 11);
        g.drawLine(22, h / 2 + 2, 26, h / 2 + 6);
        if (field.getText().isEmpty()) {
            g.setFont(Cute.font(Font.PLAIN, 13));
            g.setColor(Pixel.MUTED);
            g.drawString("Search events to add...", 34, h / 2 + 5);
        }
        g.dispose();
    }

    /** A suggestion: the name, and a little tag saying where it's from. */
    private static final class Suggestion extends JComponent implements ListCellRenderer<String[]> {
        private String name = "", kind = "";
        private boolean over;

        @Override
        public Component getListCellRendererComponent(JList<? extends String[]> l, String[] v, int i, boolean sel, boolean focus) {
            name = v[1].equals(YOURS) ? "Add \u201C" + v[0] + "\u201D" : v[0];
            kind = v[1];
            over = sel && !ON.equals(kind);
            return this;
        }

        @Override
        public Dimension getPreferredSize() {
            return new Dimension(200, 30);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int w = getWidth(), h = getHeight();
            if (over) {
                g.setColor(Pixel.PINK_SOFT);
                g.fill(Pixel.round(5, 1, w - 10, h - 2, 9));
            }
            g.setFont(Cute.font(Font.BOLD, 10));
            FontMetrics tf = g.getFontMetrics();
            int tw = tf.stringWidth(kind) + 14;
            boolean ev = kind.equals(EVENT);
            g.setColor(ev ? Pixel.PINK_SOFT : Pixel.LAV_SOFT);
            if (over && ev) g.setColor(Pixel.SHEET);
            g.fill(Pixel.round(w - tw - 12, h / 2.0 - 9, tw, 18, 9));
            g.setColor(ev ? Pixel.PINK_INK : Pixel.MUTED);
            g.drawString(kind, w - tw - 5, h / 2 + 4);
            g.setFont(Cute.font(Font.PLAIN, 13));
            g.setColor(ON.equals(kind) ? Pixel.MUTED : over ? Pixel.PINK_INK : Pixel.INK);
            String n = name;
            FontMetrics f = g.getFontMetrics();
            while (n.length() > 4 && f.stringWidth(n) > w - tw - 40) n = n.substring(0, n.length() - 2);
            if (!n.equals(name)) n = n + "\u2026";
            g.drawString(n, 14, h / 2 + 5);
            g.dispose();
        }
    }

    /** An event that alerts you, as a pink chip; the x stops it. */
    static final class Chip extends JComponent {
        private final String name;
        private boolean overX;

        Chip(String name, Runnable remove) {
            this.name = name;
            setToolTipText("Stop alerting for " + name);
            setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
            addMouseListener(new MouseAdapter() {
                @Override
                public void mouseClicked(MouseEvent e) {
                    if (e.getX() >= getWidth() - 26) remove.run();
                }

                @Override
                public void mouseExited(MouseEvent e) {
                    overX = false;
                    repaint();
                }
            });
            addMouseMotionListener(new MouseMotionAdapter() {
                @Override
                public void mouseMoved(MouseEvent e) {
                    boolean x = e.getX() >= getWidth() - 26;
                    if (x != overX) {
                        overX = x;
                        repaint();
                    }
                }
            });
        }

        @Override
        public Dimension getPreferredSize() {
            FontMetrics f = getFontMetrics(Cute.font(Font.BOLD, 12));
            return new Dimension(f.stringWidth(name) + 26 + 26, 28);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int w = getWidth(), h = getHeight();
            g.setColor(Pixel.PINK_SOFT);
            g.fill(Pixel.round(0, 0, w, h, h / 2.0));
            RoundCombo.heart(g, 9, h / 2.0 - 4.5, Pixel.PINK);
            g.setFont(Cute.font(Font.BOLD, 12));
            g.setColor(Pixel.PINK_INK);
            g.drawString(name, 24, h / 2 + 4);
            int cx = w - 14, cy = h / 2;
            if (overX) {
                g.setColor(Pixel.SHEET);
                g.fillOval(cx - 8, cy - 8, 16, 16);
            }
            g.setColor(overX ? Pixel.PINK : Pixel.PINK_INK);
            g.setStroke(new BasicStroke(1.8f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
            g.drawLine(cx - 3, cy - 3, cx + 3, cy + 3);
            g.drawLine(cx + 3, cy - 3, cx - 3, cy + 3);
            g.dispose();
        }
    }
}
