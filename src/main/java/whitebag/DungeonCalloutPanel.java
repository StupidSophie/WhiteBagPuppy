package whitebag;

import javax.swing.*;
import java.awt.*;
import java.util.Arrays;
import java.util.List;
import java.util.Properties;

/** 2.34.63: Settings > Dungeon callout: what goes in the call, and a preview of it (see {@link DungeonCallout}). */
final class DungeonCalloutPanel extends JPanel {
    private final Properties settings;
    private final Runnable save;
    private String preview = "";
    private final JComponent previewBox;

    private static final String EXAMPLE_MAP = "Snake Pit", EXAMPLE_SERVER = "USEast";
    private static final List<String> EXAMPLE_MODS = Arrays.asList("MERCA", "RESILIENT_4", "VIGOROUS_1");

    /** 2.34.80: the dungeon sound's saved volume, 0 to 200 (% of the main volume). */
    static int savedDungeonVolume(Properties settings) {
        try {
            return Math.max(0, Math.min(200, Integer.parseInt(settings.getProperty("dungeon.volume", "100").trim())));
        } catch (NumberFormatException e) {
            return 100;
        }
    }

    DungeonCalloutPanel(Properties settings, Runnable save) {
        this.settings = settings;
        this.save = save;
        setOpaque(false);
        setLayout(new BoxLayout(this, BoxLayout.Y_AXIS));
        setAlignmentX(LEFT_ALIGNMENT);

        Pixel.Check on = new Pixel.Check("Copy a call when I enter a dungeon", "true".equals(settings.getProperty("callout.on", "false")));
        on.addActionListener(e -> set("callout.on", String.valueOf(on.isSelected())));
        JPanel switches = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        switches.setOpaque(false);
        switches.add(on);
        add(row(switches));
        // 2.34.80: one switch a line (side by side, the pop-up one was cut off in a narrow window)
        JPanel toast = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        toast.setOpaque(false);
        toast.add(check("Show a pop-up when it's copied", "callout.toast", true));
        add(row(toast));
        // 2.34.80: a sound as you load into a dungeon (works with the call off too)
        JPanel sound = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        sound.setOpaque(false);
        sound.add(check("Play a sound when you load into a dungeon", "dungeon.sound", false));
        add(row(sound));
        // 2.34.80: its own volume, from silent to twice as loud as your other sounds (the main volume is on Home)
        JPanel vol = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        vol.setOpaque(false);
        JLabel volLabel = Pixel.label("Its volume  ");
        VolumeSlider slider = new VolumeSlider(Squeak.dungeonVolume, 200, v -> Squeak.dungeonVolume = v, v -> {
            set("dungeon.volume", String.valueOf(v));
            Squeak.playDungeon();   // a preview
        });
        slider.setToolTipText("How loud the dungeon sound is: 100% is the same as your other sounds, up to twice as loud");
        vol.add(volLabel);
        vol.add(slider);
        add(row(vol));
        add(left(Pixel.note("Pick the sound in Alerts > Sounds, or add dungeon.wav to the sounds folder.")));
        add(Box.createVerticalStrut(4));
        add(left(Pixel.note("The pup copies the call: paste it in game with Ctrl+V and press Enter yourself.")));
        add(left(Pixel.note("It replaces whatever you had copied, so it's off until you turn it on.")));
        add(Box.createVerticalStrut(10));

        add(left(small("Send to")));
        add(Box.createVerticalStrut(4));
        String[] to = {"p", "g", "none"};
        add(row(new LogTabs.Segments(new String[]{"Party  /p", "Guild  /g", "Nearby"},
                Math.max(0, Arrays.asList(to).indexOf(settings.getProperty("callout.to", "p"))), i -> set("callout.to", to[i]))));
        add(Box.createVerticalStrut(10));

        add(left(small("Dungeon name")));
        add(Box.createVerticalStrut(4));
        String[] names = {"short", "full", "none"};
        add(row(new LogTabs.Segments(new String[]{"Short (snake)", "Full (Snake Pit)", "Leave out"},
                Math.max(0, Arrays.asList(names).indexOf(settings.getProperty("callout.name", "short"))), i -> set("callout.name", names[i]))));
        add(Box.createVerticalStrut(10));

        JPanel extras = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        extras.setOpaque(false);
        extras.add(check("Say Join", "callout.join", true));
        extras.add(check("Server (USE)", "callout.server", false));
        extras.add(check("Loot boost (lb)", "callout.loot", true));
        extras.add(check("Dust boost (db)", "callout.dust", false));
        add(row(extras));
        add(Box.createVerticalStrut(8));
        // 2.34.78: which server to call. The pup can only work it out with the realm list, which is off for now
        // (and its guesses could stick to the wrong server), so you can pick yours.
        JPanel serverRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        serverRow.setOpaque(false);
        serverRow.add(small("Your server"));
        java.util.List<String> servers = new java.util.ArrayList<>();
        servers.add(DungeonCallout.WORK_IT_OUT);
        servers.addAll(java.util.Arrays.asList(DungeonCallout.SERVERS));
        String pickedServer = settings.getProperty("callout.serverName", "").trim();
        if (!pickedServer.isEmpty() && !servers.contains(pickedServer)) servers.add(pickedServer);
        JComboBox<String> serverBox = SearchCombo.of(servers, pickedServer.isEmpty() ? DungeonCallout.WORK_IT_OUT : pickedServer,
                v -> set("callout.serverName", v == null || v.equals(DungeonCallout.WORK_IT_OUT) ? "" : v.trim()));
        serverBox.setPreferredSize(new Dimension(170, serverBox.getPreferredSize().height));
        serverRow.add(serverBox);
        serverRow.add(Pixel.note("Work it out knows each server's Nexus by its address; pick one only if it gets it wrong"));
        add(row(serverRow));
        add(Box.createVerticalStrut(2));
        add(left(Pixel.note("Party joined someone on another server? Type /server in the dungeon: the pup copies the call again with the right server.")));
        add(Box.createVerticalStrut(8));
        JPanel modRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        modRow.setOpaque(false);
        modRow.add(check("Modifier calls (synd)", "callout.mods", true));
        modRow.add(check("Modifier names (Resilient IV)", "callout.modnames", true));
        add(row(modRow));
        add(Box.createVerticalStrut(10));

        add(left(small("Only call loot or dust boost from")));
        add(Box.createVerticalStrut(4));
        String[] mins = {"0", "5", "10", "25", "50"};
        JPanel minRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        minRow.setOpaque(false);
        minRow.add(new LogTabs.Segments(new String[]{"Any", "5%", "10%", "25%", "50%"},
                Math.max(0, Arrays.asList(mins).indexOf(settings.getProperty("callout.min", "10"))), i -> set("callout.min", mins[i])));
        minRow.add(Pixel.note("smaller boosts are left out of the call"));
        add(row(minRow));
        add(Box.createVerticalStrut(10));

        JPanel pup = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        pup.setOpaque(false);
        pup.add(check("Add a random puppy line", "callout.puppy", true));
        pup.add(Pixel.note(DungeonCallout.PUPPY.length + " lines, like \"" + DungeonCallout.PUPPY[0] + "\""));
        add(row(pup));
        add(Box.createVerticalStrut(12));

        add(left(small("Preview (an example: Snake Pit on USEast, Syndicate, Resilient IV, Vigorous I, 25% loot, 10% dust)")));
        add(Box.createVerticalStrut(4));
        previewBox = new JComponent() {
            {
                setPreferredSize(new Dimension(600, 46));
                setMinimumSize(new Dimension(100, 46));
                setMaximumSize(new Dimension(Integer.MAX_VALUE, 46));
                setAlignmentX(LEFT_ALIGNMENT);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                int w = getWidth();
                g.setColor(Pixel.LAV_SOFT);
                g.fill(Pixel.round(0, 0, w, 44, 14));
                g.setColor(Pixel.LAV);
                g.draw(Pixel.round(0.5, 0.5, w - 1, 43, 14));
                String count = preview.length() + " / " + DungeonCallout.MAX;
                g.setFont(Cute.font(Font.PLAIN, 11));
                int cw = g.getFontMetrics().stringWidth(count);
                g.setColor(Pixel.MUTED);
                g.drawString(count, w - cw - 12, 27);
                g.setFont(new Font(Font.MONOSPACED, Font.BOLD, 14));
                FontMetrics fm = g.getFontMetrics();
                String call = DungeonCallout.call(settings, EXAMPLE_MAP, EXAMPLE_SERVER, EXAMPLE_MODS, 25, 10);
                String head = call == null ? "" : call;
                String tail = preview.length() > head.length() ? preview.substring(head.length()) : "";
                if (preview.isEmpty()) {
                    g.setFont(Cute.font(Font.PLAIN, 13));
                    g.drawString("Nothing to call: turn on the dungeon name or an extra.", 14, 27);
                } else {
                    g.setColor(Pixel.INK);
                    g.drawString(head, 14, 27);
                    g.setColor(Pixel.PINK_INK);
                    g.drawString(tail, 14 + fm.stringWidth(head), 27);
                }
                g.dispose();
            }
        };
        add(previewBox);
        add(Box.createVerticalStrut(8));
        JPanel buttons = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        buttons.setOpaque(false);
        Pixel.Button copy = new Pixel.Button("Copy it now", false);
        copy.setToolTipText("Copy this preview, to see how it looks in game chat");
        copy.addActionListener(e -> DungeonCallout.copy(preview));
        Pixel.Button another = new Pixel.Button("Another puppy line", false);
        another.addActionListener(e -> {
            puppy = "";   // a new one
            refresh();
        });
        buttons.add(copy);
        buttons.add(another);
        add(row(buttons));
        refresh();
    }

    private static JLabel small(String text) {
        JLabel l = new JLabel(text);
        l.setFont(Cute.font(Font.BOLD, 12));
        l.setForeground(Pixel.MUTED);
        return l;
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

    private static JComponent row(JComponent c) {
        JPanel p = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        p.setOpaque(false);
        p.add(c);
        p.setAlignmentX(LEFT_ALIGNMENT);
        p.setMaximumSize(new Dimension(Integer.MAX_VALUE, p.getPreferredSize().height));
        return p;
    }

    private Pixel.Check check(String text, String key, boolean byDefault) {
        Pixel.Check c = new Pixel.Check(text, "true".equals(settings.getProperty(key, String.valueOf(byDefault))));
        c.addActionListener(e -> set(key, String.valueOf(c.isSelected())));
        return c;
    }

    private void set(String key, String value) {
        settings.setProperty(key, value);
        save.run();
        refresh();
    }

    /** The preview's puppy line: kept while you change the switches, new on Another puppy line (or if it no longer fits). */
    private String puppy = "";

    private void refresh() {
        String built = DungeonCallout.call(settings, EXAMPLE_MAP, EXAMPLE_SERVER, EXAMPLE_MODS, 25, 10);
        if (built == null) {
            preview = "";
        } else if ("false".equals(settings.getProperty("callout.puppy", "true"))) {
            preview = built;
        } else {
            if (puppy.isEmpty() || built.length() + 1 + puppy.length() > DungeonCallout.MAX) puppy = DungeonCallout.puppyLine(built);
            preview = puppy.isEmpty() ? built : built + " " + puppy;
        }
        if (previewBox != null) previewBox.repaint();
    }
}
