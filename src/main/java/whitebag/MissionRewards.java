package whitebag;

import packets.PacketType;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Supplier;

/**
 * Rewards you claim from the season's Missions, for the UPE contest. The game doesn't say what a claimed reward is: it
 * goes to your gift chest (or seasonal spoils). So a claim (CLAIM_MISSION) is noted, and at your next vault visit the
 * UT and ST items that are new in the gift chest and spoils since the visit before are scored like a bag, with their
 * enchantments. Claims waiting for a vault visit are kept in missions-pending.txt, so a restart doesn't lose them.
 */
final class MissionRewards {
    private static final Path FILE = Paths.get("missions-pending.txt");
    private static final long KEEP_S = 14 * 86400;   // a claim older than this without a vault visit is forgotten

    private final Supplier<String> account;
    private final BiConsumer<int[], Enchant[]> onReward;
    private final Consumer<String> log;

    MissionRewards(Supplier<String> account, BiConsumer<int[], Enchant[]> onReward, Consumer<String> log) {
        this.account = account;
        this.onReward = onReward;
        this.log = log;
    }

    void register(Bus bus) {
        bus.register(PacketType.CLAIM_MISSION, p -> {
            String a = account.get();
            if (a == null) return;
            boolean first = pending(a) == 0;
            note(a, System.currentTimeMillis() / 1000);
            if (first && log != null) log.accept("*notes it down* mission reward claimed! It goes to your gift chest, so I'll count it for UPE "
                    + "next time you visit your vault.");
        });
    }

    /** A vault visit: the new UT/ST items in the gift chest and spoils are the claimed rewards. */
    void onVisit(VaultStore.Visit v) {
        String a = account.get();
        if (a == null || pending(a) == 0) return;
        clear(a);
        if (!v.hadBefore) {
            if (log != null) log.accept("*tilts head* I haven't seen your gift chest before, so I can't tell which items came from the mission "
                    + "rewards you claimed: they aren't on the UPE log this time.");
            return;
        }
        List<Integer> ids = new ArrayList<>();
        List<Enchant> enchants = new ArrayList<>();
        added(v.giftsBefore, v.gifts, v.giftEnchants, ids, enchants);
        added(v.spoilsBefore, v.spoils, v.spoilEnchants, ids, enchants);
        for (int i = ids.size() - 1; i >= 0; i--) {
            if (!Contest.counts(ItemInfo.of(ids.get(i)))) {
                ids.remove(i);
                enchants.remove(i);
            }
        }
        if (ids.isEmpty()) {
            if (log != null) log.accept("*sniffs* no new UT or ST items in your gift chest from the missions you claimed.");
            return;
        }
        int[] out = new int[ids.size()];
        for (int i = 0; i < out.length; i++) out[i] = ids.get(i);
        onReward.accept(out, enchants.toArray(new Enchant[0]));
    }

    /** The items in {@code after} that weren't in {@code before} (counting copies), with their enchantments. */
    static void added(int[] before, int[] after, String[] ench, List<Integer> ids, List<Enchant> enchants) {
        Map<Integer, Integer> had = new HashMap<>();
        for (int id : before) if (id > 0) had.merge(id, 1, Integer::sum);
        for (int i = 0; i < after.length; i++) {
            int id = after[i];
            if (id <= 0) continue;
            Integer n = had.get(id);
            if (n != null && n > 0) {
                had.put(id, n - 1);
                continue;
            }
            ids.add(id);
            enchants.add(ench != null && i < ench.length ? Enchant.of(ench[i]) : Enchant.NONE);
        }
    }

    // ---------------------------------------------------------------- claims waiting for a vault visit

    private static synchronized List<String> lines() {
        try {
            return Files.exists(FILE) ? new ArrayList<>(Files.readAllLines(FILE, StandardCharsets.UTF_8)) : new ArrayList<>();
        } catch (Exception e) {
            return new ArrayList<>();
        }
    }

    private static synchronized void write(List<String> lines) {
        try {
            Files.write(FILE, lines, StandardCharsets.UTF_8);
        } catch (Exception ignored) {
        }
    }

    static synchronized int pending(String account) {
        long cut = System.currentTimeMillis() / 1000 - KEEP_S;
        int n = 0;
        for (String l : lines()) {
            String[] f = l.split("\\|", -1);
            try {
                if (f.length == 2 && f[0].equals(account) && Long.parseLong(f[1]) >= cut) n++;
            } catch (NumberFormatException ignored) {
            }
        }
        return n;
    }

    private static synchronized void note(String account, long at) {
        List<String> l = lines();
        l.add(account.replace('|', '/') + "|" + at);
        write(l);
    }

    private static synchronized void clear(String account) {
        List<String> keep = new ArrayList<>();
        for (String l : lines()) if (!l.startsWith(account.replace('|', '/') + "|")) keep.add(l);
        write(keep);
    }
}
