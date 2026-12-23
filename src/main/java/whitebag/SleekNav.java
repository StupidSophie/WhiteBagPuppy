package whitebag;

import javax.swing.JComponent;
import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Cursor;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.Rectangle;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.geom.Ellipse2D;
import java.util.ArrayList;
import java.util.List;
import java.util.function.BooleanSupplier;
import java.util.function.Supplier;

/**
 * 2.34.71: the sleek looks' navigation, in place of the pup's sidebar. Midnight: a slim sidebar with the name and
 * version, a search box, each page with its new-things count, and the watching status at the bottom. Mono: a bar
 * across the top with the pages as pills, the status in small type and a Pause button.
 */
final class SleekNav extends JComponent {
    enum Mode { SIDE, TOP }

    private final Mode mode;
    private final Pixel.Tabs tabs;
    private final String[] labels;
    private final BooleanSupplier onSettings, watching;
    private final Runnable goHome, goSettings, toggleWatch, search;
    private final Supplier<String> statusLine;
    private final Supplier<java.awt.image.BufferedImage> pupPic;
    private final List<Rectangle> hits = new ArrayList<>();
    private Rectangle searchHit, pauseHit, settingsHit;
    private int hover = -99;
    /** A narrow window: icons only (Midnight) or icon pills (Mono). */
    private boolean compact;

    void setCompact(boolean c) {
        if (c == compact) return;
        compact = c;
        revalidate();
        repaint();
    }

    SleekNav(Mode mode, Pixel.Tabs tabs, String[] labels, BooleanSupplier onSettings, BooleanSupplier watching,
             Runnable goHome, Runnable goSettings, Runnable toggleWatch, Runnable search, Supplier<String> statusLine,
             Supplier<java.awt.image.BufferedImage> pupPic) {
        this.pupPic = pupPic;
        this.mode = mode;
        this.tabs = tabs;
        this.labels = labels;
        this.onSettings = onSettings;
        this.watching = watching;
        this.goHome = goHome;
        this.goSettings = goSettings;
        this.toggleWatch = toggleWatch;
        this.search = search;
        this.statusLine = statusLine;
        setOpaque(true);
        setToolTipText(""); // tooltips for the icons when narrow
        MouseAdapter m = new MouseAdapter() {
            @Override
            public void mouseMoved(MouseEvent e) {
                int h = hitAt(e.getX(), e.getY());
                if (h != hover) {
                    hover = h;
                    setCursor(Cursor.getPredefinedCursor(h == -99 ? Cursor.DEFAULT_CURSOR : Cursor.HAND_CURSOR));
                    repaint();
                }
            }

            @Override
            public void mouseExited(MouseEvent e) {
                hover = -99;
                repaint();
            }

            @Override
            public void mouseClicked(MouseEvent e) {
                int h = hitAt(e.getX(), e.getY());
                if (h == -99) return;
                Squeak.boop();
                if (h == -1) goSettings.run();
                else if (h == -2) search.run();
                else if (h == -3) toggleWatch.run();
                else if (h == 0) goHome.run();
                else tabs.select(h);
                repaint();
            }
        };
        addMouseListener(m);
        addMouseMotionListener(m);
        new javax.swing.Timer(1000, e -> repaint()).start(); // the status line ticks
    }

    /** A page index, -1 Settings, -2 search, -3 pause/start, or -99 for nothing. */
    private int hitAt(int x, int y) {
        for (int i = 0; i < hits.size(); i++) if (hits.get(i).contains(x, y)) return i;
        if (settingsHit != null && settingsHit.contains(x, y)) return -1;
        if (searchHit != null && searchHit.contains(x, y)) return -2;
        if (pauseHit != null && pauseHit.contains(x, y)) return -3;
        return -99;
    }

    @Override
    public Dimension getPreferredSize() {
        return mode == Mode.SIDE ? new Dimension(compact ? 68 : 232, 600) : new Dimension(compact ? 500 : 900, compact ? 60 : 76);
    }

    private boolean selected(int i) {
        boolean settings = onSettings.getAsBoolean();
        return i == -1 ? settings : i == tabs.selected() && !(i == 0 && settings);
    }

    @Override
    protected void paintComponent(Graphics g0) {
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        g.setColor(Pixel.PAGE);
        g.fillRect(0, 0, getWidth(), getHeight());
        hits.clear();
        if (mode == Mode.SIDE && compact) paintSideCompact(g);
        else if (mode == Mode.SIDE) paintSide(g);
        else paintTop(g);
        g.dispose();
    }

    private static final Color INK = Theme.c(0x33294A), MUTED = Theme.c(0x7C7196), LINE = Theme.c(0xEEE8FB),
            FIELD = Theme.c(0xF7F4FF), STRONG = Theme.c(0xE7E0FB), GREEN = new Color(0x3DD68C);

    private void paintSide(Graphics2D g) {
        int w = getWidth(), h = getHeight();
        g.setColor(LINE);
        g.fillRect(w - 1, 0, 1, h);
        // the name, with the pup in a small white tile, and the version
        g.setColor(new Color(0xF2F2F4));
        g.fill(Pixel.round(22, 22, 26, 26, 7));
        pup(g, 22, 22, 26);
        g.setFont(Cute.font(Font.PLAIN, 11));
        String v = UpdateCheck.VERSION;
        int vw = g.getFontMetrics().stringWidth(v);
        g.setFont(Cute.font(Font.BOLD, 14));
        String name = AppName.get();
        boolean beside = 58 + g.getFontMetrics().stringWidth(name) + 10 + vw <= w - 14;
        g.setColor(INK);
        if (beside) { // the version on the right when there's room
            g.drawString(name, 58, 40);
            g.setFont(Cute.font(Font.PLAIN, 11));
            g.setColor(MUTED);
            g.drawString(v, w - 14 - vw, 40);
        } else { // a long version (or name) goes under the name, so they never overlap
            g.drawString(fit(g, name, w - 14 - 58), 58, 33);
            g.setFont(Cute.font(Font.PLAIN, 11));
            g.setColor(MUTED);
            g.drawString(v, 58, 48);
        }
        // a search box that jumps to the pup's search
        searchHit = new Rectangle(12, 64, w - 24, 36);
        g.setColor(FIELD);
        g.fill(Pixel.round(searchHit.x, searchHit.y, searchHit.width, searchHit.height, 8));
        g.setColor(hover == -2 ? STRONG : LINE);
        g.draw(Pixel.round(searchHit.x + 0.5, searchHit.y + 0.5, searchHit.width - 1, searchHit.height - 1, 8));
        g.setFont(Cute.font(Font.PLAIN, 13));
        g.setColor(MUTED);
        g.drawString("Search or jump to…", searchHit.x + 12, searchHit.y + 23);
        g.drawString("Ctrl K", searchHit.x + searchHit.width - 12 - g.getFontMetrics().stringWidth("Ctrl K"), searchHit.y + 23);
        // the pages
        int[] unread = tabs.unread();
        int y = 116;
        for (int i = 0; i < labels.length; i++) {
            Rectangle r = new Rectangle(12, y, w - 24, 36);
            hits.add(r);
            sideItem(g, r, labels[i], i == 0 ? "home" : labels[i].toLowerCase(java.util.Locale.ROOT), selected(i), hover == i,
                    i < unread.length ? unread[i] : 0);
            y += 38;
        }
        settingsHit = new Rectangle(12, y, w - 24, 36);
        sideItem(g, settingsHit, "Settings", "settings", selected(-1), hover == -1, 0);
        // the status card at the bottom
        int ch = 62, cy = h - ch - 16;
        g.setColor(LINE);
        g.draw(Pixel.round(12.5, cy + 0.5, w - 25, ch - 1, 10));
        boolean on = watching.getAsBoolean();
        g.setColor(on ? GREEN : MUTED);
        g.fill(new Ellipse2D.Double(26, cy + 17, 8, 8));
        g.setFont(Cute.font(Font.BOLD, 13.5f));
        g.setColor(INK);
        g.drawString(on ? "Sniffing" : "Asleep", 42, cy + 26);
        g.setFont(Cute.font(Font.PLAIN, 12));
        g.setColor(MUTED);
        String line = on ? statusLine.get() : "Click to start watching";
        g.drawString(fit(g, line, w - 50), 26, cy + 46);
        pauseHit = new Rectangle(12, cy, w - 24, ch);
    }

    /** The narrow sidebar: the pup, a search button, the page icons (with a dot for new things) and a status light. */
    private void paintSideCompact(Graphics2D g) {
        int w = getWidth(), h = getHeight();
        g.setColor(LINE);
        g.fillRect(w - 1, 0, 1, h);
        int cx = (w - 30) / 2;
        g.setColor(new Color(0xF2F2F4));
        g.fill(Pixel.round(cx, 20, 30, 30, 8));
        pup(g, cx, 20, 30);
        searchHit = new Rectangle(10, 62, w - 20, 36);
        g.setColor(hover == -2 ? STRONG : FIELD);
        g.fill(Pixel.round(searchHit.x, searchHit.y, searchHit.width, searchHit.height, 8));
        Sidebar.icon(g, "search", (w - 16) / 2, searchHit.y + 10, MUTED, 16);
        int[] unread = tabs.unread();
        int y = 112;
        for (int i = 0; i <= labels.length; i++) {
            boolean set = i == labels.length;
            Rectangle r = new Rectangle(10, y, w - 20, 38);
            if (set) settingsHit = r;
            else hits.add(r);
            boolean on = selected(set ? -1 : i), over = hover == (set ? -1 : i);
            if (on || over) {
                g.setColor(on ? new Color(255, 255, 255, 20) : new Color(255, 255, 255, 9));
                g.fill(Pixel.round(r.x, r.y, r.width, r.height, 8));
            }
            String icon = set ? "settings" : i == 0 ? "home" : labels[i].toLowerCase(java.util.Locale.ROOT);
            Sidebar.icon(g, icon, r.x + (r.width - 18) / 2, r.y + 10, on ? new Color(0xF2F2F4) : MUTED, 18);
            if (!set && i < unread.length && unread[i] > 0) {
                g.setColor(Pixel.PRIMARY);
                g.fill(new Ellipse2D.Double(r.x + r.width - 13, r.y + 7, 7, 7));
            }
            y += 40;
        }
        boolean on = watching.getAsBoolean();
        pauseHit = new Rectangle(10, h - 54, w - 20, 38);
        g.setColor(LINE);
        g.draw(Pixel.round(pauseHit.x + 0.5, pauseHit.y + 0.5, pauseHit.width - 1, pauseHit.height - 1, 8));
        g.setColor(on ? GREEN : MUTED);
        g.fill(new Ellipse2D.Double(w / 2.0 - 5, pauseHit.y + 14, 10, 10));
    }

    @Override
    public String getToolTipText(MouseEvent e) {
        if (!compact) return null;
        int h = hitAt(e.getX(), e.getY());
        if (h == -1) return "Settings";
        if (h == -2) return "Search";
        if (h == -3) return watching.getAsBoolean() ? "Sniffing (click to pause)" : "Asleep (click to start watching)";
        return h >= 0 && h < labels.length ? labels[h] : null;
    }

    private void sideItem(Graphics2D g, Rectangle r, String label, String icon, boolean on, boolean over, int count) {
        if (on || over) {
            g.setColor(on ? new Color(255, 255, 255, 20) : new Color(255, 255, 255, 9));
            g.fill(Pixel.round(r.x, r.y, r.width, r.height, 8));
        }
        Color c = on ? new Color(0xF2F2F4) : MUTED;
        Sidebar.icon(g, icon, r.x + 10, r.y + 9, c, 18);
        g.setFont(Cute.font(on ? Font.BOLD : Font.PLAIN, 13.5f));
        g.setColor(on ? new Color(0xF2F2F4) : Theme.c(0x7C7196).brighter());
        g.drawString(label, r.x + 38, r.y + 23);
        if (count > 0) {
            g.setFont(Cute.font(Font.PLAIN, 12));
            g.setColor(MUTED);
            String n = count > 99 ? "99+" : String.valueOf(count);
            g.drawString(n, r.x + r.width - 10 - g.getFontMetrics().stringWidth(n), r.y + 23);
        }
    }

    private void paintTop(Graphics2D g) {
        int w = getWidth(), h = getHeight();
        int x = 48, mid = h / 2;
        g.setFont(Cute.font(Font.BOLD, 16));
        g.setColor(INK);
        String name = compact ? "wbp" : AppName.get().toLowerCase(java.util.Locale.ROOT);
        g.drawString(name, x, mid + 6);
        x += g.getFontMetrics().stringWidth(name);
        g.setColor(Pixel.PRIMARY);
        g.drawString(".", x, mid + 6);
        x += 28;
        int[] unread = tabs.unread();
        g.setFont(Cute.font(Font.PLAIN, 14));
        FontMetrics fm = g.getFontMetrics();

        for (int i = 0; i <= labels.length; i++) {
            boolean set = i == labels.length;
            String label = set ? "Settings" : labels[i];
            int count = !set && i < unread.length ? unread[i] : 0;
            String text = count > 0 ? label + "  " + (count > 99 ? "99+" : count) : label;
            if (compact) { // icon pills
                Rectangle r = new Rectangle(x, mid - 18, 40, 36);
                if (set) settingsHit = r;
                else hits.add(r);
                boolean on = selected(set ? -1 : i), over = hover == (set ? -1 : i);
                if (on || over) {
                    g.setColor(on ? new Color(0xEDEDED) : new Color(255, 255, 255, 14));
                    g.fill(Pixel.round(r.x, r.y, r.width, r.height, 18));
                }
                String icon = set ? "settings" : i == 0 ? "home" : label.toLowerCase(java.util.Locale.ROOT);
                Sidebar.icon(g, icon, r.x + 11, r.y + 9, on ? new Color(0x0A0A0A) : MUTED.brighter(), 18);
                if (count > 0) {
                    g.setColor(Pixel.PRIMARY);
                    g.fill(new Ellipse2D.Double(r.x + r.width - 11, r.y + 4, 7, 7));
                }
                x += 44;
                continue;
            }
            int pw = fm.stringWidth(text) + 24;
            Rectangle r = new Rectangle(x, mid - 18, pw, 36);
            if (set) settingsHit = r;
            else hits.add(r);
            boolean on = selected(set ? -1 : i), over = hover == (set ? -1 : i);
            if (on || over) {
                g.setColor(on ? new Color(0xEDEDED) : new Color(255, 255, 255, 14));
                g.fill(Pixel.round(r.x, r.y, r.width, r.height, 18));
            }
            g.setColor(on ? new Color(0x0A0A0A) : MUTED.brighter());
            g.drawString(text, r.x + 12, mid + 5);
            x += pw + 4;
        }
        // the Pause / Start button, then the status in small type to its left
        boolean on = watching.getAsBoolean();
        String b = on ? "Pause" : compact ? "Start" : "Start watching";
        int bw = fm.stringWidth(b) + 32;
        pauseHit = new Rectangle(w - 48 - bw, mid - 18, bw, 36);
        g.setColor(hover == -3 ? new Color(255, 255, 255, 14) : Pixel.PAGE);
        g.fill(Pixel.round(pauseHit.x, pauseHit.y, pauseHit.width, pauseHit.height, 18));
        g.setColor(STRONG);
        g.draw(Pixel.round(pauseHit.x + 0.5, pauseHit.y + 0.5, pauseHit.width - 1, pauseHit.height - 1, 18));
        g.setColor(INK);
        g.drawString(b, pauseHit.x + 16, mid + 5);
        g.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 13));
        String st = (on ? "sniffing" : "asleep") + (statusLine.get().isEmpty() ? "" : " · " + statusLine.get().toLowerCase(java.util.Locale.ROOT));
        FontMetrics sm = g.getFontMetrics();
        int room = pauseHit.x - 16 - x;
        if (room > 60 && !compact) {
            st = fit(g, st, room - 16);
            int sx = pauseHit.x - 16 - sm.stringWidth(st);
            g.setColor(on ? GREEN : MUTED);
            g.fill(new Ellipse2D.Double(sx - 14, mid - 4, 7, 7));
            g.setColor(MUTED.brighter());
            g.drawString(st, sx, mid + 5);
        }
        g.setColor(LINE);
        g.fillRect(0, h - 1, w, 1);
    }

    /** The pup's face, small. */
    private void pup(Graphics2D g, int x, int y, int size) {
        java.awt.image.BufferedImage pic = pupPic.get();
        if (pic == null) return;
        Graphics2D p = (Graphics2D) g.create();
        p.setRenderingHint(java.awt.RenderingHints.KEY_INTERPOLATION, java.awt.RenderingHints.VALUE_INTERPOLATION_NEAREST_NEIGHBOR);
        int s = size - 6;
        p.drawImage(pic, x + 3, y + 3, s, s, null);
        p.dispose();
    }

    static String fit(Graphics2D g, String s, int w) {
        if (s == null) return "";
        FontMetrics fm = g.getFontMetrics();
        if (fm.stringWidth(s) <= w) return s;
        while (s.length() > 1 && fm.stringWidth(s + "…") > w) s = s.substring(0, s.length() - 1);
        return s + "…";
    }

    static final BasicStroke HAIR = new BasicStroke(1f);
}
