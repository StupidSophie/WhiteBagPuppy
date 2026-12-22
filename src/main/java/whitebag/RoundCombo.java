package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import javax.swing.plaf.ComponentUI;
import javax.swing.plaf.basic.BasicComboBoxUI;
import javax.swing.plaf.basic.BasicComboPopup;
import javax.swing.plaf.basic.ComboPopup;
import java.awt.*;
import java.awt.geom.Path2D;

/**
 * Drop-down boxes in the fresh look: a rounded white box with a soft edge and a small arrow, and a rounded list.
 * Installed for every combo box in the app (Theme.installUi).
 */
public final class RoundCombo extends BasicComboBoxUI {
    public static ComponentUI createUI(JComponent c) {
        return new RoundCombo();
    }

    @Override
    public void installUI(JComponent c) {
        super.installUI(c);
        c.setOpaque(false);
        c.setFont(Cute.font(Font.PLAIN, 13));
        c.setForeground(Pixel.INK);
        c.setBackground(Pixel.SHEET);
        c.setBorder(new EmptyBorder(6, 10, 6, 6));
        comboBox.setRenderer(new Row(comboBox));
    }

    /** A list row: a rounded pink pill under the one you're on, and a little heart by the current choice. */
    static final class Row extends JLabel implements ListCellRenderer<Object> {
        private final JComboBox<?> box;
        private boolean over, current, inList;

        Row(JComboBox<?> box) {
            this.box = box;
            setFont(Cute.font(Font.PLAIN, 13));
        }

        @Override
        public Component getListCellRendererComponent(JList<?> list, Object value, int index, boolean sel, boolean focus) {
            inList = index >= 0;
            over = inList && sel;
            current = inList && value != null && value.equals(box.getSelectedItem());
            setText(value == null ? " " : value.toString());
            setForeground(over ? Pixel.PINK_INK : Pixel.INK);
            setFont(Cute.font(current ? Font.BOLD : Font.PLAIN, 13));
            setBorder(new EmptyBorder(6, inList ? 26 : 0, 6, 12));
            setOpaque(false);
            return this;
        }

        @Override
        protected void paintComponent(Graphics g0) {
            if (inList) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                if (over) {
                    g.setColor(Pixel.PINK_SOFT);
                    g.fill(Pixel.round(5, 1, getWidth() - 10, getHeight() - 2, 9));
                }
                if (current) heart(g, 10, getHeight() / 2.0 - 4.5, Pixel.PINK);
                g.dispose();
            }
            super.paintComponent(g0);
        }
    }

    /** A tiny heart, 10 by 9, with its top left at x, y. */
    static void heart(Graphics2D g, double x, double y, Color c) {
        Path2D.Double h = new Path2D.Double();
        h.moveTo(x + 5, y + 9);
        h.curveTo(x - 1.5, y + 4.5, x + 0.5, y - 1.5, x + 5, y + 2);
        h.curveTo(x + 9.5, y - 1.5, x + 11.5, y + 4.5, x + 5, y + 9);
        h.closePath();
        g.setColor(c);
        g.fill(h);
    }

    @Override
    protected JButton createArrowButton() {
        JButton b = new JButton() {
            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                int cx = getWidth() / 2 - 2, cy = getHeight() / 2;
                Path2D.Double p = new Path2D.Double();
                p.moveTo(cx - 4, cy - 2);
                p.lineTo(cx, cy + 2);
                p.lineTo(cx + 4, cy - 2);
                g.setColor(Pixel.MUTED);
                g.setStroke(new BasicStroke(1.8f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
                g.draw(p);
                g.dispose();
            }
        };
        b.setContentAreaFilled(false);
        b.setBorderPainted(false);
        b.setFocusPainted(false);
        b.setOpaque(false);
        b.setPreferredSize(new Dimension(22, 10));
        return b;
    }

    @Override
    public void paint(Graphics g0, JComponent c) {
        Graphics2D g = (Graphics2D) g0.create();
        Cute.smooth(g);
        int w = c.getWidth(), h = c.getHeight();
        g.setColor(c.isEnabled() ? Pixel.SHEET : Pixel.LAV_SOFT);
        g.fill(Pixel.round(0, 0, w, h, Math.min(10, h / 2.0)));
        boolean focus = comboBox.hasFocus() || isPopupVisible(comboBox)
                || (comboBox.isEditable() && comboBox.getEditor().getEditorComponent().hasFocus());
        g.setColor(focus ? Pixel.PINK : Pixel.LINE);
        g.setStroke(new BasicStroke(focus ? 2f : 1.2f));
        float o = focus ? 1f : 0.6f;
        g.draw(Pixel.round(o, o, w - 2 * o, h - 2 * o, Math.min(10, h / 2.0) - o));
        g.dispose();
        hasFocus = false; // no square focus box around the text
        super.paint(g0, c);
    }

    @Override
    public void paintCurrentValueBackground(Graphics g, Rectangle bounds, boolean hasFocus) {
        // the rounded box is the background
    }

    @Override
    protected ComboPopup createPopup() {
        BasicComboPopup p = new BasicComboPopup(comboBox) {
            @Override
            protected JScrollPane createScroller() {
                JScrollPane sp = super.createScroller();
                sp.setBorder(BorderFactory.createEmptyBorder());
                sp.setOpaque(false);
                sp.getViewport().setOpaque(false);
                sp.getVerticalScrollBar().setUI(new Pixel.ThinBar());
                sp.getVerticalScrollBar().setPreferredSize(new Dimension(12, 0));
                sp.getVerticalScrollBar().setOpaque(false);
                return sp;
            }

            @Override
            public void show() {
                super.show();
                Pixel.clearPopupCorners(this);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                g.setColor(Pixel.SHEET);
                g.fill(Pixel.round(0, 0, getWidth(), getHeight(), 12));
                g.setColor(Pixel.LINE);
                g.setStroke(new BasicStroke(1.5f));
                g.draw(Pixel.round(0.75, 0.75, getWidth() - 1.5, getHeight() - 1.5, 11));
                g.dispose();
            }
        };
        p.setOpaque(false);
        p.setBorder(new EmptyBorder(5, 2, 5, 2));
        p.getList().setOpaque(false);
        p.getList().setBackground(new Color(0, 0, 0, 0));
        p.getList().setFixedCellHeight(-1);
        return p;
    }
}
