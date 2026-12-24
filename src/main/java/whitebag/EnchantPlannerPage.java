package whitebag;

import javax.swing.*;
import org.w3c.dom.Element;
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
                String enchantData = id <= 0 ? "" : slotDetails(xml);
                list.add(card(gearNames[i], item + "  ·  " + rarityName + slots
                        + (enchantData.isEmpty() ? "" : "\n" + enchantData)));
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
                ItemXml.Info itemXml = ItemXml.of(id);
                String artifact = artifactDetails(itemXml);
                JLabel label = new JLabel("<html>" + escape(info.name)
                        + (artifact.isEmpty() ? "" : "<br><span style='color:#76627f'>" + escape(artifact) + "</span>")
                        + "</html>");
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
        list.add(card("Game data loaded",
                ItemXml.ready() && !EnchantNames.all().isEmpty()
                        ? "Enchantment names are loaded. Equipment XML supplies dust colour, base dust tiers (50 / 65 / 80 / 100), slot chances and pool names. Pool weights and artifact definitions are present in the XML too."
                        : "Waiting for the extracted game XML. No example prices or probabilities will be presented as real values."));
        gap(6);
        list.add(AboutMe.left(Pixel.note("The planner still needs the full rarity surcharge, lock multiplier and artifact interaction rules verified before it can show total costs, averages or a cheapest rolling route.")));
    }

    /** Reads the item's actual EnchantmentSlots attributes from its extracted game XML. */
    private static String slotDetails(ItemXml.Info info) {
        if (info == null) return "";
        Element object = info.element();
        if (object == null) return "";
        org.w3c.dom.NodeList slots = object.getElementsByTagName("EnchantmentSlots");
        if (slots.getLength() == 0) return "";
        Element e = (Element) slots.item(0);
        String dust = e.getAttribute("dustType").replace("Dust", "").toLowerCase(java.util.Locale.ROOT);
        String amounts = e.getAttribute("dustAmounts");
        String chances = e.getAttribute("slotChance");
        String pool = e.getAttribute("enchantmentList");
        StringBuilder out = new StringBuilder();
        if (!dust.isEmpty()) out.append(dust).append(" dust");
        if (!amounts.isEmpty()) out.append(out.length() == 0 ? "" : " · ").append("base costs ").append(amounts);
        if (!chances.isEmpty()) out.append(out.length() == 0 ? "" : " · ").append("slot chances ").append(chances);
        if (!pool.isEmpty()) out.append(out.length() == 0 ? "" : " · ").append(pool);
        return out.toString();
    }

    /** Artifact definitions carry their real pool, dust charge and consumption probability. */
    private static String artifactDetails(ItemXml.Info info) {
        if (info == null) return "";
        Element object = info.element();
        if (object == null) return "";
        org.w3c.dom.NodeList artifacts = object.getElementsByTagName("Artifact");
        if (artifacts.getLength() == 0) return "";
        Element e = (Element) artifacts.item(0);
        String pool = e.getAttribute("list");
        String dust = e.getAttribute("dustType");
        String amount = e.getAttribute("dustAmount");
        String consume = e.getAttribute("consumeProb");
        StringBuilder out = new StringBuilder("Artifact");
        if (!pool.isEmpty()) out.append(" · ").append(pool);
        if (!dust.isEmpty() && !amount.isEmpty()) out.append(" · ").append(amount).append(" ").append(dust);
        if (!consume.isEmpty()) out.append(" · consume chance ").append(consume);
        return out.toString();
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
