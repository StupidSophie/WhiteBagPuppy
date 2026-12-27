package whitebag;

import packets.Packet;
import packets.PacketType;
import packets.incoming.VaultContentPacket;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * What's in your vault, potion storage and gift chest. The game sends this when you enter your vault; the last copy
 * is kept in vault-account.txt next to the jar so the Vault page still shows it later. Seasonal characters have a vault
 * of their own, so there are two copies: regular and seasonal (2.31 and newer; an older file's copy counts as regular).
 */
final class VaultStore {
    interface Listener {
        void changed();
    }

    /** One vault as last seen. */
    static final class Copy {
        int[] vault = new int[0], potions = new int[0], gifts = new int[0], spoils = new int[0];
        int potionMax = -1;
        long at = 0;

        Copy snapshot() {
            Copy c = new Copy();
            c.vault = vault.clone();
            c.potions = potions.clone();
            c.gifts = gifts.clone();
            c.spoils = spoils.clone();
            c.potionMax = potionMax;
            c.at = at;
            return c;
        }
    }

    private final Listener listener;
    private final java.util.function.Consumer<String> log;
    /** The game sends the vault in several pieces; these collect them until the last one arrives (like Puppy). */
    private final List<Integer> inVault = new ArrayList<>(), inPotions = new ArrayList<>(), inGifts = new ArrayList<>(), inSpoils = new ArrayList<>();
    private boolean collecting = false;
    private int pieces = 0, collectingMax = -1;
    private Copy regular = new Copy(), seasonal = new Copy();
    /** vault-<account>.txt once the account is known (see useFile). */
    private volatile String file;
    /** Called with {vault, gifts, seasonal spoils} once a whole vault has been read, and with what was saved when it loads (for the Collection). */
    volatile java.util.function.Consumer<int[][]> onRead = v -> { };
    /** True while you're on a seasonal character (whose vault this is, then). */
    volatile java.util.function.BooleanSupplier seasonalNow = () -> false;

    VaultStore(Listener listener, java.util.function.Consumer<String> log) {
        this.listener = listener;
        this.log = log;
    }

    void register(Bus bus) {
        bus.register(PacketType.VAULT_UPDATE, this::onVault);
    }

    /** The regular or the seasonal vault as last seen (a copy). */
    synchronized Copy copy(boolean seasonalVault) {
        return (seasonalVault ? seasonal : regular).snapshot();
    }

    // the regular vault (what older code and the DPS calculator use)
    synchronized int[] vault() { return regular.vault.clone(); }
    synchronized int[] potions() { return regular.potions.clone(); }
    synchronized int[] gifts() { return regular.gifts.clone(); }
    synchronized int[] spoils() { return regular.spoils.clone(); }
    synchronized int potionMax() { return regular.potionMax; }

    /** When either vault was last seen (0 if never). */
    synchronized long updatedAt() { return Math.max(regular.at, seasonal.at); }

    private void onVault(Packet packet) {
        VaultContentPacket p = (VaultContentPacket) packet;
        boolean done, wasSeasonal = false;
        Copy into = null;
        synchronized (this) {
            if (!collecting) { // first piece of a new vault visit
                inVault.clear();
                inPotions.clear();
                inGifts.clear();
                inSpoils.clear();
                pieces = 0;
                collectingMax = -1;
            }
            add(inVault, p.vaultContents);
            add(inPotions, p.potionContents);
            add(inGifts, p.giftContents);
            add(inSpoils, p.seasonalSpoilContent);
            pieces++;
            if (p.currentPotionMax > 0) collectingMax = p.currentPotionMax;
            collecting = !p.lastVaultPacket;
            done = p.lastVaultPacket;
            if (done) {
                boolean s;
                try {
                    s = seasonalNow.getAsBoolean();
                } catch (RuntimeException e) {
                    s = false;
                }
                into = new Copy();
                into.vault = toArray(inVault);
                into.potions = toArray(inPotions);
                into.gifts = toArray(inGifts);
                into.spoils = toArray(inSpoils);
                into.potionMax = collectingMax > 0 ? collectingMax : (s ? seasonal : regular).potionMax;
                Copy previous = s ? seasonal : regular;
                // 2.34.75: an update while you're in the vault can leave a chest out (no slots at all, not even empty
                // ones): that chest didn't change, so keep what it held. A chest that really is empty still has slots.
                if (previous.at > 0) {
                    if (into.vault.length == 0) into.vault = previous.vault.clone();
                    if (into.potions.length == 0) into.potions = previous.potions.clone();
                    if (into.gifts.length == 0) into.gifts = previous.gifts.clone();
                    if (into.spoils.length == 0) into.spoils = previous.spoils.clone();
                }
                // The server can repeat the completed vault packet batch several times.
                // Only publish a new snapshot when its contents actually changed.
                boolean changed = previous.at == 0
                        || !Arrays.equals(previous.vault, into.vault)
                        || !Arrays.equals(previous.potions, into.potions)
                        || !Arrays.equals(previous.gifts, into.gifts)
                        || !Arrays.equals(previous.spoils, into.spoils)
                        || previous.potionMax != into.potionMax;
                if (changed) {
                    into.at = System.currentTimeMillis();
                    if (s) seasonal = into;
                    else regular = into;
                    wasSeasonal = s;
                    save();
                } else {
                    into = null;
                }
            }
        }
        if (!done || into == null) return;
        try {
            onRead.accept(new int[][]{into.vault.clone(), into.gifts.clone(), into.spoils.clone()});
        } catch (Exception e) {
            e.printStackTrace();
        }
        if (log != null) {
            int items = count(into.vault) + count(into.potions) + count(into.gifts) + count(into.spoils);
            log.accept("*sniff sniff* read your " + (wasSeasonal ? "seasonal " : "") + "vault: " + count(into.vault) + " in the vault, "
                    + count(into.gifts) + " in the gift chest, " + count(into.spoils) + " in the seasonal spoils"
                    + " (" + items + " items in all). It's on Me > Vault!");
        }
        try {
            listener.changed();
        } catch (Exception e) {
            e.printStackTrace();
        }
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

    static int count(int[] a) {
        int n = 0;
        for (int v : a) if (v > 0) n++;
        return n;
    }

    private void save() {
        List<String> lines = new ArrayList<>();
        for (int k = 0; k < 2; k++) {
            Copy c = k == 0 ? regular : seasonal;
            String pre = k == 0 ? "" : "seasonal.";
            if (k == 1 && c.at == 0) break;
            lines.add(pre + "at|" + c.at);
            lines.add(pre + "potionMax|" + c.potionMax);
            lines.add(pre + "vault|" + join(c.vault));
            lines.add(pre + "potions|" + join(c.potions));
            lines.add(pre + "gifts|" + join(c.gifts));
            lines.add(pre + "spoils|" + join(c.spoils));
        }
        try {
            if (file != null) Files.write(Paths.get(file), lines, StandardCharsets.UTF_8);
        } catch (Exception ignored) {
        }
    }

    /** Uses this file for the account's vault, loading what's saved in it. */
    synchronized void useFile(String path) {
        file = path;
        load();
        if (regular.at > 0) { // the last vault seen before this version counts for the Collection too
            try {
                onRead.accept(new int[][]{regular.vault.clone(), regular.gifts.clone(), regular.spoils.clone(), null});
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
                Copy c = f[0].startsWith("seasonal.") ? seasonal : regular;
                switch (f[0].replaceFirst("^seasonal\\.", "")) {
                    case "at": c.at = Long.parseLong(f[1]); break;
                    case "potionMax": c.potionMax = Integer.parseInt(f[1]); break;
                    case "vault": c.vault = split(f[1]); break;
                    case "potions": c.potions = split(f[1]); break;
                    case "gifts": c.gifts = split(f[1]); break;
                    case "spoils": c.spoils = split(f[1]); break;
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
