package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import java.awt.*;
import java.awt.event.*;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.Consumer;

/**
 * A drop-down you can type in to search: the list narrows to the names with what you typed in them (ones that
 * start with it first). Enter or a click picks one; leaving it half-typed goes back to what was picked.
 */
final class SearchCombo {
    private SearchCombo() {
    }

    static JComboBox<String> of(List<String> all, String selected, Consumer<String> onPick) {
        DefaultComboBoxModel<String> model = new DefaultComboBoxModel<>(all.toArray(new String[0]));
        JComboBox<String> box = new JComboBox<>(model);
        box.setEditable(true);
        box.setMaximumRowCount(12);
        final String[] picked = {all.contains(selected) ? selected : all.isEmpty() ? null : all.get(0)};
        final boolean[] quiet = {false};
        box.setSelectedItem(picked[0]);
        box.setToolTipText("Type to search");

        JTextField tf = (JTextField) box.getEditor().getEditorComponent();
        tf.setOpaque(false);
        tf.setBorder(new EmptyBorder(0, 0, 0, 0));
        tf.setFont(Cute.font(Font.PLAIN, 13));
        tf.setForeground(Pixel.INK);
        tf.setCaretColor(Pixel.PINK);
        tf.setSelectionColor(Pixel.PINK_SOFT);
        tf.setSelectedTextColor(Pixel.INK);

        Runnable restore = () -> {
            quiet[0] = true;
            model.removeAllElements();
            for (String n : all) model.addElement(n);
            box.setSelectedItem(picked[0]);
            quiet[0] = false;
        };

        tf.addKeyListener(new KeyAdapter() {
            @Override
            public void keyPressed(KeyEvent e) {
                // typing over the picked name starts a fresh search instead of adding to it
                char c = e.getKeyChar();
                if (c != KeyEvent.CHAR_UNDEFINED && !Character.isISOControl(c) && !e.isControlDown()
                        && tf.getSelectedText() == null && tf.getText().equals(picked[0])) tf.setText("");
            }

            @Override
            public void keyReleased(KeyEvent e) {
                int k = e.getKeyCode();
                if (k == KeyEvent.VK_UP || k == KeyEvent.VK_DOWN || k == KeyEvent.VK_ENTER || k == KeyEvent.VK_ESCAPE
                        || k == KeyEvent.VK_TAB || k == KeyEvent.VK_SHIFT || k == KeyEvent.VK_CONTROL || k == KeyEvent.VK_ALT
                        || k == KeyEvent.VK_LEFT || k == KeyEvent.VK_RIGHT || k == KeyEvent.VK_HOME || k == KeyEvent.VK_END) return;
                String text = tf.getText();
                int caret = tf.getCaretPosition();
                List<String> hits = matches(all, text);
                quiet[0] = true;
                model.removeAllElements();
                for (String n : hits) model.addElement(n);
                model.setSelectedItem(null);
                tf.setText(text);
                tf.setCaretPosition(Math.min(caret, text.length()));
                quiet[0] = false;
                box.hidePopup();
                if (!hits.isEmpty()) box.showPopup();
            }
        });
        box.addActionListener(e -> {
            if (quiet[0]) return;
            Object item = box.getSelectedItem();
            String choice = item instanceof String && all.contains(item) ? (String) item : null;
            if (choice == null && "comboBoxEdited".equals(e.getActionCommand()) && model.getSize() > 0
                    && !all.contains(tf.getText())) choice = model.getElementAt(0);   // Enter: the first match
            if (choice == null) return;
            boolean changed = !choice.equals(picked[0]);
            picked[0] = choice;
            SwingUtilities.invokeLater(() -> {
                restore.run();
                if (changed) onPick.accept(picked[0]);
            });
        });
        tf.addFocusListener(new FocusAdapter() {
            @Override
            public void focusGained(FocusEvent e) {
                box.repaint();   // the pink outline while you type
            }

            @Override
            public void focusLost(FocusEvent e) {
                box.repaint();
                if (!e.isTemporary()) SwingUtilities.invokeLater(restore);
            }
        });
        tf.addMouseListener(new MouseAdapter() {
            @Override
            public void mousePressed(MouseEvent e) {
                if (!box.isPopupVisible()) {
                    SwingUtilities.invokeLater(tf::selectAll);   // ready to type over
                    box.showPopup();
                }
            }
        });
        return box;
    }

    /** The names with the text in them, case ignored: the ones that start with it (or a word of them that does) first. */
    static List<String> matches(List<String> all, String text) {
        String q = text == null ? "" : text.trim().toLowerCase(Locale.ROOT);
        if (q.isEmpty()) return new ArrayList<>(all);
        List<String> first = new ArrayList<>(), word = new ArrayList<>(), rest = new ArrayList<>();
        for (String n : all) {
            String l = n.toLowerCase(Locale.ROOT);
            if (l.startsWith(q)) first.add(n);
            else if (l.contains(" " + q)) word.add(n);
            else if (l.contains(q)) rest.add(n);
        }
        first.addAll(word);
        first.addAll(rest);
        return first;
    }
}
