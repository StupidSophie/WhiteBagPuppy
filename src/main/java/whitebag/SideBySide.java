package whitebag;

import java.awt.*;

/**
 * Two components side by side, sharing the width by weight (each at least its preferred width) and as tall as the
 * taller one; when the row is too narrow for both, the second goes under the first, full width.
 */
final class SideBySide implements LayoutManager {
    private final int gap;
    private final double firstWeight;

    SideBySide(int gap, double firstWeight) {
        this.gap = gap;
        this.firstWeight = firstWeight;
    }

    private boolean stacked(Container p) {
        if (p.getComponentCount() < 2) return false;
        int w = p.getWidth();
        if (w <= 0) return false;
        Insets in = p.getInsets();
        return w - in.left - in.right < p.getComponent(0).getPreferredSize().width + gap + p.getComponent(1).getPreferredSize().width;
    }

    @Override
    public void layoutContainer(Container p) {
        if (p.getComponentCount() < 2) return;
        Insets in = p.getInsets();
        int w = p.getWidth() - in.left - in.right, x = in.left, y = in.top;
        Component a = p.getComponent(0), b = p.getComponent(1);
        Dimension pa = a.getPreferredSize(), pb = b.getPreferredSize();
        if (stacked(p)) {
            a.setBounds(x, y, w, pa.height);
            b.setBounds(x, y + pa.height + gap, w, pb.height);
            return;
        }
        int room = w - gap;
        int wa = (int) Math.round(room * firstWeight / (firstWeight + 1));
        wa = Math.max(pa.width, Math.min(wa, room - pb.width));
        int h = Math.max(pa.height, pb.height);
        a.setBounds(x, y, wa, h);
        b.setBounds(x + wa + gap, y, room - wa, h);
    }

    @Override
    public Dimension preferredLayoutSize(Container p) {
        if (p.getComponentCount() < 2) return new Dimension(0, 0);
        Insets in = p.getInsets();
        Dimension pa = p.getComponent(0).getPreferredSize(), pb = p.getComponent(1).getPreferredSize();
        if (stacked(p)) return new Dimension(Math.max(pa.width, pb.width) + in.left + in.right, pa.height + gap + pb.height + in.top + in.bottom);
        return new Dimension(pa.width + gap + pb.width + in.left + in.right, Math.max(pa.height, pb.height) + in.top + in.bottom);
    }

    @Override
    public Dimension minimumLayoutSize(Container p) {
        Dimension d = preferredLayoutSize(p);
        if (p.getComponentCount() >= 2) d.width = Math.max(p.getComponent(0).getPreferredSize().width, p.getComponent(1).getPreferredSize().width);
        return d;
    }

    @Override
    public void addLayoutComponent(String name, Component comp) {
    }

    @Override
    public void removeLayoutComponent(Component comp) {
    }
}
