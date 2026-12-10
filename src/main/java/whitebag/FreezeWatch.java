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
            boolean reported = false;
            while (true) {
                try {
                    Thread.sleep(2_000);
                } catch (InterruptedException e) {
                    return;
                }
                SwingUtilities.invokeLater(() -> answeredAt = System.currentTimeMillis());
                long stuck = System.currentTimeMillis() - answeredAt;
                if (stuck < STUCK_MS) {
                    reported = false;
                } else if (!reported) {
                    reported = true;
                    report(stuck);
                }
            }
        }, "freeze watch");
        t.setDaemon(true);
        t.start();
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
