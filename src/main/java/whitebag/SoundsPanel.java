package whitebag;

import javax.swing.*;
import java.awt.*;
import java.util.Properties;

/**
 * 2.34.64, Alerts > Sounds: a sound for every alert in one place. Each one can be the pup's own (your named file like
 * gold.wav, else the pup's sound), one of the pup's other sounds, or any file in your sounds folder.
 */
final class SoundsPanel extends JPanel {
    /** {id, label, colour (0 for none)}: ids are the sound file names, so gold.wav still works with "Pup's own". */
    static final Object[][] BAGS = {
            {"white", "White bag", 0xF5F5F5}, {"red", "Red bag", 0xE53935}, {"orange", "Orange bag", 0xFB8C00},
            {"gold", "Gold bag", 0xFDD835}, {"egg", "Egg basket", 0xF8BBD0}, {"blue", "Blue bag", 0x1E88E5},
            {"cyan", "Cyan bag", 0x26C6DA}};
    static final Object[][] OTHERS = {
            {"divine", "Divine item", 0}, {"shiny", "Shiny item", 0}, {"chat-ping", "Your name in chat", 0},
            {"danger", "Danger (something that's killed you)", 0},
            {"dungeon", "Loading into a dungeon", 0},
            {"proc-matrix", "Protective Matrix procs", 0}, {"proc-ready-matrix", "Protective Matrix ready again", 0},
            {"proc-amulet", "Amulet of Restoration procs", 0}, {"proc-ready-amulet", "Amulet of Restoration ready again", 0},
            {"proc-ready-refinery", "Coral Juice Refinery ready again", 0},
            {"proc-ready-alien", "Miniature Alien Generator ready again", 0}};

    /** Saved as alertsound.&lt;id&gt; ("sound.&lt;bag&gt;" is already the bag's sound on or off, on Home). */
    static final String KEY = "alertsound.";

    private final Properties settings;
    private final Runnable save;

    SoundsPanel(Properties settings, Runnable save) {
        this.settings = settings;
        this.save = save;
        setOpaque(false);
        setLayout(new BoxLayout(this, BoxLayout.Y_AXIS));
        add(left(Pixel.note("Pick a sound for each alert. Pup's own is its usual sound, or your file named for it, like gold.wav.")));
        JPanel own = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        own.setOpaque(false);
        own.add(Pixel.note("Add .wav files to the sounds folder to pick them here too.  "));
        own.add(SoundMenu.folderLink());
        add(row(own));
        add(Box.createVerticalStrut(14));
        add(left(small("Bags")));
        add(Box.createVerticalStrut(6));
        add(grid(BAGS));
        add(Box.createVerticalStrut(14));
        add(left(small("Other alerts")));
        add(Box.createVerticalStrut(6));
        add(grid(OTHERS));
        add(Box.createVerticalStrut(8));
        add(left(Pixel.note("Boosted bags use their colour's sound. A bag with its sound switched off on Home stays quiet.")));
    }

    /** The saved choice for an alert; 2.34.70: one picked before for "Matrix or amulet" carries over to each of them. */
    static String saved(Properties settings, String id) {
        String old = id.startsWith("proc-ready-") ? "proc-ready" : id.startsWith("proc-") ? "proc" : null;
        return settings.getProperty(KEY + id, old == null ? Squeak.OWN : settings.getProperty(KEY + old, Squeak.OWN));
    }

    /** Loads the saved choices into the sound player (at start-up). */
    static void load(Properties settings) {
        for (Object[][] list : new Object[][][]{BAGS, OTHERS}) {
            for (Object[] r : list) {
                String v = saved(settings, (String) r[0]);
                if (Squeak.OWN.equals(v)) Squeak.chosen.remove((String) r[0]);
                else Squeak.chosen.put((String) r[0], v);
            }
        }
    }

    private JComponent grid(Object[][] list) {
        JPanel g = new JPanel(new GridBagLayout());
        g.setOpaque(false);
        g.setAlignmentX(LEFT_ALIGNMENT);
        GridBagConstraints c = new GridBagConstraints();
        c.gridy = 0;
        c.insets = new Insets(3, 0, 3, 12);
        c.anchor = GridBagConstraints.WEST;
        String[] choices = new String[Squeak.BUILT_IN.length + 1];
        choices[0] = Squeak.OWN;
        System.arraycopy(Squeak.BUILT_IN, 0, choices, 1, Squeak.BUILT_IN.length);
        for (Object[] r : list) {
            String id = (String) r[0];
            c.gridx = 0;
            c.weightx = 0;
            g.add(name((String) r[1], (Integer) r[2]), c);
            JComboBox<String> menu = SoundMenu.of(choices, saved(settings, id));
            menu.setPreferredSize(new Dimension(160, 30));
            menu.setMinimumSize(menu.getPreferredSize());
            menu.addActionListener(e -> {
                String v = (String) menu.getSelectedItem();
                if (v == null) return;
                settings.setProperty(KEY + id, v);
                if (Squeak.OWN.equals(v)) Squeak.chosen.remove(id);
                else Squeak.chosen.put(id, v);
                save.run();
            });
            c.gridx = 1;
            g.add(menu, c);
            Pixel.Button hear = new Pixel.Button("Woof", false);
            hear.setToolTipText("Hear it");
            hear.addActionListener(e -> preview(id));
            c.gridx = 2;
            c.weightx = 1;
            g.add(hear, c);
            c.gridy++;
        }
        g.setMaximumSize(new Dimension(Integer.MAX_VALUE, g.getPreferredSize().height));
        return g;
    }

    /** Plays the alert as it would play now. */
    static void preview(String id) {
        boolean was = Squeak.enabled;
        Squeak.enabled = true;
        try {
            switch (id) {
                case "divine": Squeak.playDivine(); break;
                case "shiny": Squeak.playShiny(); break;
                case "chat-ping": Squeak.playPing(); break;
                case "danger": Squeak.playDanger(); break;
                case "proc": Squeak.playProc(); break;
                case "proc-ready": Squeak.playProcReady(); break;
                case "proc-matrix": Squeak.playProc(ProcWatch.Family.MATRIX); break;
                case "proc-amulet": Squeak.playProc(ProcWatch.Family.AMULET); break;
                case "proc-ready-matrix": Squeak.playProcReady(ProcWatch.Family.MATRIX); break;
                case "proc-ready-amulet": Squeak.playProcReady(ProcWatch.Family.AMULET); break;
                case "proc-ready-refinery": Squeak.playProcReady(ProcWatch.Family.REFINERY); break;
                case "proc-ready-alien": Squeak.playProcReady(ProcWatch.Family.ALIEN); break;
                default:
                    for (BagType t : BagType.values()) {
                        if (t == LootStats.colour(t) && Squeak.bagId(t).equals(id)) {
                            if (Squeak.playChosen(id)) return;
                            java.io.File f = Squeak.customSound(t);
                            if (f == null || !Squeak.playMine(f.getName())) Squeak.playDefault(t);
                            return;
                        }
                    }
            }
        } finally {
            Squeak.enabled = was;
        }
    }

    /** The alert's name, with a little bag-coloured dot for bags. */
    private static JComponent name(String text, int colour) {
        JLabel l = new JLabel(text) {
            @Override
            protected void paintComponent(Graphics g0) {
                if (colour != 0) {
                    Graphics2D g = (Graphics2D) g0.create();
                    Cute.smooth(g);
                    g.setColor(new Color(colour));
                    g.fillOval(1, getHeight() / 2 - 6, 12, 12);
                    g.setColor(Pixel.LINE);
                    g.drawOval(1, getHeight() / 2 - 6, 12, 12);
                    g.dispose();
                }
                super.paintComponent(g0);
            }
        };
        l.setFont(Cute.font(Font.PLAIN, 13));
        l.setForeground(Pixel.INK);
        if (colour != 0) l.setBorder(BorderFactory.createEmptyBorder(0, 20, 0, 0));
        l.setPreferredSize(new Dimension(250, 30));
        return l;
    }

    private static JLabel small(String text) {
        JLabel l = new JLabel(text);
        l.setFont(Cute.font(Font.BOLD, 12));
        l.setForeground(Pixel.MUTED);
        return l;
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

    @Override
    public Dimension getMaximumSize() {
        return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
    }
}
