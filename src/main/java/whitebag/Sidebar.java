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
    static final int W = 212;
    private static final int PAD = 14, ITEM_H = 40, ITEM_GAP = 4, BRAND_H = 74;

    private final Pixel.Tabs tabs;
    private final String[] labels;
    private final Supplier<BufferedImage> pup;
    private final Supplier<String> statusTitle, statusDetail;
    private final BooleanSupplier active, onSettings;
    private final Runnable openSettings, openHome;
    private int hover = -2; // tab index, -1 for Settings, -2 for nothing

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
            BooleanSupplier active, BooleanSupplier onSettings, Runnable openSettings, Runnable openHome) {
        this.tabs = tabs;
        this.labels = labels;
        this.pup = pup;
        this.statusTitle = statusTitle;
        this.statusDetail = statusDetail;
        this.active = active;
        this.onSettings = onSettings;
        this.openSettings = openSettings;
        this.openHome = openHome;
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
                    setCursor(h >= -1 ? Cursor.getPredefinedCursor(Cursor.HAND_CURSOR) : Cursor.getDefaultCursor());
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
    static final int W_COMPACT = 72;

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

    private static final int CARD_H = 60, BOTTOM = 18;

    /** Where everything goes for the height there is: {top of the nav, item height, show the status card}. */
    private int[] plan() {
        int h = getHeight(), n = labels.length;
        int top = (h < 470 ? 16 + 50 : 22 + BRAND_H);
        boolean card = !compact;
        int reserve = BOTTOM + 10 + (card ? CARD_H + 10 : 44 + 8);
        int itemH = ITEM_H;
        if (top + (n + 1) * (ITEM_H + ITEM_GAP) + reserve > h) {
            if (card) { // the status card goes first
                card = false;
                reserve = BOTTOM + 10;
            }
            itemH = Math.max(28, Math.min(ITEM_H, (h - top - reserve) / (n + 1) - ITEM_GAP));
        }
        return new int[]{top, itemH, card ? 1 : 0};
    }

    private Rectangle item(int i) {
        int[] p = plan();
        int x = compact ? 12 : PAD, w = compact ? W_COMPACT - 24 : W - 2 * PAD;
        return new Rectangle(x, p[0] + i * (p[1] + ITEM_GAP), w, p[1]);
    }

    private Rectangle settingsItem() {
        int[] p = plan();
        Rectangle last = item(labels.length - 1);
        int below = BOTTOM + (p[2] == 1 ? CARD_H + 10 : compact && getHeight() >= p[0] + (labels.length + 1) * (p[1] + ITEM_GAP) + BOTTOM + 52 ? 52 : 0);
        int y = Math.max(last.y + last.height + 8, getHeight() - below - p[1]);
        return new Rectangle(last.x, y, last.width, p[1]);
    }

    /** The small status light under Settings on the icons-only strip (null if there's no room). */
    private Rectangle compactStatus() {
        if (!compact) return null;
        Rectangle s = settingsItem();
        int y = getHeight() - BOTTOM - 44;
        return y >= s.y + s.height + 8 ? new Rectangle(12, y, W_COMPACT - 24, 44) : null;
    }

    private int hit(Point p) {
        for (int i = 0; i < labels.length; i++) if (item(i).contains(p)) return i;
        if (settingsItem().contains(p)) return -1;
        Rectangle st = compactStatus();
        if (st != null && st.contains(p)) return -3;
        return -2;
    }

    @Override
    public String getToolTipText(MouseEvent e) {
        int h = hit(e.getPoint());
        if (h == -3) return statusTitle.get() + ": " + statusDetail.get();
        if (!compact) return null;
        return h >= 0 ? labels[h] : h == -1 ? "Settings" : null;
    }

    @Override
    protected void paintComponent(Graphics g0) {
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        g.setColor(getBackground());
        g.fillRect(0, 0, getWidth(), getHeight());
        g.setColor(Pixel.LINE);
        g.fillRect(getWidth() - 1, 0, 1, getHeight());
        int[] plan = plan();
        boolean small = getHeight() < 470;

        // brand: the pup in a white tile, the name and the version
        int tile = small ? 40 : 48;
        int bx = compact ? (W_COMPACT - tile) / 2 : PAD + 8, by = small ? 14 : 22;
        g.setColor(Pixel.SHEET);
        g.fill(Pixel.round(bx, by, tile, tile, 12));
        BufferedImage pic = pup.get();
        if (pic != null) {
            double s = (tile - 6.0) / Math.max(pic.getWidth(), pic.getHeight());
            if (s >= 2) s = Math.floor(s); // whole pixels when there's room
            int pw = (int) Math.round(pic.getWidth() * s), ph = (int) Math.round(pic.getHeight() * s);
            Graphics2D p = (Graphics2D) g.create();
            p.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_NEAREST_NEIGHBOR);
            p.drawImage(pic, bx + (tile - pw) / 2, by + (tile - ph) / 2 + 1, pw, ph, null);
            p.dispose();
        }
        if (!compact) {
            g.setColor(Pixel.INK);
            g.setFont(Cute.heavy(15));
            if (small) {
                g.drawString("White Bag Puppy", bx + tile + 10, by + tile / 2 + 5);
            } else {
                g.drawString("White Bag", bx + 60, by + 17);
                g.drawString("Puppy", bx + 60, by + 35);
                g.setFont(Cute.font(Font.PLAIN, 11));
                g.setColor(Pixel.MUTED);
                g.drawString("v" + UpdateCheck.VERSION, bx + 60, by + 50);
            }
        }

        int[] unread = tabs.unread();
        boolean settingsOn = onSettings.getAsBoolean();
        for (int i = 0; i < labels.length; i++) {
            boolean on = i == tabs.selected() && !(i == 0 && settingsOn);
            drawItem(g, item(i), labels[i], i, on, hover == i, i < unread.length ? unread[i] : 0);
        }
        drawItem(g, settingsItem(), "Settings", -1, settingsOn, hover == -1, 0);

        boolean on = active.getAsBoolean();
        Color dot = on ? Pixel.GREEN : Theme.c(0xCFC4DD);
        Rectangle cs = compactStatus();
        if (cs != null) { // icons only: just the light, in a little white tile
            g.setColor(Pixel.SHEET);
            g.fill(Pixel.round(cs.x, cs.y, cs.width, cs.height, 12));
            double cx = cs.x + cs.width / 2.0, cy = cs.y + cs.height / 2.0;
            if (on) {
                g.setColor(new Color(dot.getRed(), dot.getGreen(), dot.getBlue(), 50));
                g.fill(new Ellipse2D.Double(cx - 8, cy - 8, 16, 16));
            }
            g.setColor(dot);
            g.fill(new Ellipse2D.Double(cx - 4, cy - 4, 8, 8));
        }
        if (plan[2] == 1) {
            // what the pup is doing
            int cy = getHeight() - BOTTOM - CARD_H, cw = W - 2 * PAD;
            Pixel.shadow(g, PAD, cy, cw, CARD_H, 14);
            g.setColor(Pixel.SHEET);
            g.fill(Pixel.round(PAD, cy, cw, CARD_H, 14));
            if (on) {
                g.setColor(new Color(dot.getRed(), dot.getGreen(), dot.getBlue(), 50));
                g.fill(new Ellipse2D.Double(PAD + 10, cy + 13, 16, 16));
            }
            g.setColor(dot);
            g.fill(new Ellipse2D.Double(PAD + 14, cy + 17, 8, 8));
            g.setColor(Pixel.INK);
            g.setFont(Cute.font(Font.BOLD, 13));
            g.drawString(fit(g, statusTitle.get(), cw - 44), PAD + 32, cy + 26);
            g.setColor(Pixel.MUTED);
            g.setFont(Cute.font(Font.PLAIN, 11.5f));
            g.drawString(fit(g, statusDetail.get(), cw - 24), PAD + 12, cy + 46);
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

    private void drawItem(Graphics2D g, Rectangle r, String label, int index, boolean on, boolean over, int unread) {
        if (on || over) {
            if (on) Pixel.shadow(g, r.x, r.y, r.width, r.height, 12);
            g.setColor(on ? Pixel.SHEET : Theme.c(0xE9DFF7));
            g.fill(Pixel.round(r.x, r.y, r.width, r.height, 12));
        }
        Color ic = on ? Pixel.PINK : Pixel.MUTED;
        String name = index == -1 ? "settings" : label.toLowerCase(java.util.Locale.ROOT);
        if (compact) {
            icon(g, name, r.x + (r.width - 16) / 2, r.y + r.height / 2 - 8, ic);
            if (unread > 0) { // a small pink count in the corner
                String n = unread >= 99 ? "99" : String.valueOf(unread);
                g.setFont(Cute.font(Font.BOLD, 9.5f));
                FontMetrics f2 = g.getFontMetrics();
                int bw = Math.max(15, f2.stringWidth(n) + 8), bh = 15, bx = r.x + r.width - bw + 3, byy = r.y - 3;
                g.setColor(Pixel.PINK);
                g.fill(Pixel.round(bx, byy, bw, bh, bh / 2.0));
                g.setColor(Color.WHITE);
                g.drawString(n, bx + (bw - f2.stringWidth(n)) / 2, byy + (bh - f2.getHeight()) / 2 + f2.getAscent());
            }
            return;
        }
        icon(g, name, r.x + 14, r.y + r.height / 2 - 8, ic);
        g.setColor(on ? Pixel.INK : Pixel.MUTED);
        g.setFont(Cute.font(Font.BOLD, 14));
        FontMetrics fm = g.getFontMetrics();
        g.drawString(label, r.x + 44, r.y + (r.height - fm.getHeight()) / 2 + fm.getAscent());
        if (unread > 0) {
            String n = unread >= 99 ? "99" : String.valueOf(unread);
            g.setFont(Cute.font(Font.BOLD, 11));
            FontMetrics f2 = g.getFontMetrics();
            int bw = Math.max(20, f2.stringWidth(n) + 12), bh = 18, bx = r.x + r.width - bw - 10, byy = r.y + (r.height - bh) / 2;
            g.setColor(Pixel.PINK);
            g.fill(Pixel.round(bx, byy, bw, bh, bh / 2.0));
            g.setColor(Color.WHITE);
            g.drawString(n, bx + (bw - f2.stringWidth(n)) / 2, byy + (bh - f2.getHeight()) / 2 + f2.getAscent());
        }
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
            case "loot": // a sparkle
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
            case "me": // a smiley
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
            case "settings": // a cog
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
