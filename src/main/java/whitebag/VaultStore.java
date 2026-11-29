package whitebag;

import packets.Packet;
import packets.PacketType;
import packets.incoming.VaultContentPacket;
import packets.packetcapture.register.Register;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * What's in your vault, potion storage and gift chest. The game sends this when you enter your vault;
 * the last copy is kept in vault.txt next to the jar so the tab still shows it later.
 */
final class VaultStore {
    interface Listener {
        void changed();
    }

    private final Listener listener;
    private final java.util.function.Consumer<String> log;
    /** The game sends the vault in several pieces; these collect them until the last one arrives (like Puppy). */
    private final List<Integer> inVault = new ArrayList<>(), inPotions = new ArrayList<>(), inGifts = new ArrayList<>(), inSpoils = new ArrayList<>();
    private boolean collecting = false;
    private int pieces = 0;
    private int[] vault = new int[0], potions = new int[0], gifts = new int[0], spoils = new int[0];
    private int potionMax = -1;
    private long at = 0;
    /** vault-<account>.txt once the account is known (see useFile). */
    private volatile String file;
    /** One vault visit read in full, with what the gift chest and seasonal spoils held at the visit before. */
    static final class Visit {
        int[] gifts, spoils, giftsBefore, spoilsBefore;
        /** Each gift / spoils item's enchantment data, in the same order ("" if not known). */
        String[] giftEnchants, spoilEnchants;
        /** False when no earlier visit is known, so nothing can be compared. */
        boolean hadBefore;
    }

    /** Called once each vault visit has been read in full (MissionRewards uses it). */
    volatile java.util.function.Consumer<Visit> onVisit = v -> { };
    private final List<String> inGiftEnch = new ArrayList<>(), inSpoilEnch = new ArrayList<>();
    private int[] giftsBefore = new int[0], spoilsBefore = new int[0];
    private boolean hadBefore;

    /** Called with {vault, gifts, seasonal spoils} once a whole vault has been read, and with what was saved when it loads (for the Collection). */
    volatile java.util.function.Consumer<int[][]> onRead = v -> { };

    VaultStore(Listener listener, java.util.function.Consumer<String> log) {
        this.listener = listener;
        this.log = log;
    }

    void register(Bus bus) {
        bus.register(PacketType.VAULT_UPDATE, this::onVault);
    }

    synchronized int[] vault() { return vault.clone(); }
    synchronized int[] potions() { return potions.clone(); }
    synchronized int[] gifts() { return gifts.clone(); }
    synchronized int[] spoils() { return spoils.clone(); }
    synchronized int potionMax() { return potionMax; }
    synchronized long updatedAt() { return at; }

    private void onVault(Packet packet) {
        VaultContentPacket p = (VaultContentPacket) packet;
        boolean done;
        int items;
        synchronized (this) {
            if (!collecting) { // first piece of a new vault visit
                inVault.clear();
                inPotions.clear();
                inGifts.clear();
                inSpoils.clear();
                inGiftEnch.clear();
                inSpoilEnch.clear();
                pieces = 0;
                giftsBefore = gifts.clone();
                spoilsBefore = spoils.clone();
                hadBefore = at > 0;
            }
            addEnchants(inGiftEnch, p.giftChestEnchants, p.giftContents);
            addEnchants(inSpoilEnch, p.spoilsChestEnchants, p.seasonalSpoilContent);
            add(inVault, p.vaultContents);
            add(inPotions, p.potionContents);
            add(inGifts, p.giftContents);
            add(inSpoils, p.seasonalSpoilContent);
            pieces++;
            if (p.currentPotionMax > 0) potionMax = p.currentPotionMax;
            collecting = !p.lastVaultPacket;
            // show what we have so far, and keep it once the last piece is in
            vault = toArray(inVault);
            potions = toArray(inPotions);
            gifts = toArray(inGifts);
            spoils = toArray(inSpoils);
            at = System.currentTimeMillis();
            done = p.lastVaultPacket;
            items = count(vault) + count(potions) + count(gifts) + count(spoils);
            if (done) save();
        }
        if (done) {
            try {
                onRead.accept(new int[][]{vault(), gifts(), spoils()});
            } catch (Exception e) {
                e.printStackTrace();
            }
            Visit v = new Visit();
            synchronized (this) {
                v.gifts = gifts.clone();
                v.spoils = spoils.clone();
                v.giftsBefore = giftsBefore.clone();
                v.spoilsBefore = spoilsBefore.clone();
                v.giftEnchants = inGiftEnch.toArray(new String[0]);
                v.spoilEnchants = inSpoilEnch.toArray(new String[0]);
                v.hadBefore = hadBefore;
            }
            try {
                onVisit.accept(v);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
        if (log != null && done) {
            int v, g, sp;
            synchronized (this) {
                v = count(vault);
                g = count(gifts);
                sp = count(spoils);
            }
            log.accept("*sniff sniff* read your vault: " + v + " in the vault, " + g + " in the gift chest, " + sp + " in the seasonal spoils"
                    + " (" + items + " items in all). It's in the Vault tab!");
        }
        try {
            listener.changed();
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    /** One enchantment entry per item of this piece (comma-separated, like a bag's), or blanks if they don't line up. */
    private static void addEnchants(List<String> to, String data, int[] items) {
        int n = items == null ? 0 : items.length;
        String[] parts = data == null ? new String[0] : data.split(",", -1);
        for (int i = 0; i < n; i++) to.add(parts.length == n ? parts[i] : "");
    }

    private static void add(List<Integer> to, int[] from) {
        if (from == null) return;
        for (int v : from) to.add(v);
    }

    private static int[] toArray(List<Integer> l) {
        int[] a = new int[l.size()];
        for (int i = 0; i < a.length; i++) a[i] = l.get(i);
        return a;
    }

    private static int count(int[] a) {
        int n = 0;
        for (int v : a) if (v > 0) n++;
        return n;
    }

    private void save() {
        List<String> lines = new ArrayList<>();
        lines.add("at|" + at);
        lines.add("potionMax|" + potionMax);
        lines.add("vault|" + join(vault));
        lines.add("potions|" + join(potions));
        lines.add("gifts|" + join(gifts));
        lines.add("spoils|" + join(spoils));
        try {
            if (file != null) Files.write(Paths.get(file), lines, StandardCharsets.UTF_8);
        } catch (Exception ignored) {
        }
    }

    /** Uses this file for the account's vault, loading what's saved in it. */
    synchronized void useFile(String path) {
        file = path;
        load();
        if (at > 0) { // the last vault seen before this version counts for the Collection too
            try {
                onRead.accept(new int[][]{vault.clone(), gifts.clone(), spoils.clone(), null});
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
        try {
            listener.changed();
        } catch (Exception ignored) {
        }
    }

    private void load() {
        try {
            for (String l : Files.readAllLines(Paths.get(file), StandardCharsets.UTF_8)) {
                String[] f = l.split("\\|", 2);
                if (f.length < 2) continue;
                switch (f[0]) {
                    case "at": at = Long.parseLong(f[1]); break;
                    case "potionMax": potionMax = Integer.parseInt(f[1]); break;
                    case "vault": vault = split(f[1]); break;
                    case "potions": potions = split(f[1]); break;
                    case "gifts": gifts = split(f[1]); break;
                    case "spoils": spoils = split(f[1]); break;
                    default:
                }
            }
        } catch (Exception ignored) {
        }
    }

    private static String join(int[] a) {
        StringBuilder sb = new StringBuilder();
        for (int v : a) {
            if (sb.length() > 0) sb.append(',');
            sb.append(v);
        }
        return sb.toString();
    }

    private static int[] split(String s) {
        if (s.trim().isEmpty()) return new int[0];
        return Arrays.stream(s.split(",")).mapToInt(x -> Integer.parseInt(x.trim())).toArray();
    }
}
