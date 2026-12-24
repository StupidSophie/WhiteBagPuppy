package whitebag;

import java.awt.Color;
import java.util.ArrayList;
import java.util.List;

/**
 * 2.34.71: the newest drops, runs and events for the sleek looks' Home page (Midnight's Activity, Mono's Latest): a
 * short list kept in memory for this session, newest first.
 */
final class ActivityFeed {
    private ActivityFeed() {
    }

    /** What kind of thing it is, for the filter buttons and the tag. */
    enum Kind {
        WHITE("White"), BAG("Bag"), DIVINE("Divine"), UPE("UPE"), RUN("Run"), KEY("Key"), NEW("New"), EVENT("Event");
        final String tag;

        Kind(String tag) {
            this.tag = tag;
        }
    }

    static final class Entry {
        final long at;
        final String title, meta, tag;
        final Kind kind;
        final Color dot;

        Entry(long at, String title, String meta, Kind kind, String tag, Color dot) {
            this.at = at;
            this.title = title == null ? "" : title;
            this.meta = meta == null ? "" : meta;
            this.kind = kind;
            this.tag = tag == null || tag.isEmpty() ? kind.tag : tag;
            this.dot = dot;
        }
    }

    static final int MAX = 60;
    private static final List<Entry> entries = new ArrayList<>();
    /** Told after something new is added (the Home page repaints). */
    static volatile Runnable changed = () -> { };

    static void add(String title, String meta, Kind kind, String tag, Color dot) {
        synchronized (entries) {
            entries.add(0, new Entry(System.currentTimeMillis(), title, meta, kind, tag, dot));
            while (entries.size() > MAX) entries.remove(entries.size() - 1);
        }
        try {
            changed.run();
        } catch (Throwable ignored) {
        }
    }

    /** Newest first; {@code kinds} null for everything. */
    static List<Entry> recent(java.util.Set<Kind> kinds, int max) {
        List<Entry> out = new ArrayList<>();
        synchronized (entries) {
            for (Entry e : entries) {
                if (kinds != null && !kinds.contains(e.kind)) continue;
                out.add(e);
                if (out.size() >= max) break;
            }
        }
        return out;
    }

    static void clear() {
        synchronized (entries) {
            entries.clear();
        }
    }
}
