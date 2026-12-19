package whitebag;

import java.io.File;

/**
 * How the pup is started: the Java settings it runs with, and the small White Bag Puppy.exe launcher.
 *
 * <ul>
 *   <li>{@link #FLAGS}: the simple collector needs ~40 MB less than Java's default; the ratios make Java hand unused
 *   memory back to Windows, all at once rather than a bit per clean-up (ShrinkHeapInSteps off), with a smaller area for
 *   brand-new objects (NewRatio); the small starting size lets it shrink that far; the same text (player, item and
 *   dungeon names, repeated thousands of times) is kept once (UseStringDeduplication); no Direct3D for Java's drawing
 *   saves memory too. On a test like the pup (170 MB in use after a start-up peak): 986 MB held before, 262 MB after one
 *   clean-up. Kept in step with FLAGS in installer/wbp.c.</li>
 *   <li>{@link #launcher()}: White Bag Puppy.exe in the install folder runs Java inside itself (so Task Manager shows
 *   "White Bag Puppy", not "OpenJDK Platform binary") and says where it is; restarts and start-up shortcuts use it.</li>
 * </ul>
 */
final class Jvm {
    static final String[] FLAGS = {"-Xms32m", "-XX:+UseSerialGC", "-XX:-ShrinkHeapInSteps", "-XX:NewRatio=4",
            "-XX:MinHeapFreeRatio=10", "-XX:MaxHeapFreeRatio=20", "-XX:+UseStringDeduplication", "-Dsun.java2d.d3d=false"};

    private Jvm() {
    }

    /** The flags as one string, for a shortcut or a script. */
    static String flagsText() {
        return String.join(" ", FLAGS);
    }

    /** The White Bag Puppy.exe launcher the pup is running in, or null (started some other way). */
    static File launcher() {
        String p = System.getProperty("wbp.launcher");
        if (p == null || p.isEmpty()) return null;
        File f = new File(p);
        return f.isFile() ? f : null;
    }
}
