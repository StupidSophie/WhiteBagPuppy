package whitebag;

import java.awt.*;

/**
 * Same-size tiles in rows, as many across as fit (up to {@code maxCols}). It asks for room for all of them in one
 * row (so side-by-side cards know when to stack), but wraps when it gets less, and is as tall as its rows.
 */
final class TileGrid implements LayoutManager {
    private final int maxCols, gap;

    TileGrid(int maxCols, int gap) {
        this.maxCols = maxCols;
        this.gap = gap;
    }

    private static Dimension cell(Container p) {
        int w = 0, h = 0;
        for (Component c : p.getComponents()) {
            Dimension d = c.getPreferredSize();
            w = Math.max(w, d.width);
            h = Math.max(h, d.height);
        }
        return new Dimension(w, h);
    }

    /** How many fit across this width (at least 1). */
    int cols(Container p, int width) {
        Dimension c = cell(p);
        if (width <= 0 || c.width == 0) return maxCols;
        return Math.max(1, Math.min(maxCols, (width + gap) / (c.width + gap)));
    }

    private int rows(Container p, int cols) {
        int n = p.getComponentCount();
        return (n + cols - 1) / Math.max(1, cols);
    }

    @Override
    public void layoutContainer(Container p) {
        Insets in = p.getInsets();
        Dimension c = cell(p);
        int cols = cols(p, p.getWidth() - in.left - in.right);
        Component[] k = p.getComponents();
        for (int i = 0; i < k.length; i++)
            k[i].setBounds(in.left + (i % cols) * (c.width + gap), in.top + (i / cols) * (c.height + gap), c.width, c.height);
    }

    @Override
    public Dimension preferredLayoutSize(Container p) {
        Insets in = p.getInsets();
        Dimension c = cell(p);
        int all = Math.min(maxCols, p.getComponentCount());
        int cols = p.getWidth() > 0 ? cols(p, p.getWidth() - in.left - in.right) : maxCols;
        int r = rows(p, cols);
        return new Dimension(in.left + in.right + all * c.width + Math.max(0, all - 1) * gap,
                in.top + in.bottom + r * c.height + Math.max(0, r - 1) * gap);
    }

    @Override
    public Dimension minimumLayoutSize(Container p) {
        Dimension c = cell(p);
        Dimension d = preferredLayoutSize(p);
        return new Dimension(c.width, d.height);
    }

    @Override
    public void addLayoutComponent(String name, Component comp) {
    }

    @Override
    public void removeLayoutComponent(Component comp) {
    }
}
