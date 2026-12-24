package whitebag;

import javax.swing.BorderFactory;

import javax.swing.UIManager;
import java.awt.Color;
import java.io.FileInputStream;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;
import java.util.Properties;

/**
 * Light or dark mode. The app's colours are written for light mode; in dark mode {@link #c} turns each one into its
 * night-time version (pale backgrounds go dark, dark text goes light, bright accents stay bright). Chosen once when the
 * pup opens ("theme.dark" in whitebag-notifier.properties), so switching restarts the pup.
 */
final class Theme {
    private Theme() {
    }

    private static final Properties SAVED = readSettings();
    /** The look picked on Settings: "plushie" (the usual), "glass" or "midnight". */
    static final String LOOK = SAVED.getProperty("theme.look", "plushie").trim().toLowerCase(java.util.Locale.ROOT);
    /**
     * 2.34.71: the Midnight look: near-black and neutral grey, flat hairline cards, no ears or ledges, the clean Outfit
     * font. Always dark, whatever the Dark mode switch says. "theme.look=midnight".
     */
    static final boolean MIDNIGHT = "midnight".equals(LOOK);
    /** 2.34.71: the Mono look: black and white with one pink accent, big thin numbers, a top bar instead of a sidebar. */
    static final boolean MONO = "mono".equals(LOOK);
    /** Midnight or Mono: the sleek looks, with their own navigation and Home page (see SleekNav, SleekHome). */
    static final boolean SLEEK = MIDNIGHT || MONO;
    static final boolean DARK = SLEEK || "true".equalsIgnoreCase(SAVED.getProperty("theme.dark", "false").trim());
    /**
     * The Glass look (2.33, picked on Settings): frosted see-through cards over a soft pink, lilac and peach glow, the
     * modern Outfit font and pink-to-lilac buttons. "theme.look=glass"; anything else is the Plushie look.
     */
    static final boolean GLASS = "glass".equals(LOOK);
    /** Where the Glass look's gradients end (lilac). */
    static final Color GLASS_END = new Color(DARK ? 0xA57BFF : 0xB58CFF);

    /** The Glass look's colours for the main surfaces and text (light mode; dark mode keeps its night colours). */
    private static final Map<Integer, Integer> GLASS_MAP = new HashMap<>();

    static {
        GLASS_MAP.put(0xF3EFFF, 0xFBE9F3); // the page
        GLASS_MAP.put(0x33294A, 0x2A1F33); // ink
        GLASS_MAP.put(0x7C7196, 0x8A7690); // muted text
        GLASS_MAP.put(0xEEE8FB, 0xF1DDEA); // lines
        GLASS_MAP.put(0xF7F4FF, 0xFFF3F8); // soft tiles and boxes you type in
        GLASS_MAP.put(0xD9CCFF, 0xF6C9DD); // ears, other players' bars
        GLASS_MAP.put(0xE7E0FB, 0xF0DCE7); // a switch that's off
        GLASS_MAP.put(0xDDD3FB, 0xEFD3E1); // the ledge under a quiet button
        GLASS_MAP.put(0xFAF8FF, 0xFFF6FA); // an empty slot
    }

    /** The accent colour: the app is pink, and the others replace its pinks. */
    enum Accent {
        PINK("Pink", 0xFF6FA8, 0, 1f, 0f), MINT("Mint", 0x45C99A, 155, 0.62f, -0.06f),
        LAVENDER("Lavender", 0xA27BF2, 265, 0.8f, 0f), PEACH("Peach", 0xFF9C6B, 22, 0.95f, 0f),
        SKY("Sky blue", 0x5AB4F2, 205, 0.85f, -0.02f);
        final String label;
        final int swatch;
        final float hue, sat, light;

        Accent(String label, int swatch, float hueDegrees, float sat, float light) {
            this.label = label;
            this.swatch = swatch;
            this.hue = hueDegrees / 360f;
            this.sat = sat;
            this.light = light;
        }

        static Accent of(String name) {
            try {
                return valueOf(name == null ? "LAVENDER" : name.trim()); // lavender is the Plushie look's own colour (2.32)
            } catch (IllegalArgumentException e) {
                return LAVENDER;
            }
        }
    }

    static final Accent ACCENT = Accent.of(SAVED.getProperty("theme.accent"));

    private static Properties readSettings() {
        Properties p = new Properties();
        try (InputStream in = new FileInputStream("whitebag-notifier.properties")) {
            p.load(in);
        } catch (Exception ignored) {
        }
        return p;
    }

    /** The Midnight look's own colours for the main surfaces and text (by their light-mode colour). */
    private static final Map<Integer, Integer> MIDNIGHT_MAP = new HashMap<>();

    /** The sleek looks' surfaces: {page, card, raised, line, strong, ink, muted}. */
    static final int[] SLEEK_COLOURS = MONO ? new int[]{0x0A0A0A, 0x111111, 0x1A1A1A, 0x262626, 0x333333, 0xEDEDED, 0x8A8A8A}
            : new int[]{0x0B0C10, 0x111319, 0x16181F, 0x1F222B, 0x2A2D38, 0xE6E7EB, 0x8B8F9C};

    static {
        int page = SLEEK_COLOURS[0], card = SLEEK_COLOURS[1], raised = SLEEK_COLOURS[2], line = SLEEK_COLOURS[3], strong = SLEEK_COLOURS[4],
                ink = SLEEK_COLOURS[5], muted = SLEEK_COLOURS[6];
        for (int k : new int[]{0xF3EFFF, 0xE9E2F3, 0xFFF4F7, 0xF6F2FB}) MIDNIGHT_MAP.put(k, page);          // pages
        for (int k : new int[]{0xFFFFFF, 0xEFE8F7}) MIDNIGHT_MAP.put(k, card);                              // cards, sidebar
        for (int k : new int[]{0xF7F4FF, 0xFAF8FF, 0xFFF9FB, 0xF4F2F7, 0xF1ECF7, 0xE9E1F4, 0xF1EBFB}) MIDNIGHT_MAP.put(k, raised); // tiles, fields
        for (int k : new int[]{0xEEE8FB, 0xF1EBF8, 0xE6DDF1, 0xD5C9E4, 0xF8D7E3}) MIDNIGHT_MAP.put(k, line);  // lines, card edges
        for (int k : new int[]{0xD9CCFF, 0xE7E0FB, 0xDDD3FB, 0xDCD2EA, 0xDDD3EA, 0xE2DCEA, 0xDCD1EA, 0xEFE9F7, 0xF4EFFA, 0xE9DFF7}) MIDNIGHT_MAP.put(k, strong); // off switches, ledges, tabs
        for (int k : new int[]{0x33294A, 0x000000, 0x3A2B4E, 0x2F2540, 0x5B4A5E}) MIDNIGHT_MAP.put(k, ink);   // text
        for (int k : new int[]{0x7C7196, 0x8A7F99, 0x6E6283, 0x9C92AC, 0xA8909F, 0x84779A, 0x9A8FAB}) MIDNIGHT_MAP.put(k, muted); // quiet text
        // soft coloured tiles (pink, peach, mint, lavender) go neutral too: the colour stays in their text and icons
        for (int k : new int[]{0xFFE4F0, 0xFFE2EE, 0xFFE8DF, 0xDCF6EA, 0xE3F6EC, 0xFFE8EC, 0xEBE4FF}) MIDNIGHT_MAP.put(k, raised);
        MIDNIGHT_MAP.put(0xF2C9D8, 0x050608); // card shadow
        MIDNIGHT_MAP.put(0xCFC4DD, 0x3A3D48); // status light off
    }

    /** A colour in the Midnight look: its own surfaces, else the night colour with the purple taken out of the greys. */
    private static Color midnight(Color col) {
        int a = col.getAlpha();
        Integer m = MIDNIGHT_MAP.get(col.getRGB() & 0xFFFFFF);
        if (m != null) return new Color((m & 0xFFFFFF) | (a << 24), true);
        Color n = night(col);
        float[] hsl = hsl(n);
        // dark and greyish colours (surfaces, lines, quiet tiles) become neutral cool greys; bright accents stay
        if (hsl[2] < 0.32f || hsl[1] < 0.45f) {
            Color out = fromHsl(0.63f, MONO ? 0f : Math.min(hsl[1], 0.10f), hsl[2] < 0.32f ? hsl[2] * 0.72f : hsl[2]);
            return new Color(out.getRed(), out.getGreen(), out.getBlue(), a);
        }
        return n;
    }

    /** Hand-picked night colours for the main surfaces and text, so they look just right. */
    private static final Map<Integer, Integer> NIGHT = new HashMap<>();

    static {
        NIGHT.put(0xFFFFFF, 0x262036); // white: cards and sheets
        NIGHT.put(0x000000, 0xEEE7F7); // black text
        NIGHT.put(0xE9E2F3, 0x16121D); // page
        NIGHT.put(0xFFF4F7, 0x1A1521); // cute background
        NIGHT.put(0x3A2B4E, 0xF1EAFA); // ink
        NIGHT.put(0x5B4A5E, 0xE4D9EA); // cute text
        NIGHT.put(0xD5C9E4, 0x4A3F5C); // lines
        NIGHT.put(0xDCD2EA, 0x2C2438); // tabs that aren't open
        NIGHT.put(0xEFE9F7, 0x382E47); // tab under the mouse
        NIGHT.put(0xF1ECF7, 0x2F273B); // bar tracks
        NIGHT.put(0xFFE2EE, 0x4D2440); // soft pink fill
        NIGHT.put(0xF8D7E3, 0x3D3047); // card edge
        NIGHT.put(0xF2C9D8, 0x0E0B13); // card shadow
        NIGHT.put(0xFFF9FB, 0x1E1826); // text fields
        NIGHT.put(0xF4F2F7, 0x2A2334); // locked / empty chips
        NIGHT.put(0xE2DCEA, 0x463C55); // their edges
        NIGHT.put(0x9C92AC, 0x9D93AE); // greyed text stays readable
        NIGHT.put(0x8A7F99, 0xADA2BF); // quiet text
        NIGHT.put(0xA8909F, 0xB4A2AF); // cute muted text
        NIGHT.put(0x84779A, 0xB0A5C2);
        NIGHT.put(0xD63F7E, 0xFF7FB2); // pink text
        NIGHT.put(0x1F7A67, 0x5FD6B8); // teal text
        NIGHT.put(0x1F8A70, 0x5FD6B8);
        NIGHT.put(0x1F8A72, 0x5FD6B8);
        NIGHT.put(0xB0305F, 0xFF7FAE);
        // the fresh look (2.31)
        NIGHT.put(0xF6F2FB, 0x17131E); // page
        NIGHT.put(0xEFE8F7, 0x1D1826); // sidebar
        NIGHT.put(0x2F2540, 0xF1EAFA); // ink
        NIGHT.put(0x6E6283, 0xB4A9C6); // quiet text
        NIGHT.put(0xE6DDF1, 0x3A3148); // lines
        NIGHT.put(0xF1EBFB, 0x302840); // soft lavender fill
        NIGHT.put(0xE9DFF7, 0x3B3150); // ...under the mouse
        NIGHT.put(0xDDD3EA, 0x4A3F5C); // switch that's off
        NIGHT.put(0xF1EBF8, 0x332A42); // card edge
        NIGHT.put(0x9A8FAB, 0x8C819E); // example text in boxes
        NIGHT.put(0xDCD1EA, 0x4A3F5C); // scroll bar
        NIGHT.put(0xCFC4DD, 0x51466A); // status light off
        NIGHT.put(0xB79CE6, 0x9C80D6); // lavender
        NIGHT.put(0xE9E1F4, 0x251F30); // the page switch's track
        NIGHT.put(0xF4EFFA, 0x31293F); // ...a part of it under the mouse
        NIGHT.put(0xE3F6EC, 0x1E3A2E); // a maxed stat
        NIGHT.put(0xFFE8EC, 0x3D2330); // the sad pup's tile in a warning box
        // the Plushie look (2.32)
        NIGHT.put(0xF3EFFF, 0x1B1726); // page
        NIGHT.put(0x33294A, 0xF1ECFF); // ink
        NIGHT.put(0x7C7196, 0xA79CC0); // quiet text
        NIGHT.put(0xEEE8FB, 0x332B47); // lines and dots
        NIGHT.put(0xF7F4FF, 0x2D2640); // soft tiles
        NIGHT.put(0xD9CCFF, 0x5B4A8F); // ears, others' bars
        NIGHT.put(0xDCF6EA, 0x1F3A32); // mint tile
        NIGHT.put(0x2A8F66, 0x6FD9A3); // mint text
        NIGHT.put(0xFFE8DF, 0x3A2A26); // peach tile
        NIGHT.put(0xC46A46, 0xFFB49A); // peach text
        NIGHT.put(0xFFE4F0, 0x3B2333); // pink tile
        NIGHT.put(0xC2487E, 0xFF9FCB); // pink text
        NIGHT.put(0xDDD3FB, 0x3A3150); // the ledge under a quiet button
        NIGHT.put(0xE7E0FB, 0x433A59); // a switch that's off, food bowls
        NIGHT.put(0xFAF8FF, 0x2A2339); // an empty slot
        NIGHT.put(0x1F8A5C, 0x6FD9A3); // ...its text
    }

    static final Color WHITE = c(0xFFFFFF), BLACK = c(0x000000);

    static Color c(int rgb) {
        return c(new Color(rgb));
    }

    static Color c(int r, int g, int b, int a) {
        return c(new Color(r, g, b, a));
    }

    /** This colour as it should look in the current mode and accent colour. */
    static Color c(Color col) {
        if (SLEEK && col != null) return midnight(col);
        if (GLASS && !DARK && col != null) {
            Integer g = GLASS_MAP.get(col.getRGB() & 0xFFFFFF);
            if (g != null) col = new Color((col.getAlpha() << 24) | g, true);
        }
        return accent(night(col));
    }

    /**
     * The main colour in its four tints, from the accent picked on Settings (lavender unless you chose another):
     * 0 = main (buttons, the chosen chip), 1 = deep (the ledge under a button, text on soft), 2 = light (top of a
     * button's gradient), 3 = soft (behind a chosen tile).
     */
    static Color primary(int which) {
        int[][] t = {
                {0xA58CF0, 0x7F63D9, 0xB9A4F6, 0xEBE4FF}, // lavender
                {0xFF8CBF, 0xD9608F, 0xFFA7CC, 0xFFE4F0}, // pink
                {0x5CCFA2, 0x2E9E73, 0x7ADDB5, 0xDCF6EA}, // mint
                {0xFFA27F, 0xD9714D, 0xFFB49A, 0xFFE8DF}, // peach
                {0x6FB6F2, 0x3F86C9, 0x8CC6F6, 0xE0EFFD}}; // sky
        int row = ACCENT == Accent.PINK ? 1 : ACCENT == Accent.MINT ? 2 : ACCENT == Accent.PEACH ? 3 : ACCENT == Accent.SKY ? 4 : 0;
        if (SLEEK) { // the sleek looks have their own soft pink: Midnight's dusty rose, Mono's hot pink
            int[] p = MONO ? new int[]{0xFF6FAE, 0xD94A8A, 0xFF9CC7, 0x2A1520} : new int[]{0xE7A3C4, 0xC27699, 0xF2C3D9, 0x2A1E26};
            return new Color(p[which]);
        }
        // The Glass look keeps its frosted rose/lilac surfaces, but the chosen accent must still recolour controls.
        if (DARK && which == 3) { // the soft tint at night: a little of the colour on the dark card
            Color m = new Color(t[row][0]), card = new Color(0x262036);
            return new Color((m.getRed() * 22 + card.getRed() * 78) / 100, (m.getGreen() * 22 + card.getGreen() * 78) / 100,
                    (m.getBlue() * 22 + card.getBlue() * 78) / 100);
        }
        return new Color(t[row][which]);
    }

    /** Colours stay as they are (since 2.32 the accent picks the main colour instead, see primary). */
    static Color accent(Color col) {
        return col;
    }

    /** How the accent re-tinted pinks before 2.32 (kept for the overlay). */
    static Color accentOld(Color col) {
        if (col == null || ACCENT == Accent.PINK) return col;
        float[] hsl = hsl(col);
        float deg = hsl[0] * 360;
        boolean pink = (deg >= 300 || deg < 8) && hsl[1] > 0.3f;
        if (!pink) {
            // the soft lavender greys of pages, tabs and lines take a hint of the accent too
            boolean lavenderGrey = deg >= 245 && deg < 295 && hsl[1] > 0.05f && hsl[1] < 0.55f;
            if (!lavenderGrey || ACCENT == Accent.LAVENDER) return col;
            Color out = fromHsl(ACCENT.hue, hsl[1] * 0.75f, hsl[2]);
            return new Color(out.getRed(), out.getGreen(), out.getBlue(), col.getAlpha());
        }
        float l = Math.max(0f, Math.min(1f, hsl[2] + (hsl[2] < 0.9f ? ACCENT.light : 0)));
        Color out = fromHsl(ACCENT.hue, Math.min(1f, hsl[1] * ACCENT.sat), l);
        return new Color(out.getRed(), out.getGreen(), out.getBlue(), col.getAlpha());
    }

    private static Color night(Color col) {
        if (!DARK || col == null) return col;
        int a = col.getAlpha();
        Integer n = NIGHT.get(col.getRGB() & 0xFFFFFF);
        if (n != null) return new Color((n & 0xFFFFFF) | (a << 24), true);
        float[] hsl = hsl(col);
        float h = hsl[0], s = hsl[1], l = hsl[2];
        if (l >= 0.86f || (s < 0.5f && l >= 0.74f)) { // pale backgrounds, fills and borders go dark
            l = 0.12f + (1 - l) * 0.95f;
            s *= 0.55f;
        } else if (l <= 0.40f) { // dark text and outlines go light
            l = 0.93f - l * 0.55f;
            s *= 0.8f;
        } else { // bright accents stay bright, just a touch softer
            l = Math.min(l, 0.72f);
            s *= 0.92f;
        }
        Color out = fromHsl(h, s, l);
        return new Color(out.getRed(), out.getGreen(), out.getBlue(), a);
    }

    /** "#1F8A70" for HTML in labels and tooltips. */
    static String hex(int rgb) {
        Color c = c(rgb);
        return String.format("#%02X%02X%02X", c.getRed(), c.getGreen(), c.getBlue());
    }

    private static float[] hsl(Color c) {
        float r = c.getRed() / 255f, g = c.getGreen() / 255f, b = c.getBlue() / 255f;
        float max = Math.max(r, Math.max(g, b)), min = Math.min(r, Math.min(g, b));
        float l = (max + min) / 2, h = 0, s = 0;
        if (max != min) {
            float d = max - min;
            s = l > 0.5f ? d / (2 - max - min) : d / (max + min);
            if (max == r) h = (g - b) / d + (g < b ? 6 : 0);
            else if (max == g) h = (b - r) / d + 2;
            else h = (r - g) / d + 4;
            h /= 6;
        }
        return new float[]{h, s, l};
    }

    private static Color fromHsl(float h, float s, float l) {
        if (s == 0) {
            int v = Math.round(l * 255);
            return new Color(v, v, v);
        }
        float q = l < 0.5f ? l * (1 + s) : l + s - l * s, p = 2 * l - q;
        return new Color(clamp(hue(p, q, h + 1f / 3)), clamp(hue(p, q, h)), clamp(hue(p, q, h - 1f / 3)));
    }

    private static float hue(float p, float q, float t) {
        if (t < 0) t += 1;
        if (t > 1) t -= 1;
        if (t < 1f / 6) return p + (q - p) * 6 * t;
        if (t < 1f / 2) return q;
        if (t < 2f / 3) return p + (q - p) * (2f / 3 - t) * 6;
        return p;
    }

    private static int clamp(float v) {
        return Math.max(0, Math.min(255, Math.round(v * 255)));
    }

    /** Dark colours for the plain Swing bits (dialogs, file picker, tooltips, scroll bars, menus). */
    static void installUi() {
        UIManager.put("ComboBoxUI", RoundCombo.class.getName()); // rounded drop-downs, day and night
        UIManager.put(RoundCombo.class.getName(), RoundCombo.class);
        if (!DARK) { // light: menus in the pup's colours too (the Item finder's Category menu, 2.34.0)
            Color pink = c(GLASS ? 0xFBD5E6 : 0xFFE2EE), white = c(0xFFFFFF), ink = c(0x33294A);
            for (String k : new String[]{"PopupMenu.background", "Menu.background", "MenuItem.background"}) UIManager.put(k, white);
            for (String k : new String[]{"Menu.foreground", "MenuItem.foreground", "Menu.selectionForeground", "MenuItem.selectionForeground"}) UIManager.put(k, ink);
            for (String k : new String[]{"Menu.selectionBackground", "MenuItem.selectionBackground"}) UIManager.put(k, pink);
            UIManager.put("PopupMenu.border", BorderFactory.createLineBorder(c(0xE7E0FB), 2));
            return;
        }
        Color bg = c(0xE9E2F3), card = WHITE, text = BLACK, line = c(0xD5C9E4), field = c(0xFFF9FB), sel = c(0xFFE2EE);
        String[] backs = {"Panel.background", "OptionPane.background", "Viewport.background", "ScrollPane.background",
                "ScrollBar.background", "ScrollBar.track", "TabbedPane.background", "SplitPane.background", "ToolBar.background",
                "Button.background", "CheckBox.background", "RadioButton.background", "ToggleButton.background", "Label.background",
                "MenuBar.background", "PopupMenu.background", "Menu.background", "MenuItem.background", "FileChooser.background"};
        for (String k : backs) UIManager.put(k, bg);
        String[] fores = {"Panel.foreground", "OptionPane.messageForeground", "OptionPane.foreground", "Label.foreground",
                "Button.foreground", "CheckBox.foreground", "RadioButton.foreground", "ToggleButton.foreground", "TitledBorder.titleColor",
                "Menu.foreground", "MenuItem.foreground", "List.foreground", "Table.foreground", "Tree.textForeground",
                "TextField.foreground", "TextArea.foreground", "TextPane.foreground", "EditorPane.foreground", "ComboBox.foreground",
                "FormattedTextField.foreground", "PasswordField.foreground", "Spinner.foreground", "TableHeader.foreground"};
        for (String k : fores) UIManager.put(k, text);
        String[] fields = {"TextField.background", "TextArea.background", "TextPane.background", "EditorPane.background",
                "FormattedTextField.background", "PasswordField.background", "List.background", "Table.background", "Tree.background",
                "Tree.textBackground", "ComboBox.background", "Spinner.background", "TableHeader.background"};
        for (String k : fields) UIManager.put(k, field);
        String[] sels = {"TextField.selectionBackground", "TextArea.selectionBackground", "TextPane.selectionBackground",
                "List.selectionBackground", "Table.selectionBackground", "Tree.selectionBackground", "ComboBox.selectionBackground",
                "MenuItem.selectionBackground", "Menu.selectionBackground", "EditorPane.selectionBackground"};
        for (String k : sels) UIManager.put(k, sel);
        String[] selFore = {"TextField.selectionForeground", "TextArea.selectionForeground", "List.selectionForeground",
                "Table.selectionForeground", "Tree.selectionForeground", "ComboBox.selectionForeground", "MenuItem.selectionForeground"};
        for (String k : selFore) UIManager.put(k, text);
        for (String k : new String[]{"TextField.caretForeground", "TextArea.caretForeground", "TextPane.caretForeground", "EditorPane.caretForeground"})
            UIManager.put(k, c(0xD63F7E));
        UIManager.put("ToolTip.background", card);
        UIManager.put("ToolTip.foreground", text);
        UIManager.put("ToolTip.border", javax.swing.BorderFactory.createLineBorder(line));
        UIManager.put("ScrollBar.thumb", line);
        UIManager.put("ScrollBar.thumbHighlight", line);
        UIManager.put("ScrollBar.thumbShadow", line);
        UIManager.put("ScrollBar.thumbDarkShadow", bg);
        UIManager.put("Separator.foreground", line);
        UIManager.put("control", bg);
        UIManager.put("controlText", text);
        UIManager.put("text", field);
        UIManager.put("textText", text);
        UIManager.put("window", bg);
        UIManager.put("info", card);
        UIManager.put("infoText", text);
        UIManager.put("Table.gridColor", line);
    }
}
