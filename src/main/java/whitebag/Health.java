package whitebag;

/**
 * 2.34.29: the sidebar's health chip. Green while the pup keeps up and the PC has memory to spare; amber when it's
 * reading the game late; red when the PC's memory is nearly full (the worse one wins). Worked out at most every 2 s.
 */
final class Health {
    enum Level { OK, BEHIND, MEMORY }

    /** Amber from this far behind; it stays amber until the pup has been on time for {@link #CALM_MS}. */
    static final long LATE_MS = 3000, CALM_MS = 15_000;

    final Level level;
    /** How far behind the game right now (ms), or -1 when not in game. */
    final long behindMs;
    /** The PC's memory in use (0-100), or -1 if unknown. */
    final int memory;

    private Health(Level level, long behindMs, int memory) {
        this.level = level;
        this.behindMs = behindMs;
        this.memory = memory;
    }

    private static volatile Health last;
    private static volatile long lastAt;

    static Health now() {
        long t = System.currentTimeMillis();
        Health h = last;
        if (h != null && t - lastAt < 2000) return h;
        boolean inGame = t - MeTracker.lastTickAt < 10_000;
        long behind = inGame ? MeTracker.lastBehindMs : -1;
        boolean late = inGame && t - MeTracker.lastLateAt < CALM_MS;
        int mem = PcHealth.memoryPercent();
        Level level = mem >= PcHealth.HIGH_PERCENT ? Level.MEMORY : late ? Level.BEHIND : Level.OK;
        h = new Health(level, behind, mem);
        last = h;
        lastAt = t;
        return h;
    }

    /** The chip's second line: "On time", "6 s behind", "Memory 94%". */
    String shortText() {
        if (level == Level.MEMORY) return "RAM " + memory + "%";
        if (level == Level.BEHIND) return Math.max(1, Math.round(Math.max(behindMs, LATE_MS) / 1000.0)) + " s behind";
        return "On time";
    }

    /** The heading of the details card. */
    String title() {
        return level == Level.MEMORY ? "Your PC is low on memory" : level == Level.BEHIND ? "Falling behind the game" : "All good";
    }

    /** "Game: ...", one line, for the details card. */
    String gameLine() {
        if (behindMs < 0) return "not in game right now";
        if (behindMs < 1000) return "on time";
        return Math.round(behindMs / 1000.0) + " s behind" + (behindMs >= LATE_MS ? " (bags and sounds may be late)" : "");
    }

    String memoryLine() {
        return memory < 0 ? "unknown" : memory + "% used (" + PcHealth.memoryText() + ")";
    }

    /** One short tip for amber and red, or "". */
    String tip() {
        if (level == Level.OK) return "";
        return "Close Chrome and apps you're not using" + (level == Level.MEMORY ? ", and restart the game every few hours." : ".");
    }
}
