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
    static final long SPARE_BYTES = 64L << 20;

    static void start() {
        try {
            com.sun.management.HotSpotDiagnosticMXBean hs =
                    ManagementFactory.getPlatformMXBean(com.sun.management.HotSpotDiagnosticMXBean.class);
            hs.setVMOption("MinHeapFreeRatio", "10"); // the lower one first: the higher can't go below it
            hs.setVMOption("MaxHeapFreeRatio", "20"); // same as Jvm.FLAGS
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
                FightLog.forgetIfIdle(System.currentTimeMillis()); // old DPS boards, if the history page is closed
                trimIfWasteful();
                writeReport();
            }
        }, "memory trim");
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY);
        t.start();
    }

    /** Writes memory-report.txt: where the pup's memory is, to compare with what Task Manager shows. */
    static void writeReport() {
        if (!DebugFiles.on) return;
        StringBuilder sb = new StringBuilder();
        try {
            Runtime r = Runtime.getRuntime();
            long mb = 1 << 20;
            sb.append("White Bag Puppy ").append(UpdateCheck.VERSION).append(", ").append(new java.util.Date()).append('\n');
            sb.append("Java ").append(System.getProperty("java.version")).append(" (").append(System.getProperty("java.vendor"))
                    .append("), ").append(r.availableProcessors()).append(" cores\n");
            for (java.lang.management.GarbageCollectorMXBean g : ManagementFactory.getGarbageCollectorMXBeans())
                sb.append("collector: ").append(g.getName()).append(" (").append(g.getCollectionCount()).append(" runs)\n");
            sb.append("main memory: ").append((r.totalMemory() - r.freeMemory()) / mb).append(" MB in use, ")
                    .append(r.totalMemory() / mb).append(" MB held, max ").append(r.maxMemory() / mb).append(" MB\n");
            java.lang.management.MemoryUsage nh = ManagementFactory.getMemoryMXBean().getNonHeapMemoryUsage();
            sb.append("Java's own (code, classes): ").append(nh.getUsed() / mb).append(" MB in use, ").append(nh.getCommitted() / mb).append(" MB held\n");
            for (java.lang.management.BufferPoolMXBean b : ManagementFactory.getPlatformMXBeans(java.lang.management.BufferPoolMXBean.class))
                sb.append("buffers (").append(b.getName()).append("): ").append(b.getMemoryUsed() / mb).append(" MB in ").append(b.getCount()).append('\n');
            sb.append("threads: ").append(ManagementFactory.getThreadMXBean().getThreadCount()).append('\n');
            sb.append("sprite sheets packed: ").append(PackedSheets.packedBytes() / mb).append(" MB\n");
            for (java.lang.management.MemoryPoolMXBean p : ManagementFactory.getMemoryPoolMXBeans())
                sb.append("  ").append(p.getName()).append(": ").append(p.getUsage().getUsed() / mb).append(" MB in use, ")
                        .append(p.getUsage().getCommitted() / mb).append(" MB held\n");
            sb.append("started with: ").append(String.join(" ", ManagementFactory.getRuntimeMXBean().getInputArguments())).append('\n');
            try {   // what the memory in use is made of (the 20 biggest kinds of thing)
                Object h = ManagementFactory.getPlatformMBeanServer().invoke(
                        new javax.management.ObjectName("com.sun.management:type=DiagnosticCommand"), "gcClassHistogram",
                        new Object[]{new String[0]}, new String[]{String[].class.getName()});
                String[] lines = String.valueOf(h).split("\n");
                sb.append("biggest in use:\n");
                for (int i = 0; i < Math.min(lines.length, 24); i++) sb.append("  ").append(lines[i]).append('\n');
            } catch (Throwable ignored) {
            }
            java.nio.file.Files.write(java.nio.file.Paths.get("memory-report.txt"), sb.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        } catch (Throwable ignored) {
        }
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
        // a few passes when needed: without ShrinkHeapInSteps off (an old shortcut) each one only gives back a share
        for (int i = 0; i < 4 && Runtime.getRuntime().totalMemory() - live > SPARE_BYTES; i++) {
            System.gc();
            live = Runtime.getRuntime().totalMemory() - Runtime.getRuntime().freeMemory();
        }
    }
}
