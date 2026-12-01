package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import java.awt.*;
import java.awt.event.KeyEvent;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.geom.RoundRectangle2D;
import java.awt.image.BufferedImage;

/**
 * The app's pop-up boxes in the fresh look: a rounded card with the pup (happy for news, ears up for a question, sad for
 * a warning), a bold title, the message, and pill buttons (the main one pink). Same calls and answers as JOptionPane,
 * so a call site only swaps the class name. Enter picks the main button, Esc cancels.
 */
final class CuteDialog {
    private CuteDialog() {
    }

    // ---------------------------------------------------------------- JOptionPane's calls

    static void showMessageDialog(Component parent, Object message) {
        showMessageDialog(parent, message, "White Bag Puppy", JOptionPane.INFORMATION_MESSAGE);
    }

    static void showMessageDialog(Component parent, Object message, String title, int type) {
        show(parent, message, title, type, new String[]{"OK"}, 0, null);
    }

    static int showConfirmDialog(Component parent, Object message) {
        return showConfirmDialog(parent, message, "White Bag Puppy", JOptionPane.YES_NO_CANCEL_OPTION, JOptionPane.QUESTION_MESSAGE);
    }

    static int showConfirmDialog(Component parent, Object message, String title, int optionType) {
        return showConfirmDialog(parent, message, title, optionType, JOptionPane.QUESTION_MESSAGE);
    }

    static int showConfirmDialog(Component parent, Object message, String title, int optionType, int type) {
        String[] labels;
        int[] answers;
        switch (optionType) {
            case JOptionPane.OK_CANCEL_OPTION:
                labels = new String[]{"OK", "Cancel"};
                answers = new int[]{JOptionPane.OK_OPTION, JOptionPane.CANCEL_OPTION};
                break;
            case JOptionPane.YES_NO_OPTION:
                labels = new String[]{"Yes", "No"};
                answers = new int[]{JOptionPane.YES_OPTION, JOptionPane.NO_OPTION};
                break;
            case JOptionPane.YES_NO_CANCEL_OPTION:
                labels = new String[]{"Yes", "No", "Cancel"};
                answers = new int[]{JOptionPane.YES_OPTION, JOptionPane.NO_OPTION, JOptionPane.CANCEL_OPTION};
                break;
            default:
                labels = new String[]{"OK"};
                answers = new int[]{JOptionPane.OK_OPTION};
        }
        int pick = show(parent, message, title, type, labels, 0, null);
        return pick < 0 ? JOptionPane.CLOSED_OPTION : answers[pick];
    }

    static int showOptionDialog(Component parent, Object message, String title, int optionType, int type, Icon icon,
                                Object[] options, Object initial) {
        if (options == null || options.length == 0) return showConfirmDialog(parent, message, title, optionType, type);
        String[] labels = new String[options.length];
        int main = 0;
        for (int i = 0; i < options.length; i++) {
            labels[i] = String.valueOf(options[i]);
            if (options[i] != null && options[i].equals(initial)) main = i;
        }
        return show(parent, message, title, type, labels, main, null);
    }

    /** A box with a text field; returns what was typed, or null if cancelled. */
    static Object showInputDialog(Component parent, Object message, String title, int type, Icon icon, Object[] values, Object initial) {
        JTextField field = Pixel.field(initial == null ? "" : initial.toString(), 26, "");
        int pick = show(parent, message, title, type, new String[]{"OK", "Cancel"}, 0, field);
        return pick == 0 ? field.getText() : null;
    }

    // ---------------------------------------------------------------- the box itself

    /** Shows the box; returns the index of the button pressed, or -1 if it was closed. */
    private static int show(Component parent, Object message, String title, int type, String[] buttons, int main, JTextField field) {
        Window owner = parent == null ? null : parent instanceof Window ? (Window) parent : SwingUtilities.getWindowAncestor(parent);
        JDialog d = new JDialog(owner, title == null ? "White Bag Puppy" : title, Dialog.ModalityType.APPLICATION_MODAL);
        final int[] answer = {-1};
        boolean round = false;
        try {
            d.setUndecorated(true);
            GraphicsDevice gd = GraphicsEnvironment.getLocalGraphicsEnvironment().getDefaultScreenDevice();
            round = gd.isWindowTranslucencySupported(GraphicsDevice.WindowTranslucency.PERPIXEL_TRANSPARENT)
                    && gd.isWindowTranslucencySupported(GraphicsDevice.WindowTranslucency.PERPIXEL_TRANSLUCENT);
            if (round) d.setBackground(new Color(0, 0, 0, 0));
        } catch (Exception ignored) {
        }
        final boolean rounded = round;

        JPanel card = new JPanel(new BorderLayout(18, 0)) {
            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                int w = getWidth(), h = getHeight();
                Shape s = rounded ? new RoundRectangle2D.Double(0.5, 0.5, w - 1, h - 1, 26, 26) : new Rectangle(0, 0, w, h);
                g.setColor(Pixel.SHEET);
                g.fill(s);
                g.setColor(Pixel.LINE);
                g.setStroke(new BasicStroke(1.5f));
                g.draw(s);
                g.dispose();
            }
        };
        card.setOpaque(!rounded);
        card.setBackground(Pixel.SHEET);
        card.setBorder(new EmptyBorder(20, 22, 18, 24));

        // the pup, with a face to match
        BufferedImage pup = pupFor(type);
        JComponent pic = new JComponent() {
            @Override
            public Dimension getPreferredSize() {
                return new Dimension(78, 78);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                Color soft = type == JOptionPane.WARNING_MESSAGE || type == JOptionPane.ERROR_MESSAGE ? Theme.c(0xFFE8EC) : Pixel.PRIMARY_SOFT;
                g.setColor(soft);
                g.fill(new RoundRectangle2D.Double(0, 0, 78, 78, 24, 24));
                if (pup != null) {
                    int s = Math.max(1, 64 / Math.max(pup.getWidth(), pup.getHeight()));
                    int pw = pup.getWidth() * s, ph = pup.getHeight() * s;
                    g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_NEAREST_NEIGHBOR);
                    g.drawImage(pup, (78 - pw) / 2, (78 - ph) / 2 + 2, pw, ph, null);
                }
                g.dispose();
            }
        };
        JPanel left = new JPanel(new BorderLayout());
        left.setOpaque(false);
        left.add(pic, BorderLayout.NORTH);
        card.add(left, BorderLayout.WEST);

        JPanel body = new JPanel();
        body.setOpaque(false);
        body.setLayout(new BoxLayout(body, BoxLayout.Y_AXIS));
        JLabel head = new JLabel(title == null ? "White Bag Puppy" : title);
        head.setFont(Cute.heavy(17));
        head.setForeground(Pixel.INK);
        head.setAlignmentX(Component.LEFT_ALIGNMENT);
        body.add(head);
        body.add(Box.createVerticalStrut(8));
        Component msg = message instanceof Component ? (Component) message : text(String.valueOf(message));
        if (msg instanceof JComponent) ((JComponent) msg).setAlignmentX(Component.LEFT_ALIGNMENT);
        if (msg instanceof JComponent && message instanceof Component) ((JComponent) msg).setOpaque(false);
        body.add(msg);
        if (field != null) {
            body.add(Box.createVerticalStrut(10));
            field.setAlignmentX(Component.LEFT_ALIGNMENT);
            field.setMaximumSize(new Dimension(Integer.MAX_VALUE, field.getPreferredSize().height));
            body.add(field);
        }
        body.add(Box.createVerticalStrut(16));

        JPanel row = new JPanel(new FlowLayout(FlowLayout.RIGHT, 8, 0));
        row.setOpaque(false);
        row.setAlignmentX(Component.LEFT_ALIGNMENT);
        Pixel.Button primary = null;
        for (int i = 0; i < buttons.length; i++) {
            final int k = i;
            Pixel.Button b = new Pixel.Button(buttons[i], i == main);
            b.addActionListener(e -> {
                answer[0] = k;
                d.dispose();
            });
            row.add(b);
            if (i == main) primary = b;
        }
        body.add(row);
        card.add(body, BorderLayout.CENTER);

        // drag it by the card (there's no title bar)
        MouseAdapter drag = new MouseAdapter() {
            Point from;

            @Override
            public void mousePressed(MouseEvent e) {
                from = e.getPoint();
            }

            @Override
            public void mouseDragged(MouseEvent e) {
                if (from == null) return;
                Point at = d.getLocation();
                d.setLocation(at.x + e.getX() - from.x, at.y + e.getY() - from.y);
            }
        };
        card.addMouseListener(drag);
        card.addMouseMotionListener(drag);

        JRootPane root = d.getRootPane();
        root.registerKeyboardAction(e -> d.dispose(), KeyStroke.getKeyStroke(KeyEvent.VK_ESCAPE, 0), JComponent.WHEN_IN_FOCUSED_WINDOW);
        if (primary != null) root.setDefaultButton(primary);
        d.setContentPane(card);
        d.pack();
        if (rounded) d.setShape(new RoundRectangle2D.Double(0, 0, d.getWidth(), d.getHeight(), 26, 26));
        d.setLocationRelativeTo(owner);
        final Component focus = field != null ? field : primary;
        if (focus != null) d.addWindowListener(new java.awt.event.WindowAdapter() {
            @Override
            public void windowOpened(java.awt.event.WindowEvent e) {
                focus.requestFocusInWindow();
            }
        });
        Squeak.boop();
        d.setVisible(true); // waits here until a button is pressed
        return answer[0];
    }

    /** The message as wrapped text (line breaks kept). */
    private static JComponent text(String s) {
        if (s.regionMatches(true, 0, "<html>", 0, 6)) { // already HTML (JOptionPane showed these as formatted text too)
            JLabel l = new JLabel(s);
            l.setFont(Cute.font(Font.PLAIN, 13.5f));
            l.setForeground(Pixel.MUTED);
            return l;
        }
        String html = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\n", "<br>");
        JLabel l = new JLabel("<html><div style='width:" + (s.length() > 60 ? 360 : 0) + "px'>" + html + "</div></html>");
        if (s.length() <= 60) l.setText("<html>" + html + "</html>");
        l.setFont(Cute.font(Font.PLAIN, 13.5f));
        l.setForeground(Pixel.MUTED);
        return l;
    }

    /** The pup for this kind of box: sad for a warning or error, ears up for a question, happy otherwise. */
    private static BufferedImage pupFor(int type) {
        try {
            PixelPup.Face face = type == JOptionPane.WARNING_MESSAGE || type == JOptionPane.ERROR_MESSAGE ? PixelPup.Face.SAD
                    : type == JOptionPane.QUESTION_MESSAGE ? PixelPup.Face.OPEN : PixelPup.Face.HAPPY;
            PixelPup.Ears ears = face == PixelPup.Face.SAD ? PixelPup.Ears.DOWN : PixelPup.Ears.UP;
            PixelPup.Tail tail = face == PixelPup.Face.SAD ? PixelPup.Tail.DOWN : PixelPup.Tail.UP;
            return PixelPup.frame(face, ears, tail, PixelPup.hatFor(java.time.LocalDate.now()), PixelPup.outfitNow());
        } catch (Throwable e) {
            return null;
        }
    }
}
