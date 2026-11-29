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
        comboBox.setRenderer(new DefaultListCellRenderer() {
            @Override
            public Component getListCellRendererComponent(JList<?> list, Object value, int index, boolean sel, boolean focus) {
                JLabel l = (JLabel) super.getListCellRendererComponent(list, value, index, sel, false);
                l.setFont(Cute.font(Font.PLAIN, 13));
                l.setBorder(new EmptyBorder(5, index < 0 ? 0 : 10, 5, 10));
                l.setOpaque(index >= 0);
                l.setBackground(sel ? Pixel.PINK_SOFT : Pixel.SHEET);
                l.setForeground(Pixel.INK);
                return l;
            }
        });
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
        boolean focus = comboBox.hasFocus() || isPopupVisible(comboBox);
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
        BasicComboPopup p = new BasicComboPopup(comboBox);
        p.setBorder(BorderFactory.createCompoundBorder(BorderFactory.createLineBorder(Pixel.LINE), new EmptyBorder(4, 0, 4, 0)));
        p.getList().setBackground(Pixel.SHEET);
        return p;
    }
}
