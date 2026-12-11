package whitebag;

/**
 * Reads the pup's history files once, in the background, as it starts. Each history keeps its file in memory after the
 * first read, so this way that first read never happens on the window's thread, where it froze the window on a PC that
 * is slow to open files. Pages wait for it ({@link #awaitReady()}) before they draw, so they draw from memory.
 */
final class HistoryWarmup {
    private HistoryWarmup() {
    }

    private static volatile java.util.concurrent.CountDownLatch ready;

    /** Waits (up to 30 s, on a very slow disk) until the histories have been read; at once if they never will be. */
    static void awaitReady() {
        java.util.concurrent.CountDownLatch r = ready;
        if (r == null) return;
        try {
            r.await(30, java.util.concurrent.TimeUnit.SECONDS);
        } catch (InterruptedException ignored) {
        }
    }

    static void start() {
        java.util.concurrent.CountDownLatch latch = new java.util.concurrent.CountDownLatch(1);
        ready = latch;
        Thread t = new Thread(() -> {
            java.util.function.Predicate<String> none = a -> false;
            Runnable[] reads = {
                    LootStats::all, RunLog::all, CharacterBags::all, ChestLog::all, FightLog::all, TradeLog::all,
                    History::fame, History::play, History::exalts, History::allNames, History::dps,
                    Badges::unlocks, () -> Badges.count("", ""), ClassMax::classTypes, PetInfo::load,
                    () -> DeathLog.of(none), () -> CloseCalls.of(none), () -> FameDungeons.of(none), () -> CharacterBags.of(none),
                    () -> Titles.wornBy(none), () -> EnchantNames.of(0),
                    ItemXml::ids, Titles::all, LootBook::shinies, LootBook::places, // items last: the slowest, and the rest don't need them
            };
            for (Runnable r : reads) {
                try {
                    r.run();
                } catch (Throwable e) {
                    System.out.println("Couldn't read a history early: " + e);
                }
            }
            latch.countDown();
            // anything drawn before these were read: drop what was worked out without them and redraw
            Runnable redraw = ItemXml.whenLoaded;
            if (redraw != null) javax.swing.SwingUtilities.invokeLater(redraw);
            MemoryTrim.trimIfWasteful();
        }, "read histories");
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY);
        t.start();
    }
}
