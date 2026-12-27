package whitebag;

import javax.swing.*;
import javax.swing.border.CompoundBorder;
import javax.swing.border.EmptyBorder;
import javax.swing.border.LineBorder;
import java.awt.*;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.util.Properties;

/**
 * The mini UPE window: a small always-on-top box with your contest total and the last item that scored. Drag it
 * anywhere (it remembers where); the × hides it. Turned on and off on the UPE tab ("upe.mini").
 */
final class UpeMini {
    private final Contest contest;
    private final Properties settings;
    private final Runnable save;
    /** Called when the × hides it, so the UPE tab's switch can follow. */
    Runnable onClosed = () -> { };

    private JWindow window;
    private JLabel who, total, last;
    private Timer tick;
    private Timer hoverTick;
    private Timer fadeTick;
    private long fadeStartedAt;
    private static final long FADE_DURATION_MS = 450;
    private Point grab;
    private JPanel fullBox, edgeTab;
    private int lastTotal = -1;
    private long visibleUntil;
    private static final String MODE_ALWAYS = "always";
    private static final String MODE_TIMED = "timed";
    private static final String MODE_HOVER = "hover";

    String displayMode() {
        String mode = settings.getProperty("upe.mini.display", MODE_ALWAYS);
        return MODE_TIMED.equals(mode) || MODE_HOVER.equals(mode) ? mode : MODE_ALWAYS;
    }

    int displaySeconds() {
        try { return Math.max(1, Math.min(60, Integer.parseInt(settings.getProperty("upe.mini.seconds", "5")))); }
        catch (NumberFormatException ignored) { return 5; }
    }

    void setDisplayMode(String mode) {
        if (!MODE_TIMED.equals(mode) && !MODE_HOVER.equals(mode)) mode = MODE_ALWAYS;
        settings.setProperty("upe.mini.display", mode);
        save.run();
        SwingUtilities.invokeLater(this::applyDisplayMode);
    }

    void setDisplaySeconds(int seconds) {
        settings.setProperty("upe.mini.seconds", String.valueOf(Math.max(1, Math.min(60, seconds))));
        save.run();
    }

    UpeMini(Contest contest, Properties settings, Runnable save) {
        this.contest = contest;
        this.settings = settings;
        this.save = save;
    }

    boolean isOn() {
        return "true".equals(settings.getProperty("upe.mini"));
    }

    /** Shows or hides it, and remembers which. */
    void setOn(boolean on) {
        settings.setProperty("upe.mini", String.valueOf(on));
        save.run();
        SwingUtilities.invokeLater(() -> {
            if (on) show();
            else hide();
        });
    }

    /** At start-up: shows it if it was on last time. */
    void start() {
        if (isOn()) SwingUtilities.invokeLater(this::show);
    }

    private void show() {
        if (window == null) build();
        refresh();
        if (tick == null) {
            tick = new Timer(500, e -> refresh());
            tick.start();
        }
        applyDisplayMode();
        applyOpacity();
    }

    /** Saves and applies the mini window's translucent look. */
    void setTransparent(boolean transparent) {
        settings.setProperty("upe.mini.transparent", String.valueOf(transparent));
        save.run();
        SwingUtilities.invokeLater(this::applyOpacity);
    }

    boolean isTransparent() {
        return "true".equals(settings.getProperty("upe.mini.transparent"));
    }

    private float baseOpacity() {
        return isTransparent() ? 0.72f : 1.0f;
    }

    private void applyOpacity() {
        if (window == null || !window.isDisplayable()) return;
        try {
            window.setOpacity(baseOpacity());
        } catch (UnsupportedOperationException | IllegalComponentStateException ignored) {
            // Some graphics systems do not support translucent windows.
        }
    }

    /** The user-selected text colour for all three lines in the mini UPE box. */
    Color fontColor() {
        try {
            return Color.decode(settings.getProperty("upe.mini.fontColor", "#F4EEFB"));
        } catch (NumberFormatException ignored) {
            return new Color(0xF4, 0xEE, 0xFB);
        }
    }

    void setFontColor(Color color) {
        if (color == null) return;
        settings.setProperty("upe.mini.fontColor", String.format(java.util.Locale.ROOT, "#%06X", color.getRGB() & 0xFFFFFF));
        save.run();
        SwingUtilities.invokeLater(this::applyFontColor);
    }

    private void applyFontColor() {
        if (who == null) return;
        Color color = fontColor();
        who.setForeground(color);
        total.setForeground(color);
        last.setForeground(color);
    }

    private void hide() {
        if (tick != null) {
            tick.stop();
            tick = null;
        }
        if (hoverTick != null) { hoverTick.stop(); hoverTick = null; }
        stopFade();
        if (window != null) window.setVisible(false);
    }

    private void applyDisplayMode() {
        if (window == null) return;
        String mode = displayMode();
        if (MODE_HOVER.equals(mode)) {
            showEdgeTab();
            return;
        }
        if (MODE_TIMED.equals(mode)) {
            // Give the overlay a short initial appearance when enabled or the app starts.
            // After that first display, refresh() only brings it back for new points.
            if (visibleUntil <= 0) visibleUntil = System.currentTimeMillis() + displaySeconds() * 1000L;
            if (hoverTick != null) { hoverTick.stop(); hoverTick = null; }
            fullBoxBack();   // coming from Auto-hide it was the thin edge tab: the pop-up is the whole box
            applyOpacity();
            window.setVisible(visibleUntil > System.currentTimeMillis());
            return;
        }
        if (hoverTick != null) { hoverTick.stop(); hoverTick = null; }
        window.setContentPane(fullBox);
        window.setSize(260, 92);
        window.setVisible(true);
    }

    /** The whole box again (from the edge tab), keeping its right edge where the tab was. */
    private void fullBoxBack() {
        if (window == null || fullBox == null || window.getWidth() == 260) return;
        window.setContentPane(fullBox);
        window.setLocation(window.getX() - 242, window.getY());
        window.setSize(260, 92);
    }

    /** New points: shows the whole box for a few seconds (Timed, and Auto-hide too, which then tucks back). */
    private void popOut() {
        stopFade();
        visibleUntil = System.currentTimeMillis() + displaySeconds() * 1000L;
        fullBoxBack();
        applyOpacity();
        window.setVisible(true);
    }

    private void showEdgeTab() {
        if (edgeTab == null) return;
        if (window.getWidth() == 260) window.setLocation(window.getX() + 242, window.getY());
        window.setContentPane(edgeTab);
        window.setSize(18, 92);
        window.setVisible(true);
        if (hoverTick == null) {
            hoverTick = new Timer(180, e -> {
                if (!MODE_HOVER.equals(displayMode()) || window == null) return;
                PointerInfo pointer = MouseInfo.getPointerInfo();
                if (pointer == null) return;
                Point p = pointer.getLocation();
                Rectangle bounds = window.getBounds();
                boolean poppedOut = visibleUntil > System.currentTimeMillis();
                if (bounds.contains(p) || poppedOut) {
                    if (window.getWidth() != 260) {
                        window.setContentPane(fullBox);
                        window.setSize(260, 92);
                        window.setLocation(bounds.x - 242, bounds.y);
                    }
                } else if (window.getWidth() != 18) {
                    window.setLocation(window.getX() + 242, window.getY());
                    window.setContentPane(edgeTab);
                    window.setSize(18, 92);
                }
            });
            hoverTick.start();
        }
    }

    private void build() {
        window = new JWindow();
        window.setAlwaysOnTop(true);
        window.setFocusableWindowState(false);
        JPanel box = new JPanel(new BorderLayout(0, 2));
        // Match the mini overlay's dark plum glass card, rather than the old pastel UPE card.
        box.setBackground(new Color(0x24, 0x1D, 0x2E, 242));
        box.setBorder(new CompoundBorder(new LineBorder(new Color(255, 255, 255, 34), 1),
                new EmptyBorder(6, 10, 8, 8)));
        JPanel top = new JPanel(new BorderLayout(8, 0));
        top.setOpaque(false);
        who = label(Font.BOLD, 12, new Color(0xFF, 0x8F, 0xC0));
        JLabel close = label(Font.BOLD, 13, new Color(0xF4, 0xEE, 0xFB));
        close.setText("×");
        close.setToolTipText("Hide (turn it back on in the UPE tab)");
        close.setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
        close.addMouseListener(new MouseAdapter() {
            @Override
            public void mouseClicked(MouseEvent e) {
                setOn(false);
                onClosed.run();
            }
        });
        top.add(who, BorderLayout.CENTER);
        top.add(close, BorderLayout.EAST);
        total = label(Font.BOLD, 20, new Color(0xF4, 0xEE, 0xFB));
        last = label(Font.PLAIN, 12, new Color(0xB4, 0xA9, 0xC6));
        applyFontColor();
        box.add(top, BorderLayout.NORTH);
        box.add(total, BorderLayout.CENTER);
        box.add(last, BorderLayout.SOUTH);
        // drag anywhere to move it
        MouseAdapter drag = new MouseAdapter() {
            @Override
            public void mousePressed(MouseEvent e) {
                grab = e.getPoint();
            }

            @Override
            public void mouseDragged(MouseEvent e) {
                if (grab == null) return;
                Point p = e.getLocationOnScreen();
                window.setLocation(p.x - grab.x, p.y - grab.y);
            }

            @Override
            public void mouseReleased(MouseEvent e) {
                grab = null;
                settings.setProperty("upe.mini.x", String.valueOf(window.getX()));
                settings.setProperty("upe.mini.y", String.valueOf(window.getY()));
                save.run();
            }
        };
        box.addMouseListener(drag);
        box.addMouseMotionListener(drag);
        fullBox = box;
        edgeTab = new JPanel(new GridBagLayout());
        edgeTab.setBackground(new Color(0x24, 0x1D, 0x2E, 242));
        edgeTab.setBorder(new LineBorder(new Color(255, 255, 255, 55), 1));
        JLabel edgeLabel = label(Font.BOLD, 11, new Color(0xFF, 0x8F, 0xC0));
        edgeLabel.setText("‹");
        edgeTab.add(edgeLabel);
        window.setContentPane(fullBox);
        window.setSize(260, 92);
        try {
            int x = Integer.parseInt(settings.getProperty("upe.mini.x", "")), y = Integer.parseInt(settings.getProperty("upe.mini.y", ""));
            if (onScreen(x, y)) window.setLocation(x, y);
            else window.setLocationRelativeTo(null);
        } catch (NumberFormatException e) {
            Rectangle s = GraphicsEnvironment.getLocalGraphicsEnvironment().getMaximumWindowBounds();
            window.setLocation(s.x + s.width - 290, s.y + 40);
        }
    }

    private static boolean onScreen(int x, int y) {
        for (GraphicsDevice d : GraphicsEnvironment.getLocalGraphicsEnvironment().getScreenDevices())
            if (d.getDefaultConfiguration().getBounds().contains(x + 20, y + 20)) return true;
        return false;
    }

    private static JLabel label(int style, float size, Color c) {
        JLabel l = new JLabel(" ");
        l.setFont(Cute.font(style, size));
        l.setForeground(c);
        return l;
    }

    /** What the box shows right now. */
    String[] text() {
        if (!contest.on()) return new String[]{"UPE contest", "off", "tick Contest mode on the UPE tab"};
        if (contest.charId() < 0) {
            String died = settings.getProperty("contest.diedTo");
            return died != null
                    ? new String[]{"UPE  ·  RIP" + (died.isEmpty() ? "" : " to " + died), contest.total() + " points", "pick your next character on the UPE tab"}
                    : new String[]{"UPE contest", "no character yet", "pick one on the UPE tab"};
        }
        String l = contest.last;
        return new String[]{"UPE  ·  " + contest.who(), contest.total() + (contest.total() == 1 ? " point" : " points"),
                l == null || l.isEmpty() ? "nothing scored yet" : "last: " + l};
    }

    private void stopFade() {
        if (fadeTick != null) {
            fadeTick.stop();
            fadeTick = null;
        }
        fadeStartedAt = 0;
    }

    /** Softly fades the timed overlay before making it fully invisible. */
    private void startFade() {
        if (fadeTick != null || window == null || !window.isVisible()) return;
        visibleUntil = 0;
        fadeStartedAt = System.currentTimeMillis();
        fadeTick = new Timer(30, e -> {
            long elapsed = System.currentTimeMillis() - fadeStartedAt;
            float remaining = Math.max(0f, 1f - (float) elapsed / FADE_DURATION_MS);
            try {
                window.setOpacity(baseOpacity() * remaining);
            } catch (UnsupportedOperationException | IllegalComponentStateException ignored) {
                // Still complete the hide if this platform cannot animate window opacity.
            }
            if (remaining <= 0f) {
                stopFade();
                window.setVisible(false);
                applyOpacity();
            }
        });
        fadeTick.start();
    }

    private void refresh() {
        if (window == null) return;
        String[] t = text();
        // the pup's own count goes up the moment a drop scores; Biscuit's only after she's read the post (often after
        // the dungeon), so a pop-up waits for neither: whichever rises first brings it out
        int now = Math.max(contest.total(), contest.shownTotal());
        String mode = displayMode();
        if (lastTotal < 0) lastTotal = now;
        else if (now > lastTotal && (MODE_TIMED.equals(mode) || MODE_HOVER.equals(mode))) popOut();
        lastTotal = now;
        if (MODE_TIMED.equals(mode) && visibleUntil > 0 && System.currentTimeMillis() >= visibleUntil) {
            startFade();
        }
        if (MODE_HOVER.equals(mode) && visibleUntil > 0 && System.currentTimeMillis() >= visibleUntil) visibleUntil = 0;   // tucks back
        who.setText(t[0]);
        total.setText(t[1]);
        last.setText(t[2]);
    }
}
