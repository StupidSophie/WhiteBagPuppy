package whitebag;

import javax.swing.*;
import java.awt.*;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;

/**
 * Private 2.34.x Enchant planner foundation.
 *
 * This first slice deliberately shows only facts the client can read from the live character,
 * vault packets and extracted game XML. Dust prices and roll probabilities are not guessed.
 */
final class EnchantPlannerPage extends MoreTabs.Page {
    private final MeTracker me;
    private final VaultStore vault;
    private final String[] gearNames = {"Weapon", "Ability", "Armor", "Ring"};

    EnchantPlannerPage(MeTracker me, VaultStore vault) {
        this.me = me;
        this.vault = vault;
        ItemXml.whenLoaded = this::changed;
        ItemXml.startLoading();
    }

    @Override
    void prepare() {
        ItemXml.startLoading();
    }

    @Override
    void fill() {
        list.add(AboutMe.left(new Pixel.Heading("enchant planner", 2)));
        gap(4);
        list.add(AboutMe.left(Pixel.note("A little workshop for planning your gear. The pup only uses values read from your game files.")));
        gap(12);

        MeTracker.Thing character = me.character();
        int classType = character == null ? -1 : character.objectType;
        String className = classType < 0 ? "Waiting for character" : AboutMe.objectName(classType, "Unknown class");
        list.add(card("Your class", className));
        gap(8);

        list.add(AboutMe.left(new Pixel.Heading("your gear", 3)));
        int[] equipped = me.equipped();
        int[] rarities = me.equippedRarity();
        if (equipped == null) {
            list.add(AboutMe.left(Pixel.note("Load into the game and the pup will fill in your four equipment slots.")));
        } else {
            for (int i = 0; i < 4; i++) {
                int id = equipped[i];
                String item = id <= 0 ? "Empty" : ItemInfo.of(id).name;
                int rarity = rarities == null ? 0 : rarities[i];
                String rarityName = rarity >= 1 && rarity <= 4 ? Enchant.values()[rarity].label : "No rarity data";
                ItemXml.Info xml = id > 0 ? ItemXml.of(id) : null;
                String slots = xml == null || id <= 0 ? "" : " · slot type " + (xml.slotType > 0 ? xml.slotType : "unknown");
                list.add(card(gearNames[i], item + "  ·  " + rarityName + slots));
                gap(5);
            }
        }

        gap(10);
        list.add(AboutMe.left(new Pixel.Heading("vault & gift chest", 3)));
        VaultStore.Copy copy = vault.copy(Owned.seasonal(character));
        int[] stored = concat(copy.vault, copy.gifts);
        int count = 0;
        for (int id : stored) if (id > 0) count++;
        list.add(AboutMe.left(Pixel.note(count + " stored item(s) available to inspect. This is the live vault snapshot, not a guessed artifact list.")));
        if (count > 0) {
            List<Integer> ids = new ArrayList<>();
            for (int id : stored) if (id > 0) ids.add(id);
            Collections.sort(ids, Comparator.comparing((Integer id) -> ItemInfo.of(id).name, String.CASE_INSENSITIVE_ORDER));
            int shown = Math.min(ids.size(), 36);
            JPanel grid = new JPanel(new GridLayout(0, 2, 8, 4));
            grid.setOpaque(false);
            for (int i = 0; i < shown; i++) {
                int id = ids.get(i);
                ItemInfo info = ItemInfo.of(id);
                JLabel label = new JLabel(info.name);
                label.setFont(Cute.font(Font.PLAIN, 12));
                label.setForeground(Pixel.INK);
                label.setToolTipText("Item type " + id);
                grid.add(label);
            }
            list.add(AboutMe.left(grid));
            if (ids.size() > shown) list.add(AboutMe.left(Pixel.note("Showing the first " + shown + " items; " + (ids.size() - shown) + " more are stored.")));
        } else {
            list.add(AboutMe.left(Pixel.note(copy.at == 0 ? "The pup has not received a vault snapshot yet. Visit your vault in-game." : "No items in the saved vault or gift chest.")));
        }

        gap(12);
        list.add(card("Dust costs & roll odds",
                ItemXml.ready() && !EnchantNames.all().isEmpty()
                        ? "Game enchant names are loaded. Verified dust costs and roll-weight data have not been found yet, so calculations are intentionally disabled."
                        : "Waiting for the extracted game XML. No example prices or probabilities will be presented as real values."));
        gap(6);
        list.add(AboutMe.left(Pixel.note("Next: verify the game's enchant pool, dust costs, lock rules and artifact effects before enabling averages or cheapest-route advice.")));
    }

    private static int[] concat(int[] a, int[] b) {
        int[] out = new int[(a == null ? 0 : a.length) + (b == null ? 0 : b.length)];
        int n = 0;
        if (a != null) for (int v : a) out[n++] = v;
        if (b != null) for (int v : b) out[n++] = v;
        return out;
    }

    private static JComponent card(String heading, String value) {
        JPanel panel = new JPanel();
        panel.setLayout(new BoxLayout(panel, BoxLayout.Y_AXIS));
        panel.setOpaque(true);
        panel.setBackground(Pixel.LAV_SOFT);
        panel.setBorder(BorderFactory.createCompoundBorder(
                BorderFactory.createLineBorder(Pixel.LINE),
                BorderFactory.createEmptyBorder(9, 11, 9, 11)));
        JLabel title = new JLabel(heading);
        title.setFont(Cute.font(Font.BOLD, 12));
        title.setForeground(Pixel.MUTED);
        JLabel body = new JLabel("<html>" + escape(value) + "</html>");
        body.setFont(Cute.font(Font.PLAIN, 13));
        body.setForeground(Pixel.INK);
        panel.add(title);
        panel.add(Box.createVerticalStrut(3));
        panel.add(body);
        panel.setAlignmentX(Component.LEFT_ALIGNMENT);
        panel.setMaximumSize(new Dimension(Integer.MAX_VALUE, panel.getPreferredSize().height + 4));
        return panel;
    }

    private static String escape(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }
}
