package whitebag;

import java.awt.Graphics2D;
import java.awt.geom.AffineTransform;
import java.awt.geom.Point2D;
import java.awt.image.BufferedImage;
import java.util.Collections;
import java.util.Map;
import java.util.WeakHashMap;

/**
 * 2.34.54: game sprites drawn the way the Discord pictures are: whole-number blocks with a 1px black outline, sized
 * from the whole sprite cell (so every item is drawn at the same scale), and on the screen's own pixels, so Windows'
 * display scale (125%, 150%...) doesn't stretch them again into uneven, blurry blocks.
 *
 * <p>{@link AboutMe#sprite} still hands out a ready-made picture (its size is used for layout); it is remembered here
 * with its plain sprite, and {@link #draw} redraws it from that sprite at the screen's real size.
 */
final class Sharp {
    private Sharp() {
    }

    private static final class Src {
        final BufferedImage raw;
        final int box;

        Src(BufferedImage raw, int box) {
            this.raw = raw;
            this.box = box;
        }
    }

    private static final Map<BufferedImage, Src> MADE = Collections.synchronizedMap(new WeakHashMap<>());

    /** A ready-made sprite picture for {@code box} that {@link #draw} can redraw sharply, or null. */
    static BufferedImage make(BufferedImage raw, int box) {
        if (raw == null || LootImage.isBlank(raw)) return null;
        BufferedImage pic = LootImage.gameIcon(raw, box, null);
        if (pic != null) MADE.put(pic, new Src(raw, box));
        return pic;
    }

    /** Draws a picture from {@link #make} centred on ({@code cx}, {@code cy}); any other picture is drawn as it is. */
    static void draw(Graphics2D g, BufferedImage pic, double cx, double cy) {
        if (pic == null) return;
        Src s = MADE.get(pic);
        if (s == null) {
            g.drawImage(pic, (int) Math.round(cx - pic.getWidth() / 2.0), (int) Math.round(cy - pic.getHeight() / 2.0), null);
            return;
        }
        sprite(g, s.raw, s.box, cx, cy);
    }

    /** Draws a plain game sprite as it would look in a {@code box}-sized slot, centred on ({@code cx}, {@code cy}). */
    static void sprite(Graphics2D g, BufferedImage raw, int box, double cx, double cy) {
        if (raw == null) return;
        int x0 = raw.getWidth(), y0 = raw.getHeight(), x1 = -1, y1 = -1;
        for (int y = 0; y < raw.getHeight(); y++) {
            for (int x = 0; x < raw.getWidth(); x++) {
                if ((raw.getRGB(x, y) >>> 24) == 0) continue;
                x0 = Math.min(x0, x);
                y0 = Math.min(y0, y);
                x1 = Math.max(x1, x);
                y1 = Math.max(y1, y);
            }
        }
        if (x1 < 0) return;
        AffineTransform t = g.getTransform();
        double scale = Math.abs(t.getScaleX()) > 0 ? Math.abs(t.getScaleX()) : 1;
        // the same size step as the Discord pictures (LootImage.sharpIcon), at the screen's real size
        int k = Math.max(1, (int) ((box * scale - 2) / Math.max(raw.getWidth(), raw.getHeight())));
        BufferedImage img = LootImage.thinOutlined(raw, k);
        if (img == null) return;
        int rx = x0 * k, ry = y0 * k, rw = (x1 - x0 + 1) * k + 2, rh = (y1 - y0 + 1) * k + 2; // visible part + outline
        Point2D c = t.transform(new Point2D.Double(cx, cy), null);
        int dx = (int) Math.round(c.getX() - rw / 2.0), dy = (int) Math.round(c.getY() - rh / 2.0);
        g.setTransform(new AffineTransform()); // the screen's own pixels
        try {
            g.drawImage(img, dx, dy, dx + rw, dy + rh, rx, ry, rx + rw, ry + rh, null);
        } finally {
            g.setTransform(t);
        }
    }

    /** A Swing icon for a picture from {@link #make}, drawn sharply. */
    static javax.swing.Icon icon(BufferedImage pic) {
        return new javax.swing.Icon() {
            @Override
            public void paintIcon(java.awt.Component c, java.awt.Graphics g, int x, int y) {
                draw((Graphics2D) g, pic, x + pic.getWidth() / 2.0, y + pic.getHeight() / 2.0);
            }

            @Override
            public int getIconWidth() {
                return pic.getWidth();
            }

            @Override
            public int getIconHeight() {
                return pic.getHeight();
            }
        };
    }
}
