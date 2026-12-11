package whitebag;

import javax.swing.SwingUtilities;
import java.io.File;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadInfo;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

/**
 * Notices when the window stops responding (the screen thread stuck for {@link #STUCK_MS}) and writes what every
 * thread was doing to freeze-report.txt, once per freeze, so a white, frozen window can be traced to its cause.
 */
final class FreezeWatch {
    private FreezeWatch() {
    }

    static final long STUCK_MS = 15_000;
    private static volatile long answeredAt = System.currentTimeMillis();

    static void start() {
        Thread t = new Thread(() -> {
            boolean reported = false, noted = false;
            while (true) {
                try {
                    Thread.sleep(250);
                } catch (InterruptedException e) {
                    return;
                }
                SwingUtilities.invokeLater(() -> answeredAt = System.currentTimeMillis());
                long stuck = System.currentTimeMillis() - answeredAt;
                if (stuck < SLOW_MS) {
                    reported = false;
                    noted = false;
                    continue;
                }
                if (!noted) {
                    noted = true;
                    noteSlow(stuck);
                }
                if (stuck >= STUCK_MS && !reported) {
                    reported = true;
                    report(stuck);
                }
            }
        }, "freeze watch");
        t.setDaemon(true);
        t.start();
    }

    /** A shorter stall worth noting in lag-report.txt (the pup feeling laggy rather than frozen). */
    static final long SLOW_MS = 1_500;
    private static int slowNoted;

    /** Adds what the window thread was doing, and any thread holding what it waits for, to lag-report.txt. */
    private static void noteSlow(long stuck) {
        if (!DebugFiles.on) return;
        if (slowNoted >= 30) return;
        StringBuilder sb = new StringBuilder();
        try {
            ThreadInfo[] all = ManagementFactory.getThreadMXBean().dumpAllThreads(true, true);
            ThreadInfo window = null;
            for (ThreadInfo ti : all) if (ti.getThreadName().startsWith("AWT-EventQueue")) window = ti;
            if (window == null) return;
            sb.append(new java.util.Date()).append(": window slow for ").append(stuck).append(" ms so far\n");
            appendThread(sb, window, 25);
            if (window.getLockOwnerName() != null) {
                for (ThreadInfo ti : all) if (ti.getThreadId() == window.getLockOwnerId()) appendThread(sb, ti, 25);
            }
            sb.append('\n');
            File f = new File("lag-report.txt");
            if (slowNoted == 0) Files.write(f.toPath(), ("White Bag Puppy " + UpdateCheck.VERSION + " lag report\n\n").getBytes(StandardCharsets.UTF_8));
            Files.write(f.toPath(), sb.toString().getBytes(StandardCharsets.UTF_8), java.nio.file.StandardOpenOption.CREATE, java.nio.file.StandardOpenOption.APPEND);
            slowNoted++;
        } catch (Throwable ignored) {
        }
    }

    private static void appendThread(StringBuilder sb, ThreadInfo ti, int frames) {
        sb.append('"').append(ti.getThreadName()).append("\" ").append(ti.getThreadState());
        if (ti.getLockName() != null) sb.append(" waiting for ").append(ti.getLockName());
        if (ti.getLockOwnerName() != null) sb.append(" held by \"").append(ti.getLockOwnerName()).append('"');
        sb.append('\n');
        StackTraceElement[] st = ti.getStackTrace();
        for (int i = 0; i < st.length && i < frames; i++) sb.append("    at ").append(st[i]).append('\n');
    }

    private static void report(long stuck) {
        StringBuilder sb = new StringBuilder("White Bag Puppy ").append(UpdateCheck.VERSION)
                .append(": the window stopped responding for ").append(stuck / 1000).append(" s, ")
                .append(new java.util.Date()).append("\n\n");
        try {
            for (ThreadInfo ti : ManagementFactory.getThreadMXBean().dumpAllThreads(true, true)) {
                sb.append('"').append(ti.getThreadName()).append("\" ").append(ti.getThreadState());
                if (ti.getLockName() != null) sb.append(" waiting for ").append(ti.getLockName());
                if (ti.getLockOwnerName() != null) sb.append(" held by \"").append(ti.getLockOwnerName()).append('"');
                sb.append('\n');
                for (StackTraceElement e : ti.getStackTrace()) sb.append("    at ").append(e).append('\n');
                sb.append('\n');
            }
        } catch (Throwable e) {
            sb.append("couldn't read the threads: ").append(e).append('\n');
        }
        try {
            File f = new File("freeze-report.txt");
            Files.write(f.toPath(), sb.toString().getBytes(StandardCharsets.UTF_8));
            System.out.println("Window froze: wrote " + f.getAbsolutePath());
        } catch (Throwable ignored) {
        }
    }
}
