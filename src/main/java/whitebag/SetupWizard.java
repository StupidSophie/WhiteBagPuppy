package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import java.awt.*;
import java.awt.geom.Ellipse2D;
import java.awt.geom.Path2D;
import java.io.File;

/**
 * The first-time setup, shown once on a fresh install: Npcap, the Biscuit link, which bags to watch, then start.
 * Every step can be skipped; everything here can also be changed later on Home and Settings.
 */
final class SetupWizard extends JPanel {
    /** What the setup changes, in the app. */
    interface Host {
        String link();

        /** Saves the Biscuit link (or a webhook) as the bag post address. */
        void saveLink(String link);

        boolean bagOn(BagType t);

        void setBag(BagType t, boolean on);

        boolean autoStart();

        void setAutoStart(boolean on);

        void startWatching();

        /** Setup is finished or skipped: show the app. */
        void done();
    }

    private static final String[][] STEPS = {
            {"Npcap", "Lets the pup see the game"},
            {"Biscuit link", "Where your posts go"},
            {"Bags to watch", "White bags, and more if you like"},
            {"All set!", "Start watching"}};

    private final Host host;
    private int step = 0;
    private final StepList steps = new StepList();
    private final JPanel right = new JPanel(new BorderLayout());
    private final JTextField linkField;
    private final Pixel.Button back = new Pixel.Button("Back", false), skip = new Pixel.Button("Skip for now", false),
            next = new Pixel.Button("Next", true);

    /** True if Npcap is installed (always true off Windows, where it isn't needed). */
    static boolean npcapInstalled() {
        if (!System.getProperty("os.name", "").toLowerCase(java.util.Locale.ROOT).contains("win")) return true;
        String root = System.getenv("SystemRoot");
        if (root == null || root.isEmpty()) root = "C:\\Windows";
        return new File(root, "System32\\Npcap\\wpcap.dll").exists() || new File(root, "System32\\wpcap.dll").exists();
    }

    SetupWizard(Host host) {
        super(new GridBagLayout());
        this.host = host;
        setOpaque(false);
        putClientProperty("pixel.bare", true);
        linkField = Pixel.field(host.link(), 30, "Paste your link here");

        Pixel.Card card = new Pixel.Card(new BorderLayout(34, 0));
        card.setBorder(new EmptyBorder(30, 34, 34, 34));
        JPanel left = new JPanel(new BorderLayout(0, 14));
        left.setOpaque(false);
        JPanel pupRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        pupRow.setOpaque(false);
        pupRow.add(pupOnly());
        left.add(pupRow, BorderLayout.NORTH);
        left.add(steps, BorderLayout.CENTER);
        card.add(left, BorderLayout.WEST);
        JComponent divider = new JComponent() {
            @Override
            protected void paintComponent(Graphics g) {
                g.setColor(Pixel.LINE);
                g.fillRect(0, 0, 1, getHeight());
            }

            @Override
            public Dimension getPreferredSize() {
                return new Dimension(1, 10);
            }
        };
        JPanel mid = new JPanel(new BorderLayout(34, 0));
        mid.setOpaque(false);
        mid.add(divider, BorderLayout.WEST);
        right.setOpaque(false);
        right.setPreferredSize(new Dimension(420, 330));
        mid.add(right, BorderLayout.CENTER);
        card.add(mid, BorderLayout.CENTER);

        back.addActionListener(e -> go(step - 1));
        skip.addActionListener(e -> {
            if (step == STEPS.length - 1) host.done();
            else go(step + 1);
        });
        next.addActionListener(e -> {
            if (step == 1 && !linkField.getText().trim().isEmpty()) host.saveLink(linkField.getText().trim());
            if (step == STEPS.length - 1) {
                host.startWatching();
                host.done();
            } else {
                go(step + 1);
            }
        });
        add(card, new GridBagConstraints());
        go(npcapInstalled() ? 1 : 0);
    }

    /** The pup on its own (awake), for the corner of the card. */
    private static JComponent pupOnly() {
        return new JComponent() {
            {
                new Timer(300, e -> repaint()).start();
            }

            @Override
            public Dimension getPreferredSize() {
                return new Dimension(PixelPup.W * 4, PixelPup.H * 4);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                long now = System.currentTimeMillis();
                boolean blink = now % 4300 < 140;
                PixelPup.draw(g, PixelPup.frame(blink ? PixelPup.Face.CLOSED : PixelPup.Face.OPEN, PixelPup.Ears.UP,
                        (now / 380) % 2 == 0 ? PixelPup.Tail.UP : PixelPup.Tail.SIDE, PixelPup.hatFor(java.time.LocalDate.now()), PixelPup.outfitNow()), 0, 0, 4);
                g.dispose();
            }
        };
    }

    private void go(int s) {
        step = Math.max(0, Math.min(STEPS.length - 1, s));
        steps.repaint();
        right.removeAll();
        JPanel body = new JPanel();
        body.setOpaque(false);
        body.setLayout(new BoxLayout(body, BoxLayout.Y_AXIS));
        JLabel kicker = Pixel.note("STEP " + (step + 1) + " OF " + STEPS.length);
        kicker.setFont(Cute.font(Font.BOLD, 12));
        body.add(left(kicker));
        body.add(Box.createVerticalStrut(8));
        JLabel title = new JLabel(new String[]{"Install Npcap", "Connect to Biscuit", "Bags to watch", "All set!"}[step]);
        title.setFont(Cute.heavy(26));
        title.setForeground(Pixel.INK);
        body.add(left(title));
        body.add(Box.createVerticalStrut(12));
        switch (step) {
            case 0: {
                body.add(left(text("The pup reads the game's network traffic to see bags drop, and that needs Npcap. "
                        + "Install it from npcap.com and tick <b>WinPcap API-compatible mode</b> while installing.")));
                body.add(Box.createVerticalStrut(14));
                boolean have = npcapInstalled();
                if (have) body.add(left(good("Npcap is installed and ready")));
                else {
                    Pixel.Button get = new Pixel.Button("Open npcap.com", false);
                    get.addActionListener(e -> open("https://npcap.com/#download"));
                    body.add(left(get));
                }
                break;
            }
            case 1: {
                body.add(left(text("In the Femcore Discord, type <b>/pup link</b>. Biscuit sends you a link: paste it here and your "
                        + "white bags, badges and deaths go to the guild. A Discord webhook works too.")));
                body.add(Box.createVerticalStrut(16));
                linkField.setAlignmentX(LEFT_ALIGNMENT);
                linkField.setMaximumSize(new Dimension(Integer.MAX_VALUE, linkField.getPreferredSize().height));
                body.add(linkField);
                body.add(Box.createVerticalStrut(12));
                if (npcapInstalled()) body.add(left(good("Npcap is installed and working")));
                break;
            }
            case 2: {
                body.add(left(text("The pup barks when one of these drops. White bags are on to start with; you can change "
                        + "this any time on Home.")));
                body.add(Box.createVerticalStrut(14));
                JPanel grid = new JPanel(new GridLayout(0, 2, 12, 2));
                grid.setOpaque(false);
                BagType[] kinds = {BagType.WHITE, BagType.RED, BagType.ORANGE, BagType.GOLD, BagType.EGG, BagType.CYAN, BagType.BLUE};
                for (BagType t : kinds) {
                    Pixel.Check c = new Pixel.Check(t.displayName + " bags", host.bagOn(t));
                    c.addActionListener(e -> host.setBag(t, c.isSelected()));
                    grid.add(c);
                }
                body.add(left(grid));
                break;
            }
            default: {
                body.add(left(text("That's everything! Press <b>Start watching</b>, then play. The pup sits in the corner of your "
                        + "screen and barks when a bag you're watching drops.")));
                body.add(Box.createVerticalStrut(14));
                Pixel.Check auto = new Pixel.Check("Start watching when the app opens", host.autoStart());
                auto.addActionListener(e -> host.setAutoStart(auto.isSelected()));
                body.add(left(auto));
            }
        }
        right.add(body, BorderLayout.NORTH);
        JPanel buttons = new JPanel(new BorderLayout());
        buttons.setOpaque(false);
        JPanel leftButtons = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        leftButtons.setOpaque(false);
        if (step > 0) {
            leftButtons.add(back);
            leftButtons.add(Box.createHorizontalStrut(8));
        }
        skip.setText(step == STEPS.length - 1 ? "Not yet" : "Skip for now");
        leftButtons.add(skip);
        next.setText(step == STEPS.length - 1 ? "Start watching" : "Next");
        buttons.add(leftButtons, BorderLayout.WEST);
        buttons.add(next, BorderLayout.EAST);
        right.add(buttons, BorderLayout.SOUTH);
        right.revalidate();
        right.repaint();
    }

    private static JComponent left(JComponent c) {
        c.setAlignmentX(LEFT_ALIGNMENT);
        return c;
    }

    private static JLabel text(String html) {
        JLabel l = new JLabel("<html><body style='width:330px'>" + html + "</body></html>");
        l.setFont(Cute.font(Font.PLAIN, 14));
        l.setForeground(Pixel.MUTED);
        return l;
    }

    private static JLabel good(String s) {
        JLabel l = new JLabel(s);
        l.setFont(Cute.font(Font.BOLD, 13));
        l.setForeground(Theme.c(0x2E9E68));
        l.setIconTextGap(6);
        l.setIcon(new Icon() { // a drawn tick (not every font has one)
            @Override public int getIconWidth() { return 12; }
            @Override public int getIconHeight() { return 12; }
            @Override public void paintIcon(Component c, Graphics g0, int x, int y) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                g.setColor(l.getForeground());
                g.setStroke(new BasicStroke(2.2f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
                Path2D.Double t = new Path2D.Double();
                t.moveTo(x + 1.5, y + 6.5);
                t.lineTo(x + 4.5, y + 9.5);
                t.lineTo(x + 10.5, y + 2.5);
                g.draw(t);
                g.dispose();
            }
        });
        return l;
    }

    private static void open(String url) {
        try {
            Desktop.getDesktop().browse(new java.net.URI(url));
        } catch (Exception ignored) {
        }
    }

    /** The four steps down the left: done (green tick), now (pink) and still to come (lavender). */
    private final class StepList extends JComponent {
        @Override
        public Dimension getPreferredSize() {
            return new Dimension(250, STEPS.length * 62);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            for (int i = 0; i < STEPS.length; i++) {
                int y = i * 62;
                boolean done = i < step, now = i == step;
                Color dot = done ? Pixel.GREEN : now ? Pixel.PINK : Theme.c(0xD9CCF0);
                g.setColor(dot);
                g.fill(new Ellipse2D.Double(0, y + 4, 34, 34));
                g.setColor(Color.WHITE);
                if (done) {
                    Path2D.Double t = new Path2D.Double();
                    t.moveTo(10, y + 21);
                    t.lineTo(15, y + 26);
                    t.lineTo(24, y + 16);
                    g.setStroke(new BasicStroke(2.6f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
                    g.draw(t);
                } else {
                    g.setFont(Cute.heavy(15));
                    String n = String.valueOf(i + 1);
                    FontMetrics fm = g.getFontMetrics();
                    g.drawString(n, 17 - fm.stringWidth(n) / 2f, y + 26);
                }
                g.setColor(done || now ? Pixel.INK : Pixel.MUTED);
                g.setFont(Cute.font(Font.BOLD, 15));
                g.drawString(STEPS[i][0], 48, y + 18);
                g.setColor(Pixel.MUTED);
                g.setFont(Cute.font(Font.PLAIN, 13));
                g.drawString(STEPS[i][1], 48, y + 36);
            }
            g.dispose();
        }
    }
}
