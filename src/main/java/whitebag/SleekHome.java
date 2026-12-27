package whitebag;

import javax.swing.BorderFactory;
import javax.swing.Box;
import javax.swing.BoxLayout;
import javax.swing.JComponent;
import javax.swing.JLabel;
import javax.swing.JPanel;
import javax.swing.JScrollPane;
import javax.swing.JTextArea;
import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Component;
import java.awt.Cursor;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.Rectangle;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Date;
import java.util.EnumSet;
import java.util.List;
import java.util.Set;

/**
 * 2.34.71: the Home page for the sleek looks. Midnight: a strip of today's numbers, the Activity list with filters, and
 * a column with the bags you watch, the UPE and your cooldowns. Mono: big thin numbers, a quiet Latest list with times
 * down the side, and the same column as pills and rules. The diary stays underneath.
 */
final class SleekHome extends JPanel {

    /** What the page shows, from the rest of the pup. */
    interface Ctl {
        /** Four {label, value, note} for the numbers at the top. */
        String[][] stats();

        List<Bag> bags();

        /** {points, line under it, "fresh ✓" or ""}, or null when no UPE character is picked. */
        String[] upe();

        List<ProcWatch.Row> procs();

        boolean watching();

        void toggleWatch();

        void postTotal();

        javax.swing.text.Document diary();

        /** "Posts at Legendary and up" and the like. */
        String postsLine();
    }

    static final class Bag {
        final String name;
        final Color colour;
        final boolean on, boosted;
        final Runnable toggle;

        Bag(String name, Color colour, boolean on, boolean boosted, Runnable toggle) {
            this.name = name;
            this.colour = colour;
            this.on = on;
            this.boosted = boosted;
            this.toggle = toggle;
        }
    }

    private final Ctl ctl;
    private final boolean mono = Theme.MONO;
    private final Board board = new Board();
    private Set<ActivityFeed.Kind> filter = null;
    private int filterIndex = 0;

    private static final Color INK = Theme.c(0x33294A), MUTED = Theme.c(0x7C7196), LINE = Theme.c(0xEEE8FB),
            SOFTLINE = Theme.c(0xF1EBF8), RAISED = Theme.c(0xF7F4FF), STRONG = Theme.c(0xE7E0FB), GREEN = new Color(0x3DD68C),
            WHITE = new Color(0xF2F2F4);

    SleekHome(Ctl ctl) {
        this.ctl = ctl;
        setOpaque(false);
        setLayout(new BoxLayout(this, BoxLayout.Y_AXIS));
        putClientProperty("pixel.bare", true);
        board.setAlignmentX(Component.LEFT_ALIGNMENT);
        add(board);
        add(Box.createVerticalStrut(22));
        JLabel diaryTitle = new JLabel(mono ? "Diary" : "Diary");
        diaryTitle.setFont(Cute.font(Font.BOLD, mono ? 14 : 13));
        diaryTitle.setForeground(mono ? INK : MUTED.brighter());
        diaryTitle.setAlignmentX(Component.LEFT_ALIGNMENT);
        add(diaryTitle);
        add(Box.createVerticalStrut(8));
        JTextArea diary = new JTextArea(ctl.diary());
        diary.setEditable(false);
        diary.setLineWrap(true);
        diary.setWrapStyleWord(true);
        diary.setFont(mono ? new Font(Font.MONOSPACED, Font.PLAIN, 12) : Cute.font(Font.PLAIN, 12.5f));
        diary.setForeground(MUTED.brighter());
        diary.setBackground(Pixel.PAGE);
        diary.setBorder(BorderFactory.createEmptyBorder(10, 14, 10, 14));
        diary.setRows(6);
        JScrollPane sp = new JScrollPane(diary);
        sp.setBorder(mono ? BorderFactory.createMatteBorder(1, 0, 0, 0, LINE) : BorderFactory.createLineBorder(LINE));
        sp.getVerticalScrollBar().setUI(new Pixel.ThinBar());
        sp.setPreferredSize(new Dimension(400, 150));
        sp.setMaximumSize(new Dimension(Integer.MAX_VALUE, 150));
        sp.setAlignmentX(Component.LEFT_ALIGNMENT);
        add(sp);
        ActivityFeed.changed = () -> javax.swing.SwingUtilities.invokeLater(board::repaint);
        new javax.swing.Timer(1000, e -> board.repaint()).start();
    }

    /** The painted part: numbers, the list and the column. */
    private final class Board extends JComponent {
        private final List<Rectangle> hitBoxes = new ArrayList<>();
        private final List<Runnable> hitActions = new ArrayList<>();
        private int hover = -1;
        private int lastHeight = 560;

        Board() {
            MouseAdapter m = new MouseAdapter() {
                @Override
                public void mouseMoved(MouseEvent e) {
                    int h = hit(e.getX(), e.getY());
                    if (h != hover) {
                        hover = h;
                        setCursor(Cursor.getPredefinedCursor(h < 0 ? Cursor.DEFAULT_CURSOR : Cursor.HAND_CURSOR));
                        repaint();
                    }
                }

                @Override
                public void mouseExited(MouseEvent e) {
                    hover = -1;
                    repaint();
                }

                @Override
                public void mouseClicked(MouseEvent e) {
                    int h = hit(e.getX(), e.getY());
                    if (h >= 0) {
                        Squeak.boop();
                        hitActions.get(h).run();
                        repaint();
                    }
                }
            };
            addMouseListener(m);
            addMouseMotionListener(m);
        }

        private int hit(int x, int y) {
            for (int i = 0; i < hitBoxes.size(); i++) if (hitBoxes.get(i).contains(x, y)) return i;
            return -1;
        }

        private boolean over(Rectangle r) {
            return hover >= 0 && hover < hitBoxes.size() && hitBoxes.get(hover).equals(r);
        }

        private Rectangle clickable(int x, int y, int w, int h, Runnable action) {
            Rectangle r = new Rectangle(x, y, w, h);
            hitBoxes.add(r);
            hitActions.add(action);
            return r;
        }

        @Override
        public Dimension getPreferredSize() {
            return new Dimension(600, lastHeight);
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, lastHeight);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int hoverWas = hover;
            hitBoxes.clear();
            hitActions.clear();
            hover = hoverWas;
            int bottom = mono ? paintMono(g) : paintMidnight(g);
            g.dispose();
            if (Math.abs(bottom - lastHeight) > 2) {
                lastHeight = bottom;
                javax.swing.SwingUtilities.invokeLater(() -> {
                    revalidate();
                    repaint();
                });
            }
        }

        // ------------------------------------------------------------------ Midnight

        private int paintMidnight(Graphics2D g) {
            int w = getWidth();
            // the buttons on the right, above the numbers
            boolean on = ctl.watching();
            int bx = w;
            if (ctl.upe() != null) bx = button(g, bx, 0, "Post total", true, ctl::postTotal) - 8;
            button(g, bx, 0, on ? "Pause" : "Start watching", !on, ctl::toggleWatch);
            g.setFont(Cute.font(Font.PLAIN, 13));
            g.setColor(MUTED);
            g.drawString("Today", 0, 21);
            // the numbers, in one bordered strip
            String[][] st = ctl.stats();
            int perRow = w < 640 ? 2 : st.length, rowsN = (st.length + perRow - 1) / perRow, cellH = 78;
            int y = 44, sh = cellH * rowsN;
            g.setColor(LINE);
            g.draw(Pixel.round(0.5, y + 0.5, w - 1, sh - 1, 12));
            int cw = w / perRow;
            for (int r = 1; r < rowsN; r++) g.fillRect(1, y + r * cellH, w - 2, 1);
            for (int i = 0; i < st.length; i++) {
                int x = (i % perRow) * cw, cy0 = y + (i / perRow) * cellH;
                if (i % perRow > 0) g.fillRect(x, cy0, 1, cellH);
                int yy = cy0;
                g.setFont(Cute.font(Font.PLAIN, 12.5f));
                g.setColor(MUTED);
                g.drawString(SleekNav.fit(g, st[i][0], cw - 30), x + 18, yy + 26);
                g.setFont(Cute.heavy(24));
                g.setColor(INK);
                g.drawString(st[i][1], x + 18, yy + 58);
                int vw = g.getFontMetrics().stringWidth(st[i][1]);
                g.setFont(Cute.font(Font.PLAIN, 12));
                g.setColor(st[i][2].startsWith("+") ? GREEN : MUTED);
                if (cw - vw - 40 > 40) g.drawString(SleekNav.fit(g, st[i][2], cw - vw - 40), x + 26 + vw, yy + 58);
                g.setColor(LINE);
            }
            // Activity on the left, the column on the right
            y += sh + 22;
            if (w < 820) { // narrow: the column goes under the list
                int below = activityMidnight(g, 0, y, w);
                return columnMidnight(g, 0, below + 24, w) + 4;
            }
            int colW = 300, gap = 22, leftW = w - colW - gap;
            int leftBottom = activityMidnight(g, 0, y, leftW);
            int rightBottom = columnMidnight(g, leftW + gap, y, colW);
            return Math.max(leftBottom, rightBottom) + 4;
        }

        private int button(Graphics2D g, int right, int y, String text, boolean primary, Runnable action) {
            g.setFont(Cute.font(Font.BOLD, 13));
            int bw = g.getFontMetrics().stringWidth(text) + 26, x = right - bw;
            Rectangle r = clickable(x, y, bw, 32, action);
            g.setColor(primary ? (over(r) ? Color.WHITE : WHITE) : over(r) ? STRONG : RAISED);
            g.fill(Pixel.round(x, y, bw, 32, 7));
            if (!primary) {
                g.setColor(STRONG);
                g.draw(Pixel.round(x + 0.5, y + 0.5, bw - 1, 31, 7));
            }
            g.setColor(primary ? new Color(0x0B0C10) : INK);
            g.drawString(text, x + 13, y + 21);
            return x;
        }

        private final String[] FILTERS = {"All", "White", "Divine", "UPE"};

        private Set<ActivityFeed.Kind> kinds(int i) {
            switch (i) {
                case 1: return EnumSet.of(ActivityFeed.Kind.WHITE);
                case 2: return EnumSet.of(ActivityFeed.Kind.DIVINE);
                case 3: return EnumSet.of(ActivityFeed.Kind.UPE);
                default: return null;
            }
        }

        private int activityMidnight(Graphics2D g, int x, int y, int w) {
            g.setFont(Cute.font(Font.BOLD, 13));
            g.setColor(MUTED.brighter());
            g.drawString("Activity", x, y + 19);
            // the filters, on the right of the heading
            g.setFont(Cute.font(Font.PLAIN, 12.5f));
            FontMetrics fm = g.getFontMetrics();
            int fx = x + w;
            for (int i = FILTERS.length - 1; i >= 0; i--) {
                int fw = fm.stringWidth(FILTERS[i]) + 20;
                fx -= fw;
                final int idx = i;
                Rectangle r = clickable(fx, y, fw, 28, () -> {
                    filterIndex = idx;
                    filter = kinds(idx);
                });
                boolean sel = filterIndex == i;
                if (sel || over(r)) {
                    g.setColor(sel ? RAISED : new Color(255, 255, 255, 8));
                    g.fill(Pixel.round(fx, y, fw, 28, 6));
                    if (sel) {
                        g.setColor(STRONG);
                        g.draw(Pixel.round(fx + 0.5, y + 0.5, fw - 1, 27, 6));
                    }
                }
                g.setColor(sel ? WHITE : MUTED);
                g.drawString(FILTERS[i], fx + 10, y + 19);
                fx -= 4;
            }
            y += 38;
            List<ActivityFeed.Entry> list = ActivityFeed.recent(filter, 8);
            int rows = Math.max(1, list.size()), rh = 52;
            g.setColor(LINE);
            g.draw(Pixel.round(x + 0.5, y + 0.5, w - 1, rows * rh - 1, 12));
            if (list.isEmpty()) {
                g.setFont(Cute.font(Font.PLAIN, 13.5f));
                g.setColor(MUTED);
                g.drawString(SleekNav.fit(g, ctl.watching() ? "Nothing yet. Drops, runs and events show up here." : "Start watching and drops, runs and events show up here.", w - 36), x + 18, y + 31);
                return y + rh;
            }
            SimpleDateFormat hm = new SimpleDateFormat("HH:mm");
            for (int i = 0; i < list.size(); i++) {
                ActivityFeed.Entry e = list.get(i);
                int ry = y + i * rh;
                if (i > 0) {
                    g.setColor(SOFTLINE);
                    g.fillRect(x + 1, ry, w - 2, 1);
                }
                g.setColor(e.dot == null ? MUTED : e.dot);
                g.fill(Pixel.round(x + 16, ry + 22, 8, 8, 2));
                g.setFont(Cute.font(Font.BOLD, 14));
                g.setColor(INK);
                String time = hm.format(new Date(e.at));
                g.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 12));
                int tw = g.getFontMetrics().stringWidth(time);
                g.setColor(MUTED);
                g.drawString(time, x + w - 16 - tw, ry + 31);
                g.setFont(Cute.font(Font.PLAIN, 11.5f));
                int pw = g.getFontMetrics().stringWidth(e.tag) + 16, px = x + w - 16 - tw - 14 - pw;
                g.setColor(STRONG);
                g.draw(Pixel.round(px + 0.5, ry + 15.5, pw - 1, 21, 5));
                g.setColor(e.dot == null ? MUTED : brighten(e.dot));
                g.drawString(e.tag, px + 8, ry + 30);
                g.setFont(Cute.font(Font.BOLD, 14));
                g.setColor(INK);
                int titleRoom = px - x - 36 - 12;
                boolean meta = titleRoom > 300;
                String title = SleekNav.fit(g, e.title, meta ? titleRoom * 2 / 3 : titleRoom);
                g.drawString(title, x + 36, ry + 31);
                int ttw = g.getFontMetrics().stringWidth(title);
                g.setFont(Cute.font(Font.PLAIN, 13.5f));
                g.setColor(MUTED);
                if (meta && titleRoom - ttw - 10 > 40) g.drawString(SleekNav.fit(g, e.meta, titleRoom - ttw - 10), x + 36 + ttw + 10, ry + 31);
            }
            return y + list.size() * rh;
        }

        private int columnMidnight(Graphics2D g, int x, int y, int w) {
            // the bags you watch, with switches
            heading(g, "Watching", x, y);
            y += 28;
            List<Bag> bags = ctl.bags();
            int rh = 40;
            g.setColor(LINE);
            g.draw(Pixel.round(x + 0.5, y + 0.5, w - 1, bags.size() * rh - 1, 12));
            for (int i = 0; i < bags.size(); i++) {
                Bag b = bags.get(i);
                int ry = y + i * rh;
                if (i > 0) {
                    g.setColor(SOFTLINE);
                    g.fillRect(x + 1, ry, w - 2, 1);
                }
                Rectangle r = clickable(x, ry, w, rh, b.toggle);
                if (over(r)) {
                    g.setColor(new Color(255, 255, 255, 6));
                    g.fillRect(x + 1, ry + 1, w - 2, rh - 2);
                }
                g.setColor(b.colour);
                g.fill(Pixel.round(x + 14, ry + 15, 10, 10, 3));
                g.setFont(Cute.font(Font.PLAIN, 13.5f));
                g.setColor(INK);
                g.drawString(b.name + " bag", x + 34, ry + 25);
                if (b.boosted) {
                    g.setFont(Cute.font(Font.PLAIN, 12));
                    g.setColor(MUTED);
                    g.drawString("+ boosted", x + w - 58 - g.getFontMetrics().stringWidth("+ boosted"), ry + 25);
                }
                toggle(g, x + w - 42, ry + 12, b.on);
            }
            y += bags.size() * rh + 10;
            g.setFont(Cute.font(Font.PLAIN, 12));
            g.setColor(MUTED);
            g.drawString(SleekNav.fit(g, ctl.postsLine(), w), x, y + 12);
            y += 30;
            // the UPE
            String[] upe = ctl.upe();
            if (upe != null) {
                heading(g, "UPE", x, y);
                y += 28;
                int ch = 96;
                g.setColor(LINE);
                g.draw(Pixel.round(x + 0.5, y + 0.5, w - 1, ch - 1, 12));
                g.setFont(Cute.heavy(24));
                g.setColor(INK);
                g.drawString(upe[0], x + 16, y + 38);
                int pw = g.getFontMetrics().stringWidth(upe[0]);
                g.setFont(Cute.font(Font.PLAIN, 13));
                g.setColor(MUTED);
                g.drawString("points", x + 22 + pw, y + 38);
                if (!upe[2].isEmpty()) {
                    g.setFont(Cute.font(Font.PLAIN, 12));
                    g.setColor(GREEN);
                    g.drawString(upe[2], x + w - 16 - g.getFontMetrics().stringWidth(upe[2]), y + 36);
                }
                g.setColor(LINE);
                g.fill(Pixel.round(x + 16, y + 52, w - 32, 4, 2));
                g.setFont(Cute.font(Font.PLAIN, 12));
                g.setColor(MUTED);
                g.drawString(SleekNav.fit(g, upe[1], w - 32), x + 16, y + 78);
                y += ch + 22;
            }
            // cooldowns
            List<ProcWatch.Row> procs = ctl.procs();
            if (!procs.isEmpty()) {
                heading(g, "Cooldowns", x, y);
                y += 28;
                g.setColor(LINE);
                g.draw(Pixel.round(x + 0.5, y + 0.5, w - 1, procs.size() * 40 - 1, 12));
                long now = System.currentTimeMillis();
                for (int i = 0; i < procs.size(); i++) {
                    ProcWatch.Row r = procs.get(i);
                    int ry = y + i * 40;
                    if (i > 0) {
                        g.setColor(SOFTLINE);
                        g.fillRect(x + 1, ry, w - 2, 1);
                    }
                    g.setFont(Cute.font(Font.PLAIN, 13.5f));
                    g.setColor(INK);
                    g.drawString(SleekNav.fit(g, r.name, w - 110), x + 14, ry + 25);
                    String t = r.ready(now) ? "ready" : ProcOverlay.clock(r.leftMs(now));
                    g.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 12.5f > 0 ? 13 : 13));
                    g.setColor(r.ready(now) ? GREEN : Pixel.PRIMARY);
                    g.drawString(t, x + w - 14 - g.getFontMetrics().stringWidth(t), ry + 25);
                }
                y += procs.size() * 40;
            }
            return y;
        }

        private void heading(Graphics2D g, String text, int x, int y) {
            g.setFont(Cute.font(Font.BOLD, 13));
            g.setColor(MUTED.brighter());
            g.drawString(text, x, y + 16);
        }

        private void toggle(Graphics2D g, int x, int y, boolean on) {
            g.setColor(on ? GREEN : STRONG);
            g.fill(Pixel.round(x, y, 28, 16, 8));
            g.setColor(WHITE);
            g.fill(new java.awt.geom.Ellipse2D.Double(on ? x + 14 : x + 2, y + 2, 12, 12));
        }

        // ------------------------------------------------------------------ Mono

        private int paintMono(Graphics2D g) {
            int w = getWidth();
            String[][] st = ctl.stats();
            int perRow = w < 640 ? 2 : st.length, cw = w / perRow, y = 8;
            int big = w < 640 ? 44 : 60;
            for (int i = 0; i < st.length; i++) {
                int x = (i % perRow) * cw, yy = y + (i / perRow) * (big + 50);
                g.setFont(Cute.font(Font.PLAIN, big));
                g.setColor(i == 0 ? Color.WHITE : INK);
                g.drawString(st[i][1], x, yy + big - 2);
                g.setFont(Cute.font(Font.PLAIN, 14));
                g.setColor(MUTED.brighter());
                String label = st[i][0].toLowerCase(java.util.Locale.ROOT) + (st[i][2].isEmpty() ? "" : " · " + st[i][2]);
                g.drawString(SleekNav.fit(g, label, cw - 16), x, yy + big + 26);
            }
            y += ((st.length + perRow - 1) / perRow) * (big + 50) + 12;
            if (w < 820) { // narrow: the column goes under the list
                int below = latestMono(g, 0, y, w);
                return columnMono(g, 0, below + 28, w) + 4;
            }
            int colW = 340, gap = 56, leftW = w - colW - gap;
            int left = latestMono(g, 0, y, leftW);
            int right = columnMono(g, leftW + gap, y, colW);
            return Math.max(left, right) + 4;
        }

        private int rule(Graphics2D g, String title, String note, int x, int y, int w) {
            g.setFont(Cute.font(Font.BOLD, 14));
            g.setColor(INK);
            g.drawString(title, x, y + 16);
            if (note != null && !note.isEmpty()) {
                int tw = g.getFontMetrics().stringWidth(title);
                g.setFont(Cute.font(Font.PLAIN, 13));
                g.setColor(MUTED);
                g.drawString(note, x + tw + 12, y + 16);
            }
            g.setColor(LINE);
            g.fillRect(x, y + 28, w, 1);
            return y + 29;
        }

        private int latestMono(Graphics2D g, int x, int y, int w) {
            y = rule(g, "Latest", w >= 620 ? "drops, runs and events" : null, x, y, w);
            // the filter words on the right of the heading, in pink when picked
            g.setFont(Cute.font(Font.PLAIN, 13));
            FontMetrics fm = g.getFontMetrics();
            int fx = x + w;
            for (int i = FILTERS.length - 1; i >= 0; i--) {
                int fw = fm.stringWidth(FILTERS[i]);
                fx -= fw;
                final int idx = i;
                Rectangle r = clickable(fx - 6, y - 29, fw + 12, 26, () -> {
                    filterIndex = idx;
                    filter = kinds(idx);
                });
                g.setColor(filterIndex == i ? Pixel.PRIMARY : over(r) ? INK : MUTED);
                g.drawString(FILTERS[i], fx, y - 13);
                fx -= 16;
            }
            List<ActivityFeed.Entry> list = ActivityFeed.recent(filter, 8);
            if (list.isEmpty()) {
                g.setFont(Cute.font(Font.PLAIN, 14));
                g.setColor(MUTED);
                g.drawString(SleekNav.fit(g, ctl.watching() ? "Nothing yet. Drops, runs and events show up here." : "Start watching and drops, runs and events show up here.", w), x, y + 34);
                return y + 56;
            }
            SimpleDateFormat hm = new SimpleDateFormat("HH:mm");
            int rh = 62;
            for (int i = 0; i < list.size(); i++) {
                ActivityFeed.Entry e = list.get(i);
                int ry = y + i * rh;
                g.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 12));
                g.setColor(MUTED);
                g.drawString(hm.format(new Date(e.at)), x, ry + 26);
                g.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 12));
                String tag = e.tag.toUpperCase(java.util.Locale.ROOT);
                int tw = g.getFontMetrics().stringWidth(tag);
                g.setColor(e.kind == ActivityFeed.Kind.WHITE ? Pixel.PRIMARY : e.dot == null ? MUTED : brighten(e.dot));
                g.drawString(tag, x + w - tw, ry + 26);
                g.setFont(Cute.font(e.kind == ActivityFeed.Kind.WHITE ? Font.BOLD : Font.PLAIN, 15));
                g.setColor(e.kind == ActivityFeed.Kind.WHITE ? Color.WHITE : INK);
                g.drawString(SleekNav.fit(g, e.title, w - 72 - tw - 16), x + 72, ry + 26);
                g.setFont(Cute.font(Font.PLAIN, 13));
                g.setColor(MUTED);
                g.drawString(SleekNav.fit(g, e.meta, w - 72 - tw - 16), x + 72, ry + 46);
                g.setColor(SOFTLINE);
                g.fillRect(x, ry + rh - 1, w, 1);
            }
            return y + list.size() * rh;
        }

        private int columnMono(Graphics2D g, int x, int y, int w) {
            y = rule(g, "Watching", null, x, y, w);
            y += 14;
            g.setFont(Cute.font(Font.PLAIN, 13));
            FontMetrics fm = g.getFontMetrics();
            int px = x;
            for (Bag b : ctl.bags()) {
                int pw = fm.stringWidth(b.name) + 40;
                if (px + pw > x + w) {
                    px = x;
                    y += 44;
                }
                Rectangle r = clickable(px, y, pw, 36, b.toggle);
                g.setColor(b.on ? RAISED : over(r) ? new Color(255, 255, 255, 10) : Pixel.PAGE);
                g.fill(Pixel.round(px, y, pw, 36, 18));
                g.setColor(b.on ? STRONG : LINE);
                g.draw(Pixel.round(px + 0.5, y + 0.5, pw - 1, 35, 18));
                g.setColor(b.colour);
                g.fill(new java.awt.geom.Ellipse2D.Double(px + 14, y + 14, 8, 8));
                g.setColor(b.on ? Color.WHITE : MUTED);
                g.drawString(b.name, px + 28, y + 23);
                px += pw + 8;
            }
            y += 50;
            g.setFont(Cute.font(Font.PLAIN, 13));
            g.setColor(MUTED);
            g.drawString(SleekNav.fit(g, ctl.postsLine(), w), x, y + 4);
            y += 30;
            String[] upe = ctl.upe();
            if (upe != null) {
                y = rule(g, "UPE", null, x, y, w);
                if (!upe[2].isEmpty()) {
                    g.setFont(Cute.font(Font.PLAIN, 13));
                    g.setColor(GREEN);
                    g.drawString(upe[2], x + w - g.getFontMetrics().stringWidth(upe[2]), y - 13);
                }
                g.setFont(Cute.font(Font.PLAIN, 40));
                g.setColor(INK);
                g.drawString(upe[0], x, y + 52);
                int pw = g.getFontMetrics().stringWidth(upe[0]);
                g.setFont(Cute.font(Font.PLAIN, 14));
                g.setColor(MUTED.brighter());
                g.drawString("points", x + pw + 10, y + 52);
                g.setColor(LINE);
                g.fillRect(x, y + 68, w, 2);
                g.setFont(Cute.font(Font.PLAIN, 13));
                g.setColor(MUTED);
                g.drawString(SleekNav.fit(g, upe[1], w), x, y + 92);
                y += 116;
            }
            List<ProcWatch.Row> procs = ctl.procs();
            if (!procs.isEmpty()) {
                y = rule(g, "Cooldowns", null, x, y, w);
                long now = System.currentTimeMillis();
                for (ProcWatch.Row r : procs) {
                    y += 30;
                    g.setFont(Cute.font(Font.PLAIN, 14));
                    g.setColor(INK);
                    g.drawString(SleekNav.fit(g, r.name, w - 80), x, y);
                    String t = r.ready(now) ? "ready" : ProcOverlay.clock(r.leftMs(now));
                    g.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 13));
                    g.setColor(r.ready(now) ? GREEN : Pixel.PRIMARY);
                    g.drawString(t, x + w - g.getFontMetrics().stringWidth(t), y);
                }
                y += 12;
            }
            return y;
        }
    }

    /** A bag or tag colour a little lighter, so it reads on the near-black. */
    private static Color brighten(Color c) {
        return new Color(Math.min(255, (c.getRed() * 3 + 255) / 4), Math.min(255, (c.getGreen() * 3 + 255) / 4), Math.min(255, (c.getBlue() * 3 + 255) / 4));
    }

    static List<ActivityFeed.Entry> none() {
        return Collections.emptyList();
    }

    static final BasicStroke HAIR = new BasicStroke(1f);
}
