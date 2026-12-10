package whitebag;

import java.lang.management.ManagementFactory;

/**
 * Keeps the pup from holding on to memory it isn't using. Java grows its memory for busy moments (re-reading the game
 * files, decoding the big sprite sheets) and by default keeps most of it afterwards: on one PC the pup sat at 1.7 GB
 * while using about 320 MB. This tells Java to keep little spare (a setting it can change while running) and, once a
 * minute, hands back memory when Java is holding much more than the pup uses.
 */
final class MemoryTrim {
    private MemoryTrim() {
    }

    /** Hand memory back when Java holds this much more than is in use. */
    static final long SPARE_BYTES = 150L << 20;

    static void start() {
        try {
            com.sun.management.HotSpotDiagnosticMXBean hs =
                    ManagementFactory.getPlatformMXBean(com.sun.management.HotSpotDiagnosticMXBean.class);
            hs.setVMOption("MinHeapFreeRatio", "10"); // the lower one first: the higher can't go below it
            hs.setVMOption("MaxHeapFreeRatio", "25");
        } catch (Throwable ignored) {
            // not every Java has these: the minute check still helps where it can
        }
        Thread t = new Thread(() -> {
            while (true) {
                try {
                    Thread.sleep(60_000);
                } catch (InterruptedException e) {
                    return;
                }
                trimIfWasteful();
            }
        }, "memory trim");
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY);
        t.start();
    }

    /** Hands back memory now if Java is holding a lot more than the pup uses (after a busy moment, say). */
    static void trimIfWasteful() {
        // what was in use after Java's last clean-up (right now's "used" still counts garbage from the busy moment)
        long live = 0;
        try {
            for (java.lang.management.MemoryPoolMXBean p : ManagementFactory.getMemoryPoolMXBeans()) {
                if (p.getType() != java.lang.management.MemoryType.HEAP) continue;
                java.lang.management.MemoryUsage u = p.getCollectionUsage();
                if (u != null) live += u.getUsed();
            }
        } catch (Throwable e) {
            Runtime r = Runtime.getRuntime();
            live = r.totalMemory() - r.freeMemory();
        }
        if (Runtime.getRuntime().totalMemory() - live > SPARE_BYTES) System.gc();
    }
}
