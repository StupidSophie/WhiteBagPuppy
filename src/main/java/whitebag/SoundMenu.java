package whitebag;

import javax.swing.*;
import javax.swing.event.PopupMenuEvent;
import javax.swing.event.PopupMenuListener;
import java.awt.*;

/** A sound menu: the pup's own sounds, then every sound file in your sounds folder (looked at again each time it opens). */
final class SoundMenu {
    private SoundMenu() {
    }

    static JComboBox<String> of(String[] builtIn, String selected) {
        DefaultComboBoxModel<String> model = new DefaultComboBoxModel<>();
        for (String b : builtIn) model.addElement(b);
        for (String f : Squeak.mine()) model.addElement(f);
        // a file you picked before stays picked even if it's been moved away (it falls back to the built-in sound)
        if (selected != null && model.getIndexOf(selected) < 0 && Squeak.isMine(selected)) model.addElement(selected);
        JComboBox<String> box = new JComboBox<>(model);
        box.setSelectedItem(selected != null && model.getIndexOf(selected) >= 0 ? selected : builtIn[0]);
        box.setMaximumRowCount(14);
        @SuppressWarnings("unchecked")
        ListCellRenderer<Object> look = (ListCellRenderer<Object>) (ListCellRenderer<?>) box.getRenderer();
        box.setRenderer((list, value, index, sel, focus) -> {
            String v = value == null ? "" : value.toString();
            // your files show without ".wav", in the pup's own menu style
            Object shown = Squeak.isMine(v) ? v.substring(0, v.lastIndexOf('.')) : value;
            Component c = look.getListCellRendererComponent((JList<Object>) (JList<?>) list, shown, index, sel, focus);
            if (c instanceof JComponent) ((JComponent) c).setToolTipText(Squeak.isMine(v) ? v + " in your sounds folder" : null);
            return c;
        });
        box.addPopupMenuListener(new PopupMenuListener() {
            @Override
            public void popupMenuWillBecomeVisible(PopupMenuEvent e) {
                java.util.List<String> now = Squeak.mine();
                Object picked = box.getSelectedItem();
                for (int i = model.getSize() - 1; i >= builtIn.length; i--) {
                    String v = model.getElementAt(i);
                    if (!now.contains(v) && !v.equals(picked)) model.removeElementAt(i);
                }
                for (String f : now) if (model.getIndexOf(f) < 0) model.addElement(f);
            }

            @Override
            public void popupMenuWillBecomeInvisible(PopupMenuEvent e) {
            }

            @Override
            public void popupMenuCanceled(PopupMenuEvent e) {
            }
        });
        return box;
    }

    /** "Sounds folder" link that opens it, to drop your own sounds in. */
    static JComponent folderLink() {
        return MeCards.quietLink("Sounds folder", "Open the folder: any .wav you put there shows up in the sound menus", Squeak::openFolder);
    }
}
