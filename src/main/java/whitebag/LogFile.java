package whitebag;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardOpenOption;
import java.net.HttpURLConnection;
import java.net.URL;
import java.io.OutputStream;
import java.util.UUID;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.LinkedBlockingQueue;

/**
 * The Log tab, also kept in pup-log.txt (next to the pup) for the last three days, so you can check what happened
 * after the pup was closed: "did it log that token?". Each line goes through the same hiding as "Copy debug info"
 * (webhook and Biscuit links, codes, emails, Discord ids and your Windows user name are hidden). The pup's log never
 * holds anyone's chat. Written on its own thread so logging never stutters; trimmed to three days (and about 2 MB)
 * each time the pup starts.
 */
final class LogFile {
    private LogFile() {
    }

    static final String FILE = "pup-log.txt";
    private static final long KEEP_MS = 3L * 24 * 3600 * 1000;
    private static final long MAX_BYTES = 2L * 1024 * 1024;
    private static final LinkedBlockingQueue<String> queue = new LinkedBlockingQueue<>(5000);
    private static volatile boolean started;

    static void add(String msg, String playerName) {
        if (msg == null) return;
        start();
        String stamp = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.ROOT).format(new Date());
        String safe = Doctor.redact(msg).replace('\n', ' ').replace('\r', ' ');
        String line = stamp + "  " + safe;
        queue.offer(line);
        // Sync only the already-redacted local log through the personal Biscuit link.
        DiarySync.enqueue(line, playerName);
    }

    private static synchronized void start() {
        if (started) return;
        started = true;
        Thread t = new Thread(() -> {
            trim();
            List<String> batch = new ArrayList<>();
            while (true) {
                try {
                    batch.add(queue.take());
                } catch (InterruptedException e) {
                    return;
                }
                queue.drainTo(batch);
                try {
                    Files.write(Paths.get(FILE), batch, StandardCharsets.UTF_8, StandardOpenOption.CREATE, StandardOpenOption.APPEND);
                } catch (Exception ignored) {
                }
                batch.clear();
            }
        }, "log file");
        t.setDaemon(true);
        t.start();
    }

    /** Drops lines older than three days, and the oldest lines past about 2 MB. */
    static void trim() {
        Path f = Paths.get(FILE);
        try {
            if (!Files.exists(f)) return;
            List<String> lines = Files.readAllLines(f, StandardCharsets.UTF_8);
            String cut = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.ROOT).format(new Date(System.currentTimeMillis() - KEEP_MS));
            int from = 0;
            while (from < lines.size() && lines.get(from).length() >= 19 && lines.get(from).substring(0, 19).compareTo(cut) < 0) from++;
            long size = 0;
            int keepFrom = lines.size();
            for (int i = lines.size() - 1; i >= from; i--) {
                size += lines.get(i).length() + 1;
                if (size > MAX_BYTES) break;
                keepFrom = i;
            }
            if (keepFrom == 0) return;
            List<String> kept = keepFrom >= lines.size() ? Collections.<String>emptyList() : lines.subList(keepFrom, lines.size());
            Files.write(f, kept, StandardCharsets.UTF_8);
        } catch (Exception ignored) {
        }
    }
    
}
