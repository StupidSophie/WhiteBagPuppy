package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import java.awt.*;
import java.util.List;
import java.util.Locale;

import static whitebag.AboutMe.heading;
import static whitebag.AboutMe.left;
import static whitebag.AboutMe.note;
import static whitebag.AboutMe.small;

/**
 * UPE Contest (under Loot): the same contest scoring as Loot Puppy. One character until it dies, UT and ST items
 * only, each item once (a better modification adds the difference; the first shiny is +4), posted to a contest webhook.
 */
final class ContestPage extends MoreTabs.Page {
    /** What the page needs from the app. */
    interface Ctl {
        Contest contest();

        java.util.Properties settings();

        void save();

        /** Makes this account's current character the contest character (false if it isn't known yet). */
        boolean pick(Account a);

        /** 2.34.68: why this account's current character can't start a UPE (empty if it's fresh, or not loaded yet). */
        default java.util.List<String> notFresh(Account a) {
            return java.util.Collections.emptyList();
        }

        void postTotal();

        void test(String url);

        /** The mini UPE window. */
        UpeMini mini();

        /** A line in the diary. */
        default void log(String line) {
        }

        /** True if a Biscuit link is saved (the guild rank comes from Biscuit). */
        default boolean hasBiscuit() {
            return false;
        }
    }

    private final Account account;
    private final Ctl ctl;
    private final Pixel.Check on;
    private final JTextField url;
    private Pixel.Check mini;
    private Pixel.Check miniTransparent;
    /** Holds the "Undo: go back to …" button while there's a run to go back to. */
    private final JPanel undoRow = new JPanel();
    private String undoShown;

    /** Shows (or hides) the button that puts the last UPE run back. */
    private void refreshUndo() {
        String[] back = ctl.contest().previousRun();
        String sig = back == null ? "" : back[0] + "|" + back[1];
        if (sig.equals(undoShown)) return;
        undoShown = sig;
        undoRow.removeAll();
        if (back != null) {
            Pixel.Button undo = new Pixel.Button("Undo: go back to " + back[0] + " (" + back[1] + " points)", false);
            undo.setToolTipText("Picked a new UPE character by mistake? This puts your last run back, with its points and items "
                    + "(drops since then join it, without counting what it already had twice).");
            undo.addActionListener(e -> {
                int ok = CuteDialog.showConfirmDialog(this, "Go back to your " + back[0] + " run, with its " + back[1] + " points?",
                        "Undo new contest character", JOptionPane.OK_CANCEL_OPTION);
                if (ok != JOptionPane.OK_OPTION) return;
                if (ctl.contest().undoNewRun()) {
                    ctl.save();
                    ctl.log("*happy wiggle* UPE: back to " + ctl.contest().who() + " with " + ctl.contest().total() + " points.");
                } else {
                    CuteDialog.showMessageDialog(this, "I couldn't put the last run back.", "Undo", JOptionPane.WARNING_MESSAGE);
                }
                on.setSelected(ctl.contest().on());
                changed();
            });
            undoRow.add(Box.createVerticalStrut(6));
            undoRow.add(row(undo));
        }
        undoRow.revalidate();
        undoRow.repaint();
    }

    @Override
    void changed() {
        SwingUtilities.invokeLater(this::refreshUndo);
        super.changed();
    }

    ContestPage(Account account, Ctl ctl) {
        this.account = account;
        this.ctl = ctl;
        JPanel top = new JPanel();
        top.setLayout(new BoxLayout(top, BoxLayout.Y_AXIS));
        top.setOpaque(false);
        top.setBorder(new EmptyBorder(0, 0, 12, 0));
        on = new Pixel.Check("Contest mode (UPE: UT and ST items only)", ctl.contest().on());
        on.addActionListener(e -> {
            ctl.settings().setProperty("contest.on", String.valueOf(on.isSelected()));
            ctl.save();
            changed();
        });
        top.add(row(on));
        top.add(Box.createVerticalStrut(6));
        Pixel.Check only = new Pixel.Check("Contest only (pause my normal bag posts)",
                "true".equals(ctl.settings().getProperty("contest.only")));
        only.setToolTipText("Your usual bag posts stop while you have a contest character. The diary, sounds and contest posts keep going.");
        only.addActionListener(e -> {
            ctl.settings().setProperty("contest.only", String.valueOf(only.isSelected()));
            ctl.save();
            changed();
        });
        top.add(row(only));
        top.add(Box.createVerticalStrut(8));
        url = Pixel.field(ctl.settings().getProperty("contest.webhook", ""), 30, "Your /pup link, or empty to use the one in Bag posts");
        url.setToolTipText("The webhook for the contest channel. Your normal bag posts keep going to your usual webhook.");
        url.addActionListener(e -> saveUrl());
        url.addFocusListener(new java.awt.event.FocusAdapter() {
            @Override
            public void focusLost(java.awt.event.FocusEvent e) {
                saveUrl();
            }
        });
        Pixel.Button test = new Pixel.Button("Send test post", false);
        test.addActionListener(e -> {
            saveUrl();
            ctl.test(url.getText().trim());
        });
        top.add(row(url, test));
        top.add(Box.createVerticalStrut(8));
        Pixel.Button pick = new Pixel.Button("Use the character I'm on now", false);
        pick.addActionListener(e -> {
            Contest c = ctl.contest();
            if (c.charId() >= 0 && c.charId() != account.me.charId() && c.total() > 0) {
                int ok = CuteDialog.showConfirmDialog(this, "Start a new contest run on this character?\nYour current " + c.who() + " has "
                        + c.total() + " points, which will be reset to 0.", "New contest character", JOptionPane.OK_CANCEL_OPTION);
                if (ok != JOptionPane.OK_OPTION) return;
            }
            java.util.List<String> why = ctl.notFresh(account);
            if (!why.isEmpty()) {
                StringBuilder msg = new StringBuilder("*tilts head* The UPE has to start on a brand-new character.\n\n");
                for (String w : why) msg.append("✗ ").append(w).append("\n");
                msg.append("\nMake a new character, load in on it, then press this again.");
                CuteDialog.showMessageDialog(this, msg.toString(), "That character isn't fresh", JOptionPane.INFORMATION_MESSAGE);
                return;
            }
            if (!ctl.pick(account)) {
                CuteDialog.showMessageDialog(this, "Load in on your UPE character while the puppy is watching\n(change area once if you're already in game), then press this again.",
                        "Contest character", JOptionPane.INFORMATION_MESSAGE);
            }
            on.setSelected(ctl.contest().on());
            changed();
        });
        Pixel.Button total = new Pixel.Button("Post my contest total", false);
        total.addActionListener(e -> ctl.postTotal());
        top.add(row(pick, total));
        // picked a new character by mistake? the way back appears here right away (it used to need a restart)
        undoRow.setOpaque(false);
        undoRow.setLayout(new BoxLayout(undoRow, BoxLayout.Y_AXIS));
        undoRow.setAlignmentX(LEFT_ALIGNMENT);
        top.add(undoRow);
        refreshUndo();
        top.add(Box.createVerticalStrut(8));
        mini = new Pixel.Check("Mini UPE window (on top of the game)", ctl.mini().isOn());
        mini.setToolTipText("A small always-on-top box with your contest total and the last item that scored. Drag it anywhere.");
        mini.addActionListener(e -> ctl.mini().setOn(mini.isSelected()));
        ctl.mini().onClosed = () -> SwingUtilities.invokeLater(() -> mini.setSelected(false));
        Pixel.Check rip = new Pixel.Check("Add a game picture to my RIP post", !"false".equals(ctl.settings().getProperty("contest.ripShot")));
        rip.setToolTipText("When your contest character dies, the RIP post shows the game at that moment.");
        rip.addActionListener(e -> {
            ctl.settings().setProperty("contest.ripShot", String.valueOf(rip.isSelected()));
            ctl.save();
        });
        top.add(row(mini));
        miniTransparent = new Pixel.Check("Transparent mini UPE box", ctl.mini().isTransparent());
        miniTransparent.setToolTipText("Makes the mini UPE box see-through (about 72% opacity).");
        miniTransparent.addActionListener(e -> ctl.mini().setTransparent(miniTransparent.isSelected()));
        top.add(Box.createVerticalStrut(6));
        top.add(row(miniTransparent));
        top.add(Box.createVerticalStrut(8));
        String savedMode = ctl.mini().displayMode();
        JComboBox<String> miniMode = new JComboBox<>(new String[]{"Always visible", "Timed (when points increase)", "Auto-hide (show on hover)"});
        miniMode.setSelectedIndex("timed".equals(savedMode) ? 1 : "hover".equals(savedMode) ? 2 : 0);
        miniMode.setToolTipText("Choose when the mini UPE display appears.");
        miniMode.addActionListener(e -> {
            ctl.mini().setDisplayMode(miniMode.getSelectedIndex() == 1 ? "timed"
                    : miniMode.getSelectedIndex() == 2 ? "hover" : "always");
        });
        final int[] miniDuration = {ctl.mini().displaySeconds()};
        JLabel miniSeconds = Pixel.label(miniDuration[0] + " seconds");
        miniSeconds.setFont(Cute.font(Font.BOLD, 12));
        miniSeconds.setForeground(Pixel.INK);
        miniSeconds.setHorizontalAlignment(SwingConstants.CENTER);
        miniSeconds.setPreferredSize(new Dimension(76, 28));
        Pixel.Button shorter = new Pixel.Button("−", false);
        Pixel.Button longer = new Pixel.Button("+", false);
        shorter.setToolTipText("Show the mini UPE for one second less.");
        longer.setToolTipText("Show the mini UPE for one second longer.");
        Runnable updateDuration = () -> {
            miniSeconds.setText(miniDuration[0] + (miniDuration[0] == 1 ? " second" : " seconds"));
            ctl.mini().setDisplaySeconds(miniDuration[0]);
            shorter.setEnabled(miniDuration[0] > 1);
            longer.setEnabled(miniDuration[0] < 60);
        };
        shorter.addActionListener(e -> { miniDuration[0] = Math.max(1, miniDuration[0] - 1); updateDuration.run(); });
        longer.addActionListener(e -> { miniDuration[0] = Math.min(60, miniDuration[0] + 1); updateDuration.run(); });
        boolean timedInitially = "timed".equals(savedMode);
        shorter.setEnabled(timedInitially && miniDuration[0] > 1);
        longer.setEnabled(timedInitially && miniDuration[0] < 60);
        miniMode.addActionListener(e -> {
            boolean timed = miniMode.getSelectedIndex() == 1;
            miniSeconds.setEnabled(timed);
            shorter.setEnabled(timed && miniDuration[0] > 1);
            longer.setEnabled(timed && miniDuration[0] < 60);
        });
        miniSeconds.setEnabled(timedInitially);
        JPanel durationControl = new JPanel(new FlowLayout(FlowLayout.LEFT, 4, 0));
        durationControl.setOpaque(false);
        durationControl.add(shorter);
        durationControl.add(miniSeconds);
        durationControl.add(longer);
        JPanel modeRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0));
        modeRow.setOpaque(false);
        modeRow.add(miniMode);
        modeRow.add(durationControl);
        top.add(row(Pixel.label("Mini UPE display"), modeRow));
        top.add(Box.createVerticalStrut(8));
        Pixel.Button fontColour = new Pixel.Button("Pick a font colour", true);
        fontColour.setToolTipText("Choose a colour for the text in your mini UPE window.");
        JLabel fontColourPreview = new JLabel(String.format("#%06X", ctl.mini().fontColor().getRGB() & 0xFFFFFF));
        fontColourPreview.setFont(Cute.font(Font.BOLD, 12));
        fontColourPreview.setForeground(ctl.mini().fontColor());
        fontColourPreview.setBorder(new EmptyBorder(0, 8, 0, 8));
        fontColour.addActionListener(e -> {
            Color chosen = showFontColourPicker(ctl.mini().fontColor());
            if (chosen != null) {
                ctl.mini().setFontColor(chosen);
                fontColourPreview.setText(String.format("#%06X", chosen.getRGB() & 0xFFFFFF));
                fontColourPreview.setForeground(chosen);
            }
        });
        JPanel fontColourRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        fontColourRow.setOpaque(false);
        fontColourRow.add(fontColour);
        fontColourRow.add(fontColourPreview);
        top.add(row(Pixel.label("Mini UPE font colour"), fontColourRow));
        top.add(Box.createVerticalStrut(6));
        top.add(row(rip));
        top.add(Box.createVerticalStrut(10));
        // item check: type a name, see what it would score on this character
        JTextField find = Pixel.field("", 22, "Check an item: type its name");
        find.setToolTipText("Type a UT or ST item's name to see what it would score on your contest character");
        JPanel answer = new JPanel();
        answer.setLayout(new BoxLayout(answer, BoxLayout.Y_AXIS));
        answer.setOpaque(false);
        answer.setAlignmentX(LEFT_ALIGNMENT);
        answer.setBorder(new EmptyBorder(4, 10, 0, 0));
        Runnable look = () -> {
            answer.removeAll();
            String q = find.getText().trim();
            if (q.length() >= 2) {
                List<ItemInfo> hits = Contest.find(q, 6);
                if (hits.isEmpty()) answer.add(small("No UT or ST item called that."));
                else {
                    ItemInfo it = hits.get(0);
                    JLabel name = new JLabel("<html><b>" + esc(it.name) + "</b> <span style='color:" + Theme.hex(0x8A7F99) + "'>" + it.rarity + "</span></html>");
                    name.setFont(Cute.font(Font.PLAIN, 13));
                    name.setForeground(Pixel.INK);
                    answer.add(left(name));
                    for (String l : ctl.contest().preview(it, classType())) answer.add(small(l));
                    if (hits.size() > 1) {
                        StringBuilder also = new StringBuilder();
                        for (int i = 1; i < hits.size(); i++) also.append(i > 1 ? ", " : "").append(hits.get(i).name);
                        answer.add(small("Also: " + also));
                    }
                }
            }
            answer.revalidate();
            answer.repaint();
        };
        find.getDocument().addDocumentListener(new javax.swing.event.DocumentListener() {
            public void insertUpdate(javax.swing.event.DocumentEvent e) { look.run(); }
            public void removeUpdate(javax.swing.event.DocumentEvent e) { look.run(); }
            public void changedUpdate(javax.swing.event.DocumentEvent e) { look.run(); }
        });
        top.add(row(find));
        top.add(answer);
        add(top, BorderLayout.NORTH);
        addHierarchyListener(e -> {
            if ((e.getChangeFlags() & java.awt.event.HierarchyEvent.SHOWING_CHANGED) != 0 && isShowing()) changed();
        });
    }

    /** The class to check items against: the character you're on now (-1 if not known). */
    private int classType() {
        MeTracker.Thing ch = account.me.character();
        return ch == null ? -1 : ch.objectType;
    }


    /** A compact, modern colour picker with a live preview, pastel swatches and editable hex value. */
    private Color showFontColourPicker(Color initial) {
        final Color[] selected = {initial};
        final boolean[] accepted = {false};
        Window owner = SwingUtilities.getWindowAncestor(this);
        JDialog dialog = new JDialog(owner, "Mini UPE text colour", Dialog.ModalityType.APPLICATION_MODAL);
        JPanel surface = new JPanel();
        surface.setLayout(new BoxLayout(surface, BoxLayout.Y_AXIS));
        surface.setBackground(Cute.BG);
        surface.setBorder(new EmptyBorder(20, 22, 18, 22));

        JLabel title = new JLabel("Choose your text colour");
        title.setFont(Cute.heavy(20));
        title.setForeground(Cute.TEXT);
        JLabel subtitle = new JLabel("A little colour makes your mini pup feel more yours.");
        subtitle.setFont(Cute.font(Font.PLAIN, 12));
        subtitle.setForeground(Cute.MUTED);
        surface.add(title);
        surface.add(Box.createVerticalStrut(4));
        surface.add(subtitle);
        surface.add(Box.createVerticalStrut(16));

        JPanel previewCard = new JPanel(new BorderLayout(12, 0));
        previewCard.setBackground(Color.WHITE);
        previewCard.setBorder(BorderFactory.createCompoundBorder(
                BorderFactory.createLineBorder(Cute.CARD_EDGE, 1, true), new EmptyBorder(12, 14, 12, 14)));
        JPanel swatch = new JPanel();
        swatch.setPreferredSize(new Dimension(42, 42));
        swatch.setBackground(initial);
        swatch.setBorder(BorderFactory.createLineBorder(new Color(0xE8DCE4), 1, true));
        JLabel previewText = new JLabel("Mini UPE preview");
        previewText.setFont(Cute.heavy(16));
        previewText.setForeground(initial);
        previewCard.add(swatch, BorderLayout.WEST);
        previewCard.add(previewText, BorderLayout.CENTER);
        surface.add(previewCard);
        surface.add(Box.createVerticalStrut(16));

        JLabel paletteTitle = new JLabel("Pretty little palette");
        paletteTitle.setFont(Cute.font(Font.BOLD, 13));
        paletteTitle.setForeground(Cute.TEXT);
        surface.add(paletteTitle);
        surface.add(Box.createVerticalStrut(8));

        JTextField hex = new JTextField(String.format("%06X", initial.getRGB() & 0xFFFFFF), 8);
        JPanel palette = new JPanel(new GridLayout(2, 8, 8, 8));
        palette.setOpaque(false);
        Color[] colours = {
                new Color(0xFFF0F5), new Color(0xFFC1D2), new Color(0xF48FB1), new Color(0xE85D91),
                new Color(0xE6D9FF), new Color(0xBFA7F2), new Color(0x9274D8), new Color(0x624A9B),
                new Color(0xD8F5E8), new Color(0x91DDBB), new Color(0x4DBA91), new Color(0x287A60),
                new Color(0xFFE5D2), new Color(0xFFB98E), new Color(0xE98A62), new Color(0x80564A)
        };
        for (Color colour : colours) {
            JButton chip = new JButton();
            chip.setPreferredSize(new Dimension(30, 30));
            chip.setBackground(colour);
            chip.setOpaque(true);
            chip.setFocusPainted(false);
            chip.setBorder(BorderFactory.createLineBorder(new Color(0xE8DCE4), 1, true));
            chip.setToolTipText(String.format("#%06X", colour.getRGB() & 0xFFFFFF));
            chip.addActionListener(e -> {
                selected[0] = colour;
                swatch.setBackground(colour);
                previewText.setForeground(colour);
                hex.setText(String.format("%06X", colour.getRGB() & 0xFFFFFF));
            });
            palette.add(chip);
        }
        surface.add(palette);
        surface.add(Box.createVerticalStrut(14));

        JLabel hexLabel = new JLabel("Hex colour");
        hexLabel.setFont(Cute.font(Font.BOLD, 13));
        hexLabel.setForeground(Cute.TEXT);
        hex.setFont(Cute.font(Font.BOLD, 14));
        hex.setForeground(Cute.TEXT);
        hex.setBackground(Color.WHITE);
        hex.setBorder(BorderFactory.createCompoundBorder(
                BorderFactory.createLineBorder(Cute.CARD_EDGE, 1, true), new EmptyBorder(8, 10, 8, 10)));
        hex.setToolTipText("Enter six hexadecimal digits, for example F48FB1.");
        JPanel hexRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0));
        hexRow.setOpaque(false);
        hexRow.add(hexLabel);
        hexRow.add(hex);
        surface.add(hexRow);

        Runnable syncHex = () -> {
            String value = hex.getText().trim().replace("#", "");
            if (value.matches("(?i)[0-9a-f]{6}")) {
                Color c = new Color(Integer.parseInt(value, 16));
                selected[0] = c;
                swatch.setBackground(c);
                previewText.setForeground(c);
            }
        };
        hex.addActionListener(e -> syncHex.run());
        hex.getDocument().addDocumentListener(new javax.swing.event.DocumentListener() {
            public void insertUpdate(javax.swing.event.DocumentEvent e) { syncHex.run(); }
            public void removeUpdate(javax.swing.event.DocumentEvent e) { syncHex.run(); }
            public void changedUpdate(javax.swing.event.DocumentEvent e) { syncHex.run(); }
        });

        surface.add(Box.createVerticalStrut(16));
        JPanel actions = new JPanel(new FlowLayout(FlowLayout.RIGHT, 8, 0));
        actions.setOpaque(false);
        Pixel.Button custom = new Pixel.Button("More colours", false);
        custom.addActionListener(e -> {
            Color c = JColorChooser.showDialog(dialog, "Custom text colour", selected[0]);
            if (c != null) {
                selected[0] = c;
                swatch.setBackground(c);
                previewText.setForeground(c);
                hex.setText(String.format("%06X", c.getRGB() & 0xFFFFFF));
            }
        });
        Pixel.Button cancel = new Pixel.Button("Cancel", false);
        cancel.addActionListener(e -> dialog.dispose());
        Pixel.Button apply = new Pixel.Button("Use this colour", true);
        apply.addActionListener(e -> {
            syncHex.run();
            String value = hex.getText().trim().replace("#", "");
            if (!value.matches("(?i)[0-9a-f]{6}")) {
                hex.setBorder(BorderFactory.createLineBorder(Cute.PINK_DARK, 1, true));
                return;
            }
            selected[0] = new Color(Integer.parseInt(value, 16));
            accepted[0] = true;
            dialog.dispose();
        });
        actions.add(custom);
        actions.add(cancel);
        actions.add(apply);
        surface.add(actions);

        dialog.setContentPane(surface);
        dialog.getRootPane().setDefaultButton(apply);
        dialog.pack();
        dialog.setMinimumSize(new Dimension(430, dialog.getHeight()));
        dialog.setResizable(false);
        dialog.setLocationRelativeTo(this);
        dialog.setVisible(true);
        return accepted[0] ? selected[0] : null;
    }

    private void saveUrl() {
        String u = url.getText().trim();
        if (u.equals(ctl.settings().getProperty("contest.webhook", ""))) return;
        ctl.settings().setProperty("contest.webhook", u);
        ctl.save();
    }

    private static JPanel row(JComponent... parts) {
        JPanel r = new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0));
        r.setOpaque(false);
        for (JComponent c : parts) r.add(c);
        r.setAlignmentX(LEFT_ALIGNMENT);
        return r;
    }

    @Override
    void fill() {
        Contest c = ctl.contest();
        if (on.isSelected() != c.on()) on.setSelected(c.on());
        if (mini != null && mini.isSelected() != ctl.mini().isOn()) mini.setSelected(ctl.mini().isOn());
        // the score at a glance
        // Biscuit's scoring wins when it has this run (it's what the guild scoreboard counts, hand-added items too)
        UpeRank.Info fromBiscuit = c.biscuit();
        List<String[]> top = c.on() ? c.shownBest() : java.util.Collections.<String[]>emptyList();
        JPanel tiles = new JPanel(new GridLayout(1, 3, 12, 0));
        tiles.setOpaque(false);
        boolean playing = c.on() && c.charId() >= 0;
        String scoreUnder = !c.on() ? "Contest mode is off" : !playing ? "No contest character yet"
                : fromBiscuit != null ? "Biscuit's count · " + top.size() + (top.size() == 1 ? " item" : " items")
                + (fromBiscuit.total != c.total() ? " (your pup: " + c.total() + ")" : "")
                : c.charName() + " · " + c.items() + (c.items() == 1 ? " item" : " items");
        tiles.add(Pixel.statTile("Your score", String.valueOf(c.on() ? c.shownTotal() : 0), scoreUnder, true));
        // the guild rank comes from Biscuit's leaderboard
        UpeRank.Info rank = playing ? UpeRank.latest(c.charName()) : null;
        String rankBig = rank != null && rank.rank > 0 ? "#" + rank.rank + (rank.of > 0 ? " of " + rank.of : "") : "-";
        String rankUnder = !playing ? "Set a contest character" : !ctl.hasBiscuit() ? "Needs your Biscuit link (/pup link)"
                : rank == null ? "Asking Biscuit..." : rank.line();
        tiles.add(Pixel.statTile("Guild rank", rankBig, rankUnder, Pixel.TONE_PEACH));
        tiles.add(Pixel.statTile("Best item", top.isEmpty() ? "-" : "+" + top.get(0)[1], top.isEmpty() ? "nothing scored yet" : top.get(0)[0], Pixel.TONE_MINT));
        tiles.setAlignmentX(LEFT_ALIGNMENT);
        tiles.setMaximumSize(new Dimension(Integer.MAX_VALUE, 104));
        list.add(tiles);
        gap(18);
        list.add(heading("UPE contest", c.on() && c.charId() >= 0 ? c.shownTotal() + " points" : null));
        gap(8);
        if (!c.on()) {
            list.add(note(rules(c)));
            return;
        }
        if (c.charId() < 0) {
            String died = ctl.settings().getProperty("contest.diedTo");
            list.add(note(died != null
                    ? "Your last contest character died" + (died.isEmpty() ? "" : " to " + died) + " with " + c.total() + " points. Load in on a new one and press Use the character I'm on now."
                    : "No contest character yet: load in on your UPE character while the puppy is watching, then press Use the character I'm on now."));
        } else {
            if (UpeRank.seasonKnown) {
                String sn = UpeRank.seasonName.isEmpty() ? "UPE season" : UpeRank.seasonName;
                if (!UpeRank.seasonOpen) {
                    list.add(note("No UPE season is running right now, so new posts don't count. Biscuit will say when " + "the next one starts."));
                    gap(8);
                } else if (UpeRank.seasonStart > 0 && c.startedAt() < UpeRank.seasonStart) {
                    String when = java.time.format.DateTimeFormatter.ofPattern("d MMM yyyy, HH:mm", Locale.ROOT)
                            .format(java.time.Instant.ofEpochSecond(UpeRank.seasonStart).atZone(java.time.ZoneId.systemDefault()));
                    list.add(note(sn + " started on " + when + ", but this character was picked before that, so its posts won't count. "
                            + "Load in on your new UPE character and press Use the character I'm on now."));
                    gap(8);
                }
            }
            int shownItems = fromBiscuit != null ? top.size() : c.items();
            JLabel l = new JLabel("<html>Contest character: <b>" + esc(c.who()) + "</b>  ·  <b>" + c.shownTotal() + " points</b> from "
                    + shownItems + (shownItems == 1 ? " item" : " items") + (fromBiscuit != null ? " (Biscuit's scoreboard)" : "") + "</html>");
            l.setFont(Cute.font(Font.PLAIN, 13));
            l.setForeground(Pixel.INK);
            list.add(left(l));
            if (!c.fresh().isEmpty()) {
                gap(4);
                list.add(small("✓ Fresh character at the start: " + c.fresh()));
            }
            if ("true".equals(ctl.settings().getProperty("contest.only"))) {
                gap(4);
                list.add(small("Contest only is on: your normal bag posts are paused until the contest character dies or you turn it off."));
            }
            if (BiscuitLinks.upeUrl(ctl.settings()).isEmpty()) {
                gap(4);
                list.add(small("No contest webhook or Biscuit link yet, so drops are only scored here (and in the diary), not posted. "
                        + "Run /pup link in Discord and paste it into Settings > Bag posts."));
            } else if (!DiscordWebhook.isDiscordWebhook(ctl.settings().getProperty("contest.webhook", ""))) {
                gap(4);
                list.add(note("UPE posts go to your own UPE channel through your Biscuit link."));
            }
        }
        List<String[]> best = c.shownBest();
        if (best.isEmpty()) return;
        gap(16);
        list.add(heading("this run's items", String.valueOf(best.size())));
        gap(6);
        for (int i = 0; i < best.size(); i++) list.add(scoreRow(best.get(i), i > 0));
        gap(10);
        list.add(small(fromBiscuit != null
                ? "Scored by Biscuit, the same as the guild's UPE scoreboard (items added by hand included). Your pup's own list of drops is in upe-contest.txt next to the app."
                : "Every scored drop is in upe-contest.txt next to the app."));
    }

    /** The contest rules, with the points as they're set now (the same as Biscuit's leaderboard counts them). */
    static String rules(Contest c) {
        int[] r = c.rulePoints();
        int oryx = c.placePoints("Oryx's Sanctuary", 3), moon = c.placePoints("Moonlight Village", 3), shat = c.placePoints("The Shatters", 5);
        return "Tick Contest mode to score a UPE: one character until it dies, UT and ST items only, and only items your class can equip. "
                + "Each item counts once: its dismantling tier (5 = " + c.tierPoints(5) + ", 4 = " + c.tierPoints(4) + ", 3 = " + c.tierPoints(3)
                + ", 2 = " + c.tierPoints(2) + ", 1 = " + c.tierPoints(1) + ", a UT with no tier = " + c.utPoints(0) + ") plus its modification (uncommon +"
                + c.bonus(Enchant.UNCOMMON) + ", rare +" + c.bonus(Enchant.RARE) + ", legendary +" + c.bonus(Enchant.LEGENDARY) + ", divine +"
                + c.bonus(Enchant.DIVINE) + "). A shiny adds +" + c.shinyBonus() + " on top. ST items are " + c.stPoints("", false) + " instead of their tier ("
                + r[0] + " from the Shatters). "
                + "A white bag from Oryx's Sanctuary adds +" + oryx + ", Moonlight Village +" + moon + " (+" + r[1] + " from Umi) and the Shatters +" + shat
                + " (an ST from the Shatters already has it in its " + r[0] + "). "
                + "Neo Reality Reactor is +" + r[2] + " extra, Neo Laser Rifle +" + r[3] + ", and every other Neo weapon and armor +" + r[4]
                + "; Neo rings and cores, Alien Cores, Locked Reactor, Loaded Core, Entropy Reactor and Agents of Oryx items don't count. "
                + "Forging a wearable UT with Concentrated Soul Fire is worth " + r[5] + (r[6] > 0 ? " (" + r[6] + " without)" : " (nothing without it)")
                + ", once per item, and a forged UT also scores its own points like a drop. Forging an ST doesn't count (it still scores if one drops). "
                + "A better modification later adds the difference, and your first shiny copy adds +" + c.shinyBonus() + ".";
    }

    /** One scored item: a pink dot, the item and why it scored, and its points on the right. */
    private static JComponent scoreRow(String[] b, boolean line) {
        JComponent r = new JComponent() {
            @Override
            public Dimension getPreferredSize() {
                return new Dimension(300, 38);
            }

            @Override
            public Dimension getMaximumSize() {
                return new Dimension(Integer.MAX_VALUE, 38);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                int w = getWidth(), h = getHeight();
                if (line) {
                    g.setColor(Pixel.LINE);
                    g.fillRect(0, 0, w, 1);
                }
                g.setColor(Pixel.PINK);
                g.fill(new java.awt.geom.Ellipse2D.Double(2, h / 2.0 - 4, 8, 8));
                String pts = "+" + b[1];
                g.setFont(Cute.heavy(15));
                FontMetrics pf = g.getFontMetrics();
                int pw = pf.stringWidth(pts);
                g.setColor(Pixel.PINK_INK);
                g.drawString(pts, w - pw - 4, (h - pf.getHeight()) / 2 + pf.getAscent());
                g.setFont(Cute.font(Font.BOLD, 13));
                FontMetrics fm = g.getFontMetrics();
                int base = (h - fm.getHeight()) / 2 + fm.getAscent();
                String name = b[0];
                int room = w - pw - 40;
                while (name.length() > 2 && fm.stringWidth(name) > room) name = name.substring(0, name.length() - 2) + "…";
                g.setColor(Pixel.INK);
                g.drawString(name, 20, base);
                if (!b[2].isEmpty()) {
                    int x = 20 + fm.stringWidth(name) + 10;
                    g.setFont(Cute.font(Font.PLAIN, 12));
                    FontMetrics nf = g.getFontMetrics();
                    String why = b[2];
                    while (why.length() > 2 && x + nf.stringWidth(why) > w - pw - 20) why = why.substring(0, why.length() - 2) + "…";
                    if (why.length() > 2) {
                        g.setColor(Pixel.MUTED);
                        g.drawString(why, x, base);
                    }
                }
                g.dispose();
            }
        };
        r.setAlignmentX(LEFT_ALIGNMENT);
        return r;
    }

    private static String esc(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }
}
