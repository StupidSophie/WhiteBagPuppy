package whitebag;

import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.UUID;

/**
 * Durable, private Bag Log delivery. Only lines already redacted by LogFile are accepted here.
 * The queue is written before delivery and kept until Biscuit acknowledges the batch. Stable IDs
 * let Biscuit deduplicate a retry if the response was lost after it stored the entries.
 */
final class DiarySync {
    private static final Object LOCK = new Object();
    private static final int BATCH_SIZE = 100;
    private static final long IDLE_MS = 30000L;
    private static final long SUCCESS_PAUSE_MS = 5000L;
    private static final long MAX_BACKOFF_MS = 300000L;
    private static final List<Entry> PENDING = new ArrayList<Entry>();
    private static boolean loaded;
    private static boolean started;

    private DiarySync() { }

    /** Start at app launch too, so a queue left by the previous run drains even before a new log line arrives. */
    static void start() {
        synchronized (LOCK) {
            loadLocked();
            startWorkerLocked();
            LOCK.notifyAll();
        }
    }

    static void enqueue(String redactedLine, String playerName) {
        if (redactedLine == null || redactedLine.length() == 0) return;
        String player = playerName == null ? "" : playerName.trim();
        if (player.length() > 40) player = player.substring(0, 40);
        synchronized (LOCK) {
            loadLocked();
            PENDING.add(new Entry(UUID.randomUUID().toString(), player, redactedLine));
            try {
                persistLocked();
            } catch (Exception err) {
                PENDING.remove(PENDING.size() - 1);
                System.err.println("Bag Diary: couldn't save the pending entry: " + err.getClass().getSimpleName());
                return;
            }
            startWorkerLocked();
            LOCK.notifyAll();
        }
    }

    private static void startWorkerLocked() {
        if (started) return;
        started = true;
        Thread t = new Thread(DiarySync::run, "bag diary sync");
        t.setDaemon(true);
        t.start();
    }

    private static Path queuePath() {
        return Paths.get(LogFile.FILE).toAbsolutePath().resolveSibling("pup-diary-queue.txt");
    }

    private static void loadLocked() {
        if (loaded) return;
        loaded = true;
        Path file = queuePath();
        if (!Files.isRegularFile(file)) return;
        try {
            for (String row : Files.readAllLines(file, StandardCharsets.UTF_8)) {
                int first = row.indexOf('\t');
                if (first <= 0 || first == row.length() - 1) continue;
                try {
                    String id = row.substring(0, first);
                    int second = row.indexOf('\t', first + 1);
                    // Older queue rows contained only id + line; keep them deliverable during upgrade.
                    String player = second < 0 ? "" : new String(Base64.getDecoder().decode(row.substring(first + 1, second)), StandardCharsets.UTF_8);
                    String encodedLine = second < 0 ? row.substring(first + 1) : row.substring(second + 1);
                    String line = new String(Base64.getDecoder().decode(encodedLine), StandardCharsets.UTF_8);
                    if (id.length() <= 80 && player.length() <= 40 && line.length() <= 2000) PENDING.add(new Entry(id, player, line));
                } catch (IllegalArgumentException ignored) { }
            }
        } catch (Exception err) {
            System.err.println("Bag Diary: couldn't load the pending queue: " + err.getClass().getSimpleName());
        }
    }

    private static void persistLocked() throws Exception {
        Path file = queuePath();
        Path parent = file.getParent();
        if (parent != null) Files.createDirectories(parent);
        Path tmp = file.resolveSibling(file.getFileName().toString() + ".tmp");
        List<String> rows = new ArrayList<String>();
        for (Entry e : PENDING) {
            rows.add(e.id + "\t" + Base64.getEncoder().encodeToString(e.player.getBytes(StandardCharsets.UTF_8)) + "\t" + Base64.getEncoder().encodeToString(e.line.getBytes(StandardCharsets.UTF_8)));
        }
        Files.write(tmp, rows, StandardCharsets.UTF_8);
        try {
            Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        } catch (AtomicMoveNotSupportedException err) {
            Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
        }
    }

    private static void run() {
        long backoff = 5000L;
        while (true) {
            List<Entry> batch;
            synchronized (LOCK) {
                while (PENDING.isEmpty()) {
                    try { LOCK.wait(); } catch (InterruptedException ignored) { }
                }
                batch = new ArrayList<Entry>(PENDING.subList(0, Math.min(BATCH_SIZE, PENDING.size())));
            }

            String link = WhiteBagNotifier.diarySyncLink();
            if (link == null || !link.matches("https?://[^\\s/?#]+/pup/post\\?code=[\\w-]+(?:&kind=\\w+)?")) {
                pause(IDLE_MS);
                continue;
            }

            if (post(batch, link)) {
                synchronized (LOCK) {
                    for (Entry sent : batch) {
                        for (int i = 0; i < PENDING.size(); i++) {
                            if (PENDING.get(i).id.equals(sent.id)) {
                                PENDING.remove(i);
                                break;
                            }
                        }
                    }
                    try {
                        persistLocked();
                        backoff = 5000L;
                    } catch (Exception err) {
                        // Restore in-memory entries too; retry is safe because IDs are stable and Biscuit deduplicates.
                        PENDING.addAll(0, batch);
                        System.err.println("Bag Diary: couldn't update the pending queue: " + err.getClass().getSimpleName());
                    }
                }
                pause(SUCCESS_PAUSE_MS);
            } else {
                pause(backoff);
                backoff = Math.min(MAX_BACKOFF_MS, backoff * 2L);
            }
        }
    }

    private static boolean post(List<Entry> entries, String link) {
        HttpURLConnection con = null;
        try {
            String endpoint = link.replace("/pup/post?", "/pup/diary?");
            StringBuilder json = new StringBuilder("{\"entries\":[");
            for (int i = 0; i < entries.size(); i++) {
                if (i > 0) json.append(',');
                Entry e = entries.get(i);
                json.append("{\"id\":\"").append(escape(e.id)).append("\",\"player\":\"")
                    .append(escape(e.player)).append("\",\"line\":\"").append(escape(e.line)).append("\"}");
            }
            json.append("]}");
            byte[] bytes = json.toString().getBytes(StandardCharsets.UTF_8);
            con = (HttpURLConnection) new URL(endpoint).openConnection();
            con.setRequestMethod("POST");
            con.setConnectTimeout(5000);
            con.setReadTimeout(10000);
            con.setDoOutput(true);
            con.setRequestProperty("Content-Type", "application/json; charset=utf-8");
            con.setRequestProperty("User-Agent", "WhiteBagPuppy-Diary");
            con.setFixedLengthStreamingMode(bytes.length);
            try (OutputStream out = con.getOutputStream()) { out.write(bytes); }
            int status = con.getResponseCode();
            return status >= 200 && status < 300;
        } catch (Exception err) {
            return false;
        } finally {
            if (con != null) con.disconnect();
        }
    }

    private static String escape(String value) {
        StringBuilder b = new StringBuilder(value.length() + 16);
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            if (c == '\\' || c == '"') b.append('\\').append(c);
            else if (c == '\n') b.append("\\n");
            else if (c == '\r') b.append("\\r");
            else if (c == '\t') b.append("\\t");
            else if (c < 32) b.append(' ');
            else b.append(c);
        }
        return b.toString();
    }

    private static void pause(long millis) {
        try { Thread.sleep(millis); } catch (InterruptedException ignored) { }
    }

    private static final class Entry {
        final String id;
        final String player;
        final String line;
        Entry(String id, String player, String line) { this.id = id; this.player = player; this.line = line; }
    }
}
