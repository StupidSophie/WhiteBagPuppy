package whitebag;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.List;

/**
 * The pup's own game logic as the reference for rust/wbp-core: reads inputs written by wbp-core/tests/java_parity.rs
 * and prints what the Java makes of them, one line each.
 *
 *   enchant <file>   each line a slot's rarity entry (hex of its UTF-8): Enchant.of, Enchant.slots, unlockedSlots
 *   names <file>     each line "name display" (hex): BagTracker.cleanName, DpsTracker.cleanName, DeathNotice.clean
 *   deaths <file>    each line a PlayerDeath notification's message (hex): DeathNotice.of
 *   upgrades <file>  a script for UpgradeWatch: "C id", "F", "D now", "U now stat:value ..." (text values as s+hex)
 *
 * Run: java -cp WhiteBagPuppy.jar:. whitebag.CoreParity <command> <file>
 */
public class CoreParity {
    static String unhex(String h) {
        byte[] b = new byte[h.length() / 2];
        for (int i = 0; i < b.length; i++) b[i] = (byte) Integer.parseInt(h.substring(2 * i, 2 * i + 2), 16);
        return new String(b, StandardCharsets.UTF_8);
    }

    static String hex(String s) {
        if (s == null) return "-";
        StringBuilder out = new StringBuilder("s");
        for (byte x : s.getBytes(StandardCharsets.UTF_8)) out.append(String.format("%02x", x & 0xff));
        return out.toString();
    }

    public static void main(String[] a) throws Exception {
        List<String> lines = Files.readAllLines(Paths.get(a[1]));
        StringBuilder out = new StringBuilder();
        UpgradeWatch w = new UpgradeWatch();
        for (String line : lines) {
            String r;
            try {
                r = one(a[0], line, w);
            } catch (Throwable e) {
                r = "THROWS";
            }
            out.append(r).append('\n');
        }
        System.out.print(out);
        System.out.flush();
        System.exit(0);
    }

    static String one(String cmd, String line, UpgradeWatch w) {
        switch (cmd) {
            case "enchant": {
                String e = unhex(line);
                return Enchant.of(e).name() + " " + Enchant.slots(e) + " " + Enchant.unlockedSlots(e);
            }
            case "names": {
                String[] p = line.split(" ", -1);
                String n = unhex(p[0]), d = unhex(p[1]);
                String dead;
                try {
                    dead = hex(DeathNotice.clean(n));
                } catch (Throwable e) {
                    dead = "THROWS";
                }
                return hex(BagTracker.cleanName(n, d)) + " " + hex(DpsTracker.cleanName(n)) + " " + dead;
            }
            case "deaths": {
                packets.incoming.NotificationPacket p = new packets.incoming.NotificationPacket();
                p.effect = packets.data.enums.NotificationEffectType.PlayerDeath;
                p.message = unhex(line);
                p.pictureType = 0x723;
                DeathNotice d;
                try {
                    d = DeathNotice.of(p);
                } catch (RuntimeException e) {
                    d = null; // a level too big for an int: the pup's packet handler drops the notice
                }
                return d == null ? "null" : hex(d.name) + " " + d.level + " " + hex(d.killer) + " " + d.grave;
            }
            default: {
                String[] p = line.split(" ");
                switch (p[0]) {
                    case "C": w.character(Integer.parseInt(p[1])); return "";
                    case "F": w.forget(); return "";
                    case "D": return show(w.due(Long.parseLong(p[1])));
                    default: {
                        packets.data.StatData[] st = new packets.data.StatData[p.length - 2];
                        for (int k = 2; k < p.length; k++) {
                            String[] kv = p[k].split(":", 2);
                            st[k - 2] = new packets.data.StatData();
                            st[k - 2].statTypeNum = Integer.parseInt(kv[0]);
                            if (kv[1].startsWith("s")) st[k - 2].stringStatValue = unhex(kv[1].substring(1));
                            else st[k - 2].statValue = Integer.parseInt(kv[1]);
                        }
                        return show(w.update(st, Long.parseLong(p[1])));
                    }
                }
            }
        }
    }

    static String show(List<UpgradeWatch.Upgrade> ups) {
        StringBuilder s = new StringBuilder("[");
        for (UpgradeWatch.Upgrade u : ups) {
            if (s.length() > 1) s.append(' ');
            s.append(u.item).append(',').append(u.slot).append(',').append(u.from.name()).append(',').append(u.to.name());
        }
        return s.append(']').toString();
    }
}
