package whitebag;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;

/**
 * Brings a UPE run across from an old pup folder, for someone who moved to the installed pup (AppData) without their
 * history coming with it: the installer only copies it when it's run from inside the old folder, before the new pup
 * has started. If the installed pup's upe-contest.txt has no scored items, this looks in the usual places for an old
 * pup folder whose upe-contest.txt has some, backs up the empty one and copies the old one in. Other history files the
 * new pup doesn't have yet come too (nothing is overwritten).
 */
final class OldPupData {
    private OldPupData() {
    }

    static final String UPE = "upe-contest.txt";
    private static final long SEARCH_MS = 20_000;
    private static final int DEPTH = 3;

    /** The settings that say which UPE run is going (the rest of contest.* are preferences, kept as they are). */
    static final String[] RUN_KEYS = {"contest.account", "contest.charId", "contest.name", "contest.class", "contest.total",
            "contest.items", "contest.started", "contest.diedTo"};
    static final String SETTINGS = "whitebag-notifier.properties";

    /** Runs the check; returns a line for the log, or null if there was nothing to do. */
    static String rescue() {
        try {
            File here = new File(".").getCanonicalFile();
            if (!isInstalled(here)) return null;
            boolean needFile = items(new File(here, UPE)) == 0;
            boolean needRun = !hasRun(new File(here, SETTINGS));
            if (!needFile && !needRun) return null;
            File best = null;
            int bestItems = 0;
            long until = System.currentTimeMillis() + SEARCH_MS;
            for (File root : roots()) {
                for (File dir : pupFolders(root, here, until)) {
                    int n = items(new File(dir, UPE));
                    if (needRun && !needFile && !hasRun(new File(dir, SETTINGS))) continue; // only its run is wanted
                    if (n > bestItems || (n == bestItems && n > 0 && best != null
                            && new File(dir, UPE).lastModified() > new File(best, UPE).lastModified())) {
                        best = dir;
                        bestItems = n;
                    }
                }
            }
            if (best == null || bestItems == 0) return null;
            String run = needRun ? copyRun(new File(best, SETTINGS), new File(here, SETTINGS)) : null;
            if (!needFile) {
                return run == null ? null : "*sniff sniff* your UPE run (" + run + ") came across from your old pup folder (" + best + ").";
            }
            File mine = new File(here, UPE);
            if (mine.exists()) {
                File backups = new File(here, "backups");
                backups.mkdirs();
                Files.copy(mine.toPath(), new File(backups, "upe-contest-before-restore-" + System.currentTimeMillis() + ".txt").toPath(),
                        StandardCopyOption.REPLACE_EXISTING);
            }
            Files.copy(new File(best, UPE).toPath(), mine.toPath(), StandardCopyOption.REPLACE_EXISTING);
            int more = copyMissing(best, here);
            return "*sniff sniff* found your UPE run" + (run == null ? "" : " (" + run + ")") + " in your old pup folder (" + best
                    + "): brought " + bestItems + " scored items across"
                    + (more > 0 ? ", and " + more + " other history files you didn't have here" : "") + ".";
        } catch (Throwable e) {
            return "*whimper* couldn't bring your old UPE run across: " + e;
        }
    }

    /** True if these settings say which UPE run is going. */
    static boolean hasRun(File settings) {
        java.util.Properties p = load(settings);
        String id = p.getProperty("contest.charId", "").trim();
        return !id.isEmpty() && !id.equals("-1");
    }

    private static java.util.Properties load(File f) {
        java.util.Properties p = new java.util.Properties();
        if (f.isFile()) {
            try (java.io.InputStream in = new java.io.FileInputStream(f)) {
                p.load(in);
            } catch (IOException ignored) {
            }
        }
        return p;
    }

    /**
     * Copies the run settings from the old settings into the new ones (everything else in the new ones stays); returns
     * "Class Name" for the log, or null if the old settings have no run.
     */
    static String copyRun(File from, File to) throws IOException {
        java.util.Properties old = load(from);
        String id = old.getProperty("contest.charId", "").trim();
        if (id.isEmpty() || id.equals("-1")) return null;
        java.util.Properties now = load(to);
        for (String k : RUN_KEYS) {
            String v = old.getProperty(k);
            if (v != null) now.setProperty(k, v);
        }
        File tmp = new File(to.getParentFile(), to.getName() + ".new");
        try (java.io.OutputStream out = new java.io.FileOutputStream(tmp)) {
            now.store(out, "White Bag Notifier settings (keep your webhook URL private)");
        }
        Files.move(tmp.toPath(), to.toPath(), StandardCopyOption.REPLACE_EXISTING);
        return (old.getProperty("contest.class", "") + " " + old.getProperty("contest.name", "")).trim();
    }

    /** True for the installed pup (in %LOCALAPPDATA%\WhiteBagPuppy). */
    static boolean isInstalled(File here) {
        String local = System.getenv("LOCALAPPDATA");
        if (local == null || local.isEmpty()) return false;
        try {
            return here.equals(new File(local, "WhiteBagPuppy").getCanonicalFile());
        } catch (IOException e) {
            return false;
        }
    }

    /** How many scored items a UPE file holds (rows of 7+ fields). */
    static int items(File f) {
        if (!f.isFile()) return 0;
        int n = 0;
        try {
            for (String l : Files.readAllLines(f.toPath(), StandardCharsets.UTF_8)) {
                if (!l.startsWith("==") && l.split("\\|", -1).length >= 7) n++;
            }
        } catch (Throwable ignored) {
        }
        return n;
    }

    /** Where an old pup folder usually is: home, Desktop, Downloads, Documents, and their OneDrive versions. */
    static List<File> roots() {
        List<File> out = new ArrayList<>();
        String home = System.getProperty("user.home");
        if (home == null) return out;
        File h = new File(home);
        for (String s : new String[]{"Desktop", "Downloads", "Documents", "OneDrive", "OneDrive/Desktop", "OneDrive/Documents",
                "OneDrive/Downloads"}) {
            File f = new File(h, s);
            if (f.isDirectory()) out.add(f);
        }
        out.add(h); // last: only its direct folders are worth a look
        return out;
    }

    /** Folders under root (a few levels down) that are a pup's: they hold whitebag-notifier.properties. */
    static List<File> pupFolders(File root, File skip, long until) {
        List<File> out = new ArrayList<>();
        walk(root, skip, out, root.equals(new File(System.getProperty("user.home", ""))) ? 1 : DEPTH, until);
        return out;
    }

    private static void walk(File dir, File skip, List<File> out, int depth, long until) {
        if (System.currentTimeMillis() > until) return;
        try {
            if (dir.getCanonicalFile().equals(skip)) return;
        } catch (IOException e) {
            return;
        }
        if (new File(dir, "whitebag-notifier.properties").isFile()) out.add(dir);
        if (depth <= 0) return;
        File[] kids = dir.listFiles(File::isDirectory);
        if (kids == null) return;
        for (File k : kids) {
            String n = k.getName();
            if (n.startsWith(".") || n.equalsIgnoreCase("node_modules") || n.equalsIgnoreCase("AppData")) continue;
            walk(k, skip, out, depth - 1, until);
        }
    }

    /** Copies history files (.txt, .properties) from the old folder that aren't here yet; returns how many. */
    static int copyMissing(File from, File to) {
        int n = 0;
        File[] files = from.listFiles(File::isFile);
        if (files == null) return 0;
        for (File f : files) {
            String name = f.getName().toLowerCase(java.util.Locale.ROOT);
            if (!(name.endsWith(".txt") || name.endsWith(".properties"))) continue;
            if (name.equals("readme.txt") || name.equals("debug-start.txt") || name.startsWith("freeze-report")
                    || name.startsWith("lag-report") || name.startsWith("crash")) continue;
            File dest = new File(to, f.getName());
            if (dest.exists()) continue;
            try {
                Files.copy(f.toPath(), dest.toPath());
                n++;
            } catch (IOException ignored) {
            }
        }
        return n;
    }
}
