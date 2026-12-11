package whitebag;

import java.lang.management.ManagementFactory;

/**
 * 2.34.28: how the PC is doing, for the Connection check and the diary: how full its memory is, and whether the pup is
 * the jar on an old Java (the exe, with its own newer Java, is faster and lighter).
 */
final class PcHealth {
    private PcHealth() {
    }

    /** Above this much of the PC's memory in use, the Connection check warns (Windows starts swapping to disk). */
    static final int HIGH_PERCENT = 90;

    /** {total, available} bytes of the PC's memory, or null if Java can't say. */
    static long[] memory() {
        Object os = ManagementFactory.getOperatingSystemMXBean();
        long total = call(os, "getTotalMemorySize", "getTotalPhysicalMemorySize");
        long free = call(os, "getFreeMemorySize", "getFreePhysicalMemorySize");
        return total > 0 && free >= 0 ? new long[]{total, free} : null;
    }

    /** Tests can pretend the PC's memory is this full (0-100); -1 reads the real PC. */
    static volatile int memoryForTests = -1;

    /** How full the PC's memory is (0-100), or -1 if unknown. */
    static int memoryPercent() {
        if (memoryForTests >= 0) return memoryForTests;
        long[] m = memory();
        return m == null ? -1 : (int) Math.round(100.0 * (m[0] - m[1]) / m[0]);
    }

    /** "12.4 of 15.7 GB" or "". */
    static String memoryText() {
        long[] m = memory();
        if (m == null) return "";
        return String.format(java.util.Locale.ROOT, "%.1f of %.1f GB", (m[0] - m[1]) / 1e9, m[0] / 1e9);
    }

    /** True when this is the jar running on Java 8 or older (the exe brings its own newer Java). */
    static boolean oldJavaJar() {
        String v = System.getProperty("java.version", "");
        return v.startsWith("1.") && Updater.runningJar() != null;
    }

    private static long call(Object o, String... names) {
        for (String n : names) {
            try {
                java.lang.reflect.Method m = o.getClass().getMethod(n);
                m.setAccessible(true);
                return ((Number) m.invoke(o)).longValue();
            } catch (Throwable ignored) {
            }
        }
        return -1;
    }
}
