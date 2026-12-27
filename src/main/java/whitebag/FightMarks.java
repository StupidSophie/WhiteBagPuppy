package whitebag;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;

/**
 * Starred and removed fights in Fights > History (2.34.77), kept in fight-marks.txt as "star" or "removed", a tab and
 * the fight's key. fights-log.txt itself is never changed, so a removed fight can always be put back.
 */
final class FightMarks {
    private FightMarks() {
    }

    static Path file = Paths.get("fight-marks.txt");
    private static Set<String> starred, removed;

    /** One fight: when it ended, the account and the board's title. */
    static String key(FightLog.Fight f) {
        return f.at + "|" + (f.account == null ? "" : f.account) + "|" + (f.board == null ? "" : f.board.title);
    }

    private static synchronized void load() {
        if (starred != null) return;
        starred = new LinkedHashSet<>();
        removed = new LinkedHashSet<>();
        try {
            if (Files.exists(file)) {
                for (String l : Files.readAllLines(file, StandardCharsets.UTF_8)) {
                    int tab = l.indexOf('\t');
                    if (tab <= 0) continue;
                    String what = l.substring(0, tab), k = l.substring(tab + 1);
                    if (what.equals("star")) starred.add(k);
                    else if (what.equals("removed")) removed.add(k);
                }
            }
        } catch (Exception ignored) {
        }
    }

    static synchronized boolean starred(String key) {
        load();
        return starred.contains(key);
    }

    static synchronized boolean removed(String key) {
        load();
        return removed.contains(key);
    }

    static synchronized int removedCount() {
        load();
        return removed.size();
    }

    static synchronized void star(String key, boolean on) {
        load();
        if (on ? starred.add(key) : starred.remove(key)) save();
    }

    static synchronized void remove(String key, boolean on) {
        load();
        if (on ? removed.add(key) : removed.remove(key)) save();
    }

    private static void save() {
        List<String> lines = new ArrayList<>();
        for (String k : starred) lines.add("star\t" + k);
        for (String k : removed) lines.add("removed\t" + k);
        try {
            Files.write(file, lines, StandardCharsets.UTF_8);
        } catch (Exception ignored) {
        }
    }

    /** Forgets what was read (tests point {@link #file} somewhere else). */
    static synchronized void reset() {
        starred = null;
        removed = null;
    }
}
