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
            "contest.items", "contest.started", "contest.diedTo", "contest.fresh"};
    static final String SETTINGS = "whitebag-notifier.properties";

    /** Runs the check; returns a line for the log, or null if there was nothing to do. */
    static String rescue() {
        try {
            File here = new File(".").getCanonicalFile();
            if (!isInstalled(here)) return null;
            boolean needFile = items(new File(here, UPE)) == 0;
            boolean needRun = !hasRun(new File(here, SETTINGS));
            boolean needMerge = !new File(here, MERGED).exists();
            if (!needFile && !needRun && !needMerge) return null;
            List<File> found = new ArrayList<>();
            long until = System.currentTimeMillis() + SEARCH_MS;
            for (File root : roots()) found.addAll(pupFolders(root, here, until));
            String merged = needMerge ? merge(found, here) : null;
            String restored = restore(found, here, needFile, needRun);
            if (merged == null) return restored;
            return restored == null ? merged : restored + " " + merged;
        } catch (Throwable e) {
            return "*whimper* couldn't bring your old pup's history across: " + e;
        }
    }

    /** Brings the UPE run (items and/or the run's settings) across from the old folder with the most UPE items. */
    private static String restore(List<File> found, File here, boolean needFile, boolean needRun) {
        if (!needFile && !needRun) return null;
        try {
            File best = null;
            int bestItems = 0;
            {
                for (File dir : found) {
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

    /** Marks that old pup folders were merged (and which), so it's done once and later starts don't search again. */
    static final String MERGED = "merged-old-pups.txt";
    /** History logs that only ever gain lines: merging old and new keeps every line once. */
    static final String[] LOGS = {"loot-log.txt", "fights-log.txt", "runs-log.txt", "trade-log.txt", "quest-chests.txt",
            "deaths.txt", "close-calls.txt", "fame-dungeons.txt", "new-items.txt", "badges.txt", "badge-events.txt",
            "fame-log.txt", "play-log.txt", "exalt-log.txt", "dps-log.txt", "names.txt", "titles-worn.txt", "boss-filter.txt"};
    /** Of those, the ones whose order doesn't matter (no times to sort by: later lines just add or win). */
    private static final java.util.Set<String> UNSORTED = new java.util.HashSet<>(java.util.Arrays.asList(
            "names.txt", "titles-worn.txt", "boss-filter.txt"));

    /**
     * Merges every old pup folder's history into the installed pup's: each log keeps every line from both, once, in
     * time order (the new files are backed up first); backups and sounds the new pup lacks are copied. Then writes the
     * marker. Returns a line for the log, or null if there was nothing to merge.
     */
    static String merge(List<File> found, File here) throws IOException {
        List<File> old = new ArrayList<>();
        for (File f : found) if (!f.getCanonicalFile().equals(here)) old.add(f);
        int files = 0;
        long added = 0;
        File backup = new File(new File(here, "backups"), "before-merge-" + System.currentTimeMillis());
        for (String name : LOGS) {
            File mine = new File(here, name);
            List<String> now = mine.isFile() ? Files.readAllLines(mine.toPath(), StandardCharsets.UTF_8) : new ArrayList<>();
            java.util.LinkedHashSet<String> all = new java.util.LinkedHashSet<>();
            for (File dir : old) {
                File f = new File(dir, name);
                if (f.isFile()) for (String l : Files.readAllLines(f.toPath(), StandardCharsets.UTF_8)) if (!l.trim().isEmpty()) all.add(l);
            }
            for (String l : now) if (!l.trim().isEmpty()) all.add(l); // the new pup's lines last: where a later line wins, it's theirs
            int nonEmpty = 0;
            for (String l : now) if (!l.trim().isEmpty()) nonEmpty++;
            if (all.size() == nonEmpty) continue; // nothing new for this one
            List<String> out = new ArrayList<>(all);
            if (!UNSORTED.contains(name)) out = byTime(out);
            if (mine.isFile()) {
                backup.mkdirs();
                Files.copy(mine.toPath(), new File(backup, name).toPath(), StandardCopyOption.REPLACE_EXISTING);
            }
            File tmp = new File(here, name + ".merging");
            Files.write(tmp.toPath(), out, StandardCharsets.UTF_8);
            Files.move(tmp.toPath(), mine.toPath(), StandardCopyOption.REPLACE_EXISTING);
            files++;
            added += all.size() - nonEmpty;
        }
        int copied = 0;
        for (File dir : old) for (String sub : new String[]{"backups", "sounds"}) copied += copyTree(new File(dir, sub), new File(here, sub));
        List<String> mark = new ArrayList<>();
        for (File dir : old) mark.add(dir.getPath());
        if (mark.isEmpty()) mark.add("(no old pup folder found)");
        Files.write(new File(here, MERGED).toPath(), mark, StandardCharsets.UTF_8);
        if (files == 0 && copied == 0) return null;
        return "*wags* merged your old pup's history into this one: " + added + " entries across " + files
                + (files == 1 ? " log" : " logs") + (copied > 0 ? ", and " + copied + " backup and sound files" : "")
                + " (your files from before are in backups).";
    }

    /** Lines in time order, by the first time each holds (seconds or milliseconds); lines without one stay with the one before. */
    static List<String> byTime(List<String> lines) {
        List<Object[]> keyed = new ArrayList<>();
        long last = 0;
        for (int i = 0; i < lines.size(); i++) {
            long t = timeOf(lines.get(i));
            if (t > 0) last = t;
            keyed.add(new Object[]{last, i, lines.get(i)});
        }
        keyed.sort((a, b) -> {
            int c = Long.compare((Long) a[0], (Long) b[0]);
            return c != 0 ? c : Integer.compare((Integer) a[1], (Integer) b[1]);
        });
        List<String> out = new ArrayList<>();
        for (Object[] k : keyed) out.add((String) k[2]);
        return out;
    }

    private static final java.util.regex.Pattern TIME = java.util.regex.Pattern.compile("(?<![0-9.])(1[0-9]{9}|1[0-9]{12})(?![0-9.])");

    /** The first Unix time in a line (2001 to 2286), in seconds; 0 if none. */
    static long timeOf(String line) {
        java.util.regex.Matcher m = TIME.matcher(line);
        if (!m.find()) return 0;
        long v = Long.parseLong(m.group(1));
        return m.group(1).length() == 13 ? v / 1000 : v;
    }

    /** Copies files from one folder tree to another where they aren't there yet; returns how many. */
    private static int copyTree(File from, File to) {
        if (!from.isDirectory()) return 0;
        int n = 0;
        File[] kids = from.listFiles();
        if (kids == null) return 0;
        for (File k : kids) {
            File dest = new File(to, k.getName());
            if (k.isDirectory()) {
                n += copyTree(k, dest);
            } else if (!dest.exists()) {
                try {
                    to.mkdirs();
                    Files.copy(k.toPath(), dest.toPath());
                    n++;
                } catch (IOException ignored) {
                }
            }
        }
        return n;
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
