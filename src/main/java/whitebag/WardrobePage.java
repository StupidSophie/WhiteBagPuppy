package whitebag;

import javax.swing.*;
import java.awt.*;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.geom.RoundRectangle2D;
import java.awt.image.BufferedImage;

import static whitebag.AboutMe.heading;
import static whitebag.AboutMe.left;
import static whitebag.AboutMe.note;

/** The Wardrobe (under Me): dress the pup in hats and outfits unlocked by badges. */
final class WardrobePage extends MoreTabs.Page {
    WardrobePage() {
        addHierarchyListener(e -> {
            if ((e.getChangeFlags() & java.awt.event.HierarchyEvent.SHOWING_CHANGED) != 0 && isShowing()) changed();
        });
    }

    @Override
    void fill() {
        list.add(heading("wardrobe", Wardrobe.owned() + " of " + Wardrobe.total() + " unlocked"));
        gap(8);
        list.add(note("Dress up the pup at the top of the app. New hats and outfits unlock with badges: hover over a locked one "
                + "to see which. The seasonal hats are always here, and with Seasonal picked the pup wears them by itself: the heart "
                + "headband in February, bunny ears in April, the witch hat in October and the Santa hat in December. Pick a fur and "
                + "colours for the collar and outfits further down: some of those unlock with badges too."));
        gap(12);

        JPanel top = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        top.setOpaque(false);
        top.add(new Preview());
        top.setMaximumSize(new Dimension(Integer.MAX_VALUE, top.getPreferredSize().height));
        list.add(left(top));
        gap(14);

        list.add(heading("hats", null));
        gap(8);
        JPanel hats = grid();
        hats.add(new Choice("Seasonal", null, PixelPup.Hat.NONE, null, PixelPup.wornHat == null, true, () -> Wardrobe.wear((PixelPup.Hat) null)));
        for (PixelPup.Hat h : PixelPup.Hat.values()) {
            String badge = Wardrobe.HATS.get(h);
            hats.add(new Choice(h.label, badge, h, null, PixelPup.wornHat == h, Wardrobe.has(h), () -> Wardrobe.wear(h)));
        }
        hats.setMaximumSize(new Dimension(Integer.MAX_VALUE, hats.getPreferredSize().height));
        list.add(left(hats));
        gap(14);

        list.add(heading("outfits", null));
        gap(8);
        JPanel fits = grid();
        for (PixelPup.Outfit o : PixelPup.Outfit.values()) {
            String badge = Wardrobe.OUTFITS.get(o);
            fits.add(new Choice(o.label, badge, null, o, PixelPup.wornOutfit == o, Wardrobe.has(o), () -> Wardrobe.wear(o)));
        }
        fits.setMaximumSize(new Dimension(Integer.MAX_VALUE, fits.getPreferredSize().height));
        list.add(left(fits));
        gap(14);

        PixelPup.Hat hat = shownHat();
        list.add(heading("fur", null));
        gap(8);
        JPanel furs = grid();
        for (PixelPup.Fur f : PixelPup.Fur.values()) {
            furs.add(new Choice(f.label, Wardrobe.FURS.get(f),
                    () -> PixelPup.frame(PixelPup.Face.OPEN, PixelPup.Ears.UP, PixelPup.Tail.SIDE, hat, PixelPup.outfitNow(), f,
                            PixelPup.collarColour, PixelPup.outfitColours.get(PixelPup.outfitNow())),
                    PixelPup.wornFur == f, Wardrobe.has(f), () -> Wardrobe.wear(f)));
        }
        furs.setMaximumSize(new Dimension(Integer.MAX_VALUE, furs.getPreferredSize().height));
        list.add(left(furs));
        gap(14);

        list.add(heading("collar colour", null));
        gap(8);
        JPanel collars = grid();
        collars.add(new Choice("Usual pink", null, () -> PixelPup.frame(PixelPup.Face.OPEN, PixelPup.Ears.UP, PixelPup.Tail.SIDE,
                PixelPup.Hat.NONE, PixelPup.Outfit.NONE, PixelPup.wornFur, null, null), PixelPup.collarColour == null, true, () -> Wardrobe.collar(null)));
        for (PixelPup.Colour c : PixelPup.Colour.values()) {
            collars.add(new Choice(c.label, Wardrobe.COLOURS.get(c), () -> PixelPup.frame(PixelPup.Face.OPEN, PixelPup.Ears.UP,
                    PixelPup.Tail.SIDE, PixelPup.Hat.NONE, PixelPup.Outfit.NONE, PixelPup.wornFur, c, null),
                    PixelPup.collarColour == c, Wardrobe.has(c), () -> Wardrobe.collar(c)));
        }
        collars.setMaximumSize(new Dimension(Integer.MAX_VALUE, collars.getPreferredSize().height));
        list.add(left(collars));

        // the colour of the outfit the pup has on (each outfit keeps its own)
        PixelPup.Outfit on = PixelPup.outfitNow();
        gap(14);
        list.add(heading("outfit colour", PixelPup.recolourable(on) ? on.label : null));
        gap(8);
        if (!PixelPup.recolourable(on)) {
            list.add(note(on == PixelPup.Outfit.NONE
                    ? "Put an outfit on the pup to pick its colour: the bow tie, bandana, scarf, capes, pyjamas, festive jumper, hoodie and tutu all come in every colour."
                    : on.label + " keeps its own colours. The bow tie, bandana, scarf, capes, pyjamas, festive jumper, hoodie and tutu come in every colour."));
        } else {
            JPanel tints = grid();
            PixelPup.Colour now = PixelPup.outfitColours.get(on);
            tints.add(new Choice("Usual", null, () -> PixelPup.frame(PixelPup.Face.OPEN, PixelPup.Ears.UP, PixelPup.Tail.SIDE,
                    PixelPup.Hat.NONE, on, PixelPup.wornFur, PixelPup.collarColour, null), now == null, true, () -> Wardrobe.colour(on, null)));
            for (PixelPup.Colour c : PixelPup.Colour.values()) {
                tints.add(new Choice(c.label, Wardrobe.COLOURS.get(c), () -> PixelPup.frame(PixelPup.Face.OPEN, PixelPup.Ears.UP,
                        PixelPup.Tail.SIDE, PixelPup.Hat.NONE, on, PixelPup.wornFur, PixelPup.collarColour, c),
                        now == c, Wardrobe.has(c), () -> Wardrobe.colour(on, c)));
            }
            tints.setMaximumSize(new Dimension(Integer.MAX_VALUE, tints.getPreferredSize().height));
            list.add(left(tints));
        }
    }

    private static JPanel grid() {
        JPanel p = new JPanel(new GridLayout(0, 5, 10, 10));
        p.setOpaque(false);
        return p;
    }

    private static PixelPup.Hat shownHat() {
        return PixelPup.hatFor(java.time.LocalDate.now());
    }

    /** The pup as it looks now, big. */
    private static final class Preview extends JComponent {
        Preview() {
            setPreferredSize(new Dimension(PixelPup.W * 6 + 24, PixelPup.H * 6 + 16));
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            g.setColor(Theme.c(0xF8F4FC));
            g.fill(new RoundRectangle2D.Double(0, 0, getWidth() - 1, getHeight() - 1, 18, 18));
            BufferedImage f = PixelPup.frame(PixelPup.Face.HAPPY, PixelPup.Ears.UP, PixelPup.Tail.UP, shownHat(), PixelPup.outfitNow());
            PixelPup.draw(g, f, 12, 8, 6);
            g.dispose();
        }
    }

    /** One hat or outfit: the pup wearing it, its name, and what unlocks it if it's locked. */
    private final class Choice extends JComponent {
        private final String label;
        private final PixelPup.Hat hat;
        private final PixelPup.Outfit outfit;
        private final java.util.function.Supplier<BufferedImage> picture;
        private final boolean worn, open;
        private boolean over;

        /** A fur or colour: the pup as it would look with it. */
        Choice(String label, String badge, java.util.function.Supplier<BufferedImage> picture, boolean worn, boolean open, Runnable wear) {
            this(label, badge, null, null, picture, worn, open, wear);
        }

        Choice(String label, String badge, PixelPup.Hat hat, PixelPup.Outfit outfit, boolean worn, boolean open, Runnable wear) {
            this(label, badge, hat, outfit, null, worn, open, wear);
        }

        private Choice(String label, String badge, PixelPup.Hat hat, PixelPup.Outfit outfit, java.util.function.Supplier<BufferedImage> picture,
                       boolean worn, boolean open, Runnable wear) {
            this.label = label;
            this.hat = hat;
            this.outfit = outfit;
            this.picture = picture;
            this.worn = worn;
            this.open = open;
            setPreferredSize(new Dimension(104, 124));
            Badges.Badge b = badge == null ? null : Badges.byId(badge);
            if (b != null) setToolTipText(open ? "Unlocked with the " + b.name + " badge" : "Unlock with the " + b.name + " badge: " + b.desc);
            setCursor(open ? PixelPup.pawCursor() : Cursor.getDefaultCursor());
            addMouseListener(new MouseAdapter() {
                @Override public void mouseEntered(MouseEvent e) { over = true; repaint(); }
                @Override public void mouseExited(MouseEvent e) { over = false; repaint(); }
                @Override public void mousePressed(MouseEvent e) {
                    if (!open) return;
                    Squeak.boop();
                    wear.run();
                    changed();
                }
            });
            lock = b == null ? "" : b.name;
        }

        private final String lock;

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int w = getWidth(), h = getHeight();
            g.setColor(worn ? Pixel.PINK_SOFT : open ? (over ? Theme.c(0xF7F3FB) : Theme.WHITE) : Theme.c(0xF4F2F7));
            g.fill(new RoundRectangle2D.Double(0, 0, w - 1, h - 1, 14, 14));
            g.setColor(worn ? Pixel.PINK : open ? Pixel.LINE : Theme.c(0xE2DCEA));
            g.setStroke(new BasicStroke(worn ? 2.4f : 1.4f));
            g.draw(new RoundRectangle2D.Double(1, 1, w - 3, h - 3, 13, 13));
            PixelPup.Hat hh = hat != null ? hat : (outfit != null ? PixelPup.Hat.NONE : null);
            PixelPup.Outfit oo = outfit != null ? outfit : PixelPup.Outfit.NONE;
            if (label.equals("Seasonal")) hh = PixelPup.seasonalHat(java.time.LocalDate.now());
            BufferedImage f = picture != null ? picture.get() : PixelPup.frame(PixelPup.Face.OPEN, PixelPup.Ears.UP, PixelPup.Tail.SIDE, hh, oo);
            if (!open) f = grey(f);
            PixelPup.draw(g, f, (w - PixelPup.W * 3) / 2, 4, 3);
            g.setFont(Cute.font(Font.BOLD, 12));
            FontMetrics fm = g.getFontMetrics();
            g.setColor(open ? Pixel.INK : Theme.c(0x9C92AC));
            g.drawString(label, (w - fm.stringWidth(label)) / 2, h - (open ? 12 : 22));
            if (!open) {
                g.setFont(Cute.font(Font.PLAIN, 10));
                FontMetrics f2 = g.getFontMetrics();
                String s = lock;
                while (f2.stringWidth(s) > w - 10 && s.length() > 4) s = s.substring(0, s.length() - 1);
                if (!s.equals(lock)) s = s.trim() + "…";
                g.drawString(s, (w - f2.stringWidth(s)) / 2, h - 8);
            } else if (worn) {
                Cute.drawHeart(g, w - 18, 6, 10, Pixel.PINK);
            }
            g.dispose();
        }
    }

    private static BufferedImage grey(BufferedImage c) {
        BufferedImage out = new BufferedImage(c.getWidth(), c.getHeight(), BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < c.getHeight(); y++) {
            for (int x = 0; x < c.getWidth(); x++) {
                int argb = c.getRGB(x, y), a = argb >>> 24;
                int l = (int) (0.3 * ((argb >> 16) & 255) + 0.59 * ((argb >> 8) & 255) + 0.11 * (argb & 255));
                l = 160 + l / 3;
                out.setRGB(x, y, (a * 55 / 100) << 24 | l << 16 | l << 8 | l);
            }
        }
        return out;
    }
}
