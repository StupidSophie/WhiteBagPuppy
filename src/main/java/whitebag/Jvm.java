package whitebag;

/**
 * Keeping the pup light on memory.
 *
 * <ul>
 *   <li>{@link #FLAGS}: the Java settings every launch the pup makes uses (the exe's shortcuts, Start with Windows,
 *   the restart after an update). The simple collector needs ~40 MB less than Java's default, the two ratios make
 *   Java hand unused memory back to Windows instead of keeping it, and the small starting size lets it shrink that far
 *   (Java never shrinks below where it started, which is otherwise a slice of all your RAM).</li>
 *   <li>{@link #tidySoon()} / the 10-minute tidy: a quick clean-up so memory that was only needed for a moment
 *   (reading the game files, a busy run) goes back to Windows while the pup sits idle.</li>
 * </ul>
 */
final class Jvm {
    static final String[] FLAGS = {"-Xms32m", "-XX:+UseSerialGC", "-XX:MinHeapFreeRatio=10", "-XX:MaxHeapFreeRatio=30"};
    private static final long EVERY_MS = 10 * 60_000L;
    private static volatile boolean started;

    private Jvm() {
    }

    /** The flags as one string, for a shortcut or a script. */
    static String flagsText() {
        return String.join(" ", FLAGS);
    }

    /** Starts the background tidy (once): a first clean-up a minute after start, then every 10 minutes. */
    static synchronized void startTidy() {
        if (started) return;
        started = true;
        Thread t = new Thread(() -> {
            try {
                Thread.sleep(60_000);
                while (true) {
                    tidy();
                    Thread.sleep(EVERY_MS);
                }
            } catch (InterruptedException ignored) {
            }
        }, "memory tidy");
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY);
        t.start();
    }

    /** A clean-up in a few seconds (after something big was read and thrown away). */
    static void tidySoon() {
        Thread t = new Thread(() -> {
            try {
                Thread.sleep(3000);
            } catch (InterruptedException ignored) {
            }
            tidy();
        }, "memory tidy (soon)");
        t.setDaemon(true);
        t.start();
    }

    private static void tidy() {
        try {
            // a few passes: each one lets Java give back a bigger share of the memory it isn't using
            for (int i = 0; i < 4; i++) {
                System.gc();
                Thread.sleep(500);
            }
        } catch (Throwable ignored) {
        }
    }
}
