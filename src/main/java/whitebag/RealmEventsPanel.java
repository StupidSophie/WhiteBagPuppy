package whitebag;

import javax.swing.*;
import java.awt.*;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Properties;
import java.util.function.Supplier;

/**
 * 2.34.63: Alerts > Realm events. Tells you about realm events from what the game shows you (your quest arrow, bosses
 * coming into view, Oryx's and the server's announcements; see {@link EventTracker}); no outside feeds. Which events
 * ping you, the sound, a pop-up, and what's been seen in the realm you're in.
 * Settings: realm.events.on, realm.events.toast, realm.events.sound; which events ping is EventTracker's own list.
 */
final class RealmEventsPanel extends JPanel {
    static final String[] SOUNDS = {"Howl", "Sparkle", "Chime", "Ding", "Bark", "Fanfare"};

    private final Properties settings;
    private final Runnable save;
    private final Supplier<EventTracker> tracker;
    private final JPanel which = new JPanel(new WidgetBar.WrapLayout(8, 8));
    private final JPanel seen = new JPanel();
    private final JLabel seenTitle = new JLabel();

    RealmEventsPanel(Properties settings, Runnable save, Supplier<EventTracker> tracker) {
        this.settings = settings;
        this.save = save;
        this.tracker = tracker;
        setOpaque(false);
        setLayout(new BoxLayout(this, BoxLayout.Y_AXIS));
        setAlignmentX(LEFT_ALIGNMENT);

        JPanel switches = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        switches.setOpaque(false);
        switches.add(check("Tell me about realm events", "realm.events.on"));
        switches.add(check("Show a pop-up", "realm.events.toast"));
        add(row(switches));
        add(Box.createVerticalStrut(4));
        add(left(Pixel.note("From what the game shows you: your quest arrow, bosses in view, and Oryx's announcements.")));
        add(left(Pixel.note("The game doesn't list every event that's up, so it's the ones near you or called after you join.")));
        add(Box.createVerticalStrut(10));

        JPanel sound = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        sound.setOpaque(false);
        sound.add(small("Sound"));
        JComboBox<String> pick = SoundMenu.of(SOUNDS, settings.getProperty("realm.events.sound", "Howl"));
        pick.setPreferredSize(new Dimension(150, 30));
        pick.setToolTipText("Howl is the pup's event sound. Sound files you add to the sounds folder show up here too");
        pick.addActionListener(e -> {
            settings.setProperty("realm.events.sound", (String) pick.getSelectedItem());
            save.run();
            play((String) pick.getSelectedItem(), "Cube God");
        });
        sound.add(pick);
        Pixel.Button hear = new Pixel.Button("Woof", false);
        hear.addActionListener(e -> play((String) pick.getSelectedItem(), "Cube God"));
        sound.add(hear);
        sound.add(SoundMenu.folderLink());
        add(row(sound));
        add(Box.createVerticalStrut(12));

        JPanel head = new JPanel(new BorderLayout());
        head.setOpaque(false);
        head.setAlignmentX(LEFT_ALIGNMENT);
        head.add(small("Alert me for"), BorderLayout.WEST);
        JPanel links = new JPanel(new FlowLayout(FlowLayout.RIGHT, 14, 0));
        links.setOpaque(false);
        links.add(MeCards.quietLink("Add the usual ones", "Turn on the pup's usual realm events", () -> {
            for (String e : EventTracker.DEFAULT_EVENTS) EventTracker.enable(e);
            fillWhich();
        }));
        links.add(MeCards.quietLink("Clear all", "Stop alerting for every event", () -> {
            for (String e : EventTracker.enabled()) EventTracker.disable(e);
            fillWhich();
        }));
        head.add(links, BorderLayout.EAST);
        head.setMaximumSize(new Dimension(Integer.MAX_VALUE, head.getPreferredSize().height + 6));
        add(head);
        add(Box.createVerticalStrut(8));
        EventSearch search = new EventSearch(name -> {
            EventTracker.enable(name);
            fillWhich();
        });
        search.setAlignmentX(LEFT_ALIGNMENT);
        add(search);
        add(Box.createVerticalStrut(10));
        which.setOpaque(false);
        which.setAlignmentX(LEFT_ALIGNMENT);
        add(which);
        fillWhich();
        add(Box.createVerticalStrut(16));

        seenTitle.setFont(Cute.font(Font.BOLD, 12));
        seenTitle.setForeground(Pixel.MUTED);
        add(left(seenTitle));
        add(Box.createVerticalStrut(6));
        seen.setOpaque(false);
        seen.setLayout(new BoxLayout(seen, BoxLayout.Y_AXIS));
        seen.setAlignmentX(LEFT_ALIGNMENT);
        add(seen);
        fillSeen();
        // keep "Seen in this realm" fresh while the page is open
        new Timer(4000, e -> {
            if (isShowing()) fillSeen();
        }).start();
    }

    /** The chosen sound for an event (Howl is the pup's own event sound, or your file for it). */
    static void play(String sound, String event) {
        if (Squeak.isMine(sound) && Squeak.playMine(sound)) return;
        if (sound == null || "Howl".equals(sound) || Squeak.isMine(sound)) {
            Squeak.playEvent(event);
            return;
        }
        switch (sound) {
            case "Chime": Squeak.playDivine(); break;
            case "Ding": Squeak.playPing(); break;
            case "Bark": Squeak.play(BagType.WHITE); break;
            case "Fanfare": Squeak.playFanfare(); break;
            default: Squeak.playShiny();
        }
    }

    private void fillWhich() {
        which.removeAll();
        List<String> on = EventTracker.enabled();
        if (on.isEmpty()) which.add(Pixel.note("No events yet. Search above to add one, or press Add the usual ones."));
        for (String e : on) {
            which.add(new EventSearch.Chip(e, () -> {
                EventTracker.disable(e);
                fillWhich();
            }));
        }
        which.revalidate();
        which.repaint();
        revalidate();
        if (getParent() != null) {
            getParent().revalidate();
            getParent().repaint();
        }
    }

    private void fillSeen() {
        EventTracker t = tracker.get();
        String map = t == null ? "" : t.map();
        boolean realm = map.toLowerCase(Locale.ROOT).startsWith("realm");
        seenTitle.setText(realm ? "Seen in this realm  ·  " + map.replaceFirst("(?i)^Realm of the Mad God\\s*", "Realm ") : "Seen in this realm");
        seen.removeAll();
        List<EventTracker.Entry> here = new ArrayList<>();
        if (t != null && realm) for (EventTracker.Entry e : t.entries()) if (e.map.equals(map)) here.add(0, e);
        if (here.isEmpty()) {
            seen.add(left(Pixel.note(realm ? "No events spotted here yet." : "Go into a realm and the events the pup spots there show up here.")));
        }
        long now = System.currentTimeMillis();
        for (EventTracker.Entry e : here) {
            String how = String.join(", ", e.how);
            long mins = (now - e.firstMs) / 60_000L;
            String when = mins < 1 ? "just now" : mins + " min ago";
            seen.add(new Row(e.name, how + " · " + when, !e.defeated));
            seen.add(Box.createVerticalStrut(6));
        }
        seen.revalidate();
        seen.repaint();
        revalidate();
        if (getParent() != null) getParent().revalidate();
    }

    /** One event in "Seen in this realm": its name, how the pup knows and when, and Up now or Defeated. */
    private static final class Row extends JComponent {
        private final String name, line;
        private final boolean up;

        Row(String name, String line, boolean up) {
            this.name = name;
            this.line = line;
            this.up = up;
            setAlignmentX(LEFT_ALIGNMENT);
        }

        @Override
        public Dimension getPreferredSize() {
            return new Dimension(500, 44);
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, 44);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int w = getWidth();
            g.setColor(Pixel.LAV_SOFT);
            g.fill(Pixel.round(0, 0, w, 42, 14));
            g.setColor(up ? Pixel.PINK_SOFT : Pixel.LINE);
            g.fill(Pixel.round(8, 7, 28, 28, 9));
            g.setColor(up ? Pixel.PINK : Pixel.MUTED);
            Pixel.paw(g, 22, 22, 15);
            g.setFont(Cute.heavy(14));
            g.setColor(Pixel.INK);
            g.drawString(name, 46, 19);
            g.setFont(Cute.font(Font.PLAIN, 12));
            g.setColor(Pixel.MUTED);
            g.drawString(line, 46, 35);
            String t = up ? "UP NOW" : "DEFEATED";
            g.setFont(Cute.font(Font.BOLD, 10));
            int tw = g.getFontMetrics().stringWidth(t) + 16;
            g.setColor(up ? Pixel.MINT_SOFT : Pixel.LINE);
            g.fill(Pixel.round(w - tw - 12, 12, tw, 18, 9));
            g.setColor(up ? Pixel.MINT_INK : Pixel.MUTED);
            g.drawString(t, w - tw - 4, 25);
            g.dispose();
        }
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

    private Pixel.Check check(String text, String key) {
        Pixel.Check c = new Pixel.Check(text, !"false".equals(settings.getProperty(key, "true")));
        c.addActionListener(e -> {
            settings.setProperty(key, String.valueOf(c.isSelected()));
            save.run();
        });
        return c;
    }
}
