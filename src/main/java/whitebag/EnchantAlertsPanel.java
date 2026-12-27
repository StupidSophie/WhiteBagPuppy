package whitebag;

import javax.swing.*;
import java.awt.*;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;

/**
 * 2.34.63: the Enchant alerts settings: one row per enchant you want pinged for (the enchant, from what tier, which
 * sound, a button to hear it, Remove), Add an enchant, and whether the Discord post says so. Saved as enchant.alerts
 * and enchant.discord.
 */
final class EnchantAlertsPanel extends JPanel {
    private final Properties settings;
    private final Runnable save;
    private final JPanel rows = new JPanel();
    private final List<EnchantAlerts.Rule> rules;

    EnchantAlertsPanel(Properties settings, Runnable save) {
        this.settings = settings;
        this.save = save;
        this.rules = new ArrayList<>(EnchantAlerts.parse(settings.getProperty("enchant.alerts", "")));
        setOpaque(false);
        setLayout(new BoxLayout(this, BoxLayout.Y_AXIS));
        setAlignmentX(LEFT_ALIGNMENT);
        add(left(Pixel.note("Ping me when a bag has an item with one of these enchants, each with its own sound.")));
        JPanel own = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        own.setOpaque(false);
        own.add(Pixel.note("Add .wav files to the sounds folder to pick them as a sound.  "));
        own.add(SoundMenu.folderLink());
        add(left(own));
        add(Box.createVerticalStrut(8));
        rows.setOpaque(false);
        rows.setLayout(new BoxLayout(rows, BoxLayout.Y_AXIS));
        rows.setAlignmentX(LEFT_ALIGNMENT);
        add(rows);
        add(Box.createVerticalStrut(6));
        JPanel buttons = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        buttons.setOpaque(false);
        buttons.setAlignmentX(LEFT_ALIGNMENT);
        Pixel.Button addOne = new Pixel.Button("Add an enchant", true);
        addOne.addActionListener(e -> {
            List<String> fam = EnchantAlerts.families();
            rules.add(new EnchantAlerts.Rule(fam.contains("Loot Bonus") ? "Loot Bonus" : fam.isEmpty() ? EnchantAlerts.ANY_UNIQUE : fam.get(0), 3, "Sparkle"));
            changed();
        });
        buttons.add(addOne);
        Pixel.Check discord = new Pixel.Check("Also say it in the Discord post", !"false".equals(settings.getProperty("enchant.discord", "true")));
        discord.addActionListener(e -> {
            settings.setProperty("enchant.discord", String.valueOf(discord.isSelected()));
            save.run();
        });
        buttons.add(discord);
        buttons.setMaximumSize(new Dimension(Integer.MAX_VALUE, buttons.getPreferredSize().height + 8));
        add(buttons);
        fill();
    }

    /** As tall as it is now: rows come and go, so a height fixed when the page was built would cut them off. */
    @Override
    public Dimension getMaximumSize() {
        return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
    }

    private static JComponent left(JComponent c) {
        c.setAlignmentX(LEFT_ALIGNMENT);
        return c;
    }

    private void changed() {
        settings.setProperty("enchant.alerts", EnchantAlerts.format(rules));
        save.run();
        fill();
    }

    private void fill() {
        rows.removeAll();
        if (rules.isEmpty()) {
            rows.add(left(Pixel.note("No enchants yet. Press Add an enchant.")));
        }
        List<String> families = new ArrayList<>(EnchantAlerts.families());
        families.add(0, EnchantAlerts.ANY_UNIQUE);
        for (int k = 0; k < rules.size(); k++) {
            final int i = k;
            EnchantAlerts.Rule r = rules.get(i);
            JPanel line = new JPanel(new GridBagLayout());
            line.setOpaque(false);
            line.setAlignmentX(LEFT_ALIGNMENT);
            GridBagConstraints g = new GridBagConstraints();
            g.insets = new Insets(0, 0, 0, 10);
            g.anchor = GridBagConstraints.WEST;

            List<String> names = new ArrayList<>(families);
            if (!names.contains(r.family)) names.add(r.family);   // one the game files don't list (yet)
            final JComboBox<String>[] tierRef = new JComboBox[1], soundRef = new JComboBox[1], kindRef = new JComboBox[1];
            JComboBox<String> fam = SearchCombo.of(names, r.family, picked -> {
                rules.set(i, new EnchantAlerts.Rule(picked, tierRef[0].getSelectedIndex(), (String) soundRef[0].getSelectedItem(),
                        kindRef[0].getSelectedIndex()));
                changed();
            });
            fam.setPreferredSize(new Dimension(200, 30));
            fam.setMinimumSize(fam.getPreferredSize());
            fam.setToolTipText("Type to search, or pick the enchant (any tier of it) or every unique enchant");
            JComboBox<String> tier = new JComboBox<>(EnchantAlerts.TIERS);
            tier.setSelectedIndex(Math.min(r.minTier, EnchantAlerts.TIERS.length - 1));
            tier.setEnabled(!EnchantAlerts.ANY_UNIQUE.equals(r.family));
            tier.setPreferredSize(new Dimension(122, 30));
            tier.setMinimumSize(tier.getPreferredSize());
            JComboBox<String> kind = new JComboBox<>(EnchantAlerts.KINDS);
            kind.setSelectedIndex(r.kind);
            kind.setToolTipText("Only for this kind of item (Any item: weapons, abilities, armor and rings)");
            kind.setPreferredSize(new Dimension(112, 30));
            kind.setMinimumSize(kind.getPreferredSize());
            JComboBox<String> sound = SoundMenu.of(EnchantAlerts.SOUNDS, r.sound);
            sound.setPreferredSize(new Dimension(120, 30));
            sound.setMinimumSize(sound.getPreferredSize());
            tierRef[0] = tier;
            soundRef[0] = sound;
            kindRef[0] = kind;
            Runnable keep = () -> {
                rules.set(i, new EnchantAlerts.Rule(rules.get(i).family, tier.getSelectedIndex(), (String) sound.getSelectedItem(),
                        kind.getSelectedIndex()));
                settings.setProperty("enchant.alerts", EnchantAlerts.format(rules));
                save.run();
            };
            tier.addActionListener(e -> keep.run());
            kind.addActionListener(e -> keep.run());
            sound.addActionListener(e -> {
                keep.run();
                EnchantAlerts.play((String) sound.getSelectedItem());
            });
            line.add(fam, g);
            line.add(tier, g);
            line.add(kind, g);
            line.add(sound, g);
            Pixel.Button hear = new Pixel.Button("Woof", false);
            hear.setToolTipText("Hear this one's sound");
            hear.addActionListener(e -> EnchantAlerts.play((String) sound.getSelectedItem()));
            line.add(hear, g);
            g.weightx = 1;
            g.anchor = GridBagConstraints.EAST;
            g.insets = new Insets(0, 0, 0, 0);
            line.add(MeCards.quietLink("Remove", "Stop pinging for this enchant", () -> {
                rules.remove(i);
                changed();
            }), g);
            line.setMaximumSize(new Dimension(Integer.MAX_VALUE, 36));
            rows.add(line);
            rows.add(Box.createVerticalStrut(6));
        }
        rows.revalidate();
        rows.repaint();
        revalidate();
        Container page = getParent();
        if (page != null) {
            page.revalidate();
            page.repaint();
        }
    }
}
