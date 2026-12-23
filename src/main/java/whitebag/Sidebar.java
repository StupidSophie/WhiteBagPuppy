package whitebag;

import javax.swing.*;
import java.awt.*;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.geom.Ellipse2D;
import java.awt.geom.Path2D;
import java.awt.image.BufferedImage;
import java.util.function.BooleanSupplier;
import java.util.function.Supplier;

/**
 * The column down the left of the window: the pup and the app's name, a button for each tab (with how many new
 * things are waiting on it), Settings at the bottom and a little card saying what the pup is doing.
 * It drives the same {@link Pixel.Tabs} the pages listen to, so picking here is just picking a tab.
 */
final class Sidebar extends JComponent {
    static final int W = 112;
    private static final int ITEM_GAP = 6;

    private final Pixel.Tabs tabs;
    private final String[] labels;
    private final Supplier<BufferedImage> pup;
    private final Supplier<String> statusTitle, statusDetail;
    private final BooleanSupplier active, onSettings, showChatBadge;
    private final Runnable openSettings, openHome, petPup;
    private final Supplier<String> petCount;
    private int hover = -2; // tab index, -1 for Settings, -3 for the status chip, -2 for nothing
    /** Clicking the status chip while watching (2.34.29): the Connection check. */
    volatile Runnable onStatusClick;

    /**
     * @param tabs         the tabs to drive
     * @param labels       what each tab is called here ("Home", "Loot"...)
     * @param pup          the pup picture right now (it sleeps and wakes with the app)
     * @param statusTitle  "Watching" / "Asleep"
     * @param statusDetail "Kiinguu · USEast2 · Realm", or a hint
     * @param active       true while watching (the light turns green)
     * @param onSettings   true while the Settings page is on show
     * @param openSettings shows the Settings page
     * @param openHome     shows Home's first page (not Settings)
     */
    Sidebar(Pixel.Tabs tabs, String[] labels, Supplier<BufferedImage> pup, Supplier<String> statusTitle, Supplier<String> statusDetail,
            BooleanSupplier active, BooleanSupplier onSettings, BooleanSupplier showChatBadge, Runnable openSettings, Runnable openHome, Runnable petPup, Supplier<String> petCount) {
        this.tabs = tabs;
        this.labels = labels;
        this.pup = pup;
        this.statusTitle = statusTitle;
        this.statusDetail = statusDetail;
        this.active = active;
        this.onSettings = onSettings;
        this.showChatBadge = showChatBadge;
        this.openSettings = openSettings;
        this.openHome = openHome;
        this.petPup = petPup;
        this.petCount = petCount;
        setOpaque(true);
        setBackground(Pixel.SIDE);
        tabs.changed = this::repaint;
        new Timer(350, e -> repaint()).start(); // the pup blinks and the status keeps up
        MouseAdapter m = new MouseAdapter() {
            @Override
            public void mouseMoved(MouseEvent e) {
                int h = hit(e.getPoint());
                if (h != hover) {
                    hover = h;
                    boolean hand = h >= -1 || h == -4 || (h == -3 && onStatusClick != null && active.getAsBoolean());
                    setCursor(hand ? Cursor.getPredefinedCursor(Cursor.HAND_CURSOR) : Cursor.getDefaultCursor());
                    repaint();
                }
            }

            @Override
            public void mouseExited(MouseEvent e) {
                hover = -2;
                repaint();
            }

            @Override
            public void mousePressed(MouseEvent e) {
                int h = hit(e.getPoint());
                if (h == -1) {
                    Squeak.boop();
                    openSettings.run();
                } else if (h >= 0) {
                    Squeak.boop();
                    if (h == 0) openHome.run();
                    else if (h != tabs.selected()) tabs.select(h);
                } else if (h == -4) {
                    Squeak.boop();
                    petPup.run();
                } else if (h == -3 && onStatusClick != null && active.getAsBoolean()) {
                    Squeak.boop();
                    onStatusClick.run();
                }
                repaint();
            }
        };
        addMouseListener(m);
        addMouseMotionListener(m);
        setToolTipText(""); // names on the icons-only strip (getToolTipText)
    }

    /** Icons only (on a narrow window); the names show when you point at them. */
    private boolean compact;
    static final int W_COMPACT = 78;

    void setCompact(boolean on) {
        if (on == compact) return;
        compact = on;
        revalidate();
        repaint();
    }

    @Override
    public Dimension getPreferredSize() {
        return new Dimension(compact ? W_COMPACT : W, 300);
    }

    @Override
    public Dimension getMinimumSize() {
        return new Dimension(compact ? W_COMPACT : W, 0);
    }

    // the Plushie sidebar: a slim white pillow floating on the page, icons above their names
    private static final int M = 12, BOTTOM = 12;

    /** The white panel everything sits on. */
    private Rectangle panel() {
        return new Rectangle(M, M, (compact ? W_COMPACT : W) - M - 4, getHeight() - 2 * M);
    }

    /** {top of the nav, item height, collar height}. */
    private int[] plan() {
        Rectangle p = panel();
        int n = labels.length + 1; // the tabs and Settings
        boolean small = getHeight() < 520;
        int tile = small ? 44 : compact ? 50 : 64;
        int top = p.y + 12 + tile + (small ? 12 : 22);
        int collar = compact || small ? 40 : 58;
        int room = p.y + p.height - 10 - collar - 10 - top;
        int itemH = Math.max(30, Math.min(compact ? 52 : 68, room / n - ITEM_GAP));
        return new int[]{top, itemH, collar, tile};
    }

    private Rectangle item(int i) {
        int[] p = plan();
        Rectangle pn = panel();
        return new Rectangle(pn.x + 10, p[0] + i * (p[1] + ITEM_GAP), pn.width - 20, p[1]);
    }

    private Rectangle settingsItem() {
        Rectangle last = item(labels.length - 1);
        Rectangle c = collar();
        int y = Math.max(last.y + last.height + ITEM_GAP, c.y - 10 - last.height);
        return new Rectangle(last.x, y, last.width, last.height);
    }

    /** The "Awake" collar at the bottom: a mint tile with the light. */
    private Rectangle collar() {
        Rectangle pn = panel();
        int ch = plan()[2];
        return new Rectangle(pn.x + 10, pn.y + pn.height - 10 - ch, pn.width - 20, ch);
    }

    private int hit(Point p) {
        Rectangle pn = panel();
        int tile = plan()[3];
        Rectangle pupTile = new Rectangle(pn.x + (pn.width - tile) / 2, pn.y + 12, tile, tile);
        if (pupTile.contains(p)) return -4;
        for (int i = 0; i < labels.length; i++) if (item(i).contains(p)) return i;
        if (settingsItem().contains(p)) return -1;
        if (collar().contains(p)) return -3;
        return -2;
    }

    @Override
    public String getToolTipText(MouseEvent e) {
        int h = hit(e.getPoint());
        if (h == -4) return "Pet Biscuit! You have given " + petCount.get() + " puppy pats. Click for another!";
        if (h == -3) {
            if (!active.getAsBoolean()) return statusTitle.get() + ": " + statusDetail.get();
            Health hl = Health.now();
            StringBuilder b = new StringBuilder("<html><b>").append(hl.title()).append("</b><br><br>")
                    .append("Game: ").append(hl.gameLine()).append("<br>")
                    .append("PC memory: ").append(hl.memoryLine()).append("<br>")
                    .append("Posts waiting: ").append(Outbox.waiting() == 0 ? "none" : String.valueOf(Outbox.waiting())).append("<br>")
                    .append(statusDetail.get());
            if (!hl.tip().isEmpty()) b.append("<br><br><i>").append(hl.tip()).append("</i>");
            return b.append("<br><i>Click for the full Connection check.</i></html>").toString();
        }
        if (!compact && plan()[1] >= 48) return null;
        return h >= 0 ? labels[h] : h == -1 ? "Settings" : null;
    }

    /**
     * Over a background picture the strip around the white panel is see-through, so Swing must paint what's behind
     * it first (otherwise bits of the last page stay stuck there).
     */
    @Override
    public boolean isOpaque() {
        return !Pixel.glass();
    }

    @Override
    protected void paintComponent(Graphics g0) {
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        if (!Pixel.glass()) {
            g.setColor(Pixel.PAGE);
            g.fillRect(0, 0, getWidth(), getHeight());
        }
        int[] plan = plan();
        Rectangle pn = panel();
        int pr = Theme.MIDNIGHT ? 14 : 30;
        Pixel.shadow(g, pn.x, pn.y, pn.width, pn.height, pr);
        g.setColor(Theme.GLASS ? Pixel.sheetFill : Pixel.SHEET);
        g.fill(Pixel.round(pn.x, pn.y, pn.width, pn.height, pr));
        if (Theme.MIDNIGHT) { // a hairline edge
            g.setColor(Pixel.LINE);
            g.setStroke(new BasicStroke(1f));
            g.draw(Pixel.round(pn.x + 0.5, pn.y + 0.5, pn.width - 1, pn.height - 1, pr));
        } else if (Theme.GLASS) { // frosted edge
            g.setColor(new Color(255, 255, 255, Theme.DARK ? 30 : 215));
            g.setStroke(new BasicStroke(1f));
            g.draw(Pixel.round(pn.x + 0.5, pn.y + 0.5, pn.width - 1, pn.height - 1, 30));
        }

        // the pup in a lilac pillow at the top
        int tile = plan[3];
        int bx = pn.x + (pn.width - tile) / 2, by = pn.y + 12;
        g.setColor(Pixel.PRIMARY_SOFT);
        g.fill(Pixel.round(bx, by, tile, tile, tile * 0.36));
        BufferedImage pic = pup.get();
        if (pic != null) {
            double s = (tile - 10.0) / Math.max(pic.getWidth(), pic.getHeight());
            if (s >= 2) s = Math.floor(s); // whole pixels when there's room
            int pw = (int) Math.round(pic.getWidth() * s), ph = (int) Math.round(pic.getHeight() * s);
            Graphics2D p = (Graphics2D) g.create();
            p.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_NEAREST_NEIGHBOR);
            p.drawImage(pic, bx + (tile - pw) / 2, by + (tile - ph) / 2 + 1, pw, ph, null);
            p.dispose();
        }

        int[] unread = tabs.unread();
        boolean settingsOn = onSettings.getAsBoolean();
        for (int i = 0; i < labels.length; i++) {
            boolean on = i == tabs.selected() && !(i == 0 && settingsOn);
            int count = i < unread.length ? unread[i] : 0;
            if (i == 4 && !showChatBadge.getAsBoolean()) count = 0;
            drawItem(g, item(i), labels[i], i, on, hover == i, count, plan[1]);
        }
        drawItem(g, settingsItem(), "Settings", -1, settingsOn, hover == -1, 0, plan[1]);

        // the collar: mint and "Awake" while watching; amber when the pup is reading the game late, red when the PC's
        // memory is nearly full (2.34.29)
        boolean on = active.getAsBoolean();
        Health hl = on ? Health.now() : null;
        Health.Level lv = hl == null ? Health.Level.OK : hl.level;
        Rectangle c = collar();
        Color soft = !on ? Pixel.LAV_SOFT : lv == Health.Level.MEMORY ? Theme.c(0xFCE1E7) : lv == Health.Level.BEHIND ? Theme.c(0xFCF0D6) : Pixel.MINT_SOFT;
        Color ink = lv == Health.Level.MEMORY ? Theme.c(0xC2364F) : lv == Health.Level.BEHIND ? Theme.c(0xA66F0C) : Pixel.MINT_INK;
        g.setColor(soft);
        g.fill(Pixel.round(c.x, c.y, c.width, c.height, 18));
        if (on && lv != Health.Level.OK) {
            g.setColor(ink);
            g.setStroke(new BasicStroke(2f));
            g.draw(Pixel.round(c.x + 1, c.y + 1, c.width - 2, c.height - 2, 17));
        }
        Color dot = !on ? Theme.c(0xCFC4DD) : lv == Health.Level.MEMORY ? Theme.c(0xD6455F) : lv == Health.Level.BEHIND ? Theme.c(0xC98A14) : Pixel.GREEN;
        boolean words = c.height >= 50;
        double cx = c.x + c.width / 2.0, cy = words ? c.y + 20 : c.y + c.height / 2.0;
        g.setColor(Pixel.SHEET);
        g.fill(new Ellipse2D.Double(cx - 10, cy - 10, 20, 20));
        if (on) {
            g.setColor(new Color(dot.getRed(), dot.getGreen(), dot.getBlue(), 90));
            g.fill(new Ellipse2D.Double(cx - 8, cy - 8, 16, 16));
        }
        g.setColor(dot);
        g.fill(new Ellipse2D.Double(cx - 5, cy - 5, 10, 10));
        if (words) {
            g.setFont(Cute.heavy(12));
            g.setColor(on ? ink : Pixel.MUTED);
            String t = fit(g, !on ? "Asleep" : lv == Health.Level.OK ? "Awake" : hl.shortText(), c.width - 8);
            g.drawString(t, (int) (cx - g.getFontMetrics().stringWidth(t) / 2.0), c.y + c.height - 9);
        }
        g.dispose();
    }

    private static String fit(Graphics2D g, String s, int w) {
        if (s == null) return "";
        FontMetrics fm = g.getFontMetrics();
        if (fm.stringWidth(s) <= w) return s;
        while (s.length() > 1 && fm.stringWidth(s + "…") > w) s = s.substring(0, s.length() - 1);
        return s + "…";
    }

    private void drawItem(Graphics2D g, Rectangle r, String label, int index, boolean on, boolean over, int unread, int itemH) {
        double rad = Theme.MIDNIGHT ? 10 : Math.min(22, r.height / 2.0);
        if (on && Theme.MIDNIGHT) { // a quiet raised tile, the icon and words in white
            g.setColor(new Color(255, 255, 255, 18));
            g.fill(Pixel.round(r.x, r.y, r.width, r.height - 4, rad));
        } else if (over && Theme.MIDNIGHT) {
            g.setColor(new Color(255, 255, 255, 9));
            g.fill(Pixel.round(r.x, r.y, r.width, r.height - 4, rad));
        } else if (on && Theme.GLASS) { // the Glass look: a white tile that lifts off, with the icon in pink
            Pixel.shadow(g, r.x, r.y, r.width, r.height - 4, rad);
            g.setColor(Theme.DARK ? new Color(255, 255, 255, 34) : Color.WHITE);
            g.fill(Pixel.round(r.x, r.y, r.width, r.height - 4, rad));
        } else if (on) { // a lavender pillow on a darker ledge
            g.setColor(Pixel.PRIMARY_DEEP);
            g.fill(Pixel.round(r.x, r.y + 4, r.width, r.height - 4, rad));
            g.setPaint(new GradientPaint(0, r.y, Pixel.PRIMARY_LIGHT, 0, r.y + r.height, Pixel.PRIMARY));
            g.fill(Pixel.round(r.x, r.y, r.width, r.height - 4, rad));
        } else if (over) {
            g.setColor(Pixel.PRIMARY_SOFT);
            g.fill(Pixel.round(r.x, r.y, r.width, r.height - 4, rad));
        }
        Color ic = on ? (Theme.GLASS ? Pixel.PRIMARY : Color.WHITE) : Pixel.MUTED;
        String name = index == -1 ? "settings" : label.toLowerCase(java.util.Locale.ROOT);
        boolean words = !compact && itemH >= 48;
        int is = 20, ih = r.height - 4;
        if (words) {
            g.setFont(Cute.heavy(12.5f));
            FontMetrics fm = g.getFontMetrics();
            int total = is + 5 + fm.getAscent();
            int top = r.y + (ih - total) / 2;
            icon(g, name, r.x + (r.width - is) / 2, top, ic, is);
            g.setColor(on ? (Theme.GLASS ? Pixel.PRIMARY : Color.WHITE) : Pixel.MUTED);
            String t = fit(g, label, r.width - 6);
            g.drawString(t, r.x + (r.width - fm.stringWidth(t)) / 2, top + is + 5 + fm.getAscent() - 2);
        } else {
            icon(g, name, r.x + (r.width - is) / 2, r.y + (ih - is) / 2, ic, is);
        }
        if (unread > 0) { // a pink count on the corner
            String n = unread >= 99 ? "99" : String.valueOf(unread);
            g.setFont(Cute.font(Font.BOLD, 10.5f));
            FontMetrics f2 = g.getFontMetrics();
            int bw = Math.max(18, f2.stringWidth(n) + 9), bh = 18;
            int bx = r.x + r.width / 2 + 4, byy = r.y + (words ? 2 : -2);
            g.setColor(Pixel.SHEET);
            g.fill(Pixel.round(bx - 2, byy - 2, bw + 4, bh + 4, (bh + 4) / 2.0));
            g.setColor(Pixel.PINK);
            g.fill(Pixel.round(bx, byy, bw, bh, bh / 2.0));
            g.setColor(Color.WHITE);
            g.drawString(n, bx + (bw - f2.stringWidth(n)) / 2, byy + (bh - f2.getHeight()) / 2 + f2.getAscent());
        }
    }

    /** An icon at any size (drawn on the 16 by 16 grid and scaled). */
    static void icon(Graphics2D g0, String name, int x, int y, Color c, int size) {
        Graphics2D g = (Graphics2D) g0.create();
        g.translate(x, y);
        g.scale(size / 16.0, size / 16.0);
        icon(g, name, 0, 0, c);
        g.dispose();
    }

    /** Little line icons, 16 by 16, drawn so they look the same everywhere (no emoji fonts needed). */
    static void icon(Graphics2D g0, String name, int x, int y, Color c) {
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        g.translate(x, y);
        g.setColor(c);
        g.setStroke(new BasicStroke(1.8f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
        Path2D.Double p = new Path2D.Double();
        switch (name) {
            case "home":
                p.moveTo(1.5, 8);
                p.lineTo(8, 2);
                p.lineTo(14.5, 8);
                p.moveTo(3.5, 6.5);
                p.lineTo(3.5, 14.5);
                p.lineTo(12.5, 14.5);
                p.lineTo(12.5, 6.5);
                g.draw(p);
                g.draw(Pixel.round(6.5, 10, 3, 4.5, 1));
                break;
            case "loot":
            case "gift": // a little present
                g.draw(Pixel.round(2, 6.5, 12, 8, 2));
                g.fill(Pixel.round(1.2, 4, 13.6, 3.6, 1.5));
                g.draw(new java.awt.geom.Line2D.Double(8, 4, 8, 14.5));
                p.moveTo(8, 4);
                p.curveTo(6, 0.5, 2.5, 2, 5, 4);
                p.moveTo(8, 4);
                p.curveTo(10, 0.5, 13.5, 2, 11, 4);
                g.draw(p);
                break;
            case "spark": // a sparkle
                p.moveTo(8, 1);
                p.quadTo(8.6, 7.4, 15, 8);
                p.quadTo(8.6, 8.6, 8, 15);
                p.quadTo(7.4, 8.6, 1, 8);
                p.quadTo(7.4, 7.4, 8, 1);
                g.fill(p);
                break;
            case "fights": // crossed swords
                p.moveTo(2, 2);
                p.lineTo(12, 12);
                p.moveTo(14, 2);
                p.lineTo(4, 12);
                p.moveTo(10, 14);
                p.lineTo(14, 10);
                p.moveTo(2, 10);
                p.lineTo(6, 14);
                g.draw(p);
                break;
            case "me":
            case "dog": { // a puppy face with floppy ears
                g.fill(new Ellipse2D.Double(3, 3, 10, 10.5));
                g.fill(Pixel.round(0.5, 2.5, 4.5, 8, 2.2));
                g.fill(Pixel.round(11, 2.5, 4.5, 8, 2.2));
                Color hole = Pixel.SHEET;
                if (c.equals(Color.WHITE)) hole = Pixel.PRIMARY;
                g.setColor(hole);
                g.fill(new Ellipse2D.Double(5.4, 6.5, 1.8, 1.8));
                g.fill(new Ellipse2D.Double(8.8, 6.5, 1.8, 1.8));
                g.fill(new Ellipse2D.Double(6.8, 9.4, 2.4, 1.7));
                break;
            }
            case "smile": // a smiley
                g.draw(new Ellipse2D.Double(1.5, 1.5, 13, 13));
                g.fill(new Ellipse2D.Double(5, 5.5, 2, 2));
                g.fill(new Ellipse2D.Double(9, 5.5, 2, 2));
                p.moveTo(5, 10);
                p.quadTo(8, 12.8, 11, 10);
                g.draw(p);
                break;
            case "chat": // a speech bubble
                p.moveTo(3, 2.5);
                p.lineTo(13, 2.5);
                p.quadTo(14.5, 2.5, 14.5, 4);
                p.lineTo(14.5, 10);
                p.quadTo(14.5, 11.5, 13, 11.5);
                p.lineTo(7, 11.5);
                p.lineTo(4, 14.5);
                p.lineTo(4, 11.5);
                p.lineTo(3, 11.5);
                p.quadTo(1.5, 11.5, 1.5, 10);
                p.lineTo(1.5, 4);
                p.quadTo(1.5, 2.5, 3, 2.5);
                g.draw(p);
                break;
            case "alerts": // a bell (2.34.63)
                p.moveTo(3, 12);
                p.lineTo(13, 12);
                p.quadTo(11.6, 10.4, 11.6, 7.4);
                p.quadTo(11.6, 3.2, 8, 3.2);
                p.quadTo(4.4, 3.2, 4.4, 7.4);
                p.quadTo(4.4, 10.4, 3, 12);
                p.closePath();
                g.draw(p);
                g.fill(new Ellipse2D.Double(6.6, 12.4, 2.8, 2.6));
                g.fill(new Ellipse2D.Double(7.1, 1.2, 1.8, 1.8));
                break;
            case "upe": // a star
                for (int i = 0; i < 10; i++) {
                    double a = -Math.PI / 2 + i * Math.PI / 5, rr = i % 2 == 0 ? 7.5 : 3.2;
                    double px = 8 + Math.cos(a) * rr, py = 8.5 + Math.sin(a) * rr;
                    if (i == 0) p.moveTo(px, py);
                    else p.lineTo(px, py);
                }
                p.closePath();
                g.fill(p);
                break;
            case "settings":
            case "bone": // a dog bone
                g.fill(Pixel.round(4, 6, 8, 4, 1));
                g.fill(new Ellipse2D.Double(1, 3.4, 4.6, 4.6));
                g.fill(new Ellipse2D.Double(1, 8, 4.6, 4.6));
                g.fill(new Ellipse2D.Double(10.4, 3.4, 4.6, 4.6));
                g.fill(new Ellipse2D.Double(10.4, 8, 4.6, 4.6));
                break;
            case "paw":
                Pixel.paw(g, 8, 9.5, 15);
                break;
            case "heart":
                p.moveTo(8, 14);
                p.curveTo(1, 9, 0.5, 4.5, 3.5, 2.8);
                p.curveTo(5.5, 1.8, 7.3, 3, 8, 4.6);
                p.curveTo(8.7, 3, 10.5, 1.8, 12.5, 2.8);
                p.curveTo(15.5, 4.5, 15, 9, 8, 14);
                g.fill(p);
                break;
            case "sword":
                p.moveTo(13.5, 2.5);
                p.lineTo(5.5, 10.5);
                p.moveTo(3.5, 8.5);
                p.lineTo(7.5, 12.5);
                p.moveTo(2, 14);
                p.lineTo(4.5, 11.5);
                g.draw(p);
                break;
            case "cog": // a cog
                g.setStroke(new BasicStroke(2.4f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
                for (int i = 0; i < 8; i++) {
                    double a = i * Math.PI / 4;
                    g.draw(new java.awt.geom.Line2D.Double(8 + Math.cos(a) * 5, 8 + Math.sin(a) * 5, 8 + Math.cos(a) * 7, 8 + Math.sin(a) * 7));
                }
                g.setStroke(new BasicStroke(1.8f));
                g.draw(new Ellipse2D.Double(3.5, 3.5, 9, 9));
                g.fill(new Ellipse2D.Double(6.5, 6.5, 3, 3));
                break;
            case "search":
                g.draw(new Ellipse2D.Double(1.5, 1.5, 10, 10));
                g.draw(new java.awt.geom.Line2D.Double(10, 10, 14.5, 14.5));
                break;
            default:
                g.fill(new Ellipse2D.Double(4, 4, 8, 8));
        }
        g.dispose();
    }
}
