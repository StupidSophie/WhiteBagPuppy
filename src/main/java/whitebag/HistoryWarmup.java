package whitebag;

/**
 * Reads the pup's history files once, in the background, as it starts. Each history keeps its file in memory after the
 * first read, so this way that first read never happens on the window's thread, where it froze the window on a PC that
 * is slow to open files. Pages fill in the background too (MoreTabs.Page); this covers everything else that draws.
 */
final class HistoryWarmup {
    private HistoryWarmup() {
    }

    static void start() {
        Thread t = new Thread(() -> {
            Runnable[] reads = {
                    LootStats::all, RunLog::all, CharacterBags::all, ChestLog::all, FightLog::all, TradeLog::all,
                    History::fame, History::play, History::exalts, History::allNames, History::dps,
                    Badges::unlocks, ClassMax::classTypes, PetInfo::load, ItemXml::ids, Titles::all,
            };
            for (Runnable r : reads) {
                try {
                    r.run();
                } catch (Throwable e) {
                    System.out.println("Couldn't read a history early: " + e);
                }
            }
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
