package whitebag;

import javax.imageio.ImageIO;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;

/**
 * Makes the chosen app icon show on the taskbar for the installed pup. Its shortcuts (Desktop, Start menu, and a
 * taskbar pin, which Windows shows instead of the window's own icon) all point at pup.ico in the install folder, so
 * changing only the window's icon didn't reach the taskbar. This writes the chosen icon into pup.ico and asks Windows to
 * refresh its icons. Runs in the background (it writes a file); does nothing outside the installed pup.
 */
final class TaskbarIcon {
    private TaskbarIcon() {
    }

    static final int[] SIZES = {16, 24, 32, 48, 64, 256};

    static void apply(AppIcon.Preset p) {
        Thread t = new Thread(() -> {
            try {
                File here = new File(".").getCanonicalFile();
                if (!OldPupData.isInstalled(here)) return;
                File ico = new File(here, "pup.ico"), tmp = new File(here, "pup.ico.new");
                byte[] bytes = ico(p);
                if (ico.isFile() && java.util.Arrays.equals(Files.readAllBytes(ico.toPath()), bytes)) return; // already it
                Files.write(tmp.toPath(), bytes);
                Files.move(tmp.toPath(), ico.toPath(), StandardCopyOption.REPLACE_EXISTING);
                refreshIcons();
            } catch (Throwable e) {
                System.out.println("Couldn't update the taskbar icon: " + e);
            }
        }, "taskbar icon");
        t.setDaemon(true);
        t.start();
    }

    /** A Windows .ico holding the preset at each size, as PNGs (which Windows reads in .ico files since Vista). */
    static byte[] ico(AppIcon.Preset p) throws java.io.IOException {
        List<byte[]> pngs = new ArrayList<>();
        for (int s : SIZES) {
            BufferedImage img = new BufferedImage(s, s, BufferedImage.TYPE_INT_ARGB);
            java.awt.Graphics2D g = img.createGraphics();
            g.drawImage(AppIcon.at(p, s), 0, 0, s, s, null);
            g.dispose();
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            ImageIO.write(img, "png", b);
            pngs.add(b.toByteArray());
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int n = SIZES.length, offset = 6 + 16 * n;
        le16(out, 0);
        le16(out, 1); // an icon
        le16(out, n);
        for (int i = 0; i < n; i++) {
            int s = SIZES[i];
            out.write(s >= 256 ? 0 : s); // 0 means 256
            out.write(s >= 256 ? 0 : s);
            out.write(0); // no palette
            out.write(0);
            le16(out, 1); // planes
            le16(out, 32); // bits per pixel
            le32(out, pngs.get(i).length);
            le32(out, offset);
            offset += pngs.get(i).length;
        }
        for (byte[] png : pngs) out.write(png);
        return out.toByteArray();
    }

    private static void le16(ByteArrayOutputStream o, int v) {
        o.write(v & 0xFF);
        o.write((v >> 8) & 0xFF);
    }

    private static void le32(ByteArrayOutputStream o, int v) {
        le16(o, v & 0xFFFF);
        le16(o, (v >>> 16) & 0xFFFF);
    }

    /** Windows' Shell, for telling Explorer and the taskbar that icons changed. */
    public interface Shell32 extends com.sun.jna.Library {
        void SHChangeNotify(int eventId, int flags, com.sun.jna.Pointer item1, com.sun.jna.Pointer item2);
    }

    private static void refreshIcons() {
        try {
            if (!System.getProperty("os.name", "").toLowerCase(java.util.Locale.ROOT).contains("windows")) return;
            Shell32 shell = com.sun.jna.Native.load("shell32", Shell32.class);
            shell.SHChangeNotify(0x08000000 /* SHCNE_ASSOCCHANGED */, 0x0000 /* SHCNF_IDLIST */, null, null);
        } catch (Throwable e) {
            System.out.println("Couldn't refresh the icons: " + e);
        }
    }
}
