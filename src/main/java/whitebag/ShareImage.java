package whitebag;

import javax.imageio.ImageIO;
import java.awt.*;
import java.awt.datatransfer.DataFlavor;
import java.awt.datatransfer.Transferable;
import java.awt.datatransfer.UnsupportedFlavorException;
import java.awt.image.BufferedImage;
import java.io.File;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * A fight's whole board as one picture to share (2.34.76): the banner, the podium and every player, at a fixed width and
 * twice the size, with where and when it was and the pup's version at the bottom. Nothing cut off by the window or the
 * scroll bar, unlike a screenshot of the page.
 */
final class ShareImage {
    /** The board is drawn this wide (then doubled for a sharp picture). */
    static final int WIDTH = 1100;
    private static final int PAD = 28, FOOT = 34, SCALE = 2;

    private ShareImage() {
    }

    /** The picture of a board; {@code where} is the dungeon (may be empty), {@code at} when it ended (0 if not known). */
    static BufferedImage render(DpsTracker.Board b, String where, long at) {
        LogTabs.BoardView v = new LogTabs.BoardView(b, false);
        v.setSize(WIDTH, 400);
        v.setSize(WIDTH, v.getPreferredSize().height);  // the pills under the heading can need a second line at this width
        v.setSize(WIDTH, v.getPreferredSize().height);
        v.doLayout();
        int w = WIDTH + PAD * 2, h = v.getHeight() + PAD * 2 + FOOT;
        BufferedImage img = new BufferedImage(w * SCALE, h * SCALE, BufferedImage.TYPE_INT_RGB);
        Graphics2D g = img.createGraphics();
        g.scale(SCALE, SCALE);
        Cute.smooth(g);
        g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_NEAREST_NEIGHBOR);
        g.setColor(Pixel.PAGE);
        g.fillRect(0, 0, w, h);
        g.setColor(Pixel.SHEET);
        g.fill(Pixel.round(PAD / 2, PAD / 2, w - PAD, h - PAD, 26));
        Graphics2D gv = (Graphics2D) g.create(PAD, PAD, WIDTH, v.getHeight());
        v.paint(gv);
        gv.dispose();
        g.setFont(Cute.font(Font.PLAIN, 13));
        g.setColor(Pixel.MUTED);
        String foot = footer(where, at);
        if (b.allPlayers > b.rows.size()) foot = "Top 10 of " + b.allPlayers + " · " + foot;
        g.drawString(foot, PAD + 4, h - PAD / 2 - 14);
        g.dispose();
        return img;
    }

    /** "Oryx's Sanctuary · 24 Dec 2026, 1:54 PM · White Bag Puppy 2.34.76". */
    static String footer(String where, long at) {
        StringBuilder s = new StringBuilder();
        if (where != null && !where.trim().isEmpty()) s.append(where.trim()).append(" · ");
        if (at > 0) s.append(new SimpleDateFormat("d MMM yyyy, h:mm a", Locale.ENGLISH).format(new Date(at))).append(" · ");
        return s.append("White Bag Puppy ").append(UpdateCheck.VERSION).toString();
    }

    /** Puts the picture on the clipboard, ready to paste into Discord. False if the system wouldn't take it. */
    static boolean copy(BufferedImage img) {
        try {
            Toolkit.getDefaultToolkit().getSystemClipboard().setContents(new Picture(img), null);
            return true;
        } catch (Exception | Error e) {
            return false;
        }
    }

    /** Saves it as a PNG in the pup's "pictures" folder; the file, or null if it couldn't be written. */
    static File save(BufferedImage img, String title, long at) {
        try {
            File dir = new File("pictures");
            if (!dir.isDirectory() && !dir.mkdirs()) return null;
            String name = (title == null ? "fight" : title).replaceAll("[^A-Za-z0-9 _-]", "").trim().replace(' ', '-');
            if (name.isEmpty()) name = "fight";
            String stamp = new SimpleDateFormat("yyyy-MM-dd_HH-mm-ss", Locale.ROOT).format(new Date(at > 0 ? at : System.currentTimeMillis()));
            File f = new File(dir, name + "_" + stamp + ".png");
            ImageIO.write(img, "png", f);
            return f;
        } catch (Exception e) {
            return null;
        }
    }

    private static final class Picture implements Transferable {
        private final Image img;

        Picture(Image img) {
            this.img = img;
        }

        @Override
        public DataFlavor[] getTransferDataFlavors() {
            return new DataFlavor[]{DataFlavor.imageFlavor};
        }

        @Override
        public boolean isDataFlavorSupported(DataFlavor f) {
            return DataFlavor.imageFlavor.equals(f);
        }

        @Override
        public Object getTransferData(DataFlavor f) throws UnsupportedFlavorException {
            if (!isDataFlavorSupported(f)) throw new UnsupportedFlavorException(f);
            return img;
        }
    }
}
