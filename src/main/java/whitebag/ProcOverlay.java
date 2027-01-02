package whitebag;

import javax.swing.*;
import java.awt.*;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.geom.Arc2D;
import java.awt.geom.RoundRectangle2D;
import java.awt.image.BufferedImage;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;
import java.util.function.Supplier;

/**
 * The proc cooldown overlay: a small always-on-top box, in the mini UPE window's look, with each proc item you wear
 * (Protective Matrix armour, Amulet of Restoration), its in-game sprite, a dark wedge that drains as the cooldown runs
 * and the time left. A pink outline means ready. Only shows while you wear one of them. Full or compact layout, and
 * ready items can be hidden; all on the Settings page ("proc.overlay", "proc.overlay.compact", "proc.overlay.hideReady").
 * Drag it anywhere (it remembers where); the × turns it off.
 */
final class ProcOverlay {
    static final Color BG = new Color(0x24, 0x1D, 0x2E, 242), SLOT = new Color(0x3A, 0x30, 0x48),
            TEXT = new Color(0xF4, 0xEE, 0xFB), MUTED = new Color(0xB4, 0xA9, 0xC6), PINK = new Color(0xFF, 0x8F, 0xC0),
            SHADE = new Color(10, 6, 16, 158), EDGE = new Color(255, 255, 255, 34);
    private static final int ICON = 40, FULL_W = 310;

    private final Properties settings;
    private final Runnable save;
    private final Supplier<List<ProcWatch.Row>> rows;
    /** Called when the × turns it off, so the Settings switch can follow. */
    Runnable onClosed = () -> { };

    private JWindow window;
    private Box box;
    private Timer tick;
    private Point grab;
    private final java.util.Map<Integer, BufferedImage> sprites = new java.util.HashMap<>();

    ProcOverlay(Properties settings, Runnable save, Supplier<List<ProcWatch.Row>> rows) {
        this.settings = settings;
        this.save = save;
        this.rows = rows;
    }

    boolean isOn() {
        return "true".equals(settings.getProperty("proc.overlay"));   // off until you turn it on
    }

    boolean compact() {
        return "true".equals(settings.getProperty("proc.overlay.compact"));
    }

    static final double MIN_SCALE = 0.6, MAX_SCALE = 2.5;

    /** How big the box is drawn: 1 is normal; drag the corner grip to change it, double-click it for normal again. */
    double scale() {
        try {
            return clampScale(Double.parseDouble(settings.getProperty("proc.overlay.scale", "1")));
        } catch (NumberFormatException e) {
            return 1;
        }
    }

    static double clampScale(double v) {
        if (Double.isNaN(v)) return 1;
        return Math.max(MIN_SCALE, Math.min(MAX_SCALE, v));
    }

    private void setScale(double v) {
        settings.setProperty("proc.overlay.scale", String.format(java.util.Locale.ROOT, "%.2f", clampScale(v)));
    }

    boolean hideReady() {
        return "true".equals(settings.getProperty("proc.overlay.hideReady"));
    }

    void setOn(boolean on) {
        set("proc.overlay", on);
    }

    void setCompact(boolean on) {
        set("proc.overlay.compact", on);
    }

    void setHideReady(boolean on) {
        set("proc.overlay.hideReady", on);
    }

    private void set(String key, boolean on) {
        settings.setProperty(key, String.valueOf(on));
        save.run();
        SwingUtilities.invokeLater(this::refresh);
    }

    /** Starts watching (call once at start-up); the box appears by itself when there's something to show. */
    void start() {
        SwingUtilities.invokeLater(() -> {
            if (tick == null) {
                tick = new Timer(250, e -> refresh());
                tick.start();
            }
        });
    }

    /** The rows to draw now: hidden when off, ready ones left out when asked. */
    static List<ProcWatch.Row> visible(List<ProcWatch.Row> all, boolean hideReady, long now) {
        List<ProcWatch.Row> out = new ArrayList<>();
        if (all == null) return out;
        for (ProcWatch.Row r : all) if (!(hideReady && r.ready(now))) out.add(r);
        return out;
    }

    private List<ProcWatch.Row> shown = new ArrayList<>();

    private void refresh() {
        List<ProcWatch.Row> now = isOn() ? visible(safeRows(), hideReady(), System.currentTimeMillis()) : new ArrayList<>();
        shown = now;
        if (now.isEmpty()) {
            if (window != null && window.isVisible()) window.setVisible(false);
            return;
        }
        if (window == null) build();
        Dimension want = box.getPreferredSize();
        if (!window.getSize().equals(want)) window.setSize(want);
        if (!window.isVisible()) window.setVisible(true);
        box.repaint();
    }

    private List<ProcWatch.Row> safeRows() {
        try {
            return rows.get();
        } catch (Throwable e) {
            return new ArrayList<>();
        }
    }

    private void build() {
        window = new JWindow();
        window.setAlwaysOnTop(true);
        window.setFocusableWindowState(false);
        try {
            window.setBackground(new Color(0, 0, 0, 0));
        } catch (UnsupportedOperationException ignored) {
            // no see-through corners on this system: square ones it is
        }
        box = new Box();
        window.setContentPane(box);
        MouseAdapter mouse = new MouseAdapter() {
            private double startScale;
            private int startW;
            private Point startScreen;
            private boolean resizing;

            @Override
            public void mousePressed(MouseEvent e) {
                grab = e.getPoint();
                resizing = box.gripHit(e.getPoint());
                if (resizing) {
                    startScale = scale();
                    startW = Math.max(1, box.getWidth());
                    startScreen = e.getLocationOnScreen();
                }
            }

            @Override
            public void mouseClicked(MouseEvent e) {
                if (e.getClickCount() == 2 && box.gripHit(e.getPoint())) {   // back to normal size
                    setScale(1);
                    save.run();
                    refresh();
                }
            }

            @Override
            public void mouseMoved(MouseEvent e) {
                box.setCursor(Cursor.getPredefinedCursor(box.gripHit(e.getPoint()) ? Cursor.SE_RESIZE_CURSOR : Cursor.DEFAULT_CURSOR));
            }

            @Override
            public void mouseDragged(MouseEvent e) {
                if (grab == null) return;
                Point p = e.getLocationOnScreen();
                if (resizing) {
                    int dx = p.x - startScreen.x, dy = p.y - startScreen.y;
                    double byW = (startW + dx) / (double) startW;
                    double byH = (box.getHeight() + dy) / (double) Math.max(1, box.getHeight());
                    setScale(startScale * Math.max(byW, Math.abs(dy) > Math.abs(dx) ? byH : byW));
                    Dimension want = box.getPreferredSize();
                    if (!window.getSize().equals(want)) window.setSize(want);
                    box.repaint();
                    return;
                }
                window.setLocation(p.x - grab.x, p.y - grab.y);
            }

            @Override
            public void mouseReleased(MouseEvent e) {
                boolean moved = grab != null && grab.distance(e.getPoint()) > 3;
                boolean wasResizing = resizing;
                grab = null;
                resizing = false;
                if (wasResizing) {
                    save.run();
                    return;
                }
                if (!moved && box.closeHit(e.getPoint())) {
                    setOn(false);
                    onClosed.run();
                    return;
                }
                settings.setProperty("proc.overlay.x", String.valueOf(window.getX()));
                settings.setProperty("proc.overlay.y", String.valueOf(window.getY()));
                save.run();
            }
        };
        box.addMouseListener(mouse);
        box.addMouseMotionListener(mouse);
        box.setToolTipText("Proc cooldowns: drag to move, drag the corner to resize (double-click it for normal size), × to turn off");
        window.setSize(box.getPreferredSize());
        try {
            int x = Integer.parseInt(settings.getProperty("proc.overlay.x", "")), y = Integer.parseInt(settings.getProperty("proc.overlay.y", ""));
            if (onScreen(x, y)) window.setLocation(x, y);
            else window.setLocationRelativeTo(null);
        } catch (NumberFormatException e) {
            Rectangle s = GraphicsEnvironment.getLocalGraphicsEnvironment().getMaximumWindowBounds();
            window.setLocation(s.x + s.width - FULL_W - 30, s.y + 150);
        }
    }

    private static boolean onScreen(int x, int y) {
        for (GraphicsDevice d : GraphicsEnvironment.getLocalGraphicsEnvironment().getScreenDevices())
            if (d.getDefaultConfiguration().getBounds().contains(x + 20, y + 20)) return true;
        return false;
    }

    /** Draws the box as it would look now, without a window (for checking the look). */
    BufferedImage snapshot(List<ProcWatch.Row> rs) {
        shown = visible(rs, hideReady(), System.currentTimeMillis());
        Box b = new Box();
        Dimension d = b.getPreferredSize();
        b.setSize(d);
        BufferedImage img = new BufferedImage(d.width, d.height, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = img.createGraphics();
        b.paint(g);
        g.dispose();
        return img;
    }

    private BufferedImage sprite(int id) {
        return sprites.computeIfAbsent(id, k -> AboutMe.sprite(k, ICON - 8));
    }

    /** "2:14", "27:40", "1:02:00". */
    static String clock(long ms) {
        long s = (ms + 999) / 1000;
        if (s >= 3600) return String.format(java.util.Locale.ROOT, "%d:%02d:%02d", s / 3600, (s / 60) % 60, s % 60);
        return String.format(java.util.Locale.ROOT, "%d:%02d", s / 60, s % 60);
    }

    /** Short time for the compact icons: "2:14" under ten minutes, then "27m". */
    static String shortClock(long ms) {
        long s = (ms + 999) / 1000;
        return s < 600 ? clock(ms) : (s + 59) / 60 + "m";
    }

    /** "procced 46s ago", "procced 12m ago". */
    static String ago(long ms) {
        long s = Math.max(0, ms / 1000);
        return "procced " + (s < 60 ? s + "s" : s < 3600 ? s / 60 + "m" : s / 3600 + "h") + " ago";
    }

    private final class Box extends JComponent {
        private Rectangle close = new Rectangle();

        boolean closeHit(Point p) {
            return close.contains(base(p));
        }

        /** The bottom-right corner, where dragging resizes. */
        boolean gripHit(Point p) {
            Dimension b = baseSize();
            Point q = base(p);
            return q.x >= b.width - 14 && q.y >= b.height - 14;
        }

        private Point base(Point p) {
            double k = scale();
            return new Point((int) Math.floor(p.x / k), (int) Math.floor(p.y / k));
        }

        /** The size at normal scale. */
        Dimension baseSize() {
            int n = Math.max(1, shown.size());
            if (compact()) return new Dimension(8 + n * (ICON + 6) + 18, ICON + 12);
            return new Dimension(FULL_W, 30 + n * (ICON + 10));
        }

        @Override
        public Dimension getPreferredSize() {
            Dimension b = baseSize();
            double k = scale();
            return new Dimension((int) Math.ceil(b.width * k), (int) Math.ceil(b.height * k));
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
            g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            g.setComposite(AlphaComposite.Src);
            g.setColor(new Color(0, 0, 0, 0));
            g.fillRect(0, 0, getWidth(), getHeight());
            g.setComposite(AlphaComposite.SrcOver);
            // drawn at normal size, scaled; item sprites stay crisp pixel art
            double k = scale();
            g.scale(k, k);
            g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_NEAREST_NEIGHBOR);
            Dimension b = baseSize();
            int w = b.width, h = b.height;
            g.setColor(BG);
            g.fill(new RoundRectangle2D.Float(0, 0, w - 1, h - 1, 14, 14));
            g.setColor(EDGE);
            g.draw(new RoundRectangle2D.Float(0, 0, w - 1, h - 1, 14, 14));
            long now = System.currentTimeMillis();
            List<ProcWatch.Row> rs = shown;
            if (compact()) {
                int x = 6;
                for (ProcWatch.Row r : rs) {
                    slot(g, r, x, 6, now, true);
                    x += ICON + 6;
                }
                g.setFont(Cute.font(Font.BOLD, 12));
                g.setColor(MUTED);
                close = new Rectangle(w - 16, 2, 14, 16);
                g.drawString("×", w - 13, 15);
            } else {
                g.setFont(Cute.font(Font.BOLD, 12));
                g.setColor(PINK);
                g.drawString("Proc cooldowns", 12, 19);
                g.setColor(TEXT);
                g.setFont(Cute.font(Font.BOLD, 13));
                close = new Rectangle(w - 24, 4, 20, 20);
                g.drawString("×", w - 18, 19);
                int y = 28;
                for (ProcWatch.Row r : rs) {
                    slot(g, r, 10, y, now, false);
                    int tx = 10 + ICON + 10;
                    boolean ready = r.ready(now);
                    String right = ready ? "Ready" : clock(r.leftMs(now));
                    g.setFont(Cute.font(Font.BOLD, ready ? 12 : 16));
                    FontMetrics fm = g.getFontMetrics();
                    int rw = fm.stringWidth(right);
                    g.setColor(ready ? PINK : TEXT);
                    g.drawString(right, w - 12 - rw, y + ICON / 2 + fm.getAscent() / 2 - 2);
                    int maxText = w - 12 - rw - 8 - tx;
                    g.setFont(Cute.font(Font.BOLD, 13));
                    g.setColor(TEXT);
                    boolean shiny = r.name != null && r.name.endsWith("(Shiny)");
                    String name = shiny ? r.name.substring(0, r.name.length() - 7).trim() : r.name;
                    g.drawString(fit(g, name, maxText), tx, y + 17);
                    g.setFont(Cute.font(Font.PLAIN, 11));
                    g.setColor(MUTED);
                    String sub = r.family == ProcWatch.Family.AMULET ? "Soul Concentration"
                            : r.family == ProcWatch.Family.REFINERY ? "Heals HP and MP"
                            : r.family == ProcWatch.Family.ALIEN ? "+24 ATT, fading" : "Invulnerable when low";
                    if (!ready) sub = ago(now - r.procAt);
                    if (shiny) sub = "Shiny · " + sub;
                    g.drawString(fit(g, sub, maxText), tx, y + 33);
                    y += ICON + 10;
                }
            }
            // the resize grip: three short diagonal lines in the corner
            g.setColor(new Color(255, 255, 255, 70));
            for (int d = 4; d <= 10; d += 3) g.drawLine(w - 3, h - 3 - d, w - 3 - d, h - 3);
            g.dispose();
        }

        private void slot(Graphics2D g, ProcWatch.Row r, int x, int y, long now, boolean timeOnIcon) {
            RoundRectangle2D.Float rr = new RoundRectangle2D.Float(x, y, ICON - 1, ICON - 1, 10, 10);
            g.setColor(SLOT);
            g.fill(rr);
            BufferedImage s = sprite(r.itemId);
            Sharp.draw(g, s, x + ICON / 2.0, y + ICON / 2.0);
            boolean ready = r.ready(now);
            if (!ready) {
                Shape old = g.getClip();
                g.clip(rr);
                g.setColor(SHADE);
                double f = r.leftFraction(now);
                g.fill(new Arc2D.Double(x - ICON / 2.0, y - ICON / 2.0, ICON * 2.0, ICON * 2.0, 90, 360 * f, Arc2D.PIE));
                g.setClip(old);
                if (timeOnIcon) {
                    String t = shortClock(r.leftMs(now));
                    g.setFont(Cute.font(Font.BOLD, 12));
                    FontMetrics fm = g.getFontMetrics();
                    int tx = x + (ICON - fm.stringWidth(t)) / 2, ty = y + ICON / 2 + fm.getAscent() / 2 - 1;
                    g.setColor(new Color(0, 0, 0, 170));
                    g.drawString(t, tx + 1, ty + 1);
                    g.setColor(TEXT);
                    g.drawString(t, tx, ty);
                }
            }
            g.setStroke(new BasicStroke(ready ? 2f : 1f));
            g.setColor(ready ? PINK : new Color(255, 255, 255, 38));
            g.draw(new RoundRectangle2D.Float(x + (ready ? 1 : 0), y + (ready ? 1 : 0), ICON - (ready ? 3 : 1), ICON - (ready ? 3 : 1), 10, 10));
            g.setStroke(new BasicStroke(1f));
        }

        private String fit(Graphics2D g, String s, int max) {
            FontMetrics fm = g.getFontMetrics();
            if (s == null) return "";
            if (fm.stringWidth(s) <= max) return s;
            while (s.length() > 1 && fm.stringWidth(s + "…") > max) s = s.substring(0, s.length() - 1);
            return s + "…";
        }
    }
}
