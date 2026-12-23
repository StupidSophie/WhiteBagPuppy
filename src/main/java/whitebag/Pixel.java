package whitebag;

import javax.swing.*;
import javax.swing.border.AbstractBorder;
import javax.swing.border.EmptyBorder;
import javax.swing.plaf.basic.BasicScrollBarUI;
import java.awt.*;
import java.awt.event.FocusAdapter;
import java.awt.event.FocusEvent;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.geom.Path2D;
import java.awt.image.BufferedImage;
import java.util.HashMap;
import java.util.Map;

/**
 * The window's look: pixel-stepped frames like the game's own UI, a hand-made lowercase pixel font
 * for titles, and a few widgets built from them.
 * <p>
 * Rule of thumb used throughout: an ink outline with a hard offset shadow means "you can press this";
 * containers get a quiet light frame and no shadow.
 */
final class Pixel {
    private Pixel() {
    }

    // ------------------------------------------------------------------ palette

    // the Plushie look (2.32): lavender, mint and peach on a soft lilac page
    static final Color PAGE = Theme.c(0xF3EFFF);
    /** The sidebar down the left (a white rounded panel floating on the page). */
    static final Color SIDE = Theme.WHITE;
    static final Color SHEET = Theme.WHITE;
    static final Color INK = Theme.c(0x33294A);
    static final Color MUTED = Theme.c(0x7C7196); // soft plum: quiet, but still reads over a background picture
    static final Color LINE = Theme.c(0xEEE8FB);
    /** Soft lilac fill for tiles, quiet chips and boxes you type in. */
    static final Color LAV_SOFT = Theme.c(0xF7F4FF);
    /** Floppy ears, other players' bars. */
    static final Color LAV = Theme.c(0xD9CCFF);
    /** Mint: switches that are on, the "watching" light. */
    static final Color GREEN = Theme.c(0x7AD9B4);
    static final Color MINT_SOFT = Theme.c(0xDCF6EA);
    static final Color MINT_INK = Theme.c(0x2A8F66);
    static final Color PEACH = Theme.c(0xFFB49A);
    static final Color PEACH_SOFT = Theme.c(0xFFE8DF);
    static final Color PEACH_INK = Theme.c(0xC46A46);
    static final Color TAB_OFF = Theme.c(0xDCD2EA);
    static final Color PINK = Theme.c(0xFF8CBF);
    static final Color PINK_SOFT = Theme.c(0xFFE4F0);
    static final Color PINK_INK = Theme.c(0xC2487E);
    /** The main colour (lavender, or the accent picked on Settings) and its tints. */
    static final Color PRIMARY = Theme.primary(0), PRIMARY_DEEP = Theme.primary(1), PRIMARY_LIGHT = Theme.primary(2),
            PRIMARY_SOFT = Theme.primary(3);
    static final Color TEAL = Theme.c(0x2FA88F);
    static final Color TRACK = Theme.c(0xF7F4FF);
    static final Color OTHERS = Theme.c(0xD9CCFF);
    /** The picked option in a row of choices. */
    static final Color CHOSEN = PRIMARY;
    static final Color CHOSEN_EDGE = PRIMARY_DEEP;
    static final Color CHOSEN_TEXT = Color.WHITE;

    /**
     * Fill for the card the tab pages sit on. Plain white normally; see-through white when a
     * background picture is in use (set once by the app before the window is built).
     */
    static Color sheetFill = SHEET;

    static boolean glass() {
        return sheetFill.getAlpha() < 255;
    }

    static void setCardOpacity(int percent) {
        int a = Math.max(0, Math.min(255, Math.round(percent * 2.55f)));
        sheetFill = Theme.c(255, 255, 255, a);
    }

    /** One pixel-art "pixel" in screen pixels. */
    static final int P = 3;

    // ------------------------------------------------------------------ frames

    /** A rectangle with each corner cut by one step, like 1px-rounded pixel art. */
    static Shape stepped(double x, double y, double w, double h, double s) {
        Path2D.Double p = new Path2D.Double();
        p.moveTo(x + s, y);
        p.lineTo(x + w - s, y);
        p.lineTo(x + w - s, y + s);
        p.lineTo(x + w, y + s);
        p.lineTo(x + w, y + h - s);
        p.lineTo(x + w - s, y + h - s);
        p.lineTo(x + w - s, y + h);
        p.lineTo(x + s, y + h);
        p.lineTo(x + s, y + h - s);
        p.lineTo(x, y + h - s);
        p.lineTo(x, y + s);
        p.lineTo(x + s, y + s);
        p.closePath();
        return p;
    }

    /** How round a box of this size is: soft cards, gently rounded small tiles. */
    static double radius(int w, int h) {
        int m = Math.min(w, h);
        return m <= 10 ? 3 : Math.min(16, Math.max(6, m * 0.28));
    }

    static Shape round(double x, double y, double w, double h, double r) {
        return new java.awt.geom.RoundRectangle2D.Double(x, y, w, h, r * 2, r * 2);
    }

    /** A filled rounded box with a soft outline (thickness t; 0 or a null outline for none). */
    static void frame(Graphics2D g0, int x, int y, int w, int h, Color fill, Color outline, int t) {
        if (w <= 0 || h <= 0) return;
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        double r = radius(w, h);
        if (outline != null && t > 0 && !outline.equals(fill)) {
            // outlines are thinner than they were in the pixel look: 2 -> 1.5, 3 -> 2
            float sw = t >= 3 ? 2f : t == 2 ? 1.5f : 1f;
            java.awt.geom.Area ring = new java.awt.geom.Area(round(x, y, w, h, r));
            java.awt.geom.Area inner = new java.awt.geom.Area(round(x + sw, y + sw, w - 2 * sw, h - 2 * sw, Math.max(1, r - sw)));
            ring.subtract(inner);
            if (fill != null) {
                g.setColor(fill);
                g.fill(inner);
            }
            g.setColor(outline);
            g.fill(ring);
        } else if (fill != null) {
            g.setColor(fill);
            g.fill(round(x, y, w, h, r));
        }
        g.dispose();
    }

    /** A soft drop shadow under a card (drawn before the card). */
    static void shadow(Graphics2D g0, int x, int y, int w, int h, double r) {
        if (Theme.MIDNIGHT) return; // flat: hairlines, no glow
        if (glass() && !Theme.GLASS) return;
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        Color base = Theme.DARK ? new Color(0, 0, 0) : Theme.GLASS ? new Color(180, 90, 150) : new Color(127, 99, 217);
        for (int i = 10; i >= 1; i--) { // a wide, soft lavender glow under the card
            g.setColor(new Color(base.getRed(), base.getGreen(), base.getBlue(), Theme.DARK ? 9 : 4));
            g.fill(round(x - i + 3, y - i + 7, w + 2 * i - 6, h + 2 * i - 6, r + i));
        }
        g.dispose();
    }

    /** A little lighter (toward white). */
    static Color brighter(Color c) {
        return new Color((c.getRed() * 2 + 255) / 3, (c.getGreen() * 2 + 255) / 3, (c.getBlue() * 2 + 255) / 3);
    }

    /** Two floppy ears peeking out from behind a card's top corners (drawn before the card). */
    static void ears(Graphics2D g0, int x, int y, int w) {
        if (Theme.GLASS || Theme.MIDNIGHT) return; // the Glass and Midnight looks are sleek: no ears
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        g.setColor(glass() ? new Color(LAV.getRed(), LAV.getGreen(), LAV.getBlue(), 200) : LAV);
        for (int side = 0; side < 2; side++) {
            double cx = side == 0 ? x + 24 : x + w - 24, cy = y - 1;
            java.awt.geom.AffineTransform t = java.awt.geom.AffineTransform.getRotateInstance(Math.toRadians(side == 0 ? -32 : 32), cx, cy);
            // a soft floppy ear: a long oval leaning out over the corner
            g.fill(t.createTransformedShape(new java.awt.geom.Ellipse2D.Double(cx - 14, cy - 24, 28, 46)));
        }
        g.dispose();
    }

    /** Room a card with ears needs around it (the ears poke out this far). */
    static final int EAR = Theme.GLASS || Theme.MIDNIGHT ? 0 : 25;

    /** A white card with rounded corners, a hairline edge and a soft shadow. */
    static void card(Graphics2D g, int x, int y, int w, int h) {
        double r = Theme.MIDNIGHT ? Math.min(12, Math.max(8, Math.min(w, h) * 0.12)) : Math.min(26, Math.max(10, Math.min(w, h) * 0.22));
        shadow(g, x, y, w, h, r);
        Graphics2D c = (Graphics2D) g.create();
        Cute.smooth(c);
        c.setColor(sheetFill);
        c.fill(round(x, y, w, h, r));
        c.setColor(Theme.MIDNIGHT ? LINE : Theme.GLASS ? new Color(255, 255, 255, Theme.DARK ? 30 : 215) : glass() ? new Color(255, 255, 255, 90) : Theme.c(0xF1EBF8));
        c.setStroke(new BasicStroke(1f));
        c.draw(round(x + 0.5, y + 0.5, w - 1, h - 1, r));
        c.dispose();
    }

    /** Border that draws a stepped frame around a component (fields, scroll panes). */
    static class FrameBorder extends AbstractBorder {
        private final int pad;

        FrameBorder(int pad) {
            this.pad = pad;
        }

        @Override
        public void paintBorder(Component c, Graphics g0, int x, int y, int w, int h) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            boolean focus = c.isFocusOwner();
            double r = Math.min(12, Math.max(6, h * 0.3));
            // round off the corners of whatever the box filled in square
            java.awt.geom.Area outside = new java.awt.geom.Area(new Rectangle(x, y, w, h));
            outside.subtract(new java.awt.geom.Area(round(x, y, w, h, r)));
            Container parent = c.getParent();
            Color behind = parent != null && parent.isOpaque() ? parent.getBackground() : null;
            if (behind != null && !glass()) {
                g.setColor(behind);
                g.fill(outside);
            }
            g.setColor(focus ? PINK : LINE);
            g.setStroke(new BasicStroke(focus ? 2f : 1.2f));
            float o = focus ? 1f : 0.6f;
            g.draw(round(x + o, y + o, w - 2 * o, h - 2 * o, r));
            g.dispose();
        }

        @Override
        public Insets getBorderInsets(Component c) {
            return new Insets(pad, pad + 4, pad, pad + 4);
        }
    }

    // ------------------------------------------------------------------ pixel font

    private static final Map<Character, String[]> GLYPHS = new HashMap<>();

    private static void glyph(char c, String rows) {
        GLYPHS.put(c, rows.split("\\|"));
    }

    static {
        glyph('a', ".....|.....|.###.|....#|.####|#...#|.####");
        glyph('b', "#....|#....|####.|#...#|#...#|#...#|####.");
        glyph('c', ".....|.....|.###.|#....|#....|#....|.###.");
        glyph('d', "....#|....#|.####|#...#|#...#|#...#|.####");
        glyph('e', ".....|.....|.###.|#...#|#####|#....|.###.");
        glyph('f', "..##|.#..|####|.#..|.#..|.#..|.#..");
        glyph('g', ".....|.....|.####|#...#|#...#|#...#|.####|....#|.###.");
        glyph('h', "#....|#....|####.|#...#|#...#|#...#|#...#");
        glyph('i', "#|.|#|#|#|#|#");
        glyph('j', "..#|...|..#|..#|..#|..#|..#|..#|##.");
        glyph('k', "#...|#...|#..#|#.#.|##..|#.#.|#..#");
        glyph('l', "#.|#.|#.|#.|#.|#.|.#");
        glyph('m', ".....|.....|##.#.|#.#.#|#.#.#|#.#.#|#.#.#");
        glyph('n', ".....|.....|####.|#...#|#...#|#...#|#...#");
        glyph('o', ".....|.....|.###.|#...#|#...#|#...#|.###.");
        glyph('p', ".....|.....|####.|#...#|#...#|#...#|####.|#....|#....");
        glyph('q', ".....|.....|.####|#...#|#...#|#...#|.####|....#|....#");
        glyph('r', "....|....|#.##|##..|#...|#...|#...");
        glyph('s', ".....|.....|.####|#....|.###.|....#|####.");
        glyph('t', ".#..|.#..|####|.#..|.#..|.#..|..##");
        glyph('u', ".....|.....|#...#|#...#|#...#|#...#|.####");
        glyph('v', ".....|.....|#...#|#...#|#...#|.#.#.|..#..");
        glyph('w', ".....|.....|#...#|#...#|#.#.#|#.#.#|.#.#.");
        glyph('x', ".....|.....|#...#|.#.#.|..#..|.#.#.|#...#");
        glyph('y', ".....|.....|#...#|#...#|#...#|#...#|.####|....#|.###.");
        glyph('z', ".....|.....|#####|...#.|..#..|.#...|#####");
        glyph('0', ".###.|#...#|#..##|#.#.#|##..#|#...#|.###.");
        glyph('1', "..#..|.##..|..#..|..#..|..#..|..#..|.###.");
        glyph('2', ".###.|#...#|....#|...#.|..#..|.#...|#####");
        glyph('3', "####.|....#|....#|.###.|....#|....#|####.");
        glyph('4', "...#.|..##.|.#.#.|#..#.|#####|...#.|...#.");
        glyph('5', "#####|#....|####.|....#|....#|#...#|.###.");
        glyph('6', ".###.|#....|#....|####.|#...#|#...#|.###.");
        glyph('7', "#####|....#|...#.|..#..|.#...|.#...|.#...");
        glyph('8', ".###.|#...#|#...#|.###.|#...#|#...#|.###.");
        glyph('9', ".###.|#...#|#...#|.####|....#|....#|.###.");
        glyph(' ', "...|...|...|...|...|...|...");
        glyph('!', "#|#|#|#|#|.|#");
        glyph('?', ".###.|#...#|....#|...#.|..#..|.....|..#..");
        glyph('.', ".|.|.|.|.|.|#");
        glyph(',', ".|.|.|.|.|.|#|#");
        glyph('\'', "#|#|.|.|.|.|.");
        glyph('-', "...|...|...|###|...|...|...");
        glyph(':', ".|.|#|.|.|#|.");
        glyph('/', "....#|...#.|...#.|..#..|.#...|.#...|#....");
        glyph('(', ".#|#.|#.|#.|#.|#.|.#");
        glyph(')', "#.|.#|.#|.#|.#|.#|#.");
        glyph('+', ".....|.....|..#..|..#..|#####|..#..|..#..");
        glyph('~', "....|....|....|.#.#|#.#.|....|....");
    }

    private static String[] g(char c) {
        String[] r = GLYPHS.get(Character.toLowerCase(c));
        return r != null ? r : GLYPHS.get('?');
    }

    // Headings, tabs and the title use the normal bold font, capitalised ("Bags to Watch").
    // Single letters (the pup's sleepy "z"s) still use the little pixel font.

    private static final java.util.Set<String> SMALL_WORDS = new java.util.HashSet<>(java.util.Arrays.asList(
            "a", "an", "and", "of", "to", "the", "in", "on", "for", "or"));
    private static final java.awt.image.BufferedImage MEASURE = new java.awt.image.BufferedImage(1, 1, java.awt.image.BufferedImage.TYPE_INT_ARGB);

    static Font headingFont(int scale) {
        return Cute.heavy(scale * 9f);
    }

    static String titleCase(String s) {
        StringBuilder out = new StringBuilder();
        String[] words = s.split(" ", -1);
        for (int i = 0; i < words.length; i++) {
            String w = words[i];
            if (i > 0) out.append(' ');
            if (w.isEmpty()) continue;
            if (w.equalsIgnoreCase("dps")) out.append("DPS");
            else if (i > 0) out.append(w); // sentence case: "Bags to watch"
            else out.append(Character.toUpperCase(w.charAt(0))).append(w.substring(1));
        }
        return out.toString();
    }

    private static boolean pixelLook(String s) {
        return s.length() <= 1;
    }

    /** Width in screen pixels of text drawn at this scale. */
    static int textWidth(String s, int scale) {
        if (!pixelLook(s)) {
            Graphics2D g = MEASURE.createGraphics();
            Cute.smooth(g);
            int w = g.getFontMetrics(headingFont(scale)).stringWidth(titleCase(s));
            g.dispose();
            return w;
        }
        int w = 0;
        for (char c : s.toCharArray()) w += (g(c)[0].length() + 1) * scale;
        return Math.max(0, w - scale);
    }

    /** Height of the letters above the baseline (7 rows). */
    static int capHeight(int scale) {
        return 7 * scale;
    }

    /** Draws text with its top-left at (x, top). */
    static void text(Graphics2D g, String s, int x, int top, int scale, Color c) {
        g.setColor(c);
        if (!pixelLook(s)) {
            Graphics2D t = (Graphics2D) g.create();
            Cute.smooth(t);
            t.setFont(headingFont(scale));
            t.drawString(titleCase(s), x, top + capHeight(scale));
            t.dispose();
            return;
        }
        for (char ch : s.toCharArray()) {
            String[] rows = g(ch);
            for (int r = 0; r < rows.length; r++) {
                for (int col = 0; col < rows[r].length(); col++) {
                    if (rows[r].charAt(col) == '#') g.fillRect(x + col * scale, top + r * scale, scale, scale);
                }
            }
            x += (rows[0].length() + 1) * scale;
        }
    }

    /** A section heading in the pixel font. */
    static class Heading extends JComponent {
        private final String text;
        private final int scale;
        private String right;
        /** A little icon in a pastel badge before the words (Plushie), or null. */
        private String icon;
        private int tone = TONE_LAV;
        private static final int BADGE = 32;

        /** The title's words (for the settings search). */
        String words() {
            return text;
        }

        Heading(String text, int scale) {
            this.text = text;
            this.scale = scale;
            setAlignmentX(LEFT_ALIGNMENT);
            String[] pick = badgeFor(text);
            if (pick != null && scale >= 2) {
                icon = pick[0];
                tone = Integer.parseInt(pick[1]);
            }
        }

        /** Which icon and tone a heading gets. */
        private static String[] badgeFor(String t) {
            switch (t.toLowerCase(java.util.Locale.ROOT)) {
                case "bags to watch":
                case "bags to sniff for": return new String[]{"gift", "4"};
                case "pup diary": return new String[]{"paw", "2"};
                case "recaps": return new String[]{"upe", "2"};
                case "badges": return new String[]{"heart", "1"};
                case "guild deaths": return new String[]{"sword", "1"};
                case "accounts": return new String[]{"dog", "4"};
                case "discord status": return new String[]{"chat", "4"};
                case "bag posts": return new String[]{"chat", "4"};
                case "backups": return new String[]{"bone", "3"};
                case "updates": return new String[]{"spark", "3"};
                case "when i close the window": return new String[]{"bone", "2"};
                case "something not working?": return new String[]{"dog", "1"};
                case "overlay": return new String[]{"paw", "2"};
                case "look and sounds": return new String[]{"heart", "1"};
                default: return null;
            }
        }

        String headingText() {
            return text;
        }

        /** Optional small text on the right of the heading line (e.g. a count). */
        void setRight(String r) {
            right = r;
            repaint();
        }

        private int lead() {
            return icon == null ? 0 : BADGE + 12;
        }

        @Override
        public Dimension getPreferredSize() {
            return new Dimension(lead() + textWidth(text, scale) + 4, Math.max(9 * scale + 2, icon == null ? 0 : BADGE));
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            int top = (getHeight() - (9 * scale + 2)) / 2 + 1;
            if (icon != null) {
                Cute.smooth(g);
                Color bg = tone == TONE_PINK ? PINK_SOFT : tone == TONE_PEACH ? PEACH_SOFT : tone == TONE_MINT ? MINT_SOFT : PRIMARY_SOFT;
                Color ink = tone == TONE_PINK ? PINK_INK : tone == TONE_PEACH ? PEACH_INK : tone == TONE_MINT ? MINT_INK : PRIMARY;
                int by = (getHeight() - BADGE) / 2;
                g.setColor(bg);
                g.fill(round(0, by, BADGE, BADGE, 12));
                Sidebar.icon(g, icon, (BADGE - 16) / 2, by + (BADGE - 16) / 2, ink, 16);
            }
            text(g, text, lead(), top, scale, INK);
            if (right != null) {
                Cute.smooth(g);
                g.setFont(Cute.font(Font.PLAIN, 12));
                g.setColor(MUTED);
                FontMetrics fm = g.getFontMetrics();
                g.drawString(right, getWidth() - fm.stringWidth(right), top + capHeight(scale));
            }
            g.dispose();
        }
    }

    // ------------------------------------------------------------------ widgets

    /** Pressable button: ink outline and a hard shadow that disappears while pressed. */
    static class Button extends JButton {
        private boolean primary;
        private boolean over, down;

        /** Pink (on) or plain; used for on/off buttons. */
        void setPrimary(boolean p) {
            primary = p;
            repaint();
        }

        Button(String text, boolean primary) {
            super(text);
            this.primary = primary;
            setFont(Cute.heavy(13));
            setContentAreaFilled(false);
            setBorderPainted(false);
            setFocusPainted(false);
            setOpaque(false);
            setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
            setBorder(new EmptyBorder(9, 18, 13, 18));
            addActionListener(e -> Squeak.boop());
            addMouseListener(new MouseAdapter() {
                @Override public void mouseEntered(MouseEvent e) { over = true; repaint(); }
                @Override public void mouseExited(MouseEvent e) { over = false; down = false; repaint(); }
                @Override public void mousePressed(MouseEvent e) { down = true; repaint(); }
                @Override public void mouseReleased(MouseEvent e) { down = false; repaint(); }
            });
            addFocusListener(new FocusAdapter() {
                @Override public void focusGained(FocusEvent e) { repaint(); }
                @Override public void focusLost(FocusEvent e) { repaint(); }
            });
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int w = getWidth(), h = getHeight() - 4;
            boolean on = isEnabled();
            boolean pressed = down && on;
            int dy = pressed ? 3 : 0;
            double r = Theme.MIDNIGHT ? Math.min(8, h / 2.0) : Math.min(16, h / 2.0);
            if (on && primary && !pressed && !glass() && !Theme.MIDNIGHT) { // soft lavender glow under the main button
                for (int i = 5; i >= 1; i--) {
                    g.setColor(new Color(PRIMARY_DEEP.getRed(), PRIMARY_DEEP.getGreen(), PRIMARY_DEEP.getBlue(), 12));
                    g.fill(round(-i + 4, 6 + i, w + 2 * i - 8, h, r + i));
                }
            }
            // the ledge: a darker copy just below that the button squishes down onto
            if (Theme.MIDNIGHT) { // flat: a solid accent, or a quiet grey with a hairline; presses down a pixel
                dy = pressed ? 1 : 0;
                g.setColor(!on ? LAV_SOFT : primary ? (over ? PRIMARY_LIGHT : PRIMARY) : over ? Theme.c(0xDDD3FB) : LAV_SOFT);
                g.fill(round(0, dy, w, h, r));
                if (!primary) {
                    g.setColor(Theme.c(0xE7E0FB));
                    g.setStroke(new BasicStroke(1f));
                    g.draw(round(0.5, dy + 0.5, w - 1, h - 1, r));
                }
            } else if (Theme.GLASS) { // flat and glossy: no ledge, a pink-to-lilac gradient, presses down a little
                dy = pressed ? 2 : 0;
                if (!on) g.setColor(LAV_SOFT);
                else if (primary) g.setPaint(new java.awt.GradientPaint(0, 0, over ? PRIMARY_LIGHT : PRIMARY, w, 0, Theme.GLASS_END));
                else g.setColor(Theme.DARK ? new Color(255, 255, 255, over ? 40 : 24) : new Color(255, 255, 255, over ? 245 : 205));
            } else {
            g.setColor(!on ? LINE : primary ? PRIMARY_DEEP : Theme.c(0xDDD3FB));
            g.fill(round(0, 3, w, h, r));
            if (!on) g.setColor(LAV_SOFT);
            else if (primary) g.setPaint(new java.awt.GradientPaint(0, dy, over ? PRIMARY_LIGHT : brighter(PRIMARY_LIGHT), 0, dy + h, PRIMARY));
            else g.setColor(over ? Theme.c(0xEBE4FF) : PAGE);
            }
            if (!Theme.MIDNIGHT) g.fill(round(0, dy, w, h, r));
            if (isFocusOwner()) {
                g.setColor(primary ? Theme.WHITE : PRIMARY);
                g.setStroke(new BasicStroke(1.5f));
                g.draw(round(2.5, dy + 2.5, w - 5, h - 5, r - 2));
            }
            g.setFont(getFont());
            FontMetrics fm = g.getFontMetrics();
            g.setColor(!on ? MUTED : primary ? Color.WHITE : INK);
            g.drawString(getText(), (w - fm.stringWidth(getText())) / 2, dy + (h - fm.getHeight()) / 2 + fm.getAscent());
            if (on && primary) g.setColor(Theme.WHITE);
            g.dispose();
        }
    }

    /** An on/off switch with its label to the right (pink when on). */
    static class Check extends JToggleButton {
        static final int SW = 44, SH = 26, TEXT_X = 54;

        Check(String text, boolean on) {
            super(text, on);
            setFont(Cute.font(Font.PLAIN, 13));
            setContentAreaFilled(false);
            setBorderPainted(false);
            setFocusPainted(false);
            setOpaque(false);
            setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
            setBorder(new EmptyBorder(5, TEXT_X, 5, 4));
            addActionListener(e -> Squeak.boop());
        }

        /** Room for the switch even when a caller gives a narrower left border. */
        @Override
        public Dimension getPreferredSize() {
            Dimension d = super.getPreferredSize();
            int extra = Math.max(0, textX() - getInsets().left);
            return new Dimension(d.width + extra, Math.max(d.height, SH + 6));
        }

        private int textX() {
            return getText() == null || getText().isEmpty() ? SW : TEXT_X;
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int h = getHeight(), y = (h - SH) / 2;
            boolean on = isSelected();
            if (Theme.GLASS && isEnabled() && on) g.setPaint(new java.awt.GradientPaint(0, 0, PRIMARY_LIGHT, SW, 0, Theme.GLASS_END));
            else g.setColor(!isEnabled() ? LAV_SOFT : on ? GREEN : Theme.c(0xE7E0FB));
            g.fill(round(0, y, SW, SH, SH / 2.0));
            int k = SH - 6, kx = on ? SW - k - 3 : 3;
            g.setColor(new Color(51, 41, 74, 40));
            g.fill(new java.awt.geom.Ellipse2D.Double(kx, y + 4, k, k));
            g.setColor(Color.WHITE);
            g.fill(new java.awt.geom.Ellipse2D.Double(kx, y + 3, k, k));
            if (on && !Theme.GLASS && !Theme.MIDNIGHT) { // a tiny paw print on the knob
                g.setColor(MINT_SOFT);
                double px = kx + k / 2.0, py = y + 3 + k / 2.0 + 1;
                g.fill(new java.awt.geom.Ellipse2D.Double(px - 3, py - 1, 6, 5));
                for (int t = -1; t <= 1; t++) g.fill(new java.awt.geom.Ellipse2D.Double(px + t * 3.2 - 1.3, py - 5 + Math.abs(t), 2.6, 2.6));
            }
            if (isFocusOwner()) {
                g.setColor(PRIMARY_DEEP);
                g.setStroke(new BasicStroke(1.5f));
                g.draw(round(-1.5, y - 1.5, SW + 3, SH + 3, SH / 2.0 + 1.5));
            }
            g.setFont(getFont());
            FontMetrics fm = g.getFontMetrics();
            g.setColor(isEnabled() ? INK : MUTED);
            g.drawString(getText(), textX(), (h - fm.getHeight()) / 2 + fm.getAscent());
            g.dispose();
        }
    }

    /** Status text with a small square light: grey when asleep, teal when watching. */
    static class Status extends JComponent {
        private String text = "";
        private boolean active;

        Status() {
            setFont(Cute.font(Font.BOLD, 13));
        }

        String text() {
            return text;
        }

        boolean active() {
            return active;
        }

        void set(String text, boolean active) {
            this.text = text;
            this.active = active;
            revalidate();
            repaint();
        }

        @Override
        public Dimension getPreferredSize() {
            return new Dimension(getFontMetrics(getFont()).stringWidth(text) + 34, 30);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            int h = getHeight();
            Cute.smooth(g);
            int w = getWidth(), ch = 26, cy = (h - ch) / 2;
            g.setColor(active ? MINT_SOFT : LAV_SOFT);
            g.fill(round(0, cy, w, ch, ch / 2.0));
            if (active) {
                g.setColor(new Color(GREEN.getRed(), GREEN.getGreen(), GREEN.getBlue(), 70));
                g.fill(new java.awt.geom.Ellipse2D.Double(7, h / 2.0 - 7, 14, 14));
            }
            g.setColor(active ? GREEN : Theme.c(0xCFC4DD));
            g.fill(new java.awt.geom.Ellipse2D.Double(10, h / 2.0 - 4, 8, 8));
            g.setFont(getFont());
            FontMetrics fm = g.getFontMetrics();
            g.setColor(active ? MINT_INK : MUTED);
            g.drawString(text, 24, (h - fm.getHeight()) / 2 + fm.getAscent());
            g.dispose();
        }
    }

    static JTextField field(String text, int cols, String placeholder) {
        JTextField f = new JTextField(text, cols) {
            @Override
            protected void paintComponent(Graphics g0) {
                // a rounded box (not square corners poking out over a background picture)
                Graphics2D bg = (Graphics2D) g0.create();
                Cute.smooth(bg);
                bg.setColor(getBackground());
                bg.fill(round(0, 0, getWidth(), getHeight(), Math.min(12, Math.max(6, getHeight() * 0.3))));
                bg.dispose();
                super.paintComponent(g0);
                if (getText().isEmpty() && !isFocusOwner()) {
                    Graphics2D p = (Graphics2D) g0.create();
                    Cute.smooth(p);
                    p.setColor(Theme.c(0x9A8FAB)); // soft grey so example text doesn't look like something you typed
                    Insets in = getInsets();
                    FontMetrics fm = p.getFontMetrics();
                    p.drawString(placeholder, in.left, (getHeight() - fm.getHeight()) / 2 + fm.getAscent());
                    p.dispose();
                }
            }
        };
        f.setBackground(SHEET);
        f.setOpaque(false);
        f.setFont(Cute.font(Font.PLAIN, 13));
        f.setForeground(INK);
        f.setCaretColor(PINK_INK);
        f.setSelectionColor(PINK_SOFT);
        f.setSelectedTextColor(INK);
        f.setBorder(new FrameBorder(8));
        f.addFocusListener(new FocusAdapter() {
            @Override public void focusGained(FocusEvent e) { f.repaint(); }
            @Override public void focusLost(FocusEvent e) { f.repaint(); }
        });
        return f;
    }

    static JLabel label(String text) {
        JLabel l = new JLabel(text);
        l.setFont(Cute.font(Font.BOLD, 13));
        l.setForeground(INK);
        return l;
    }

    /**
     * A rounded pop-up that runs past the window's edge gets a little window of its own, which Windows fills black
     * behind the rounded corners. Makes that window see-through (or the page colour where it can't be). Call after it
     * shows; nothing to do when the pop-up sits inside the main window.
     */
    static void clearPopupCorners(Component inside) {
        clearHolders(inside);
        SwingUtilities.invokeLater(() -> {
            clearHolders(inside);
            Window w = SwingUtilities.getWindowAncestor(inside);
            if (w == null || w instanceof Frame || w instanceof Dialog) return;   // inside the main window: fine already
            try {
                GraphicsDevice gd = w.getGraphicsConfiguration().getDevice();
                if (gd.isWindowTranslucencySupported(GraphicsDevice.WindowTranslucency.PERPIXEL_TRANSLUCENT)) {
                    w.setBackground(new Color(0, 0, 0, 0));
                } else {
                    w.setBackground(PAGE);
                }
            } catch (RuntimeException e) {
                w.setBackground(PAGE);
            }
            if (w instanceof RootPaneContainer) {
                Container cp = ((RootPaneContainer) w).getContentPane();
                if (cp instanceof JComponent) ((JComponent) cp).setOpaque(false);
                JRootPane rp = ((RootPaneContainer) w).getRootPane();
                if (rp != null) rp.setOpaque(false);
            }
            w.repaint();
        });
    }

    /**
     * Inside the window, Java puts a pop-up in a plain square panel painted the theme's background (black-ish when
     * dark), which shows behind rounded corners too: makes everything between the pop-up and the window see-through.
     */
    private static void clearHolders(Component inside) {
        for (Container p = inside.getParent(); p != null && !(p instanceof JLayeredPane) && !(p instanceof Window)
                && !(p instanceof JRootPane); p = p.getParent()) {
            if (p instanceof JComponent && ((JComponent) p).isOpaque()) {
                ((JComponent) p).setOpaque(false);
                p.repaint();
            }
        }
    }

    static JLabel note(String text) {
        JLabel l = new JLabel(text);
        l.setFont(Cute.font(Font.PLAIN, 12));
        l.setForeground(MUTED);
        return l;
    }

    // ------------------------------------------------------------------ bag slot

    /** An inventory slot holding a bag sprite; toggles whether that bag is watched. */
    static class BagSlot extends JToggleButton {
        static final int SIZE = 56;
        private final BagType type;
        private BufferedImage sprite;
        private boolean over;

        BagSlot(BagType type, boolean on) {
            super("", on);
            this.type = type;
            setContentAreaFilled(false);
            setBorderPainted(false);
            setFocusPainted(false);
            setOpaque(false);
            setToolTipText(type.displayName + " bag (turn it on to hear its sound)");
            setCursor(PixelPup.pawCursor());
            addActionListener(e -> { if (!isSelected()) Squeak.boop(); }); // turning on plays the bag's own sound instead
            getAccessibleContext().setAccessibleName(type.displayName + " bag");
            addMouseListener(new MouseAdapter() {
                @Override public void mouseEntered(MouseEvent e) { over = true; repaint(); }
                @Override public void mouseExited(MouseEvent e) { over = false; repaint(); }
            });
        }

        @Override
        public Dimension getPreferredSize() {
            return new Dimension(SIZE, SIZE + 3);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            boolean on = isSelected();
            int s = SIZE;
            // a food bowl: a soft shadow under a round tile
            g.setColor(on ? new Color(PRIMARY_DEEP.getRed(), PRIMARY_DEEP.getGreen(), PRIMARY_DEEP.getBlue(), 60) : LINE);
            g.fill(new java.awt.geom.Ellipse2D.Double(5, s - 7, s - 10, 9));
            g.setColor(on ? PRIMARY_SOFT : over ? Theme.c(0xEBE4FF) : LAV_SOFT);
            g.fill(round(0, 0, s, s - 2, 20));
            if (on) {
                g.setColor(PRIMARY);
                g.setStroke(new BasicStroke(2.5f));
                g.draw(round(1.25, 1.25, s - 2.5, s - 4.5, 19));
            }
            if (sprite == null) {
                BufferedImage raw = LootImage.sprites.sprite(type.spriteType());
                if (raw != null && !LootImage.isBlank(raw)) sprite = raw;
            }
            if (sprite != null) {
                Composite c = g.getComposite();
                if (!on) g.setComposite(AlphaComposite.getInstance(AlphaComposite.SRC_OVER, 0.6f));
                Sharp.sprite(g, sprite, 42, s / 2.0, (s - 2) / 2.0);
                g.setComposite(c);
            } else {
                Graphics2D gb = (Graphics2D) g.create();
                if (!on) gb.setComposite(AlphaComposite.getInstance(AlphaComposite.SRC_OVER, 0.6f));
                Cute.drawBag(gb, 10, 8, 36, Cute.chipColor(type), false, false);
                gb.dispose();
            }
            if (type.name().startsWith("BOOSTED")) {
                // small "+" badge in the corner marks a boosted bag
                g.setColor(on ? PEACH : LAV);
                g.fill(new java.awt.geom.Ellipse2D.Double(s - 19, 3, 15, 15));
                g.setColor(Color.WHITE);
                g.fillRect(s - 12, 7, 2, 7);
                g.fillRect(s - 14, 9, 6, 2);
            }
            if (isFocusOwner()) {
                g.setColor(PRIMARY_DEEP);
                g.fillRect(14, s - 6, s - 28, 2);
            }
            g.dispose();
        }
    }

    // ------------------------------------------------------------------ tabs and the sheet

    /** Folder tabs in the pixel font; the selected one joins the white sheet below it. */
    static class Tabs extends JComponent {
        interface Select {
            void selected(int index);
        }

        static final int H = 40;
        private final String[] names;
        private final int[] unread;
        private final Rectangle[] boxes;
        private final Select onSelect;
        private int selected = 0, hover = -1;
        /** Told whenever the chosen tab or an unread count changes (the sidebar repaints). */
        Runnable changed = () -> { };

        Tabs(String[] names, Select onSelect) {
            this.names = names;
            this.onSelect = onSelect;
            unread = new int[names.length];
            boxes = new Rectangle[names.length];
            setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
            // tabs that don't fit go onto a second row; re-measure when the window is resized
            addComponentListener(new java.awt.event.ComponentAdapter() {
                private int rowsSeen = 1;
                @Override public void componentResized(java.awt.event.ComponentEvent e) {
                    int r = rows().size();
                    if (r != rowsSeen) {
                        rowsSeen = r;
                        revalidate();
                    }
                    repaint();
                }
            });
            MouseAdapter m = new MouseAdapter() {
                @Override public void mouseMoved(MouseEvent e) { int h = hit(e.getPoint()); if (h != hover) { hover = h; repaint(); } }
                @Override public void mouseExited(MouseEvent e) { hover = -1; repaint(); }
                @Override public void mousePressed(MouseEvent e) { int h = hit(e.getPoint()); if (h >= 0 && h != selected) { Squeak.boop(); select(h); } }
            };
            addMouseListener(m);
            addMouseMotionListener(m);
        }

        int selected() {
            return selected;
        }

        /** How far each row of tabs sits below the one before (rows never overlap, and never swap places). */
        private static final int ROW_STEP = H;
        private int pad = 18, gap = 4;

        private int tabWidth(int i) {
            return textWidth(names[i], 2) + pad * 2 + (unread[i] > 0 ? 26 : 0);
        }

        /** Tabs in their fixed order: squeezed a little to fit on one row, and onto a second row only if they still don't. */
        private java.util.List<java.util.List<Integer>> rows() {
            int avail = getWidth() > 0 ? getWidth() : 560;
            pad = 18;
            gap = 4;
            java.util.List<java.util.List<Integer>> normal = layout(avail);
            if (normal.size() == 1) return normal;
            // squeezed a little if that saves a row (one row instead of two, two instead of three)
            pad = 10;
            gap = 2;
            java.util.List<java.util.List<Integer>> squeezed = layout(avail);
            if (squeezed.size() < normal.size()) return squeezed;
            pad = 18;
            gap = 4;
            return normal;
        }

        /** Rows at the current padding, evened out. */
        private java.util.List<java.util.List<Integer>> layout(int avail) {
            java.util.List<java.util.List<Integer>> rows = new java.util.ArrayList<>();
            java.util.List<Integer> row = new java.util.ArrayList<>();
            int x = 0;
            for (int i = 0; i < names.length; i++) {
                int w = tabWidth(i);
                if (!row.isEmpty() && x + w > avail) {
                    rows.add(row);
                    row = new java.util.ArrayList<>();
                    x = 0;
                }
                row.add(i);
                x += w + gap;
            }
            rows.add(row);
            if (rows.size() > 1) {
                // even the rows out (5 + 5 rather than 9 + 1), keeping the order
                int n = rows.size();
                int target = (totalWidth() + gap) / n;
                java.util.List<java.util.List<Integer>> even = new java.util.ArrayList<>();
                java.util.List<Integer> cur = new java.util.ArrayList<>();
                int cx = 0;
                for (int i = 0; i < names.length; i++) {
                    int w = tabWidth(i) + gap;
                    boolean lastRow = even.size() == n - 1;
                    if (!cur.isEmpty() && !lastRow && (cx + w / 2 > target || cx + w > avail)) {
                        even.add(cur);
                        cur = new java.util.ArrayList<>();
                        cx = 0;
                    }
                    cur.add(i);
                    cx += w;
                }
                even.add(cur);
                boolean fits = true;
                for (java.util.List<Integer> r : even) {
                    int t = 0;
                    for (int i : r) t += tabWidth(i) + gap;
                    if (t - gap > avail) fits = false;
                }
                if (fits) return even;
            }
            return rows;
        }

        private int totalWidth() {
            int t = 0;
            for (int i = 0; i < names.length; i++) t += tabWidth(i) + gap;
            return t - gap;
        }

        /** True when the selected tab is on the bottom row, where it opens into the sheet. */
        private boolean selectedOnLastRow() {
            java.util.List<java.util.List<Integer>> rows = rows();
            return rows.get(rows.size() - 1).contains(selected);
        }

        @Override
        public Dimension getPreferredSize() {
            int n = rows().size();
            return new Dimension(560, H + (n - 1) * ROW_STEP);
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
        }

        /** The selected tab's box, or null if it's on an upper row (then the sheet keeps its top edge). */
        Rectangle selectedBox() {
            return selectedOnLastRow() ? boxes[selected] : null;
        }

        void select(int i) {
            selected = i;
            unread[i] = 0;
            repaint();
            if (getParent() != null) getParent().repaint();
            onSelect.selected(i);
            changed.run();
        }

        /** The unread counts (copied), so another account's counts can be swapped in. */
        int[] unread() {
            return unread.clone();
        }

        void setUnread(int[] counts) {
            for (int i = 0; i < unread.length; i++) unread[i] = i == selected || i >= counts.length ? 0 : counts[i];
            repaint();
            changed.run();
        }

        void bump(int i) {
            if (i != selected) {
                unread[i] = Math.min(99, unread[i] + 1);
                repaint();
                changed.run();
            }
        }

        private int hit(Point p) {
            for (int i = 0; i < boxes.length; i++) if (boxes[i] != null && boxes[i].contains(p)) return i;
            return -1;
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            java.util.List<java.util.List<Integer>> rows = rows();
            for (int r = 0; r < rows.size(); r++) {
            int x = 0, rowY = r * ROW_STEP;
            for (int i : rows.get(r)) {
                int tw = textWidth(names[i], 2);
                int w = tabWidth(i);
                boolean on = i == selected;
                int top = rowY + (on ? 0 : 6);
                // the box the Sheet opens under: in the bottom row's coordinates, which is where the sheet starts
                boxes[i] = new Rectangle(x, rowY, w, H);
                // tab: outline on three sides; the selected tab runs into the sheet
                g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_OFF);
                Color edge = on ? LINE : (i == hover ? INK : TAB_OFF);
                Color fill = on ? sheetFill : (i == hover ? Theme.c(0xEFE9F7) : TAB_OFF);
                Shape inner = stepped(x + 2, top + 2, w - 4, rowY + H - top + 6, 2);
                java.awt.geom.Area ring = new java.awt.geom.Area(stepped(x, top, w, rowY + H - top + 6, 2));
                ring.subtract(new java.awt.geom.Area(inner));
                g.setColor(edge);
                g.fill(ring);
                g.setColor(fill);
                g.fill(inner);
                text(g, names[i], x + pad, top + 11, 2, on ? INK : MUTED);
                if (unread[i] > 0) {
                    String n = unread[i] >= 99 ? "99" : String.valueOf(unread[i]);
                    int bw = Math.max(18, n.length() * 7 + 8), bx = x + pad + tw + 8, by = top + 10;
                    frame(g, bx, by, bw, 16, PINK, null, 0);
                    Cute.smooth(g);
                    g.setFont(Cute.font(Font.BOLD, 11));
                    FontMetrics fm = g.getFontMetrics();
                    g.setColor(Theme.WHITE);
                    g.drawString(n, bx + (bw - fm.stringWidth(n)) / 2, by + 12);
                }
                x += w + gap;
            }
            }
            g.dispose();
        }
    }

    /** A white rounded card that holds a group of things (the fresh look's main building block). */
    static class Card extends JPanel {
        private boolean ears;

        Card(LayoutManager l) {
            super(l);
            setOpaque(false);
            setBorder(new EmptyBorder(20, 22, 24, 22));
        }

        /** Floppy ears peeking over the top corners (the card moves down a little to make room). */
        Card withEars() {
            if (!ears) {
                ears = true;
                java.awt.Insets in = getInsets();
                setBorder(new EmptyBorder(in.top + EAR, in.left, in.bottom, in.right));
            }
            return this;
        }

        /** Stacked from the top. */
        static Card column() {
            Card c = new Card(null);
            c.setLayout(new BoxLayout(c, BoxLayout.Y_AXIS));
            return c;
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            int top = ears ? EAR : 0;
            if (ears) ears(g, 6, top, getWidth() - 12);
            card(g, 0, top, getWidth(), getHeight() - 6 - top);
            g.dispose();
        }
    }

    /** Pastel tones for number tiles. */
    static final int TONE_PINK = 1, TONE_PEACH = 2, TONE_MINT = 3, TONE_LAV = 4;

    /** A number tile: pink when it's the main number, soft lilac otherwise. */
    static JComponent statTile(String label, String big, String under, boolean pink) {
        return statTile(label, big, under, pink ? TONE_PINK : TONE_LAV);
    }

    /** A big pastel number tile: a small label, a big round number and a line under it, with a paw in the corner. */
    static JComponent statTile(String label, String big, String under, int tone) {
        Color bg = tone == TONE_PINK ? PINK_SOFT : tone == TONE_PEACH ? PEACH_SOFT : tone == TONE_MINT ? MINT_SOFT : LAV_SOFT;
        Color ink = tone == TONE_PINK ? PINK_INK : tone == TONE_PEACH ? PEACH_INK : tone == TONE_MINT ? MINT_INK : PRIMARY_DEEP;
        return new JComponent() {
            @Override
            public Dimension getPreferredSize() {
                return new Dimension(200, 108);
            }

            @Override
            public Dimension getMaximumSize() {
                return new Dimension(Integer.MAX_VALUE, 108);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                int w = getWidth(), h = getHeight() - 4;
                g.setColor(bg);
                g.fill(round(0, 0, w, h, 24));
                // a big faint paw tucked into the corner
                Graphics2D gp = (Graphics2D) g.create();
                gp.clip(round(0, 0, w, h, 24));
                gp.setColor(new Color(ink.getRed(), ink.getGreen(), ink.getBlue(), Theme.DARK ? 34 : 22));
                paw(gp, w - 30, h - 22, 30);
                gp.dispose();
                g.setFont(Cute.font(Font.BOLD, 12));
                g.setColor(ink);
                g.drawString(label, 18, 26);
                g.setFont(Cute.heavy(32));
                g.setColor(INK);
                FontMetrics fm = g.getFontMetrics();
                String b = big;
                while (b.length() > 2 && fm.stringWidth(b) > w - 30) b = b.substring(0, b.length() - 2) + "…";
                g.drawString(b, 17, 64);
                g.setFont(Cute.font(Font.BOLD, 12));
                g.setColor(MUTED);
                fm = g.getFontMetrics();
                String u = under == null ? "" : under;
                while (u.length() > 2 && fm.stringWidth(u) > w - 30) u = u.substring(0, u.length() - 2) + "…";
                g.drawString(u, 18, 87);
                g.dispose();
            }
        };
    }

    /** A paw print centred on (cx, cy), about size wide. */
    static void paw(Graphics2D g, double cx, double cy, double size) {
        double u = size / 10.0;
        g.fill(new java.awt.geom.Ellipse2D.Double(cx - 3 * u, cy - 1 * u, 6 * u, 5 * u));
        g.fill(new java.awt.geom.Ellipse2D.Double(cx - 5 * u, cy - 4 * u, 2.4 * u, 3 * u));
        g.fill(new java.awt.geom.Ellipse2D.Double(cx - 2.6 * u, cy - 6 * u, 2.4 * u, 3 * u));
        g.fill(new java.awt.geom.Ellipse2D.Double(cx + 0.2 * u, cy - 6 * u, 2.4 * u, 3 * u));
        g.fill(new java.awt.geom.Ellipse2D.Double(cx + 2.6 * u, cy - 4 * u, 2.4 * u, 3 * u));
    }

    /** A little "Sound" toggle with a bell, pink when on (under each bag). */
    static class SoundToggle extends JToggleButton {
        SoundToggle(String text, boolean on) {
            super(text, on);
            setFont(Cute.font(Font.BOLD, 11));
            setContentAreaFilled(false);
            setBorderPainted(false);
            setFocusPainted(false);
            setOpaque(false);
            setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
            setBorder(new EmptyBorder(2, 16, 2, 2));
            addActionListener(e -> Squeak.boop());
            // "Woof" when the sound is on, "Shh" when it's quiet
            getAccessibleContext().setAccessibleName(text);
            setText(on ? "Woof" : "Shh");
            addItemListener(e -> setText(isSelected() ? "Woof" : "Shh"));
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            boolean on = isSelected();
            g.setFont(getFont());
            FontMetrics fm = g.getFontMetrics();
            int tw = fm.stringWidth(getText()), total = 14 + tw, x = (getWidth() - total) / 2, h = getHeight();
            Color c = on ? MINT_INK : Theme.c(0xA69BB6);
            g.setColor(c);
            // a tiny bell
            int by = (h - 11) / 2;
            java.awt.geom.Path2D.Double bell = new java.awt.geom.Path2D.Double();
            bell.moveTo(x + 1, by + 8.5);
            bell.lineTo(x + 10, by + 8.5);
            bell.quadTo(x + 8.5, by + 7, x + 8.5, by + 4.5);
            bell.quadTo(x + 8.5, by + 1, x + 5.5, by + 1);
            bell.quadTo(x + 2.5, by + 1, x + 2.5, by + 4.5);
            bell.quadTo(x + 2.5, by + 7, x + 1, by + 8.5);
            if (on) g.fill(bell);
            else {
                g.setStroke(new BasicStroke(1.2f));
                g.draw(bell);
                g.draw(new java.awt.geom.Line2D.Double(x + 1, by + 10.5, x + 10, by + 0.5)); // crossed out
            }
            g.fill(new java.awt.geom.Ellipse2D.Double(x + 4.3, by + 9, 2.4, 2.4));
            g.drawString(getText(), x + 14, (h - fm.getHeight()) / 2 + fm.getAscent());
            if (isFocusOwner()) g.fillRect(x + 14, h - 2, tw, 1);
            g.dispose();
        }
    }

    /** The white sheet the tab pages sit on; the selected tab opens into it. */
    static class Sheet extends JPanel {
        Tabs tabs;

        Sheet(LayoutManager l) {
            super(l);
            setOpaque(false);
            setBorder(new EmptyBorder(20, 22, 22, 22));
        }

        /** Height for pages that scroll inside themselves; the sheet then stretches to fill the window. */
        static final int SCROLLING_PAGE_HEIGHT = 300;

        /**
         * Only as tall as the page on show (not the tallest page, which is what a card layout does), so short
         * tabs don't leave the window scrolling through empty space. Pages with their own scrollbar ask for a
         * modest height and fill whatever the window has.
         */
        @Override
        public Dimension getPreferredSize() {
            Component shown = null;
            for (Component c : getComponents()) if (c.isVisible()) shown = c;
            if (shown == null) return super.getPreferredSize();
            Insets in = getInsets();
            Dimension d = shown.getPreferredSize();
            int h = Boolean.TRUE.equals(((JComponent) shown).getClientProperty("pixel.ownScroll"))
                    ? SCROLLING_PAGE_HEIGHT : d.height;
            return new Dimension(d.width + in.left + in.right, h + in.top + in.bottom);
        }

        /** True when the page on show lays itself out as its own cards (Home), so the sheet steps aside. */
        private boolean bare() {
            Component shown = null;
            for (Component c : getComponents()) if (c.isVisible()) shown = c;
            if (shown instanceof GroupPage) shown = ((GroupPage) shown).current();
            return shown instanceof JComponent && Boolean.TRUE.equals(((JComponent) shown).getClientProperty("pixel.bare"));
        }

        @Override
        public Insets getInsets() {
            return bare() ? new Insets(0, 0, 0, 0) : super.getInsets();
        }

        @Override
        protected void paintComponent(Graphics g0) {
            if (bare()) return;
            Graphics2D g = (Graphics2D) g0.create();
            card(g, 0, 0, getWidth(), getHeight() - 6);
            g.dispose();
        }

        private Shape gapClip(Rectangle r) {
            java.awt.geom.Area a = new java.awt.geom.Area(new Rectangle(0, 0, getWidth(), getHeight()));
            a.subtract(new java.awt.geom.Area(new Rectangle(r.x + 2, 0, r.width - 4, 2)));
            return a;
        }
    }

    // ------------------------------------------------------------------ scrolling

    static JScrollPane scroll(JComponent c) {
        JScrollPane s = new JScrollPane(c);
        s.setBorder(new FrameBorder(2));
        s.getViewport().setBackground(SHEET);
        s.setBackground(SHEET);
        s.getVerticalScrollBar().setUnitIncrement(18);
        s.getVerticalScrollBar().setUI(new ThinBar());
        s.getVerticalScrollBar().setOpaque(false);
        s.getVerticalScrollBar().setPreferredSize(new Dimension(12, 0));
        s.setHorizontalScrollBarPolicy(ScrollPaneConstants.HORIZONTAL_SCROLLBAR_NEVER);
        wheelPassThrough(s);
        if (glass()) {
            c.setOpaque(false);
            s.getViewport().setOpaque(false);
            s.setOpaque(false);
        }
        return s;
    }

    /**
     * Mouse wheel: scroll this box while it can, then hand the wheel to the window behind it, so the
     * wheel always moves something instead of getting stuck on a box that's already at its end.
     */
    static void wheelPassThrough(JScrollPane s) {
        s.setWheelScrollingEnabled(false);
        s.addMouseWheelListener(e -> {
            JScrollBar bar = s.getVerticalScrollBar();
            int dir = e.getWheelRotation() < 0 ? -1 : 1;
            boolean canScroll = bar.isVisible() && bar.getMaximum() - bar.getMinimum() > bar.getVisibleAmount()
                    && (dir < 0 ? bar.getValue() > bar.getMinimum() : bar.getValue() + bar.getVisibleAmount() < bar.getMaximum());
            if (canScroll) {
                int step = Math.max(1, bar.getUnitIncrement(dir)) * 3 * Math.max(1, Math.abs(e.getWheelRotation()));
                bar.setValue(bar.getValue() + dir * step);
                e.consume();
                return;
            }
            Container outer = SwingUtilities.getAncestorOfClass(JScrollPane.class, s);
            if (outer != null) outer.dispatchEvent(SwingUtilities.convertMouseEvent(s, e, outer));
        });
    }

    /** Thin square scrollbar without arrow buttons. */
    static class ThinBar extends BasicScrollBarUI {
        @Override
        protected JButton createDecreaseButton(int o) {
            return zero();
        }

        @Override
        protected JButton createIncreaseButton(int o) {
            return zero();
        }

        private static JButton zero() {
            JButton b = new JButton();
            b.setPreferredSize(new Dimension(0, 0));
            b.setMinimumSize(new Dimension(0, 0));
            b.setMaximumSize(new Dimension(0, 0));
            return b;
        }

        @Override
        protected void paintTrack(Graphics g, JComponent c, Rectangle r) {
            if (glass()) return;
            g.setColor(SHEET);
            g.fillRect(r.x, r.y, r.width, r.height);
        }

        @Override
        protected void paintThumb(Graphics g, JComponent c, Rectangle r) {
            if (r.isEmpty()) return;
            Graphics2D t = (Graphics2D) g.create();
            Cute.smooth(t);
            t.setColor(isDragging ? LAV : Theme.c(0xDCD1EA));
            t.fill(round(r.x + 3, r.y + 2, r.width - 6, r.height - 4, (r.width - 6) / 2.0));
            t.dispose();
        }
    }
}
