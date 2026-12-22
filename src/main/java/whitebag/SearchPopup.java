package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;
import java.awt.*;
import java.awt.event.KeyAdapter;
import java.awt.event.KeyEvent;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.image.BufferedImage;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;

/**
 * The drop-down under the search box: what matches as you type (items, players...), grouped, each with where
 * clicking it takes you. Enter still does the box's own search.
 */
final class SearchPopup {
    /** One thing that matches. */
    static final class Result {
        final String group, name, sub, where;
        final BufferedImage icon;
        final Runnable go;

        Result(String group, String name, String sub, String where, BufferedImage icon, Runnable go) {
            this.group = group;
            this.name = name;
            this.sub = sub;
            this.where = where;
            this.icon = icon;
            this.go = go;
        }
    }

    private final JTextField field;
    private final Function<String, List<Result>> find;
    private final JPopupMenu popup = new JPopupMenu();
    /** The rounded white box the results sit in. */
    private final JPanel list = new JPanel() {
        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            g.setColor(Pixel.SHEET);
            g.fill(Pixel.round(0, 0, getWidth(), getHeight(), 16));
            g.setColor(Pixel.LINE);
            g.setStroke(new BasicStroke(1.2f));
            g.draw(Pixel.round(0.6, 0.6, getWidth() - 1.2, getHeight() - 1.2, 16));
            g.dispose();
        }
    };
    private final Timer debounce;
    private final List<Row> rows = new ArrayList<>();
    private int picked = -1;

    SearchPopup(JTextField field, Function<String, List<Result>> find) {
        this.field = field;
        this.find = find;
        popup.setFocusable(false);
        popup.setBorder(BorderFactory.createEmptyBorder());
        popup.setOpaque(false);
        list.setLayout(new BoxLayout(list, BoxLayout.Y_AXIS));
        list.setOpaque(false);
        list.setBorder(new EmptyBorder(8, 8, 8, 8));
        popup.add(list);
        debounce = new Timer(180, e -> refresh());
        debounce.setRepeats(false);
        field.getDocument().addDocumentListener(new DocumentListener() {
            @Override public void insertUpdate(DocumentEvent e) { debounce.restart(); }
            @Override public void removeUpdate(DocumentEvent e) { debounce.restart(); }
            @Override public void changedUpdate(DocumentEvent e) { debounce.restart(); }
        });
        field.addKeyListener(new KeyAdapter() {
            @Override
            public void keyPressed(KeyEvent e) {
                if (!popup.isVisible()) return;
                if (e.getKeyCode() == KeyEvent.VK_ESCAPE) {
                    popup.setVisible(false);
                    e.consume();
                } else if (e.getKeyCode() == KeyEvent.VK_DOWN || e.getKeyCode() == KeyEvent.VK_UP) {
                    if (rows.isEmpty()) return;
                    picked = (picked + (e.getKeyCode() == KeyEvent.VK_DOWN ? 1 : -1) + rows.size() + 1) % (rows.size() + 1);
                    if (picked == rows.size()) picked = -1;
                    for (int i = 0; i < rows.size(); i++) rows.get(i).repaint();
                    e.consume();
                } else if (e.getKeyCode() == KeyEvent.VK_ENTER && picked >= 0 && picked < rows.size()) {
                    Result r = rows.get(picked).r;
                    popup.setVisible(false);
                    r.go.run();
                    e.consume();
                } else if (e.getKeyCode() == KeyEvent.VK_ENTER) {
                    popup.setVisible(false);
                }
            }
        });
        field.addFocusListener(new java.awt.event.FocusAdapter() {
            @Override
            public void focusLost(java.awt.event.FocusEvent e) {
                // a click on a result arrives before this; close a moment later
                Timer t = new Timer(200, x -> { if (!field.isFocusOwner()) popup.setVisible(false); });
                t.setRepeats(false);
                t.start();
            }
        });
    }

    private void refresh() {
        String q = field.getText().trim();
        if (q.length() < 2 || !field.isShowing()) {
            popup.setVisible(false);
            return;
        }
        List<Result> found;
        try {
            found = find.apply(q);
        } catch (RuntimeException e) {
            found = new ArrayList<>();
        }
        list.removeAll();
        rows.clear();
        picked = -1;
        String group = null;
        for (Result r : found) {
            if (!r.group.equals(group)) {
                group = r.group;
                JLabel h = new JLabel(group.toUpperCase(java.util.Locale.ROOT));
                h.setFont(Cute.font(Font.BOLD, 11));
                h.setForeground(Pixel.MUTED);
                h.setBorder(new EmptyBorder(list.getComponentCount() == 0 ? 2 : 10, 8, 4, 0));
                h.setAlignmentX(Component.LEFT_ALIGNMENT);
                list.add(h);
            }
            Row row = new Row(r, rows.size());
            rows.add(row);
            list.add(row);
        }
        if (rows.isEmpty()) {
            popup.setVisible(false);
            return;
        }
        int w = Math.max(380, field.getWidth() + 120);
        list.setPreferredSize(null);
        Dimension d = list.getPreferredSize();
        popup.setPopupSize(w, d.height + 2);
        if (popup.isVisible()) {
            popup.pack();
            popup.setPopupSize(w, d.height + 2);
            popup.revalidate();
            popup.repaint();
        } else {
            popup.show(field, field.getWidth() - w, field.getHeight() + 6);
            Pixel.clearPopupCorners(list);
        }
        field.requestFocusInWindow();
    }

    /** One result line. */
    private final class Row extends JComponent {
        final Result r;
        final int index;
        boolean over;

        Row(Result r, int index) {
            this.r = r;
            this.index = index;
            setAlignmentX(LEFT_ALIGNMENT);
            setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
            addMouseListener(new MouseAdapter() {
                @Override public void mouseEntered(MouseEvent e) { over = true; repaint(); }
                @Override public void mouseExited(MouseEvent e) { over = false; repaint(); }
                @Override public void mousePressed(MouseEvent e) {
                    popup.setVisible(false);
                    Squeak.boop();
                    r.go.run();
                }
            });
        }

        @Override public Dimension getPreferredSize() { return new Dimension(360, 50); }
        @Override public Dimension getMaximumSize() { return new Dimension(Integer.MAX_VALUE, 50); }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int w = getWidth(), h = getHeight();
            if (over || picked == index) {
                g.setColor(Pixel.LAV_SOFT);
                g.fill(Pixel.round(0, 0, w, h, 12));
            }
            // the picture in a soft tile
            g.setColor(over || picked == index ? Pixel.SHEET : Pixel.LAV_SOFT);
            g.fill(Pixel.round(8, 7, 36, 36, 10));
            if (r.icon != null) Sharp.draw(g, r.icon, 8 + 18, 7 + 18);
            else Sidebar.icon(g, r.group.equals("Players") ? "me" : "loot", 18, 17, Pixel.LAV);
            String where = r.where;
            g.setFont(Cute.font(Font.BOLD, 12));
            FontMetrics wf = g.getFontMetrics();
            int ww = wf.stringWidth(where);
            g.setColor(Pixel.MUTED);
            g.drawString(where, w - ww - 30, h / 2 + 4);
            g.setStroke(new BasicStroke(1.6f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
            int ax = w - 20, ay = h / 2;
            g.drawLine(ax - 6, ay, ax + 2, ay);
            g.drawLine(ax - 1, ay - 3, ax + 2, ay);
            g.drawLine(ax - 1, ay + 3, ax + 2, ay);
            int room = w - ww - 30 - 56 - 10;
            g.setFont(Cute.font(Font.BOLD, 14));
            g.setColor(Pixel.INK);
            g.drawString(fit(g, r.name, room), 56, 22);
            g.setFont(Cute.font(Font.PLAIN, 12));
            g.setColor(Pixel.MUTED);
            g.drawString(fit(g, r.sub, room), 56, 39);
            g.dispose();
        }
    }

    private static String fit(Graphics2D g, String s, int w) {
        if (s == null) return "";
        FontMetrics fm = g.getFontMetrics();
        if (fm.stringWidth(s) <= w) return s;
        while (s.length() > 1 && fm.stringWidth(s + "…") > w) s = s.substring(0, s.length() - 1);
        return s + "…";
    }
}
