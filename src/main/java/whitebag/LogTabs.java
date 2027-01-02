package whitebag;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;
import javax.swing.text.BadLocationException;
import javax.swing.text.SimpleAttributeSet;
import javax.swing.text.StyleConstants;
import javax.swing.text.StyledDocument;
import java.awt.*;
import java.awt.datatransfer.StringSelection;
import java.awt.image.BufferedImage;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/**
 * The Bag log, Chat and DPS pages.
 */
final class LogTabs {
    private LogTabs() {
    }

    static String clock(long ms) {
        return new SimpleDateFormat("h:mm a", Locale.ENGLISH).format(new Date(ms)).toLowerCase(Locale.ROOT);
    }

    /** Swing can't draw colour emoji, so drop them from text shown in the window. */
    static String noEmoji(String s) {
        StringBuilder out = new StringBuilder();
        s.codePoints().filter(cp -> cp < 0x2190 || (cp > 0x2BFF && cp < 0x1F000 && (cp < 0xFE00 || cp > 0xFE0F)))
                .forEach(out::appendCodePoint);
        return out.toString().trim();
    }

    static String shortNum(long n) {
        if (n >= 1_000_000) return String.format(Locale.ROOT, "%.2fm", n / 1_000_000.0);
        if (n >= 10_000) return String.format(Locale.ROOT, "%.1fk", n / 1000.0);
        return String.format(Locale.ROOT, "%,d", n);
    }

    // ================================================================== shared bits

    /** A panel that tracks the viewport width, so rows wrap instead of scrolling sideways. */
    static class WidthPanel extends JPanel implements Scrollable {
        WidthPanel(LayoutManager l) {
            super(l);
        }

        @Override public Dimension getPreferredScrollableViewportSize() { return getPreferredSize(); }
        @Override public int getScrollableUnitIncrement(Rectangle r, int o, int d) { return 18; }
        @Override public int getScrollableBlockIncrement(Rectangle r, int o, int d) { return r.height - 30; }
        @Override public boolean getScrollableTracksViewportWidth() { return true; }
        @Override public boolean getScrollableTracksViewportHeight() { return false; }
    }

    /** Empty page: the sleeping pup and one line saying what will appear here. */
    static class Empty extends JComponent {
        private String line;

        void setLine(String l) {
            line = l;
            repaint();
        }

        Empty(String line) {
            this.line = line;
            setPreferredSize(new Dimension(400, 220));
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            int s = 80, x = (getWidth() - s) / 2, y = 40;
            Cute.drawPuppy(g, x, y, s, new Color(0xFFFDFE), false);
            Pixel.text(g, "z", x + s, y + 4, 2, Pixel.MUTED);
            Pixel.text(g, "z", x + s + 12, y - 8, 3, Pixel.LINE);
            Cute.smooth(g);
            g.setFont(Cute.font(Font.PLAIN, 13));
            g.setColor(Pixel.MUTED);
            FontMetrics fm = g.getFontMetrics();
            g.drawString(line, (getWidth() - fm.stringWidth(line)) / 2, y + s + 34);
            g.dispose();
        }
    }

    /** One-of-several filter: small square segments, the chosen one in ink. */
    static class Segments extends JPanel {
        interface Pick {
            void picked(int i);
        }

        Segments(String[] labels, Pick pick) {
            this(labels, 0, pick);
        }

        private boolean track;

        /**
         * Drawn as one rounded track with the chosen part raised in white (the page switch in the top bar), instead
         * of separate pills.
         */
        void setTrack(boolean on) {
            track = on;
            if (getLayout() instanceof FlowLayout) ((FlowLayout) getLayout()).setHgap(on ? 0 : 6);
            setBorder(on ? new EmptyBorder(3, 3, 3, 3) : null);
            revalidate();
            repaint();
        }

        boolean track() {
            return track;
        }

        /** No gap before the first segment (the layout's gap only goes between them). */
        @Override
        public Insets getInsets() {
            Insets in = super.getInsets();
            int gap = getLayout() instanceof FlowLayout ? ((FlowLayout) getLayout()).getHgap() : 0;
            return new Insets(in.top, in.left - gap, in.bottom, in.right - gap);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            super.paintComponent(g0);
            if (!track) return;
            Graphics2D g = (Graphics2D) g0.create();
            Cute.smooth(g);
            g.dispose(); // Plushie: the pills stand on their own, no track behind them
        }

        /** Shows segment i as chosen (without calling back). */
        void choose(int i) {
            if (i >= 0 && i < getComponentCount() && getComponent(i) instanceof JToggleButton) ((JToggleButton) getComponent(i)).setSelected(true);
        }

        /** With {@code selected} picked to start with. */
        Segments(String[] labels, int selected, Pick pick) {
            super(new FlowLayout(FlowLayout.LEFT, 6, 0));
            setOpaque(false);
            ButtonGroup group = new ButtonGroup();
            for (int i = 0; i < labels.length; i++) {
                final int idx = i;
                JToggleButton b = new JToggleButton(labels[i], i == selected) {
                    @Override
                    protected void paintComponent(Graphics g0) {
                        Graphics2D g = (Graphics2D) g0.create();
                        Cute.smooth(g);
                        boolean on = isSelected(), hover = Boolean.TRUE.equals(getClientProperty("hover"));
                        int w = getWidth(), h = getHeight();
                        boolean tr = Segments.this.track;
                        if (tr) { // separate white pills; the chosen one is dark ink
                            g.setColor(on ? Pixel.INK : hover ? Pixel.PRIMARY_SOFT : Pixel.SHEET);
                            g.fill(Pixel.round(0, 0, w, h - 1, (h - 1) / 2.0));
                            if (!on) {
                                g.setColor(Pixel.LINE);
                                g.setStroke(new BasicStroke(1.2f));
                                g.draw(Pixel.round(0.6, 0.6, w - 1.2, h - 2.2, (h - 2) / 2.0));
                            }
                        } else { // round chips; the chosen one sits on a darker ledge
                            if (on) {
                                g.setColor(Pixel.PRIMARY_DEEP);
                                g.fill(Pixel.round(0, 2, w, h - 2, 14));
                            }
                            g.setColor(on ? Pixel.CHOSEN : hover ? Pixel.PRIMARY_SOFT : Pixel.LAV_SOFT);
                            g.fill(Pixel.round(0, 0, w, h - 2, 14));
                        }
                        if (isFocusOwner()) {
                            g.setColor(Pixel.PRIMARY_DEEP);
                            g.setStroke(new BasicStroke(1.5f));
                            g.draw(Pixel.round(1, 1, w - 2, h - 3, Math.min(14, h / 2.0 - 1)));
                        }
                        g.setFont(getFont());
                        FontMetrics fm = g.getFontMetrics();
                        g.setColor(on ? (tr ? Pixel.SHEET : Pixel.CHOSEN_TEXT) : Pixel.MUTED);
                        g.drawString(getText(), (getWidth() - fm.stringWidth(getText())) / 2, (getHeight() - 1 - fm.getHeight()) / 2 + fm.getAscent());
                        g.dispose();
                    }
                };
                b.setFont(Cute.font(Font.BOLD, 12));
                b.setContentAreaFilled(false);
                b.setBorderPainted(false);
                b.setFocusPainted(false);
                b.setOpaque(false);
                b.setBorder(new EmptyBorder(7, 15, 8, 15));
                b.setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
                b.addMouseListener(new java.awt.event.MouseAdapter() {
                    @Override public void mouseEntered(java.awt.event.MouseEvent e) { b.putClientProperty("hover", true); b.repaint(); }
                    @Override public void mouseExited(java.awt.event.MouseEvent e) { b.putClientProperty("hover", false); b.repaint(); }
                });
                b.addActionListener(e -> { Squeak.boop(); pick.picked(idx); });
                group.add(b);
                add(b);
            }
        }
    }

    // ================================================================== Bag log

    static class BagLogPanel extends JPanel {
        private final WidthPanel list = new WidthPanel(null);
        private final JLabel count = Pixel.note("");
        private final List<BagDrop> bags = new ArrayList<>();
        private final CardLayout cards = new CardLayout();
        private final JPanel body = new JPanel(cards);

        BagLogPanel() {
            super(new BorderLayout(0, 14));
            setOpaque(false);
            list.setLayout(new BoxLayout(list, BoxLayout.Y_AXIS));
            list.setBackground(Pixel.SHEET);
            list.setBorder(new EmptyBorder(4, 14, 10, 14));
            body.setOpaque(false);
            JPanel empty = new JPanel(new BorderLayout());
            empty.setBackground(Pixel.SHEET);
            empty.add(new Empty("No bags yet. Each one the pup barks about lands here."), BorderLayout.CENTER);
            body.add(Pixel.scroll(empty), "empty");
            body.add(Pixel.scroll(list), "list");
            add(count, BorderLayout.NORTH);
            add(body, BorderLayout.CENTER);
            refresh();
        }

        void add(BagDrop drop) {
            bags.add(drop);
            BagRow row = new BagRow(drop, false);
            row.divider = list.getComponentCount() > 0; // newest goes on top, so it sits above an older row
            list.add(row, 0);
            refresh();
            list.revalidate();
            list.repaint();
        }

        private void refresh() {
            int n = bags.size();
            count.setText(n == 0 ? "Bags the pup barks about this session." : n + (n == 1 ? " bag" : " bags") + " this session, newest first.");
            cards.show(body, n == 0 ? "empty" : "list");
        }
    }

    /** One bag: an inventory slot with the bag, where and when, then its items as slots. */
    static final Color ENCHANT_SOFT = Theme.c(0xFFF1D2), ENCHANT_INK = Theme.c(0xB9781E);

    static class BagRow extends JComponent {
        private static final int SLOT = 44;
        private final BagDrop drop;
        private final List<ItemInfo> items;
        private final BufferedImage bagIcon;
        private final List<BufferedImage> icons = new ArrayList<>();
        /** Where each item's box was drawn, for clicks and tooltips. */
        private final List<Rectangle> boxes = new ArrayList<>();
        boolean divider;

        private int boxAt(Point p) {
            for (int i = 0; i < boxes.size(); i++) if (boxes.get(i).contains(p)) return i;
            return -1;
        }

        @Override
        public String getToolTipText(java.awt.event.MouseEvent e) {
            int i = boxAt(e.getPoint());
            if (i < 0 || i >= items.size()) return null;
            ItemInfo it = items.get(i);
            // 2.34.80: the enchantments themselves, one a line
            List<List<Integer>> slots = drop.itemSlots();
            String ench = i < slots.size() ? AboutMe.ItemStrip.enchantLines(slots.get(i)) : "";
            return "<html><b>" + it.name.replace("<", "&lt;") + "</b>" + (it.rarity.isEmpty() ? "" : " (" + it.rarity + ")")
                    + (it.enchant != Enchant.NONE ? " &middot; " + it.enchant.label : "")
                    + (ench.isEmpty() ? "" : "<br>" + ench.replace("&", "&amp;").replace("<", "&lt;").replace("\n", "<br>"))
                    + "<br><i>" + RealmEye.HINT + "</i></html>";
        }

        BagRow(BagDrop drop, boolean unused) {
            this.drop = drop;
            this.items = drop.items();
            // 2.34.54: raw sprites, drawn sharp at paint time (like the boards and the Discord pictures): a thin outline
            // and whole-number blocks on the screen's own pixels, not a thick outline stretched by Windows' display scale
            BufferedImage bi = null;
            try {
                bi = LootImage.sprites.sprite(drop.bagObjectType());
                if (bi != null && LootImage.isBlank(bi)) bi = null;
            } catch (Throwable ignored) {
            }
            bagIcon = bi;
            for (ItemInfo i : items) {
                BufferedImage ic = null;
                try {
                    ic = LootImage.sprites.sprite(i.id);
                    if (ic != null && LootImage.isBlank(ic)) ic = null;
                } catch (Throwable ignored) {
                }
                icons.add(ic);
            }
            setAlignmentX(LEFT_ALIGNMENT);
            setToolTipText(""); // per-item tooltips
            addMouseListener(new java.awt.event.MouseAdapter() {
                @Override
                public void mouseClicked(java.awt.event.MouseEvent e) {
                    int i = boxAt(e.getPoint());
                    if (i >= 0 && i < items.size()) RealmEye.open(items.get(i).name);
                }
            });
            addMouseMotionListener(new java.awt.event.MouseMotionAdapter() {
                @Override
                public void mouseMoved(java.awt.event.MouseEvent e) {
                    setCursor(boxAt(e.getPoint()) >= 0 ? Cursor.getPredefinedCursor(Cursor.HAND_CURSOR) : Cursor.getDefaultCursor());
                }
            });
        }

        @Override
        public Dimension getPreferredSize() {
            return new Dimension(400, (drop.note == null ? 124 : 142) + (drop.enchantAlert == null ? 0 : 18));
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            int w = getWidth(), h = getHeight();
            if (divider) {
                g.setColor(Pixel.TRACK);
                g.fillRect(0, h - 2, w, 2);
            }
            int top = 14;

            // the bag, in a slot
            Pixel.frame(g, 0, top, 60, 60, Pixel.PINK_SOFT, Pixel.LINE, 2);
            if (bagIcon != null) Sharp.sprite(g, bagIcon, 44, 30, top + 30);
            else Cute.drawBag(g, 10, top + 8, 40, new Color(0xFFFDFE), false, false);

            int tx = 76;
            Cute.smooth(g);
            g.setColor(Pixel.INK);
            g.setFont(Cute.font(Font.BOLD, 15));
            g.drawString(drop.bagName + " bag", tx, top + 15);
            g.setFont(Cute.font(Font.PLAIN, 12));
            g.setColor(Pixel.MUTED);
            String where = (drop.mapName.isEmpty() ? "Somewhere" : drop.mapName + (drop.mapGuessed ? " (guessed)" : "")) + " at " + clock(drop.droppedAt * 1000L)
                    + (drop.playerName.isEmpty() ? "" : ", on " + drop.playerName);
            g.drawString(where, tx, top + 33);
            int y = top + 44;
            if (drop.note != null) {
                g.setColor(Pixel.PINK_INK);
                g.setFont(Cute.font(Font.BOLD, 12));
                g.drawString(noEmoji(drop.note), tx, top + 50);
                y = top + 60;
            }
            if (drop.enchantAlert != null) {   // 2.34.63: an enchant from your enchant alerts, in gold with a tag
                String tag = "ENCHANT YOU WANTED";
                g.setFont(Cute.font(Font.BOLD, 9));
                int tw = g.getFontMetrics().stringWidth(tag) + 14;
                int ty = y + (drop.note == null ? 6 : 0);
                g.setColor(ENCHANT_SOFT);
                g.fill(Pixel.round(tx, ty - 11, tw, 16, 8));
                g.setColor(ENCHANT_INK);
                g.drawString(tag, tx + 7, ty + 1);
                g.setFont(Cute.font(Font.BOLD, 12));
                g.drawString(drop.enchantAlert, tx + tw + 8, ty + 1);
                y = ty + 16;
            }

            int cellX = tx;
            boxes.clear();
            for (int i = 0; i < items.size(); i++) {
                ItemInfo item = items.get(i);
                boolean special = !item.rarity.isEmpty();
                boolean enchanted = item.enchant != Enchant.NONE;
                // a long tag ("Consumable") gets a wider space, so tags never run into the next slot
                g.setFont(Cute.font(Font.BOLD, 9));
                int bw = special ? g.getFontMetrics().stringWidth(item.rarity) + 8 : 0;
                int cell = Math.max(SLOT, bw);
                int x = cellX + (cell - SLOT) / 2;
                boxes.add(new Rectangle(x, y, SLOT, SLOT));
                // the frame's colour is the enchantment rarity; an item with no slots gets a plain frame (its UT/ST
                // tag below still says what it is), so a UT isn't mistaken for a Legendary
                Color edge = enchanted ? item.enchant.color : Pixel.LINE;
                Pixel.frame(g, x, y, SLOT, SLOT, enchanted ? Cute.mix(Theme.WHITE, edge, 0.14) : Pixel.SHEET, edge, 2);
                BufferedImage ic = icons.get(i);
                if (ic != null) {
                    Sharp.sprite(g, ic, 34, x + SLOT / 2.0, y + SLOT / 2.0);
                } else {
                    Cute.smooth(g);
                    g.setFont(Cute.font(Font.BOLD, 9));
                    g.setColor(Pixel.INK);
                    g.drawString(item.name.length() > 7 ? item.name.substring(0, 7) : item.name, x + 4, y + SLOT / 2 + 3);
                }
                if (enchanted) {
                    // one dot per enchantment slot, in the rarity's colour (like the game's slot icon)
                    for (int k = 0; k < item.enchant.ordinal(); k++) {
                        g.setColor(Theme.WHITE);
                        g.fillRect(x + 3 + k * 7, y + 3, 6, 6);
                        g.setColor(item.enchant.color);
                        g.fillRect(x + 4 + k * 7, y + 4, 4, 4);
                    }
                }
                if (special) {
                    // rarity tag hanging off the slot's bottom edge
                    Cute.smooth(g);
                    g.setFont(Cute.font(Font.BOLD, 9));
                    FontMetrics fm = g.getFontMetrics();
                    int bx = bw > SLOT - 6 ? cellX + (cell - bw) / 2 : x + SLOT - bw + 3; // short tags sit at the corner, long ones centred
                    Pixel.frame(g, bx, y + SLOT - 9, bw, 14, item.rarityColor, null, 0);
                    g.setColor(Theme.WHITE);
                    g.drawString(item.rarity, bx + 4, y + SLOT + 1);
                }
                cellX += cell + 6;
            }
            Cute.smooth(g);
            if (items.isEmpty()) {
                g.setFont(Cute.font(Font.PLAIN, 12));
                g.setColor(Pixel.MUTED);
                g.drawString("It left view before its contents arrived.", tx, y + 18);
            } else {
                g.setFont(Cute.font(Font.PLAIN, 12));
                FontMetrics fm = g.getFontMetrics();
                StringBuilder names = new StringBuilder();
                for (ItemInfo i : items) {
                    if (names.length() > 0) names.append(", ");
                    String tags = (i.rarity.isEmpty() ? "" : i.rarity)
                            + (i.enchant == Enchant.NONE ? "" : (i.rarity.isEmpty() ? "" : ", ") + i.enchant.label);
                    names.append(i.name).append(tags.isEmpty() ? "" : " (" + tags + ")");
                }
                String line = names.toString();
                int max = w - tx - 8;
                while (fm.stringWidth(line) > max && line.length() > 4) line = line.substring(0, line.length() - 2);
                if (!line.equals(names.toString())) line = line.trim() + "…";
                g.setColor(Pixel.INK);
                g.drawString(line, tx, y + SLOT + 20);
            }
            g.dispose();
        }
    }

    // ================================================================== Chat

    static class ChatPanel extends JPanel {
        private static final String[] FILTERS = {"All", "Guild", "Party", "Whispers", "NPCs"};
        private final ChatLog log;
        private final JTextPane pane = new JTextPane();
        private final CardLayout chatSwitch = new CardLayout();
        private final JPanel chatCards = new JPanel(chatSwitch);
        private final Empty emptyChat = new Empty("");
        private final JTextField search = Pixel.field("", 12, "Search chat");
        private int filter = 0;
        private boolean placeholder = false;
        private final SimpleAttributeSet time = sized(style(Pixel.MUTED, false, false), 11);
        /** A guild or party notice with nobody's name ("Sophie has come online."), quieter than chat. */
        private final SimpleAttributeSet notice = style(Pixel.MUTED, false, true);
        /** A little space under every message (2.34.61). */
        private final SimpleAttributeSet para = new SimpleAttributeSet();
        private final SimpleAttributeSet body = style(Pixel.INK, false, false);
        private final SimpleAttributeSet nameStyle = style(Pixel.INK, true, false);
        private final SimpleAttributeSet mine = style(Pixel.PINK_INK, true, false);
        private final SimpleAttributeSet npc = style(Theme.c(0xB4642A), true, false);
        private final SimpleAttributeSet npcText = style(Theme.c(0x8A6650), false, true);
        private final SimpleAttributeSet guild = sized(style(Theme.c(0x1F8A72), true, false), 11);
        private final SimpleAttributeSet party = sized(style(Theme.c(0x6A4BD6), true, false), 11);
        private final SimpleAttributeSet whisper = sized(style(Pixel.PINK_INK, true, false), 11);
        private final SimpleAttributeSet highlight = style(Pixel.INK, false, false);

        ChatPanel(ChatLog log) {
            super(new BorderLayout(0, 12));
            this.log = log;
            StyleConstants.setSpaceBelow(para, 5);
            setOpaque(false);
            StyleConstants.setBackground(highlight, Pixel.PINK_SOFT);

            pane.setEditable(false);
            pane.setBackground(Pixel.SHEET);
            pane.setBorder(new EmptyBorder(10, 12, 10, 12));
            pane.setFont(Cute.font(Font.PLAIN, 13));

            JPanel top = new JPanel(new BorderLayout(10, 0));
            top.setOpaque(false);
            top.add(new Segments(FILTERS, i -> {
                filter = i;
                rebuild();
            }), BorderLayout.CENTER);
            top.add(search, BorderLayout.EAST);
            // chat pings: a chime for your name, whispers and your own words
            JPanel pings = new JPanel(new BorderLayout(8, 0));
            pings.setOpaque(false);
            JLabel pingLabel = new JLabel("Ping me for:");
            pingLabel.setFont(Cute.font(Font.BOLD, 13));
            pingLabel.setForeground(Pixel.INK);
            pings.add(pingLabel, BorderLayout.WEST);
            JTextField words = Pixel.field(ChatPings.wordsText(), 20, "words, split by commas (e.g. white bag, oryx)");
            words.setToolTipText("Chime when someone says any of these words in chat. Split them with commas.");
            Runnable saveWords = () -> {
                ChatPings.words = ChatPings.parse(words.getText());
                ChatPings.saver.run();
                rebuild();
            };
            words.addActionListener(e -> saveWords.run());
            words.addFocusListener(new java.awt.event.FocusAdapter() {
                @Override
                public void focusLost(java.awt.event.FocusEvent e) {
                    if (!ChatPings.parse(words.getText()).equals(ChatPings.words)) saveWords.run();
                }
            });
            pings.add(words, BorderLayout.CENTER);
            JPanel checks = new JPanel(new java.awt.FlowLayout(java.awt.FlowLayout.LEFT, 10, 0));
            checks.setOpaque(false);
            Pixel.Check nameBox = new Pixel.Check("My name", ChatPings.name);
            nameBox.addActionListener(e -> { ChatPings.name = nameBox.isSelected(); ChatPings.saver.run(); rebuild(); });
            Pixel.Check whisperBox = new Pixel.Check("Whispers", ChatPings.whispers);
            whisperBox.addActionListener(e -> { ChatPings.whispers = whisperBox.isSelected(); ChatPings.saver.run(); rebuild(); });
            checks.add(nameBox);
            checks.add(whisperBox);
            pings.add(checks, BorderLayout.EAST);
            JPanel north = new JPanel();
            north.setLayout(new BoxLayout(north, BoxLayout.Y_AXIS));
            north.setOpaque(false);
            top.setAlignmentX(LEFT_ALIGNMENT);
            pings.setAlignmentX(LEFT_ALIGNMENT);
            north.add(top);
            north.add(Box.createVerticalStrut(8));
            north.add(pings);
            search.getDocument().addDocumentListener(new DocumentListener() {
                public void insertUpdate(DocumentEvent e) { rebuild(); }
                public void removeUpdate(DocumentEvent e) { rebuild(); }
                public void changedUpdate(DocumentEvent e) { rebuild(); }
            });
            add(north, BorderLayout.NORTH);
            // 2.34.62: an empty chat shows the sleeping pup, like the other tabs, instead of a line of text in the box
            chatCards.setOpaque(false);
            JPanel nothing = new JPanel(new BorderLayout());
            nothing.setBackground(Pixel.SHEET);
            nothing.add(emptyChat, BorderLayout.CENTER);
            chatCards.add(Pixel.scroll(pane), "chat");
            chatCards.add(Pixel.scroll(nothing), "empty");
            add(chatCards, BorderLayout.CENTER);
            rebuild();
        }

        private static SimpleAttributeSet sized(SimpleAttributeSet s, int size) {
            StyleConstants.setFontSize(s, size);
            return s;
        }

        private static SimpleAttributeSet style(Color c, boolean bold, boolean italic) {
            SimpleAttributeSet s = new SimpleAttributeSet();
            StyleConstants.setForeground(s, c);
            StyleConstants.setBold(s, bold);
            StyleConstants.setItalic(s, italic);
            StyleConstants.setFontFamily(s, Cute.FONT);
            StyleConstants.setFontSize(s, 13);
            StyleConstants.setLineSpacing(s, 0.15f);
            return s;
        }

        /** Called on the Swing thread for each new line. */
        void added(ChatLog.Line line) {
            if (!matches(line)) return;
            JScrollBar bar = ((JScrollPane) SwingUtilities.getAncestorOfClass(JScrollPane.class, pane)).getVerticalScrollBar();
            boolean atBottom = bar.getValue() + bar.getVisibleAmount() >= bar.getMaximum() - 30;
            append(line);
            trim();
            if (atBottom) pane.setCaretPosition(pane.getDocument().getLength());
        }

        private boolean matches(ChatLog.Line l) {
            String me = log.myName();
            switch (filter) {
                case 1: if (l.kind != ChatLog.Kind.GUILD) return false; break;
                case 2: if (l.kind != ChatLog.Kind.PARTY) return false; break;
                case 3: if (l.kind != ChatLog.Kind.WHISPER) return false; break;
                case 4: if (l.kind != ChatLog.Kind.SYSTEM) return false; break;
                default:
            }
            String q = search.getText().trim().toLowerCase(Locale.ROOT);
            return q.isEmpty() || l.text.toLowerCase(Locale.ROOT).contains(q) || l.name.toLowerCase(Locale.ROOT).contains(q)
                    || l.other.toLowerCase(Locale.ROOT).contains(q);
        }

        private void rebuild() {
            pane.setText("");
            placeholder = false;
            List<ChatLog.Line> shown = new ArrayList<>();
            for (ChatLog.Line l : log.lines()) if (matches(l)) shown.add(l);
            for (ChatLog.Line l : shown.subList(Math.max(0, shown.size() - 1500), shown.size())) append(l);
            if (shown.isEmpty()) {
                boolean filtered = filter != 0 || !search.getText().trim().isEmpty();
                emptyChat.setLine(filtered ? "No messages match this filter yet." : "Chat shows up here once you're in game and watching.");
                placeholder = true;
            }
            chatSwitch.show(chatCards, shown.isEmpty() ? "empty" : "chat");
            pane.setCaretPosition(pane.getDocument().getLength());
        }

        private void append(ChatLog.Line l) {
            if (placeholder) {
                pane.setText("");
                placeholder = false;
                chatSwitch.show(chatCards, "chat");
            }
            boolean aboutMe = !l.fromMe && !ChatPings.serverNotice(l) && (l.aboutMe(log.myName()) || ChatPings.reason(l, log.myName()) != null);
            int start = pane.getStyledDocument().getLength();
            put(clock(l.timeMs) + "   ", time);
            // 2.34.61: the channel only under All (on the Guild filter every line saying "Guild" was noise), smaller
            if (filter == 0 || l.kind == ChatLog.Kind.WHISPER) switch (l.kind) {
                case GUILD: put("GUILD   ", guild); break;
                case PARTY: put("PARTY   ", party); break;
                case WHISPER: put(l.fromMe ? "TO " + l.other.toUpperCase(Locale.ROOT) + "   " : "FROM " + l.other.toUpperCase(Locale.ROOT) + "   ", whisper); break;
                default:
            }
            if (l.kind == ChatLog.Kind.SYSTEM) {
                if (!l.name.isEmpty()) put(l.name + ": ", npc);
                put(l.text, npcText);
            } else if (l.name.trim().isEmpty()) {
                put(l.text, notice);   // "Sophie has come online." had a stray ": " in front of it
            } else {
                if (l.kind != ChatLog.Kind.WHISPER || l.fromMe) put(l.name + "  ", l.fromMe ? mine : nameStyle);
                put(l.text, aboutMe ? highlight : body);
            }
            put("\n", body);
            StyledDocument d = pane.getStyledDocument();
            d.setParagraphAttributes(start, d.getLength() - start, para, false);
        }

        private void put(String s, SimpleAttributeSet a) {
            try {
                StyledDocument d = pane.getStyledDocument();
                d.insertString(d.getLength(), s, a);
            } catch (BadLocationException ignored) {
            }
        }

        private void trim() {
            StyledDocument d = pane.getStyledDocument();
            javax.swing.text.Element root = d.getDefaultRootElement();
            int extra = root.getElementCount() - 1600;
            if (extra > 0) {
                try {
                    d.remove(0, root.getElement(extra - 1).getEndOffset());
                } catch (BadLocationException ignored) {
                }
            }
        }
    }

    // ================================================================== DPS

    static class DpsPanel extends JPanel {
        private final DpsTracker tracker;
        private final JLabel runLabel = Pixel.label("");
        private final Pixel.Button older = new Pixel.Button("Older run", false);
        private final Pixel.Button newer = new Pixel.Button("Newer run", false);
        private final Pixel.Button copy = new Pixel.Button("Copy results", false);
        private final WidthPanel boards = new WidthPanel(null);
        private final CardLayout cards = new CardLayout();
        private final JPanel body = new JPanel(cards);
        private int index = 0;
        private final Timer refresh;
        /** 0 = everything, 1 = bosses only, 2 = minibosses only */
        private int kindFilter = 0;
        private static final String[] KIND_FILTERS = {"All", "Bosses", "Minibosses"};
        /** Cards opened or closed by hand in the run being shown. */
        private final java.util.Map<String, Boolean> opened = new java.util.HashMap<>();
        private String openRun = "";

        DpsPanel(DpsTracker tracker) {
            super(new BorderLayout(0, 12));
            this.tracker = tracker;
            setOpaque(false);
            boards.setLayout(new BoxLayout(boards, BoxLayout.Y_AXIS));
            boards.setBackground(Pixel.SHEET);
            boards.setBorder(new EmptyBorder(12, 14, 12, 14));
            runLabel.setFont(Cute.font(Font.BOLD, 14));
            for (Pixel.Button b : new Pixel.Button[]{older, newer, copy}) {
                b.setFont(Cute.font(Font.BOLD, 12));
                b.setBorder(new EmptyBorder(6, 11, 9, 11));
            }
            older.addActionListener(e -> { index++; rebuild(); });
            newer.addActionListener(e -> { index--; rebuild(); });
            copy.addActionListener(e -> copyText());

            JPanel nav = new JPanel(new FlowLayout(FlowLayout.RIGHT, 6, 0));
            nav.setOpaque(false);
            nav.add(older);
            nav.add(newer);
            nav.add(copy);
            JPanel bar = new JPanel(new BorderLayout());
            bar.setOpaque(false);
            bar.add(runLabel, BorderLayout.WEST);
            bar.add(nav, BorderLayout.EAST);
            JPanel top = new JPanel(new BorderLayout(0, 8));
            top.setOpaque(false);
            top.add(bar, BorderLayout.NORTH);
            top.add(new Segments(KIND_FILTERS, i -> {
                kindFilter = i;
                rebuild();
            }), BorderLayout.SOUTH);

            body.setOpaque(false);
            JPanel empty = new JPanel(new BorderLayout());
            empty.setBackground(Pixel.SHEET);
            empty.add(new Empty("Damage shows up here after your first fight."), BorderLayout.CENTER);
            body.add(Pixel.scroll(empty), "empty");
            body.add(Pixel.scroll(boards), "boards");
            add(top, BorderLayout.NORTH);
            add(body, BorderLayout.CENTER);
            add(Pixel.note("DPS = damage per second. Hits taken / Dmg taken = times hit and damage received."), BorderLayout.SOUTH);

            refresh = new Timer(500, e -> rebuild());
            refresh.setRepeats(false);
            rebuild();
        }

        /** Called from the tracker (any thread). */
        void changed() {
            SwingUtilities.invokeLater(() -> {
                if (!refresh.isRunning()) refresh.restart();
            });
        }

        private void rebuild() {
            List<DpsTracker.Run> runs = tracker.runs();
            boolean any = !runs.isEmpty();
            older.setVisible(any);
            newer.setVisible(any);
            copy.setVisible(any);
            if (!any) {
                runLabel.setText("");
                cards.show(body, "empty");
                return;
            }
            index = Math.max(0, Math.min(index, runs.size() - 1));
            DpsTracker.Run run = runs.get(index);
            runLabel.setText(run.mapName + ", started " + clock(run.startMs) + (runs.size() > 1 ? "  (run " + (runs.size() - index) + " of " + runs.size() + ")" : ""));
            older.setEnabled(index < runs.size() - 1);
            newer.setEnabled(index > 0);
            boards.removeAll();
            List<DpsTracker.Board> list = filtered(tracker.boards(run));
            // 2.34.61: each enemy as a card; the first is open, and whatever you open or close stays that way while
            // the board updates (it redraws every half second during a fight)
            String runKey = run.mapName + "@" + run.startMs;
            if (!runKey.equals(openRun)) {
                openRun = runKey;
                opened.clear();
            }
            for (int i = 0; i < list.size(); i++) {
                String key = list.get(i).title + "#" + i;
                Boolean o = opened.get(key);
                if (i > 0) boards.add(Box.createVerticalStrut(8));
                boards.add(new FightCard(list.get(i), null, o != null ? o : i == 0, v -> opened.put(key, v)));
            }
            if (list.isEmpty()) {
                JLabel none = Pixel.note(kindFilter == 1 ? "No bosses fought in this run." : "No minibosses fought in this run.");
                none.setBorder(new EmptyBorder(8, 0, 0, 0));
                boards.add(none);
            }
            boards.revalidate();
            boards.repaint();
            cards.show(body, "boards");
        }

        private List<DpsTracker.Board> filtered(List<DpsTracker.Board> all) {
            if (kindFilter == 0) return all;
            DpsTracker.Kind want = kindFilter == 1 ? DpsTracker.Kind.BOSS : DpsTracker.Kind.MINIBOSS;
            List<DpsTracker.Board> out = new ArrayList<>();
            for (DpsTracker.Board b : all) if (b.kind == want) out.add(b);
            return out;
        }

        private void copyText() {
            List<DpsTracker.Run> runs = tracker.runs();
            if (runs.isEmpty()) return;
            DpsTracker.Run run = runs.get(Math.max(0, Math.min(index, runs.size() - 1)));
            StringBuilder sb = new StringBuilder();
            sb.append(run.mapName).append(", ").append(clock(run.startMs)).append('\n');
            for (DpsTracker.Board b : filtered(tracker.boards(run))) {
                sb.append('\n').append(b.title);
                if (b.maxHp > 0) sb.append(" (").append(shortNum(b.maxHp)).append(" HP, ").append((int) b.seconds).append("s").append(b.killed ? ", killed" : "").append(')');
                if (b.takenHits > 0 || b.takenDmg > 0) sb.append(" - you took ").append(shortNum(b.takenDmg)).append(" damage in ").append(b.takenHits).append(" hits");
                sb.append('\n');
                if (b.keys != null && !b.keys.isEmpty()) sb.append(b.keys).append('\n');
                String moments = BoardView.momentsText(b);
                if (!moments.isEmpty()) sb.append("Moments: ").append(moments).append('\n');
                if (b.hasSkip) sb.append(BoardView.skipLine(b)).append('\n');
                int rank = 1;
                for (DpsTracker.Row r : b.rows) {
                    sb.append(String.format(Locale.ROOT, "%2d. %-18s %9s  %5.1f%%  %s dps%s%n", rank++, r.name, shortNum(r.damage), r.percent, shortNum((long) r.dps),
                            (r.guardHits > 0 ? "  (" + r.guardHits + " guarded hits, " + shortNum(r.guardDmg) + ")" : "")
                                    + (r.skipHits > 0 ? "  (" + r.skipHits + " blast skip hits, " + shortNum(r.skipDmg) + ")" : "")
                                    + (r.takenHits > 0 ? "  took " + shortNum(r.takenDmg) + " in " + r.takenHits + " hits" : "")
                                    + (r.goneMs > 0 ? (r.died ? "  [died]" : "  [left]") : "")
                                    + (r.gear != null ? "  " + gearText(r.gear) : "")));
                }
            }
            Toolkit.getDefaultToolkit().getSystemClipboard().setContents(new StringSelection(sb.toString()), null);
            copy.setText("Copied");
            Timer t = new Timer(1400, e -> copy.setText("Copy results"));
            t.setRepeats(false);
            t.start();
        }
    }

    /** An item and its enchantments, as HTML for a tooltip or a pop-up. */
    static String itemDetail(int id, String data) {
        String name = AboutMe.names(java.util.Collections.singletonList(id));
        StringBuilder b = new StringBuilder("<html><b>").append(esc(name)).append("</b>");
        java.util.List<Integer> slots = Enchant.slots(data);
        String key = DungeonMods.keyText(Enchant.read(data));
        if (!key.isEmpty()) {
            b.append("<br>").append(esc(key));   // 2.34.67: a key's grade and modifiers
        } else if (slots == null) {
            b.append("<br>No enchantment slots");
        } else if (slots.isEmpty()) {
            b.append("<br>No enchantments");
        } else {
            Enchant r = slots.size() <= 4 ? Enchant.values()[slots.size()] : Enchant.NONE;
            b.append("<br><font color='#").append(String.format("%06X", r.color.getRGB() & 0xFFFFFF)).append("'><b>")
                    .append(r.label.isEmpty() ? slots.size() + " slots" : r.label).append("</b></font>");
            for (int e : slots) b.append("<br>").append(e < 0 ? "(empty slot)" : esc(EnchantNames.line(e)).replace("\n", "<br>"));
        }
        return b.append("</html>").toString();
    }

    private static String esc(String s) {
        return s == null ? "" : s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }

    /** "Staff of X, Tome of Y, ..." for the copied text. */
    static String gearText(int[] gear) {
        List<Integer> ids = new ArrayList<>();
        for (int id : gear) if (id > 0) ids.add(id);
        return ids.isEmpty() ? "" : "(" + AboutMe.names(ids) + ")";
    }

    /**
     * 2.34.61: one fight as a compact card (the enemy, how it went, and where you placed), which opens into its full
     * {@link BoardView} when clicked. Keeps the DPS and History tabs short: a run's every enemy, or twenty old fights,
     * used to be stacked as full boards.
     */
    static final class FightCard extends JPanel {
        private static final int H = 66;
        private final DpsTracker.Board b;
        private final String when;
        private boolean open;
        private BoardView board;
        private JComponent shareRow;
        private final java.util.function.Consumer<Boolean> remember;
        /** For the shared picture's footer (2.34.76): the dungeon and when the fight ended. */
        private String map = "";
        private long at;
        /** Fights > History (2.34.77): the fight's key for Star and Remove, and what to do after either. */
        private String markKey;
        private Runnable marked;
        /** The picture: the whole board, or the top 10 (and you, if you're further down). */
        private boolean top10;

        FightCard(DpsTracker.Board b, String when, boolean open, java.util.function.Consumer<Boolean> remember) {
            this(b, when, open, remember, "", 0);
        }

        FightCard(DpsTracker.Board b, String when, boolean open, java.util.function.Consumer<Boolean> remember, String map, long at) {
            this.map = map == null ? "" : map;
            this.at = at;
            this.b = b;
            this.when = when == null ? "" : when;
            this.remember = remember;
            setOpaque(false);
            setLayout(new BoxLayout(this, BoxLayout.Y_AXIS));
            setAlignmentX(LEFT_ALIGNMENT);
            Head head = new Head();
            add(head);
            setOpen(open);
        }

        private void setOpen(boolean o) {
            open = o;
            if (board != null) {
                remove(board);
                board = null;
            }
            if (shareRow != null) {
                remove(shareRow);
                shareRow = null;
            }
            if (open) {
                board = new BoardView(b, false).withoutBanner();
                add(board);
                shareRow = shareButtons();
                add(shareRow);
            }
            revalidate();
            repaint();
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
        }

        /** Adds Star and Remove (or Put back) under the board, for Fights > History. */
        FightCard withMarks(String key, Runnable changed) {
            markKey = key;
            marked = changed;
            if (open) setOpen(true);
            return this;
        }

        /** The board for the picture: all of it, or the top 10 plus you if you placed lower. */
        static DpsTracker.Board pictureBoard(DpsTracker.Board b, boolean top10) {
            if (!top10 || b.rows.size() <= 10) return b;
            java.util.List<DpsTracker.Row> rows = new java.util.ArrayList<>(b.rows.subList(0, 10));
            java.util.List<Integer> places = new java.util.ArrayList<>();
            for (int i = 1; i <= 10; i++) places.add(i);
            for (int i = 10; i < b.rows.size(); i++) if (b.rows.get(i).you) { rows.add(b.rows.get(i)); places.add(i + 1); }
            DpsTracker.Board c = new DpsTracker.Board(b.title, b.maxHp, b.seconds, b.killed, b.total, rows);
            c.kind = b.kind;
            c.takenDmg = b.takenDmg;
            c.takenHits = b.takenHits;
            c.hasGuard = b.hasGuard;
            c.hasSkip = b.hasSkip;
            c.skips = b.skips;
            c.endMs = b.endMs;
            c.keys = b.keys;
            c.keyMap = b.keyMap;
            c.enemyType = b.enemyType;
            c.map = b.map;
            int all = 0;
            for (DpsTracker.Row r : b.rows) if (!DpsTracker.UNKNOWN.equals(r.name)) all++;
            c.allPlayers = all;
            c.full = b;
            c.places = new int[places.size()];
            for (int i = 0; i < c.places.length; i++) c.places[i] = places.get(i);
            return c;
        }

        /** "Copy picture" and "Save picture": the whole board as one image, nothing cut off (2.34.76). */
        private JComponent shareButtons() {
            JPanel row = new JPanel(new FlowLayout(FlowLayout.RIGHT, 8, 6)) {
                @Override
                public Dimension getMaximumSize() {
                    return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
                }
            };
            row.setOpaque(false);
            row.setAlignmentX(LEFT_ALIGNMENT);
            Pixel.Button copy = new Pixel.Button("Copy picture", false), save = new Pixel.Button("Save picture", false);
            copy.setToolTipText("The whole board as a picture, ready to paste into Discord");
            save.setToolTipText("Saves the whole board as a PNG in the pup's pictures folder");
            copy.addActionListener(e -> {
                boolean ok = ShareImage.copy(ShareImage.render(pictureBoard(b, top10), map, at));
                flash(copy, ok ? "Copied!" : "Couldn't copy", "Copy picture");
            });
            save.addActionListener(e -> {
                java.io.File f = ShareImage.save(ShareImage.render(pictureBoard(b, top10), map, at), b.title, at);
                flash(save, f == null ? "Couldn't save" : "Saved!", "Save picture");
                if (f != null) {
                    save.setToolTipText("Saved to " + f.getAbsolutePath());
                    try {
                        if (Desktop.isDesktopSupported()) Desktop.getDesktop().open(f.getParentFile());
                    } catch (Exception ignored) {
                    }
                }
            });
            if (markKey != null) {
                boolean gone = FightMarks.removed(markKey), star = FightMarks.starred(markKey);
                Pixel.Button starB = new Pixel.Button(star ? "Unstar" : "Star", false);
                starB.setToolTipText(star ? "Unstar this fight" : "Star it to find it again with the Starred box");
                starB.addActionListener(e -> {
                    FightMarks.star(markKey, !FightMarks.starred(markKey));
                    if (marked != null) marked.run();
                });
                Pixel.Button removeB = new Pixel.Button(gone ? "Put back" : "Remove", false);
                removeB.setToolTipText(gone ? "Show this fight in the history again" : "Hide this fight from the history (Removed brings it back)");
                removeB.addActionListener(e -> {
                    if (!gone && CuteDialog.showConfirmDialog(this, "Remove this fight from your history?\n\nYou can put it back from the Removed box.",
                            "Remove fight", JOptionPane.OK_CANCEL_OPTION) != JOptionPane.OK_OPTION) return;
                    FightMarks.remove(markKey, !gone);
                    if (marked != null) marked.run();
                });
                row.add(starB);
                row.add(removeB);
                row.add(Box.createHorizontalStrut(12));
            }
            if (b.rows.size() > 10) {
                row.add(new Segments(new String[]{"Whole board", "Top 10"}, top10 ? 1 : 0, i -> top10 = i == 1));
            }
            row.add(copy);
            row.add(save);
            return row;
        }

        private static void flash(Pixel.Button b, String text, String back) {
            b.setText(text);
            Timer t = new Timer(1400, e -> b.setText(back));
            t.setRepeats(false);
            t.start();
        }

        private final class Head extends JComponent {
            private boolean hover;

            Head() {
                setAlignmentX(LEFT_ALIGNMENT);
                setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
                setToolTipText(null);
                addMouseListener(new java.awt.event.MouseAdapter() {
                    @Override
                    public void mouseClicked(java.awt.event.MouseEvent e) {
                        setOpen(!open);
                        if (remember != null) remember.accept(open);
                    }

                    @Override
                    public void mouseEntered(java.awt.event.MouseEvent e) {
                        hover = true;
                        repaint();
                    }

                    @Override
                    public void mouseExited(java.awt.event.MouseEvent e) {
                        hover = false;
                        repaint();
                    }
                });
            }

            @Override
            public Dimension getPreferredSize() {
                return new Dimension(400, H + 6);
            }

            @Override
            public Dimension getMaximumSize() {
                return new Dimension(Integer.MAX_VALUE, H + 6);
            }

            @Override
            protected void paintComponent(Graphics g0) {
                Graphics2D g = (Graphics2D) g0.create();
                Cute.smooth(g);
                int w = getWidth();
                Color card = Theme.DARK ? new Color(0x262036) : Color.WHITE;
                Color edge = open || hover ? Pixel.LAV : (Theme.DARK ? new Color(0x332A42) : new Color(0xEBE3F6));
                g.setColor(edge);
                g.fill(Pixel.round(0, 3, w, H, 18));
                g.setColor(card);
                g.fill(Pixel.round(0, 0, w, H, 18));
                g.setColor(edge);
                g.setStroke(new BasicStroke(1.5f));
                g.draw(Pixel.round(0.75, 0.75, w - 1.5, H - 1.5, 18));
                // the enemy's picture on a soft tile
                int t = 46, tx = 10, ty = (H - t) / 2;
                g.setColor(Pixel.LAV_SOFT);
                g.fill(Pixel.round(tx, ty, t, t, 12));
                int et = BoardView.enemyOf(b);
                java.awt.image.BufferedImage pic = et > 0 ? LootImage.sprites.sprite(et) : null;
                if (pic != null && !LootImage.isBlank(pic)) BoardView.drawSprite(g, pic, tx, ty, t, t - 10);
                else {
                    g.setColor(Pixel.LAV);
                    Pixel.paw(g, tx + t / 2, ty + t / 2 + 2, 22);
                }
                // right: where you placed (or who won it), then the arrow
                int right = w - 14;
                g.setColor(Pixel.MUTED);
                g.setStroke(new BasicStroke(2.2f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
                int cx = right - 6, cy = H / 2;
                java.awt.geom.Path2D chev = new java.awt.geom.Path2D.Double();
                if (open) {
                    chev.moveTo(cx - 5, cy - 2);
                    chev.lineTo(cx, cy + 3);
                    chev.lineTo(cx + 5, cy - 2);
                } else {
                    chev.moveTo(cx - 2, cy - 5);
                    chev.lineTo(cx + 3, cy);
                    chev.lineTo(cx - 2, cy + 5);
                }
                g.draw(chev);
                g.setStroke(new BasicStroke(1f));
                right -= 24;
                DpsTracker.Row you = null;
                int place = 0;
                for (int i = 0; i < b.rows.size(); i++) if (b.rows.get(i).you) { you = b.rows.get(i); place = b.place(i); break; }
                String pillHead, pillText;
                boolean pink = you != null;
                if (you != null) {
                    pillHead = "YOU";
                    pillText = ordinal(place) + " · " + String.format(Locale.ROOT, "%.1f%%", you.percent);
                } else if (!b.rows.isEmpty()) {
                    pillHead = "TOP DAMAGE";
                    pillText = b.rows.get(0).name + " · " + String.format(Locale.ROOT, "%.1f%%", b.rows.get(0).percent);
                } else {
                    pillHead = pillText = "";
                }
                int pillW = 0;
                if (!pillText.isEmpty()) {
                    g.setFont(Cute.font(Font.BOLD, 14));
                    FontMetrics pf = g.getFontMetrics();
                    pillW = Math.max(pf.stringWidth(pillText), g.getFontMetrics(Cute.font(Font.BOLD, 10)).stringWidth(pillHead)) + 24;
                    int px = right - pillW, py = (H - 44) / 2;
                    g.setColor(pink ? Pixel.PINK_SOFT : Pixel.LAV_SOFT);
                    g.fill(Pixel.round(px, py, pillW, 44, 14));
                    g.setColor(pink ? Pixel.PINK_INK : Pixel.PRIMARY_DEEP);
                    g.setFont(Cute.font(Font.BOLD, 10));
                    g.drawString(pillHead, px + 12, py + 16);
                    g.setFont(Cute.font(Font.BOLD, 14));
                    g.setColor(Pixel.INK);
                    g.drawString(pillText, px + 12, py + 34);
                    right = px - 12;
                }
                // middle: the enemy, a tag for how it ended, and a line about the fight
                int x = tx + t + 14;
                int room = Math.max(40, right - x);
                g.setFont(Cute.heavy(16));
                FontMetrics tf = g.getFontMetrics();
                String tag = b.killed ? "KILLED" : "GOT AWAY";
                Font tagFont = Cute.font(Font.BOLD, 10);
                int tagW = g.getFontMetrics(tagFont).stringWidth(tag) + 14;
                String title = BoardView.fit(g, b.title, room - tagW - 8);
                g.setColor(Pixel.INK);
                g.drawString(title, x, 28);
                int gx = x + tf.stringWidth(title) + 8;
                g.setColor(b.killed ? Pixel.MINT_SOFT : Pixel.LINE);
                g.fill(Pixel.round(gx, 14, tagW, 18, 9));
                g.setFont(tagFont);
                g.setColor(b.killed ? Pixel.MINT_INK : Pixel.MUTED);
                g.drawString(tag, gx + 7, 27);
                StringBuilder line = new StringBuilder();
                if (b.seconds >= 1) {
                    long sec = Math.round(b.seconds);
                    line.append(sec >= 60 ? sec / 60 + ":" + String.format(Locale.ROOT, "%02d", sec % 60) : sec + "s");
                }
                int players = 0;
                for (DpsTracker.Row r : b.rows) if (!DpsTracker.UNKNOWN.equals(r.name)) players++;
                if (players > 0) line.append(line.length() > 0 ? " · " : "").append(players).append(players == 1 ? " player" : " players");
                if (b.maxHp > 0) line.append(line.length() > 0 ? " · " : "").append(shortNum(b.maxHp)).append(" HP");
                if (open && b.seconds >= 1 && b.total > 0)
                    line.append(" · team ").append(String.format(Locale.ROOT, "%,d", Math.round(b.total / b.seconds))).append(" DPS");
                if (!when.isEmpty()) line.append(line.length() > 0 ? " · " : "").append(when);
                g.setFont(Cute.font(Font.PLAIN, 12));
                g.setColor(Pixel.MUTED);
                g.drawString(BoardView.fit(g, line.toString(), room), x, 48);
                g.dispose();
            }
        }

        static String ordinal(int n) {
            int m = n % 100;
            return n + (m >= 11 && m <= 13 ? "th" : n % 10 == 1 ? "st" : n % 10 == 2 ? "nd" : n % 10 == 3 ? "rd" : "th");
        }
    }

    /**
     * One DPS board, drawn like a little results card: a banner with the boss and the team's numbers, a podium for the
     * top three (standing on gold, silver and bronze steps with their gear), who used the Wine Cellar Incantation and
     * the Oryx runes, a few moments (most guarded hits, deaths, who left), then every player as a rounded row with
     * their damage compared with 1st shaded in behind it. Hover or click any item for its enchantments.
     */
    static class BoardView extends JComponent {
        private static final int SIDE = 10, BANNER = 96, PODIUM = 244, STRIP = 48, HEADS = 28, ROWH = 52, ICON = 26;
        private final DpsTracker.Board b;
        private final boolean divider;
        /** Item and class pictures, for the tooltips: {x, y, w, h, item id (or -class), row, slot}. */
        private final List<int[]> boxes = new ArrayList<>();
        /** Rows (indexes) on the podium, 1st first; empty with fewer than two players. */
        private final List<Integer> podium = new ArrayList<>();
        private final boolean showKeys, showMoments;
        /** The keys this board shows: only what can open the way from here (Chamber: the incantation; Wine Cellar: it
         *  and the runes; Sanctuary: the runes), plus anything someone was seen using. */
        private final List<String> keyKinds;

        /**
         * The enemy's object type, for its picture. Fights saved before 2.34.13 (9 Dec) didn't keep it, so for those it's
         * found by name among the game's enemies (built once, the first time an old fight is drawn). -1 if unknown.
         */
        static int enemyOf(DpsTracker.Board b) {
            if (b.enemyType > 0) return b.enemyType;
            if (b.title == null || b.title.isEmpty() || !LootImage.gameSpritesReady) return -1;
            java.util.Map<String, Integer> m = enemiesByName;
            if (m == null) m = buildEnemies();
            Integer t = m.get(b.title.trim().toLowerCase(Locale.ROOT));
            return t == null ? -1 : t;
        }

        private static volatile java.util.Map<String, Integer> enemiesByName;

        private static synchronized java.util.Map<String, Integer> buildEnemies() {
            if (enemiesByName != null) return enemiesByName;
            java.util.Map<String, Integer> m = new java.util.HashMap<>();
            for (int t = 1; t < 0x10000; t++) {
                try {
                    if (!"Character".equals(assets.IdToAsset.getClazz(t))) continue;
                    for (String n : new String[]{assets.IdToAsset.getDisplayName(t), assets.IdToAsset.objectName(t)}) {
                        if (n != null && !n.trim().isEmpty()) m.putIfAbsent(n.trim().toLowerCase(Locale.ROOT), t);
                    }
                } catch (Throwable ignored) {
                    // not an object, or a gap in the ids
                }
            }
            enemiesByName = m;
            return m;
        }

        static List<String> keyKinds(DpsTracker.Board b, boolean oryx) {
            String map = b.map == null ? "" : b.map.toLowerCase(Locale.ROOT);
            List<String> out = new ArrayList<>();
            if (map.contains("chamber")) out.add("Inc");
            else if (map.contains("wine cellar")) out.addAll(java.util.Arrays.asList("Inc", "Sword", "Shield", "Helm"));
            else if (map.contains("sanctuary")) out.addAll(java.util.Arrays.asList("Sword", "Shield", "Helm"));
            else if (oryx && map.isEmpty()) out.addAll(java.util.Arrays.asList("Inc", "Sword", "Shield", "Helm")); // older saved fights
            if (b.keyMap != null) for (String k : new String[]{"Inc", "Sword", "Shield", "Helm", "Rune"}) {
                if (b.keyMap.containsKey(k) && !out.contains(k)) out.add(k);
            }
            return out;
        }
        private final List<String[]> moments = new ArrayList<>();

        private static Color gold() { return Theme.DARK ? new Color(0xF2C14E) : new Color(0xE8B931); }
        private static Color silver() { return Theme.DARK ? new Color(0xC9CEDB) : new Color(0xAEB4C2); }
        private static Color bronze() { return Theme.DARK ? new Color(0xD9935A) : new Color(0xC98A4B); }
        private static Color amber() { return Theme.DARK ? new Color(0xF2C14E) : new Color(0xA8780F); }
        private static Color card() { return Theme.DARK ? new Color(0x262036) : Color.WHITE; }
        private static Color edge() { return Theme.DARK ? new Color(0x332A42) : new Color(0xF1DDEA); }
        private static Color hurt() { return Theme.DARK ? new Color(0xFF7FB2) : new Color(0xD63F7E); }

        /** Without its banner, inside a {@link FightCard} that already says the same (2.34.61). */
        private boolean noBanner;

        BoardView withoutBanner() {
            noBanner = true;
            return this;
        }

        BoardView(DpsTracker.Board b, boolean divider) {
            this.b = b;
            this.divider = divider;
            for (int i = 0; i < b.rows.size() && podium.size() < 3; i++) {
                DpsTracker.Row r = b.rows.get(i);
                if (r.damage > 0 && !DpsTracker.UNKNOWN.equals(r.name)) podium.add(i);
            }
            if (podium.size() < 2) podium.clear();
            boolean oryx = b.title != null && b.title.toLowerCase(Locale.ROOT).contains("oryx") && b.kind == DpsTracker.Kind.BOSS;
            keyKinds = keyKinds(b, oryx);
            // 2.34.61: only when someone was seen using one (a row of "not seen" pills on every Oryx fight was noise)
            showKeys = !keyKinds.isEmpty() && b.keyMap != null && !b.keyMap.isEmpty();
            // moments: most guarded hits, least and most damage taken (only players who stayed the whole fight count
            // for damage taken: someone who left after ten seconds took little because they weren't there)
            DpsTracker.Row guard = null, skip = null, least = null, most = null;
            for (DpsTracker.Row r : src().rows) {   // the Top 10 picture: from everyone in the fight
                if (DpsTracker.UNKNOWN.equals(r.name)) continue;
                if (r.guardDmg > 0 && (guard == null || r.guardDmg > guard.guardDmg)) guard = r;
                if ((r.skipDmg > 0 || r.skipHits > 0) && (skip == null || r.skipDmg > skip.skipDmg
                        || (r.skipDmg == skip.skipDmg && r.skipHits > skip.skipHits))) skip = r;
                if (r.takenDmg < 0 || r.goneMs > 0) continue;
                if (least == null || r.takenDmg < least.takenDmg) least = r;
                if (most == null || r.takenDmg > most.takenDmg) most = r;
            }
            if (guard != null) moments.add(new String[]{"G", guard.name, shortNum(guard.guardDmg), String.valueOf(src().rows.indexOf(guard))});
            // hard mode Archmage: how many blast skips there were, and who shot him most while the party held fire
            if (src().hasSkip) moments.add(new String[]{"S", "", skipsText(src()), ""});
            if (skip != null) moments.add(new String[]{"B", skip.name, shortNum(skip.skipDmg) + " in " + skip.skipHits + (skip.skipHits == 1 ? " hit" : " hits"),
                    String.valueOf(src().rows.indexOf(skip))});
            if (least != null && most != null && least != most) {
                moments.add(new String[]{"L", least.name, shortNum(least.takenDmg) + takenHits(least), String.valueOf(src().rows.indexOf(least))});
                moments.add(new String[]{"M", most.name, shortNum(most.takenDmg) + takenHits(most), String.valueOf(src().rows.indexOf(most))});
            }
            showMoments = !moments.isEmpty();
            setAlignmentX(LEFT_ALIGNMENT);
            setToolTipText("");
            // click an item: its enchantments stay open until you click elsewhere
            addMouseListener(new java.awt.event.MouseAdapter() {
                @Override
                public void mouseClicked(java.awt.event.MouseEvent e) {
                    int[] bx = boxAt(e.getX(), e.getY());
                    if (bx == null || bx[4] < 0) return;
                    JPopupMenu pop = new JPopupMenu();
                    JLabel l = new JLabel(detail(bx));
                    l.setFont(Cute.font(Font.PLAIN, 12));
                    l.setBorder(new EmptyBorder(6, 8, 6, 8));
                    pop.add(l);
                    pop.show(BoardView.this, bx[0] + SIDE, bx[1] + bx[3] + 2);
                }
            });
        }

        /** "most guarded hits TioCoruja 67.5k · least damage taken ... · most damage taken ...", for Copy results. */
        static String momentsText(DpsTracker.Board b) {
            StringBuilder sb = new StringBuilder();
            for (String[] m : new BoardView(b, false).moments) {
                if (sb.length() > 0) sb.append("  ·  ");
                if ("S".equals(m[0])) {
                    sb.append("blast skips ").append(m[2]);
                    continue;
                }
                sb.append("G".equals(m[0]) ? "most guarded hits " : "B".equals(m[0]) ? "most hits in blast skips " : "L".equals(m[0]) ? "least damage taken " : "most damage taken ")
                        .append(m[1]).append(' ').append(m[2]);
            }
            return sb.toString();
        }

        /** "1 skip, 19s" or "No skips" (a blast skip: a generator has the wrong element, so the party holds fire). */
        static String skipsText(DpsTracker.Board b) {
            int n = b.skipCount();
            if (n == 0) return "none seen";
            return n + (n == 1 ? " skip, " : " skips, ") + duration(b.skipSeconds());
        }

        /** "Blast skips: 1 skip, 19s  ·  15 hits for 450 during them  ·  0.15% of his HP", for Copy results. */
        static String skipLine(DpsTracker.Board b) {
            long hits = 0, dmg = 0;
            for (DpsTracker.Row r : b.rows) {
                hits += r.skipHits;
                dmg += r.skipDmg;
            }
            StringBuilder t = new StringBuilder("Blast skips: ").append(skipsText(b)).append("  ·  ");
            if (hits == 0) t.append("nobody hit him during them");
            else t.append(String.format(Locale.ROOT, "%,d %s for %,d during them", hits, hits == 1 ? "hit" : "hits", dmg));
            if (dmg > 0 && b.maxHp > 0) t.append("  ·  ").append(pct(100.0 * dmg / b.maxHp)).append(" of his HP");
            return t.toString();
        }

        private static String takenHits(DpsTracker.Row r) {
            return r.takenHits >= 0 ? " in " + r.takenHits + (r.takenHits == 1 ? " hit" : " hits") : "";
        }

        private int top() { return divider ? 18 : 0; }

        private int podiumY() { return top() + (noBanner ? 8 : BANNER + 12); }

        private int keysY() { return podiumY() + (podium.isEmpty() ? 0 : PODIUM + 10); }

        private int momentsY() { return keysY() + (showKeys ? stripHeight(keyPills()) : 0); }

        private int tableY() { return momentsY() + (showMoments ? stripHeight(momentPills()) : 0) + 8; }

        // ---------------------------------------------------------------- the pill strips, wrapping onto more lines

        /** One pill: {letter, head, text, colour (hex), item id or "", missing "1"/"", player row or ""}. */
        private List<String[]> keyPills() {
            List<String[]> out = new ArrayList<>();
            for (String k : keyKinds) {
                String who = b.keyMap == null ? null : b.keyMap.get(k);
                String[] spec = "Inc".equals(k) ? new String[]{"I", "INCANTATION", "8E44AD", "722"} : "Sword".equals(k) ? new String[]{"S", "SWORD RUNE", "C2185B", "2726"}
                        : "Shield".equals(k) ? new String[]{"D", "SHIELD RUNE", "2D7FD3", "2727"} : "Helm".equals(k) ? new String[]{"H", "HELM RUNE", "C99A1E", "2728"}
                        : new String[]{"R", "RUNE", "7C7196", ""};
                out.add(new String[]{spec[0], spec[1], who == null ? "not seen" : who, spec[2], spec[3], who == null ? "1" : "", ""});
            }
            return out;
        }

        /** The whole fight: the board itself, or for a Top 10 picture the board it was cut from. */
        private DpsTracker.Board src() {
            return b.full != null ? b.full : b;
        }

        private List<String[]> momentPills() {
            List<String[]> out = new ArrayList<>();
            for (String[] m : moments) {
                String col = "G".equals(m[0]) ? "D63F7E" : "S".equals(m[0]) ? "6A4BD6" : "B".equals(m[0]) ? "D9822B" : "L".equals(m[0]) ? "2FA88F" : "C2185B";
                String head = "G".equals(m[0]) ? "MOST GUARDED HITS" : "S".equals(m[0]) ? "BLAST SKIPS" : "B".equals(m[0]) ? "MOST HITS IN BLAST SKIPS"
                        : "L".equals(m[0]) ? "LEAST DAMAGE TAKEN" : "MOST DAMAGE TAKEN";
                out.add(new String[]{m[0], head, m[1].isEmpty() ? m[2] : m[1] + " · " + m[2], col, "", "", m[3]});
            }
            return out;
        }

        private static final int PILL_GAP = 8, PILL_LINE = 44;

        private int pillWidth(String head, String text) {
            int hw = getFontMetrics(Cute.font(Font.BOLD, 10)).stringWidth(head);
            int tw = getFontMetrics(Cute.font(Font.BOLD, 13)).stringWidth(text);
            return 6 + 28 + 10 + Math.max(hw, tw) + 16;
        }

        private int labelWidth(String text) {
            return getFontMetrics(Cute.heavy(14)).stringWidth(text) + 12;
        }

        private int innerWidth() {
            int w = getWidth() - 2 * SIDE;
            return w > 0 ? w : 1100;
        }

        /** Where each pill goes: {x, line}. Lines after the first start under the first pill. */
        private List<int[]> placePills(List<String[]> pills, int start) {
            List<int[]> out = new ArrayList<>();
            int w = innerWidth(), x = start, line = 0;
            // 2.34.71: on a narrow page the pills go under the heading instead of beside it, so the widest still fits
            int widest = 0;
            for (String[] p : pills) widest = Math.max(widest, pillWidth(p[1], p[2]));
            if (!pills.isEmpty() && start + widest > w) {
                start = 0;
                x = 0;
                line = 1;
            }
            for (String[] p : pills) {
                int pw = pillWidth(p[1], p[2]);
                if (x > start && x + pw > w) {
                    line++;
                    x = start;
                }
                out.add(new int[]{x, line});
                x += pw + PILL_GAP;
            }
            return out;
        }

        private int stripHeight(List<String[]> pills) {
            List<int[]> at = placePills(pills, labelWidth("Who opened the way"));
            int lines = at.isEmpty() ? 1 : at.get(at.size() - 1)[1] + 1;
            return STRIP + (lines - 1) * PILL_LINE;
        }

        private int lastWidth = -1;

        @Override
        public void setBounds(int x, int y, int w, int h) {
            super.setBounds(x, y, w, h);
            if (w != lastWidth) {
                int before = lastWidth < 0 ? -1 : getPreferredSize().height;
                lastWidth = w;
                if (before >= 0 && getPreferredSize().height != h) SwingUtilities.invokeLater(this::revalidate); // the strips wrapped differently
            }
        }

        private void drawStrip(Graphics2D g, int y, String title, List<String[]> pills) {
            label(g, title, 0, y);
            List<int[]> at = placePills(pills, labelWidth("Who opened the way"));
            for (int i = 0; i < pills.size(); i++) {
                String[] p = pills.get(i);
                int x = at.get(i)[0], py = y + at.get(i)[1] * PILL_LINE;
                int idx = p[6].isEmpty() ? -1 : Integer.parseInt(p[6]);
                DpsTracker.Row who = idx >= 0 && idx < src().rows.size() ? src().rows.get(idx) : null;
                int end = pill(g, x, py, new Color(Integer.parseInt(p[3], 16)), p[0], p[1], p[2], "1".equals(p[5]), who, idx, p[4].isEmpty() ? -1 : Integer.parseInt(p[4], 16));
                // the "most guarded hits" pill: hover its words for that player's share (the picture keeps its class)
                if ("G".equals(p[0]) && who != null) boxes.add(new int[]{x + 36, py + 4, end - 8 - x - 36, 38, GUARD_BOX, idx, -1});
                if ("B".equals(p[0]) && who != null) boxes.add(new int[]{x + 36, py + 4, end - 8 - x - 36, 38, SKIP_BOX, idx, -1});
            }
        }

        @Override
        public Dimension getPreferredSize() {
            return new Dimension(400, tableY() + HEADS + b.rows.size() * ROWH + 12);
        }

        @Override
        public Dimension getMaximumSize() {
            return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
        }

        /** 2.34.75: a box (in {@link #boxes}) over a player's guarded damage, for its tooltip. */
        static final int GUARD_BOX = Integer.MIN_VALUE;
        /** The same over a player's damage during the Archmage's blast skips. */
        static final int SKIP_BOX = Integer.MIN_VALUE + 1;

        /** The hover on a player's blast skip damage: their hits while the party held fire, and that share of his HP. */
        static String skipShare(DpsTracker.Board b, DpsTracker.Row r) {
            StringBuilder t = new StringBuilder("<html><b>").append(esc(r.name)).append("</b><br>");
            if (r.skipHits <= 0 && r.skipDmg <= 0) return t.append("No hits during the blast skips</html>").toString();
            t.append(String.format(Locale.ROOT, "%,d %s during the blast skips", r.skipHits, r.skipHits == 1 ? "hit" : "hits"));
            if (r.hits > 0) t.append(String.format(Locale.ROOT, " out of %,d hits (<b>%s</b>)", r.hits, pct(100.0 * r.skipHits / r.hits)));
            t.append(String.format(Locale.ROOT, "<br>%,d damage while a generator had the wrong element", r.skipDmg));
            if (b.maxHp > 0) t.append(String.format(Locale.ROOT, " (<b>%s</b> of his %s HP)", pct(100.0 * r.skipDmg / b.maxHp), shortNum(b.maxHp)));
            return t.append("</html>").toString();
        }

        /**
         * The hover on a player's guarded damage, kept plain: their guarded hits (and what share of all their hits that
         * was), their guarded damage, and how much of the boss's HP that is.
         */
        static String guardShare(DpsTracker.Board b, DpsTracker.Row r) {
            StringBuilder t = new StringBuilder("<html><b>").append(esc(r.name)).append("</b><br>");
            if (r.guardHits <= 0) return t.append("No guarded hits</html>").toString();
            t.append(String.format(Locale.ROOT, "%,d guarded %s", r.guardHits, r.guardHits == 1 ? "hit" : "hits"));
            if (r.hits > 0) t.append(String.format(Locale.ROOT, " out of %,d hits (<b>%s</b>)", r.hits, pct(100.0 * r.guardHits / r.hits)));
            t.append(String.format(Locale.ROOT, "<br>%,d guarded damage", r.guardDmg));
            if (b.maxHp > 0) t.append(String.format(Locale.ROOT, " (<b>%s</b> of the boss's %s HP)", pct(100.0 * r.guardDmg / b.maxHp), shortNum(b.maxHp)));
            return t.append("</html>").toString();
        }

        /** 41%, 4.2%, 0.19%: enough digits to not round small shares to 0. */
        private static String pct(double v) {
            return v >= 10 ? String.format(Locale.ROOT, "%.0f%%", v) : v >= 1 ? String.format(Locale.ROOT, "%.1f%%", v) : String.format(Locale.ROOT, "%.2f%%", v);
        }

        private int[] boxAt(int x, int y) {
            x -= SIDE;
            for (int[] bx : boxes) if (x >= bx[0] && x < bx[0] + bx[2] && y >= bx[1] && y < bx[1] + bx[3]) return bx;
            return null;
        }

        private String detail(int[] bx) {
            DpsTracker.Row r = bx[5] >= 0 && bx[5] < b.rows.size() ? b.rows.get(bx[5]) : null;
            if (bx[4] == GUARD_BOX) return r == null ? null : guardShare(b, r);
            if (bx[4] == SKIP_BOX) return r == null ? null : skipShare(b, r);
            if (bx[4] < 0) {
                String cls = AboutMe.objectName(-bx[4], "");
                String skin = r != null && r.skin > 0 ? AboutMe.objectName(r.skin, "") : "";
                String look = skin.isEmpty() || skin.equals(cls) ? cls : skin + " (" + cls + ")";
                String t1 = r != null ? dyeName(r.tex1) : null, t2 = r != null ? dyeName(r.tex2) : null;
                if (t1 == null && t2 == null) return look;
                StringBuilder sb = new StringBuilder("<html><b>").append(esc(look)).append("</b>");
                if (t1 != null) sb.append("<br>Clothing: ").append(esc(t1));
                if (t2 != null) sb.append("<br>Accessory: ").append(esc(t2));
                return sb.append("</html>").toString();
            }
            if (r == null) return AboutMe.names(java.util.Collections.singletonList(bx[4])); // the incantation or a rune
            String data = r.gearData != null && bx[6] >= 0 && bx[6] < r.gearData.length ? r.gearData[bx[6]] : null;
            return itemDetail(bx[4], data);
        }

        /** A dye or cloth's name ("Large Crown Cloth") from the item id the game sends, or null for none. */
        static String dyeName(int tex) {
            if (tex <= 0 || (tex >>> 24) != 0) return null; // none, or an old-style colour value with no item
            String n = ItemInfo.of(tex).name;
            return n == null || n.isEmpty() || n.startsWith("{") ? null : n;
        }

        @Override
        public String getToolTipText(java.awt.event.MouseEvent e) {
            int[] bx = boxAt(e.getX(), e.getY());
            return bx == null ? null : detail(bx);
        }

        /**
         * Draws an item picture in the middle of a box: the see-through edges trimmed off (sprites rarely sit in the
         * middle of their own picture), as big as fits in {@code fit} pixels without changing its shape.
         */
        /** A player's plain sprite (skin, else class; dyed when known), with no outline: for {@link #drawSprite}. */
        static java.awt.image.BufferedImage lookRaw(DpsTracker.Row r) {
            for (int type : new int[]{r.skin, r.classType}) {
                if (type <= 0) continue;
                java.awt.image.BufferedImage d = (r.tex1 != 0 || r.tex2 != 0) ? DyedLook.sprite(type, r.tex1, r.tex2) : null;
                if (d == null) d = LootImage.sprites.sprite(type);
                if (d != null && !LootImage.isBlank(d)) return d;
            }
            return null;
        }

        /**
         * Draws a plain sprite sharply: in the whole-number block size closest to {@code fit} in real
         * screen pixels, then a 1px outline at that size, on the screen's own pixels, centred in the box.
         */
        static void drawSprite(Graphics2D g, java.awt.image.BufferedImage raw, int boxX, int boxY, int box, int fit) {
            if (raw == null) return;
            int x0 = raw.getWidth(), y0 = raw.getHeight(), x1 = -1, y1 = -1;
            for (int yy = 0; yy < raw.getHeight(); yy++) {
                for (int xx = 0; xx < raw.getWidth(); xx++) {
                    if ((raw.getRGB(xx, yy) >>> 24) == 0) continue;
                    x0 = Math.min(x0, xx);
                    y0 = Math.min(y0, yy);
                    x1 = Math.max(x1, xx);
                    y1 = Math.max(y1, yy);
                }
            }
            if (x1 < 0) return;
            int cw = x1 - x0 + 1, ch = y1 - y0 + 1;
            java.awt.geom.AffineTransform t = g.getTransform();
            double scale = Math.abs(t.getScaleX()) > 0 ? Math.abs(t.getScaleX()) : 1;
            int k = Math.max(1, (int) Math.round((fit * scale - 2) / Math.max(cw, ch)));
            java.awt.image.BufferedImage img = LootImage.thinOutlined(raw, k);
            if (img == null) return;
            int rx = x0 * k, ry = y0 * k, rw = cw * k + 2, rh = ch * k + 2; // the visible part, with its outline
            java.awt.geom.Point2D c = t.transform(new java.awt.geom.Point2D.Double(boxX + box / 2.0, boxY + box / 2.0), null);
            int dx = (int) Math.round(c.getX() - rw / 2.0), dy = (int) Math.round(c.getY() - rh / 2.0);
            g.setTransform(new java.awt.geom.AffineTransform()); // the screen's own pixels
            try {
                g.drawImage(img, dx, dy, dx + rw, dy + rh, rx, ry, rx + rw, ry + rh, null);
            } finally {
                g.setTransform(t);
            }
        }

        static void drawCentered(Graphics2D g, java.awt.image.BufferedImage img, int boxX, int boxY, int box, int fit) {
            if (img == null) return;
            int x0 = img.getWidth(), y0 = img.getHeight(), x1 = -1, y1 = -1;
            for (int yy = 0; yy < img.getHeight(); yy++) {
                for (int xx = 0; xx < img.getWidth(); xx++) {
                    if ((img.getRGB(xx, yy) >>> 24) == 0) continue;
                    x0 = Math.min(x0, xx);
                    y0 = Math.min(y0, yy);
                    x1 = Math.max(x1, xx);
                    y1 = Math.max(y1, yy);
                }
            }
            if (x1 < 0) return;
            int cw = x1 - x0 + 1, ch = y1 - y0 + 1;
            // 2.34.24: pixel-perfect. Each sprite pixel becomes a whole number of screen pixels, drawn on the screen's own
            // pixels: stretching by an uneven amount (52 / 10 = 5.2x), and again by Windows' display scale (125%...),
            // made pixels uneven and blurry. The block size closest to the size asked for is used.
            java.awt.geom.AffineTransform t = g.getTransform();
            double scale = Math.abs(t.getScaleX()) > 0 ? Math.abs(t.getScaleX()) : 1;
            int k = Math.max(1, (int) Math.round(fit * scale / Math.max(cw, ch)));
            int dw = cw * k, dh = ch * k;
            java.awt.geom.Point2D c = t.transform(new java.awt.geom.Point2D.Double(boxX + box / 2.0, boxY + box / 2.0), null);
            int dx = (int) Math.round(c.getX() - dw / 2.0), dy = (int) Math.round(c.getY() - dh / 2.0);
            Object hint = g.getRenderingHint(RenderingHints.KEY_INTERPOLATION);
            g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_NEAREST_NEIGHBOR);
            g.setTransform(new java.awt.geom.AffineTransform()); // the screen's own pixels
            try {
                g.drawImage(img, dx, dy, dx + dw, dy + dh, x0, y0, x1 + 1, y1 + 1, null);
            } finally {
                g.setTransform(t);
                if (hint != null) g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, hint);
            }
        }

        @Override
        protected void paintComponent(Graphics g0) {
            Graphics2D g = (Graphics2D) g0.create();
            g.translate(SIDE, 0);
            int w = getWidth() - 2 * SIDE;
            boxes.clear();
            Cute.smooth(g);
            if (divider) {
                g.setColor(Pixel.LINE);
                g.fillRect(0, 4, w, 1);
            }
            if (!noBanner) drawBanner(g, w, top());
            if (!podium.isEmpty()) drawPodium(g, w, podiumY());
            if (showKeys) drawKeys(g, keysY());
            if (showMoments) drawMoments(g, momentsY());
            drawTable(g, w, tableY());
            g.dispose();
        }

        // ------------------------------------------------------------------------------------------------ banner

        private void drawBanner(Graphics2D g, int w, int y) {
            Color a = Theme.DARK ? new Color(0xA8467A) : new Color(0xFF8FBE), c = Theme.DARK ? new Color(0x6B4BB0) : new Color(0xC59BFF);
            g.setColor(Theme.DARK ? new Color(0x5A2A4A) : new Color(0xE874A8));
            g.fill(Pixel.round(0, y + 4, w, BANNER, 24));
            g.setPaint(new GradientPaint(0, y, a, w, y, c));
            g.fill(Pixel.round(0, y, w, BANNER, 24));
            // soft bubbles, clipped to the banner
            Shape old = g.getClip();
            g.clip(Pixel.round(0, y, w, BANNER, 24));
            g.setColor(new Color(255, 255, 255, 30));
            g.fillOval(w - 190, y - 50, 220, 220);
            g.fillOval(w - 330, y + 50, 140, 140);
            g.setClip(old);
            int x = 20;
            int et = enemyOf(b);
            java.awt.image.BufferedImage boss = et > 0 ? AboutMe.sprite(et, 64) : null;
            if (boss != null) {
                drawCentered(g, boss, x, y + 16, 64, 64);
                x += 80;
            }
            boolean whole = b.maxHp == 0;
            String kind = whole ? "WHOLE RUN" : b.kind == DpsTracker.Kind.BOSS ? (b.killed ? "BOSS DOWN" : "BOSS") : b.kind == DpsTracker.Kind.MINIBOSS ? "MINIBOSS" : "FIGHT";
            int players = 0;
            for (DpsTracker.Row r : b.rows) if (!DpsTracker.UNKNOWN.equals(r.name)) players++;
            if (b.allPlayers > players) players = b.allPlayers;   // the Top 10 picture still says how many fought
            String line = whole ? shortNum(b.total) + " damage over " + duration(b.seconds) + " · " + players + (players == 1 ? " player" : " players")
                    : (b.killed ? "Defeated in " : "Fought for ") + duration(b.seconds) + " by " + players + (players == 1 ? " player" : " players") + " · " + shortNum(b.maxHp) + " HP";
            // the numbers on the right, as many as fit
            DpsTracker.Row you = null;
            int youPlace = 0;
            for (int i = 0; i < b.rows.size(); i++) if (b.rows.get(i).you) { you = b.rows.get(i); youPlace = b.place(i); }
            List<String[]> chips = new ArrayList<>();
            chips.add(new String[]{"TEAM DAMAGE", shortNum(b.total)});
            if (b.seconds > 0) chips.add(new String[]{"TEAM DPS", shortNum((long) (b.total / b.seconds))});
            if (you != null) chips.add(new String[]{"YOU", ordinal(youPlace) + " · " + String.format(Locale.ROOT, "%.1f%%", you.percent)});
            int cx = w - 16;
            int textRight = w;
            for (int i = chips.size() - 1; i >= 0; i--) {
                String[] ch = chips.get(i);
                g.setFont(Cute.heavy(19));
                int vw = g.getFontMetrics().stringWidth(ch[1]);
                g.setFont(Cute.font(Font.BOLD, 10));
                int cw = Math.max(vw, g.getFontMetrics().stringWidth(ch[0])) + 26;
                if (cx - cw < x + 300) break; // keep room for the title
                boolean mine = "YOU".equals(ch[0]);
                g.setColor(mine ? Color.WHITE : new Color(255, 255, 255, 52));
                g.fill(Pixel.round(cx - cw, y + 22, cw, 52, 16));
                g.setColor(mine ? new Color(0xC2487E) : Color.WHITE);
                g.setFont(Cute.font(Font.BOLD, 10));
                FontMetrics lf = g.getFontMetrics();
                g.drawString(ch[0], cx - cw / 2 - lf.stringWidth(ch[0]) / 2, y + 40);
                g.setFont(Cute.heavy(19));
                FontMetrics vf = g.getFontMetrics();
                g.drawString(ch[1], cx - cw / 2 - vf.stringWidth(ch[1]) / 2, y + 64);
                cx -= cw + 8;
                textRight = cx;
            }
            int room = textRight - x - 12;
            g.setColor(new Color(255, 255, 255, 225));
            g.setFont(Cute.font(Font.BOLD, 10));
            g.drawString(kind, x, y + 28);
            g.setColor(Color.WHITE);
            g.setFont(Cute.heavy(24));
            g.drawString(fit(g, b.title, room), x, y + 55);
            g.setFont(Cute.font(Font.PLAIN, 13));
            g.drawString(fit(g, line, room), x, y + 76);
        }

        private static String ordinal(int n) {
            String s = 10 <= n % 100 && n % 100 <= 20 ? "th" : n % 10 == 1 ? "st" : n % 10 == 2 ? "nd" : n % 10 == 3 ? "rd" : "th";
            return n + s;
        }

        private static String fit(Graphics2D g, String s, int room) {
            FontMetrics fm = g.getFontMetrics();
            if (fm.stringWidth(s) <= room) return s;
            while (s.length() > 3 && fm.stringWidth(s + "…") > room) s = s.substring(0, s.length() - 1);
            return s + "…";
        }

        // ------------------------------------------------------------------------------------------------ podium

        private void drawPodium(Graphics2D g, int w, int y) {
            g.setColor(edge());
            g.fill(Pixel.round(0, y + 3, w, PODIUM, 22));
            g.setColor(card());
            g.fill(Pixel.round(0, y, w, PODIUM, 22));
            int sw = Math.min(260, (w - 48) / 3);
            int x0 = (w - 3 * sw - 16) / 2;
            int[] order = {1, 0, 2};
            int[] step = {124, 100, 88};
            Color[] col = {gold(), silver(), bronze()};
            int floor = y + PODIUM;
            Shape old = g.getClip();
            g.clip(Pixel.round(0, y, w, PODIUM, 22));
            for (int c = 0; c < 3; c++) {
                int place = order[c];
                if (place >= podium.size()) continue;
                int idx = podium.get(place);
                DpsTracker.Row r = b.rows.get(idx);
                int sx = x0 + c * (sw + 8), mid = sx + sw / 2, st = floor - step[place];
                // the step: rounded top, a darker lip at the bottom
                g.setColor(col[place]);
                g.fill(Pixel.round(sx, st, sw, step[place] + 20, 18));
                g.setColor(new Color(0, 0, 0, 28));
                g.fillRect(sx, floor - 6, sw, 6);
                g.setColor(Color.WHITE);
                g.setFont(Cute.heavy(place == 0 ? 32 : 26));
                FontMetrics nf = g.getFontMetrics();
                String num = String.valueOf(place + 1);
                g.drawString(num, mid - nf.stringWidth(num) / 2, st + (place == 0 ? 38 : 32));
                int gb = Math.max(14, Math.min(30, (sw - 12) / 4 - 4)); // 2.34.71: smaller tiles on a narrow page, so they stay on the step
                drawGear(g, r, idx, mid, st + (place == 0 ? 52 : 44), gb, Color.WHITE);
                // the player standing on it
                g.setFont(Cute.font(Font.PLAIN, 12));
                FontMetrics mf = g.getFontMetrics();
                String cls = r.classType > 0 ? AboutMe.objectName(r.classType, "") : "";
                String meta = (cls.isEmpty() ? "" : cls + " · ") + String.format(Locale.ROOT, "%,d · %.1f%%", r.damage, r.percent);
                meta = fit(g, meta, sw);
                g.setColor(Pixel.MUTED);
                g.drawString(meta, mid - mf.stringWidth(meta) / 2, st - 8);
                g.setFont(Cute.heavy(place == 0 ? 18 : 16));
                FontMetrics pf = g.getFontMetrics();
                String name = fit(g, r.name, sw);
                g.setColor(r.you ? Pixel.PINK_INK : Pixel.INK);
                g.drawString(name, mid - pf.stringWidth(name) / 2, st - 26);
                if (r.classType > 0) {
                    int cs = place == 0 ? 64 : 52;
                    java.awt.image.BufferedImage ci = lookRaw(r); // plain: drawSprite sizes and outlines it
                    if (ci != null) {
                        int iy = st - 26 - pf.getAscent() - cs - 4;
                        drawSprite(g, ci, mid - cs / 2, iy, cs, cs);
                        boxes.add(new int[]{mid - cs / 2, iy, cs, cs, -r.classType, idx, -1});
                    }
                }
            }
            g.setClip(old);
        }

        /** A player's four items in a row, centred on {@code mid}: frames take the enchantment's colour. */
        private void drawGear(Graphics2D g, DpsTracker.Row r, int idx, int mid, int y, int box, Color plain) {
            if (r.gear == null) return;
            int n = r.gear.length;
            int x = mid - (n * (box + 4) - 4) / 2;
            drawGearAt(g, r, idx, x, y, box, plain);
        }

        private void drawGearAt(Graphics2D g, DpsTracker.Row r, int idx, int x, int y, int box, Color plain) {
            if (r.gear == null) return;
            for (int k = 0; k < r.gear.length; k++) {
                int id = r.gear[k];
                String data = r.gearData != null && k < r.gearData.length ? r.gearData[k] : null;
                java.util.List<Integer> sl = id > 0 ? Enchant.slots(data) : null;
                int level = sl != null && !sl.isEmpty() && sl.size() <= 4 ? sl.size() : 0; // 1 uncommon ... 4 divine
                Color fc = level > 0 ? Enchant.values()[level].color : null;
                g.setColor(plain);
                g.fill(Pixel.round(x, y, box, box, 8));
                if (fc != null) {
                    // the rarity's colour washed over the tile, strongest at the bottom (like the game's item glow)
                    g.setPaint(new GradientPaint(0, y, new Color(fc.getRed(), fc.getGreen(), fc.getBlue(), 40),
                            0, y + box, new Color(fc.getRed(), fc.getGreen(), fc.getBlue(), 130)));
                    g.fill(Pixel.round(x, y, box, box, 8));
                }
                g.setStroke(new BasicStroke(2f));
                g.setColor(fc != null ? fc : (Theme.DARK ? new Color(0x3A3148) : new Color(0xEBE3F6)));
                g.draw(Pixel.round(x + 1, y + 1, box - 2, box - 2, 7));
                g.setStroke(new BasicStroke(1f));
                if (id > 0) {
                    drawSprite(g, LootImage.sprites.sprite(id), x, y, box, box - 8);
                    boxes.add(new int[]{x, y, box, box, id, idx, k});
                }
                if (fc != null) {
                    // one small gem per rarity level, in the bottom-right corner
                    int gs = box >= 30 ? 6 : 5;
                    for (int p = 0; p < level; p++) {
                        int gx = x + box - 4 - gs - p * (gs - 1), gy = y + box - 4 - gs;
                        java.awt.Polygon gem = new java.awt.Polygon(new int[]{gx + gs / 2, gx + gs, gx + gs / 2, gx},
                                new int[]{gy, gy + gs / 2, gy + gs, gy + gs / 2}, 4);
                        g.setColor(Theme.DARK ? new Color(0x1A1521) : Color.WHITE);
                        g.setStroke(new BasicStroke(2f));
                        g.draw(gem);
                        g.setStroke(new BasicStroke(1f));
                        g.setColor(fc);
                        g.fill(gem);
                    }
                }
                x += box + 4;
            }
        }

        // ------------------------------------------------------------------------------------- keys and moments

        private int label(Graphics2D g, String text, int x, int y) {
            g.setFont(Cute.heavy(14));
            g.setColor(Pixel.INK);
            g.drawString(text, x, y + 25);
            return x + g.getFontMetrics().stringWidth(text) + 12;
        }

        /** A rounded pill: a coloured badge with a letter, a small heading and a name. Returns where the next one goes. */
        private int pill(Graphics2D g, int x, int y, Color badge, String letter, String head, String text, boolean missing) {
            return pill(g, x, y, badge, letter, head, text, missing, null, -1);
        }

        /** The same with a player's character (their skin, if they wear one) in the badge instead of a letter. */
        private int pill(Graphics2D g, int x, int y, Color badge, String letter, String head, String text, boolean missing, DpsTracker.Row who, int idx) {
            return pill(g, x, y, badge, letter, head, text, missing, who, idx, -1);
        }

        /** ...or an item's picture (the incantation, a rune): greyed out when nobody used it. */
        private int pill(Graphics2D g, int x, int y, Color badge, String letter, String head, String text, boolean missing, DpsTracker.Row who, int idx, int item) {
            g.setFont(Cute.font(Font.BOLD, 10));
            int hw = g.getFontMetrics().stringWidth(head);
            g.setFont(Cute.font(Font.BOLD, 13));
            int tw = g.getFontMetrics().stringWidth(text);
            int pw = 6 + 28 + 10 + Math.max(hw, tw) + 16;
            Shape p = Pixel.round(x, y + 4, pw, 38, 19);
            g.setColor(card());
            g.fill(p);
            if (missing) {
                g.setStroke(new BasicStroke(1.4f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND, 1f, new float[]{4f, 4f}, 0f));
                g.setColor(Pixel.MUTED);
            } else {
                g.setStroke(new BasicStroke(1f));
                g.setColor(edge());
            }
            g.draw(p);
            g.setStroke(new BasicStroke(1f));
            java.awt.image.BufferedImage face = who != null ? lookRaw(who) : item > 0 ? LootImage.sprites.sprite(item) : null;
            if (face != null && missing) {
                // nobody used it: a faint dashed ring and a faded picture
                g.setColor(Theme.DARK ? new Color(0x2F273B) : new Color(0xF4EEFB));
                g.fillOval(x + 6, y + 9, 28, 28);
                g.setStroke(new BasicStroke(1.6f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND, 1f, new float[]{3f, 3f}, 0f));
                g.setColor(Pixel.MUTED);
                g.drawOval(x + 7, y + 10, 26, 26);
                g.setStroke(new BasicStroke(1f));
            } else if (face != null) {
                // a player's or item's badge: a soft tint of the colour with a ring in it, so the character stands out
                g.setColor(new Color(badge.getRed(), badge.getGreen(), badge.getBlue(), 51));
                g.fillOval(x + 6, y + 9, 28, 28);
                g.setStroke(new BasicStroke(2f));
                g.setColor(badge);
                g.drawOval(x + 7, y + 10, 26, 26);
                g.setStroke(new BasicStroke(1f));
            } else {
                g.setColor(missing ? (Theme.DARK ? new Color(0x3A3148) : new Color(0xEFE8F7)) : badge);
                g.fillOval(x + 6, y + 9, 28, 28);
            }
            if (face != null) {
                Composite was = g.getComposite();
                if (missing) g.setComposite(AlphaComposite.getInstance(AlphaComposite.SRC_OVER, 0.4f));
                drawSprite(g, face, x + 7, y + 10, 26, 20);
                g.setComposite(was);
                int ct = who != null && who.classType > 0 ? who.classType : 0;
                if (ct > 0) boxes.add(new int[]{x + 6, y + 9, 28, 28, -ct, idx, -1});
                else if (item > 0) boxes.add(new int[]{x + 6, y + 9, 28, 28, item, -1, -1});
            } else {
                g.setColor(missing ? Pixel.MUTED : Color.WHITE);
                g.setFont(Cute.heavy(13));
                FontMetrics bf = g.getFontMetrics();
                g.drawString(letter, x + 20 - bf.stringWidth(letter) / 2, y + 28);
            }
            g.setColor(Pixel.MUTED);
            g.setFont(Cute.font(Font.BOLD, 10));
            g.drawString(head, x + 44, y + 20);
            g.setColor(missing ? Pixel.MUTED : Pixel.INK);
            g.setFont(Cute.font(missing ? Font.PLAIN : Font.BOLD, 13));
            g.drawString(text, x + 44, y + 35);
            return x + pw + 8;
        }

        private void drawKeys(Graphics2D g, int y) {
            drawStrip(g, y, "Who opened the way", keyPills());
        }

        private void drawMoments(Graphics2D g, int y) {
            drawStrip(g, y, "Moments", momentPills());
        }

        // ------------------------------------------------------------------------------------------------ table

        private void drawTable(Graphics2D g, int w, int y) {
            // the boss mechanic's column: Oryx 3's guarded hits, or the hard mode Archmage's blast skips
            boolean skip = !b.hasGuard && b.hasSkip;
            boolean guard = b.hasGuard || skip;
            boolean narrow = w < 900;
            // columns from the right
            int xGuard = w - 12, xTaken = guard ? xGuard - 90 : xGuard, xDps = narrow ? xTaken : xTaken - 120,
                    xShare = narrow ? xTaken - (guard ? 0 : 0) : xDps - 76, xDmg = xShare - 70;
            if (narrow) {
                xShare = (guard ? xGuard - 90 : xGuard);
                xDmg = xShare - 70;
            }
            // 2.34.71: on a narrow page the gear moves left (the name gets less room), or steps aside, so it never
            // runs into the damage
            int gearW = 4 * (ICON + 2 + 4) - 4, dmgLeft = xDmg - 66;
            int gearX = 250, nameEnd = 240;
            if (gearX + gearW + 8 > dmgLeft) {
                gearX = dmgLeft - 8 - gearW;
                nameEnd = gearX - 10;
            }
            boolean showGear = nameEnd >= 140;
            if (!showGear) nameEnd = Math.min(240, dmgLeft - 8);
            g.setFont(Cute.font(Font.BOLD, 10));
            g.setColor(Pixel.MUTED);
            FontMetrics hf = g.getFontMetrics();
            int hy = y + 18;
            g.drawString("#", 18, hy);
            g.drawString("PLAYER", 50, hy);
            if (showGear) g.drawString("GEAR", gearX, hy);
            rightText(g, hf, "DAMAGE", xDmg, hy);
            rightText(g, hf, "SHARE", xShare, hy);
            if (!narrow) {
                rightText(g, hf, "DPS", xDps, hy);
                rightText(g, hf, "TAKEN", xTaken, hy);
            }
            if (guard) rightText(g, hf, skip ? "BLAST SKIP" : "GUARDED", xGuard, hy);
            long topDmg = b.rows.isEmpty() ? 0 : b.rows.get(0).damage;
            int ry = y + HEADS;
            Color[] medal = {gold(), silver(), bronze()};
            for (int i = 0; i < b.rows.size(); i++, ry += ROWH) {
                DpsTracker.Row r = b.rows.get(i);
                int rh = ROWH - 6;
                Shape row = Pixel.round(0, ry, w, rh, 16);
                g.setColor(r.you ? Pixel.PINK_SOFT : card());
                g.fill(row);
                // their damage compared with 1st, shaded in behind the row
                double frac = topDmg == 0 ? 0 : (double) r.damage / topDmg;
                Shape old = g.getClip();
                g.clip(row);
                g.setColor(r.you ? new Color(255, 127, 178, Theme.DARK ? 70 : 70) : new Color(198, 120, 220, Theme.DARK ? 48 : 46));
                g.fillRect(0, ry, (int) Math.round(w * frac), rh);
                g.setClip(old);
                g.setColor(r.you ? new Color(0xFF8CBF) : edge());
                g.draw(Pixel.round(0.5, ry + 0.5, w - 1, rh - 1, 16));
                if (r.goneMs > 0 && !r.died) g.setComposite(AlphaComposite.getInstance(AlphaComposite.SRC_OVER, 0.7f));
                int cy = ry + rh / 2;
                // place
                if (i < 3) {
                    g.setColor(medal[i]);
                    g.fillOval(10, cy - 13, 26, 26);
                    g.setColor(Color.WHITE);
                    g.setFont(Cute.heavy(13));
                } else {
                    g.setColor(Pixel.MUTED);
                    g.setFont(Cute.heavy(13));
                }
                FontMetrics pf = g.getFontMetrics();
                String num = String.valueOf(b.place(i));
                g.drawString(num, 23 - pf.stringWidth(num) / 2, cy + 5);
                // class picture, name, class name and tags
                int nx = 48;
                if (r.classType > 0) {
                    java.awt.image.BufferedImage ci = lookRaw(r);
                    if (ci != null) {
                        drawSprite(g, ci, 46, cy - 15, 30, 28);
                        boxes.add(new int[]{46, cy - 15, 30, 30, -r.classType, i, -1});
                    }
                    nx = 84;
                }
                g.setFont(Cute.font(Font.BOLD, 13));
                g.setColor(r.you ? Pixel.PINK_INK : Pixel.INK);
                String name = fit(g, r.name, nameEnd - nx - 4);
                g.drawString(name, nx, cy - 1);
                int tx = nx + g.getFontMetrics().stringWidth(name) + 6;
                if (r.goneMs > 0 && tx < nameEnd - 4) {
                    g.setFont(Cute.font(Font.BOLD, 9));
                    g.setColor(r.died ? hurt() : Pixel.MUTED);
                    g.drawString(r.died ? "DIED" : "LEFT", tx, cy - 2);
                }
                String cls = r.classType > 0 ? AboutMe.objectName(r.classType, "") : "";
                if (!cls.isEmpty()) {
                    g.setFont(Cute.font(Font.PLAIN, 11));
                    g.setColor(Pixel.MUTED);
                    g.drawString(fit(g, cls, nameEnd - nx - 4), nx, cy + 13);
                }
                if (showGear) drawGearAt(g, r, i, gearX, cy - ICON / 2, ICON + 2, card());
                // numbers
                g.setFont(Cute.heavy(13));
                FontMetrics df = g.getFontMetrics();
                g.setColor(Pixel.INK);
                rightText(g, df, String.format(Locale.ROOT, "%,d", r.damage), xDmg, cy + 5);
                g.setFont(Cute.font(Font.PLAIN, 13));
                FontMetrics tf = g.getFontMetrics();
                g.setColor(Pixel.MUTED);
                rightText(g, tf, String.format(Locale.ROOT, "%.1f%%", r.percent), xShare, cy + 5);
                if (!narrow) {
                    g.setColor(Pixel.INK);
                    rightText(g, tf, String.format(Locale.ROOT, "%,d", (long) r.dps), xDps, cy + 5);
                    g.setFont(Cute.font(Font.PLAIN, 12));
                    g.setColor(hurt());
                    String taken = r.takenHits >= 0 ? r.takenHits + " hits · " + shortNum(r.takenDmg) : "–";
                    rightText(g, g.getFontMetrics(), taken, xTaken, cy + 5);
                }
                if (guard) {
                    g.setFont(Cute.font(Font.PLAIN, 13));
                    g.setColor(amber());
                    String part = skip ? (r.skipHits > 0 || r.skipDmg > 0 ? String.format(Locale.ROOT, "%,d", r.skipDmg) : "–")
                            : r.guardHits > 0 ? String.format(Locale.ROOT, "%,d", r.guardDmg) : "–";
                    rightText(g, g.getFontMetrics(), part, xGuard, cy + 5);
                    boxes.add(new int[]{xGuard - 86, cy - ROWH / 2, 98, ROWH, skip ? SKIP_BOX : GUARD_BOX, i, -1}); // 2.34.75: hover for their share
                }
                g.setComposite(AlphaComposite.SrcOver);
            }
        }

        private static void rightText(Graphics2D g, FontMetrics fm, String text, int right, int y) {
            g.drawString(text, right - fm.stringWidth(text), y);
        }

        private static String duration(double s) {
            int secs = (int) Math.round(s);
            return secs >= 60 ? (secs / 60) + ":" + String.format(Locale.ROOT, "%02d", secs % 60) : secs + "s";
        }
    }
}
