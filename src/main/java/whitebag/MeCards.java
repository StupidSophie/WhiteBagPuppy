package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import java.awt.*;
import java.awt.image.BufferedImage;
import java.util.List;
import java.util.Locale;

/** Building blocks for the Characters and Vault pages (under Me): soft rounded blocks, stat grids and columns. */
final class MeCards {
    private MeCards() {
    }

    /** A soft lavender rounded block that holds one thing (a character, a chest...). Stacked from the top. */
    static class Block extends JPanel {
        Block() {
            setOpaque(false);
            setLayout(new BoxLayout(this, BoxLayout.Y_AXIS));
            setBorder(new EmptyBorder(14, 16, 16, 16));
            setAlignmentX(LEFT_ALIGNMENT);
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            g.setColor(Pixel.PAGE);
            g.fill(Pixel.round(0, 0, getWidth(), getHeight(), 16));
            g.dispose();
        }
    }

    /**
     * The top of a block: a picture in a white tile, a title, a line under it, and on the right a bigger number with
     * a small line (fame, item count...). An optional pill after the title ("Seasonal").
     */
    static JComponent header(BufferedImage pic, String title, String pill, String line, String right, String rightSmall) {
        JComponent c = new JComponent() {
            @Override
            public Dimension getPreferredSize() {
                return new Dimension(300, pic == null ? 42 : 58);
            }

            @Override
            public Dimension getMaximumSize() {
                return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                int w = getWidth(), h = getHeight(), x = 0;
                if (pic != null) {
                    g.setColor(Pixel.SHEET);
                    g.fill(Pixel.round(0, 0, 56, 56, 14));
                    Sharp.draw(g, pic, 28, 28);
                    x = 70;
                }
                int rw = 0;
                if (right != null && !right.isEmpty()) {
                    g.setFont(Cute.heavy(17));
                    FontMetrics rf = g.getFontMetrics();
                    rw = rf.stringWidth(right);
                    g.setColor(Pixel.INK);
                    g.drawString(right, w - rw, h / 2 - (rightSmall == null ? -6 : 2));
                    if (rightSmall != null && !rightSmall.isEmpty()) {
                        g.setFont(Cute.font(Font.PLAIN, 11.5f));
                        FontMetrics sf = g.getFontMetrics();
                        int sw = sf.stringWidth(rightSmall);
                        rw = Math.max(rw, sw);
                        g.setColor(Pixel.MUTED);
                        g.drawString(rightSmall, w - sw, h / 2 + 15);
                    }
                }
                int room = w - x - rw - 16;
                g.setFont(Cute.heavy(16));
                FontMetrics tf = g.getFontMetrics();
                String t = fit(g, title, room - (pill == null ? 0 : 70));
                g.setColor(Pixel.INK);
                int ty = h / 2 - 3;
                g.drawString(t, x, ty);
                if (pill != null && !pill.isEmpty()) {
                    g.setFont(Cute.font(Font.BOLD, 10.5f));
                    FontMetrics pf = g.getFontMetrics();
                    int px = x + tf.stringWidth(t) + 8, pw = pf.stringWidth(pill) + 14;
                    g.setColor(Pixel.PINK_SOFT);
                    g.fill(Pixel.round(px, ty - 14, pw, 18, 9));
                    g.setColor(Pixel.PINK_INK);
                    g.drawString(pill, px + 7, ty - 1);
                }
                g.setFont(Cute.font(Font.PLAIN, 12.5f));
                g.setColor(Pixel.MUTED);
                g.drawString(fit(g, line, room), x, ty + 19);
                g.dispose();
            }
        };
        c.setAlignmentX(Component.LEFT_ALIGNMENT);
        return c;
    }

    /**
     * Eight stats as four-across cells: the name, then the value out of the class's max, or a green MAX.
     * {@code max} may be null (unknown class).
     */
    static JComponent stats(int[] stats, int[] max) {
        String[] names = {"HP", "MP", "ATT", "DEF", "SPD", "DEX", "VIT", "WIS"};
        JComponent c = new JComponent() {
            @Override
            public Dimension getPreferredSize() {
                return new Dimension(300, 2 * 40 + 6);
            }

            @Override
            public Dimension getMaximumSize() {
                return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                int cw = (getWidth() - 3 * 6) / 4;
                for (int k = 0; k < 8; k++) {
                    int x = (k % 4) * (cw + 6), y = (k / 4) * 46;
                    boolean full = max != null && max[k] > 0 && stats[k] >= max[k];
                    g.setColor(full ? Theme.c(0xE3F6EC) : Pixel.SHEET);
                    g.fill(Pixel.round(x, y, cw, 40, 10));
                    g.setFont(Cute.font(Font.BOLD, 10.5f));
                    g.setColor(full ? Theme.c(0x1F8A5C) : Pixel.MUTED);
                    g.drawString(names[k], x + 10, y + 16);
                    g.setFont(Cute.heavy(13.5f));
                    g.setColor(full ? Theme.c(0x1F8A5C) : Pixel.INK);
                    String v = full ? stats[k] + " MAX" : String.valueOf(stats[k]);
                    g.drawString(v, x + 10, y + 33);
                    if (!full && max != null && max[k] > 0) {
                        FontMetrics fm = g.getFontMetrics();
                        g.setFont(Cute.font(Font.PLAIN, 11));
                        g.setColor(Pixel.MUTED);
                        g.drawString("/" + max[k], x + 10 + fm.stringWidth(v) + 1, y + 33);
                    }
                }
                g.dispose();
            }
        };
        c.setAlignmentX(Component.LEFT_ALIGNMENT);
        return c;
    }

    /** "6/8 maxed" with a row of eight dots (green for each maxed stat). */
    static JComponent maxedDots(int maxed) {
        JComponent c = new JComponent() {
            @Override
            public Dimension getPreferredSize() {
                return new Dimension(200, 18);
            }

            @Override
            public Dimension getMaximumSize() {
                return new Dimension(Integer.MAX_VALUE, 18);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                for (int k = 0; k < 8; k++) {
                    g.setColor(k < maxed ? Pixel.GREEN : Theme.c(0xDDD3EA));
                    g.fill(new java.awt.geom.Ellipse2D.Double(k * 14, 4, 10, 10));
                }
                g.setFont(Cute.font(Font.BOLD, 12));
                g.setColor(maxed == 8 ? Theme.c(0x1F8A5C) : Pixel.INK);
                g.drawString(maxed == 8 ? "8/8 maxed!" : maxed + "/8 maxed", 8 * 14 + 6, 14);
                g.dispose();
            }
        };
        c.setAlignmentX(Component.LEFT_ALIGNMENT);
        return c;
    }

    /**
     * 2.34.62: a quiet "Forget" link at the bottom right of a character's block (it was a full-size button on a row of
     * its own on every card). Underlined on hover.
     */
    static JComponent forgetLink(String tip, Runnable forget) {
        return quietLink("Forget", tip, forget);
    }

    /** A quiet text link (underlined on hover) on the right of its row. */
    static JComponent quietLink(String word, String tip, Runnable forget) {
        JLabel l = new JLabel(word);
        l.setFont(Cute.font(Font.BOLD, 12));
        l.setForeground(Pixel.MUTED);
        l.setToolTipText(tip);
        l.setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
        l.addMouseListener(new java.awt.event.MouseAdapter() {
            @Override
            public void mouseClicked(java.awt.event.MouseEvent e) {
                forget.run();
            }

            @Override
            public void mouseEntered(java.awt.event.MouseEvent e) {
                l.setText("<html><u>" + word + "</u></html>");
                l.setForeground(Pixel.PINK_INK);
            }

            @Override
            public void mouseExited(java.awt.event.MouseEvent e) {
                l.setText(word);
                l.setForeground(Pixel.MUTED);
            }
        });
        JPanel row = new JPanel(new FlowLayout(FlowLayout.RIGHT, 0, 0));
        row.setOpaque(false);
        row.add(l);
        row.setAlignmentX(Component.LEFT_ALIGNMENT);
        row.setMaximumSize(new Dimension(Integer.MAX_VALUE, row.getPreferredSize().height));
        return row;
    }

    /** A small caps label inside a block ("EQUIPPED"). */
    static JLabel label(String text) {
        JLabel l = new JLabel(text.toUpperCase(Locale.ROOT));
        l.setFont(Cute.font(Font.BOLD, 10.5f));
        l.setForeground(Pixel.MUTED);
        l.setAlignmentX(Component.LEFT_ALIGNMENT);
        l.setBorder(new EmptyBorder(0, 0, 4, 0));
        return l;
    }

    /** Item slots, {@code perRow} to a row. */
    static void items(JComponent into, List<Integer> ids, int perRow) {
        for (int k = 0; k < ids.size(); k += perRow) {
            JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
            row.setOpaque(false);
            row.add(new AboutMe.ItemStrip(ids.subList(k, Math.min(ids.size(), k + perRow)), null));
            row.setMaximumSize(new Dimension(Integer.MAX_VALUE, row.getPreferredSize().height));
            row.setAlignmentX(Component.LEFT_ALIGNMENT);
            into.add(row);
        }
    }

    /** How many item slots fit across a block this wide. */
    static int perRow(int blockWidth) {
        return Math.max(4, (blockWidth - 32) / 50);
    }

    /** Blocks in {@code cols} columns, each column stacked from the top. */
    static JComponent columns(List<JComponent> blocks, int cols) {
        JPanel row = new JPanel(new GridLayout(1, cols, 14, 0));
        row.setOpaque(false);
        JPanel[] col = new JPanel[cols];
        int[] h = new int[cols];
        for (int i = 0; i < cols; i++) {
            col[i] = new JPanel();
            col[i].setOpaque(false);
            col[i].setLayout(new BoxLayout(col[i], BoxLayout.Y_AXIS));
            row.add(col[i]);
        }
        for (JComponent b : blocks) { // each goes in the shortest column
            int c = 0;
            for (int i = 1; i < cols; i++) if (h[i] < h[c]) c = i;
            if (col[c].getComponentCount() > 0) col[c].add(Box.createVerticalStrut(14));
            col[c].add(b);
            h[c] += b.getPreferredSize().height + 14;
        }
        for (JPanel c : col) c.add(Box.createVerticalGlue());
        row.setAlignmentX(Component.LEFT_ALIGNMENT);
        return row;
    }

    /** Number tiles side by side (Pixel.statTile). */
    static JComponent tiles(JComponent... t) {
        JPanel p = new JPanel(new GridLayout(1, t.length, 12, 0));
        p.setOpaque(false);
        for (JComponent c : t) p.add(c);
        p.setAlignmentX(Component.LEFT_ALIGNMENT);
        p.setMaximumSize(new Dimension(Integer.MAX_VALUE, 104));
        return p;
    }

    static String fit(Graphics2D g, String s, int w) {
        if (s == null) return "";
        FontMetrics fm = g.getFontMetrics();
        if (fm.stringWidth(s) <= w) return s;
        while (s.length() > 1 && fm.stringWidth(s + "…") > w) s = s.substring(0, s.length() - 1);
        return s + "…";
    }
}
