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
            JComboBox<String> fam = new JComboBox<>(names.toArray(new String[0]));
            fam.setSelectedItem(r.family);
            fam.setPreferredSize(new Dimension(190, 30));
            fam.setToolTipText("The enchant (any tier of it), or every unique enchant");
            JComboBox<String> tier = new JComboBox<>(EnchantAlerts.TIERS);
            tier.setSelectedIndex(Math.min(r.minTier, EnchantAlerts.TIERS.length - 1));
            tier.setEnabled(!EnchantAlerts.ANY_UNIQUE.equals(r.family));
            tier.setPreferredSize(new Dimension(130, 30));
            JComboBox<String> sound = SoundMenu.of(EnchantAlerts.SOUNDS, r.sound);
            sound.setPreferredSize(new Dimension(130, 30));
            fam.addActionListener(e -> {
                rules.set(i, new EnchantAlerts.Rule((String) fam.getSelectedItem(), tier.getSelectedIndex(), (String) sound.getSelectedItem()));
                changed();
            });
            tier.addActionListener(e -> {
                rules.set(i, new EnchantAlerts.Rule(r.family, tier.getSelectedIndex(), (String) sound.getSelectedItem()));
                settings.setProperty("enchant.alerts", EnchantAlerts.format(rules));
                save.run();
            });
            sound.addActionListener(e -> {
                rules.set(i, new EnchantAlerts.Rule(r.family, tier.getSelectedIndex(), (String) sound.getSelectedItem()));
                settings.setProperty("enchant.alerts", EnchantAlerts.format(rules));
                save.run();
                EnchantAlerts.play((String) sound.getSelectedItem());
            });
            line.add(fam, g);
            line.add(tier, g);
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
