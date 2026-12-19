package whitebag;

import java.awt.AWTException;
import java.awt.CheckboxMenuItem;
import java.awt.Image;
import java.awt.MenuItem;
import java.awt.PopupMenu;
import java.awt.SystemTray;
import java.awt.TrayIcon;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.io.File;
import java.util.Locale;

/**
 * The pup in the system tray (2.34.0): closing the window can tuck it away by the clock, where it keeps watching for
 * bags. Double-click the icon to open it; right-click for Open, Pause or Start watching, Mute barks, the overlay, and
 * Quit. While it's in the tray, white bags still pop up as a Windows notification. Settings > When I close the window
 * picks between the tray, quitting, and asking; Start with Windows puts a shortcut in the Startup folder.
 */
final class Tray {
    private Tray() {
    }

    /** What the tray menu can do to the pup. */
    interface Host {
        void open();

        boolean watching();

        void setWatching(boolean on);

        boolean muted();

        void setMuted(boolean muted);

        boolean overlayOn();

        void setOverlay(boolean on);

        int bagsToday();

        void quit();
    }

    private static TrayIcon icon;
    private static MenuItem openItem;
    private static Host host;
    private static MenuItem status, watch;
    private static CheckboxMenuItem mute, overlay;

    /** True when this computer has a system tray to go into. */
    static boolean supported() {
        if (Boolean.getBoolean("wbp.trayTest")) return true; // screenshots on a test screen with no tray
        try {
            return SystemTray.isSupported();
        } catch (Throwable e) {
            return false;
        }
    }

    static boolean showing() {
        return icon != null;
    }

    /** Puts the pup's icon in the tray (once). False if there's no tray here. */
    static synchronized boolean show(Host h, Image image) {
        host = h;
        if (icon != null) {
            refresh();
            return true;
        }
        if (!supported()) return false;
        try {
            PopupMenu menu = new PopupMenu();
            status = new MenuItem("");
            status.setEnabled(false);
            MenuItem open = new MenuItem("Open " + AppName.get());
            openItem = open;
            open.addActionListener(e -> host.open());
            watch = new MenuItem("");
            watch.addActionListener(e -> {
                host.setWatching(!host.watching());
                refresh();
            });
            mute = new CheckboxMenuItem("Mute barks");
            mute.addItemListener(e -> host.setMuted(mute.getState()));
            overlay = new CheckboxMenuItem("Show the overlay");
            overlay.addItemListener(e -> host.setOverlay(overlay.getState()));
            MenuItem quit = new MenuItem("Quit");
            quit.addActionListener(e -> host.quit());
            menu.add(status);
            menu.addSeparator();
            menu.add(open);
            menu.add(watch);
            menu.add(mute);
            menu.add(overlay);
            menu.addSeparator();
            menu.add(quit);

            int size = SystemTray.getSystemTray().getTrayIconSize().width;
            icon = new TrayIcon(image.getScaledInstance(size, size, Image.SCALE_SMOOTH), AppName.get(), menu);
            icon.setImageAutoSize(true);
            icon.addActionListener(e -> host.open()); // double-click (Windows) or click
            icon.addMouseListener(new MouseAdapter() {
                @Override
                public void mousePressed(MouseEvent e) {
                    refresh(); // up to date before the menu opens
                }
            });
            SystemTray.getSystemTray().add(icon);
            refresh();
            return true;
        } catch (AWTException | RuntimeException e) {
            icon = null;
            return false;
        }
    }

    /** Takes the icon out of the tray. */
    static synchronized void hide() {
        if (icon == null) return;
        try {
            SystemTray.getSystemTray().remove(icon);
        } catch (Throwable ignored) {
        }
        icon = null;
    }

    /** Brings the menu's words and ticks up to date. */
    static synchronized void refresh() {
        if (icon == null || host == null) return;
        boolean on = host.watching();
        int bags = host.bagsToday();
        String s = (on ? "Watching" : "Asleep") + (bags > 0 ? " · " + bags + (bags == 1 ? " bag today" : " bags today") : "");
        status.setLabel(s);
        watch.setLabel(on ? "Pause watching" : "Start watching");
        mute.setState(host.muted());
        overlay.setState(host.overlayOn());
        icon.setToolTip(AppName.get() + ": " + s);
    }

    /** The app name changed: the tray icon's name follows it. */
    static void renamed() {
        TrayIcon i = icon;
        if (i != null) i.setToolTip(AppName.get());
        if (openItem != null) openItem.setLabel("Open " + AppName.get());
    }

    /** A Windows notification from the tray icon (only while it's in the tray). */
    static synchronized void notify(String title, String text) {
        if (icon == null) return;
        try {
            icon.displayMessage(title, text, TrayIcon.MessageType.NONE);
        } catch (Throwable ignored) {
        }
    }

    // ---------------------------------------------------------------- Start with Windows

    static boolean windows() {
        return System.getProperty("os.name", "").toLowerCase(Locale.ROOT).contains("win");
    }

    /** The shortcut in the Startup folder (Windows only), or null. */
    static File startupShortcut() {
        String appData = System.getenv("APPDATA");
        if (!windows() || appData == null) return null;
        return new File(appData, "Microsoft\\Windows\\Start Menu\\Programs\\Startup\\White Bag Puppy.lnk");
    }

    static boolean startsWithWindows() {
        File f = startupShortcut();
        return f != null && f.isFile();
    }

    /**
     * Adds or removes the Startup shortcut. It opens this same jar with this same Java, in this folder, with --startup
     * (the pup then goes straight to the tray and starts watching). Returns null if it worked, else what went wrong.
     */
    static String setStartWithWindows(boolean on) {
        File lnk = startupShortcut();
        if (lnk == null) return "that only works on Windows";
        if (!on) {
            return !lnk.exists() || lnk.delete() ? null : "couldn't remove the shortcut from your Startup folder";
        }
        File jar = Updater.runningJar();
        if (jar == null) return "the pup isn't running from its jar";
        File javaw = new File(new File(System.getProperty("java.home"), "bin"), "javaw.exe");
        String folder = new File("").getAbsolutePath();
        String icoPath = new File(folder, "pup.ico").isFile() ? new File(folder, "pup.ico").getAbsolutePath() : javaw.getAbsolutePath();
        String script = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut(" + ps(lnk.getAbsolutePath()) + ");"
                + "$s.TargetPath=" + ps(Jvm.launcher() != null ? Jvm.launcher().getAbsolutePath() : javaw.getAbsolutePath()) + ";"
                + "$s.Arguments=" + ps(Jvm.launcher() != null ? "--startup"
                        : Jvm.flagsText() + " --enable-native-access=ALL-UNNAMED -jar \"" + jar.getAbsolutePath() + "\" --startup") + ";"
                + "$s.WorkingDirectory=" + ps(folder) + ";"
                + "$s.IconLocation=" + ps(icoPath) + ";"
                + "$s.Description='White Bag Puppy (starts in the tray)';$s.Save()";
        try {
            Process p = new ProcessBuilder("powershell.exe", "-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script)
                    .redirectErrorStream(true).start();
            p.getInputStream().close();
            p.waitFor(20, java.util.concurrent.TimeUnit.SECONDS);
            return lnk.isFile() ? null : "Windows didn't make the shortcut";
        } catch (Exception e) {
            return "couldn't make the shortcut (" + e.getMessage() + ")";
        }
    }

    private static String ps(String s) {
        return "'" + s.replace("'", "''") + "'";
    }
}
