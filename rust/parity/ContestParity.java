package whitebag;

import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Properties;

/**
 * The pup's UPE contest as the reference for rust/wbp-upe: runs a script of steps (written by wbp-upe/tests/
 * java_parity.rs) on Contest and prints one line per step. Run in a folder whose assets/xml holds the UPE fixture.
 * Timestamps in the run file are shown as T and the header's date as D, so both sides compare exactly.
 */
public class ContestParity {
    static String unhex(String h) {
        if (h.equals("-")) return null;
        byte[] b = new byte[h.length() / 2];
        for (int i = 0; i < b.length; i++) b[i] = (byte) Integer.parseInt(h.substring(2 * i, 2 * i + 2), 16);
        return new String(b, StandardCharsets.UTF_8);
    }

    static String hex(String s) {
        if (s == null) return "-";
        StringBuilder out = new StringBuilder();
        for (byte x : s.getBytes(StandardCharsets.UTF_8)) out.append(String.format("%02x", x & 0xff));
        return out.toString();
    }

    static final String FILE = "upe-contest.txt";
    static Properties props = new Properties();
    static Contest c;
    static List<Contest.Score> lastScores = new ArrayList<>();
    static BagDrop lastDrop;

    public static void main(String[] a) throws Exception {
        Method m = assets.AssetExtractor.class.getDeclaredMethod("extractAssetsFromXML");
        m.setAccessible(true);
        m.invoke(null);
        assets.IdToAsset.reloadAssets();
        ItemXml.ids();
        Files.deleteIfExists(Paths.get(FILE));
        StringBuilder out = new StringBuilder();
        for (String line : Files.readAllLines(Paths.get(a[0]))) {
            String r;
            try {
                r = step(line.split(" ", -1));
            } catch (Throwable e) {
                r = "THROWS " + e;
            }
            out.append(r).append('\n');
        }
        System.out.print(out);
        System.out.flush();
        System.exit(0);
    }

    static ItemInfo item(String spec) {
        String[] f = spec.split(":");
        return ItemInfo.of(Integer.parseInt(f[0])).withEnchant(Enchant.valueOf(f[1]));
    }

    static String step(String[] p) throws Exception {
        switch (p[0]) {
            case "prop":
                if (p[2].equals("-")) props.remove(p[1]);
                else props.setProperty(p[1], unhex(p[2]));
                return "";
            case "new":
                c = new Contest(props, FILE);
                return "";
            case "fixes": {
                int a = c.loadFix(), b = c.loadReskinFix();
                return a + " " + b + " " + c.total();
            }
            case "pick":
                c.pick(unhex(p[1]), Integer.parseInt(p[2]), unhex(p[3]), unhex(p[4]));
                return c.who();
            case "score": {
                BagDrop d = new BagDrop(Integer.parseInt(p[3]), BagType.byObjectType(Integer.parseInt(p[2])), unhex(p[1]), "");
                String[] items = p[6].isEmpty() ? new String[0] : p[6].split(",");
                // the first 8 in the bag's slots (as the game sends a bag), the rest from an overflow bag
                d.applyStats(PostParity.stats(slotSpecs(items, 0, Math.min(8, items.length))));
                if (items.length > 8) {
                    BagDrop over = new BagDrop(Integer.parseInt(p[3]) + 1, d.type, "", "");
                    over.applyStats(PostParity.stats(slotSpecs(items, 8, items.length)));
                    d.absorb(over);
                }
                lastDrop = d;
                lastScores = c.score(d, unhex(p[4]), Integer.parseInt(p[5]));
                StringBuilder s = new StringBuilder();
                for (Contest.Score x : lastScores) {
                    if (s.length() > 0) s.append(';');
                    s.append(x.kind).append(',').append(x.tier).append(',').append(x.base).append(',').append(x.bonus).append(',')
                            .append(hex(x.bonusWhy)).append(',').append(x.points).append(',').append(x.place).append(',').append(hex(x.placeWhy))
                            .append(',').append(x.extra).append(',').append(x.mod).append(',').append(hex(x.modName)).append(',').append(x.shiny)
                            .append(',').append(hex(x.upWhy)).append(',').append(hex(x.line()));
                }
                return s.toString();
            }
            case "add":
                c.add(lastScores, lastDrop);
                return c.total() + " " + c.items() + " " + hex(c.last);
            case "counted":
                return String.valueOf(c.alreadyCounted(lastDrop));
            case "craft":
                return hex(c.craft(item(p[1]), Integer.parseInt(p[2]), p[3].equals("1"), item(p[1]).enchant)) + " " + c.total() + " " + c.items();
            case "upgrade":
                return hex(c.upgrade(item(p[1] + ":NONE"), Integer.parseInt(p[2]), Enchant.valueOf(p[3]))) + " " + c.total();
            case "died":
                c.died(unhex(p[1]));
                return "";
            case "note":
                return hex(c.bagNote(Integer.parseInt(p[1])));
            case "summary":
                return hex(c.summaryJson(p[1].equals("1"), p[2].equals("1")));
            case "zero": {
                BagDrop d = new BagDrop(1, BagType.WHITE, "", "");
                String[] items = p[1].split(",");
                d.applyStats(PostParity.stats(slotSpecs(items, 0, Math.min(8, items.length))));
                return hex(Contest.blueprintLines(Contest.blueprints(d))) + " " + hex(Contest.chestLines(Contest.chests(d))) + " "
                        + hex(Contest.shardLines(Contest.shards(d, -1)));
            }
            case "info": {
                ItemInfo it = item(p[1]);
                return Contest.counts(it) + " " + hex(Contest.scoreKey(it)) + " " + Contest.tier(it.id) + " " + Contest.gameTier(it.id) + " "
                        + Contest.canEquip(Integer.parseInt(p[2]), it.id) + " " + Contest.tieredReskin(it);
            }
            case "raw":
                Files.write(Paths.get(FILE), Collections.singletonList(unhex(p[1])), StandardCharsets.UTF_8,
                        java.nio.file.StandardOpenOption.CREATE, java.nio.file.StandardOpenOption.APPEND);
                return "";
            case "file": {
                List<String> lines = new ArrayList<>();
                if (Files.exists(Paths.get(FILE))) for (String l : Files.readAllLines(Paths.get(FILE), StandardCharsets.UTF_8)) lines.add(normal(l));
                Collections.sort(lines);
                return hex(String.join("\n", lines));
            }
            case "props":
                return c.total() + " " + c.items() + " " + c.charId() + " " + hex(props.getProperty("contest.diedTo")) + " " + hex(c.last);
            default:
                return "?";
        }
    }

    /** "id:ENCHANT" items as "id:entryhex" for PostParity.stats (an entry giving that rarity). */
    static String[] slotSpecs(String[] items, int from, int to) {
        String[] out = new String[to - from];
        for (int k = from; k < to; k++) {
            String[] f = items[k].split(":");
            out[k - from] = f[0] + ":" + hex(entry(Enchant.valueOf(f[1])));
        }
        return out;
    }

    static String entry(Enchant e) {
        int n = e.ordinal();
        byte[] b = new byte[3 + 8];
        b[1] = 2;
        b[2] = 4;
        for (int k = 0; k < 4; k++) {
            int id = k < n ? 0x100 + k : -3;
            b[3 + 2 * k] = (byte) id;
            b[4 + 2 * k] = (byte) (id >> 8);
        }
        return n == 0 ? "" : java.util.Base64.getUrlEncoder().encodeToString(b);
    }

    static String normal(String l) {
        return l.replaceAll("^\\d+\\|", "T|").replaceAll("#\\d{9,}\\|", "#T|").replaceAll(" started .* ==$", " started D ==");
    }
}
