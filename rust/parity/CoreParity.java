package whitebag;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The pup's own game logic as the reference for rust/wbp-core: reads inputs written by wbp-core/tests/java_parity.rs
 * and prints what the Java makes of them, one line each.
 *
 *   enchant <file>   each line a slot's rarity entry (hex of its UTF-8): Enchant.of, Enchant.slots, unlockedSlots
 *   names <file>     each line "name display" (hex): BagTracker.cleanName, DpsTracker.cleanName, DeathNotice.clean
 *   deaths <file>    each line a PlayerDeath notification's message (hex): DeathNotice.of
 *   upgrades <file>  a script for UpgradeWatch: "C id", "F", "D now", "U now stat:value ..." (text values as s+hex)
 *   procs <file>     a script for ProcWatch (2.34.50), through its Bus: "I id name(hex) cooldown" (an item),
 *                    "K character(hex)|-", "C objectId", "M" (a new area), "U now id stat:value ...", "T now id|- stat:value
 *                    ...", "R now" (the rows); each prints the sounds it set off, or the rows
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

    // ---------------------------------------------------------------------------------------------- procs (2.34.50)
    static final Map<Integer, String> procNames = new HashMap<>();
    static final Map<Integer, Integer> procCooldowns = new HashMap<>();
    static String procCharacter = null;
    static long procNow = 0;
    static final List<String> procSaid = new ArrayList<>();
    static ProcWatch procs;
    static Bus procBus;

    static packets.data.StatData[] procStats(String[] p, int from) {
        packets.data.StatData[] st = new packets.data.StatData[p.length - from];
        for (int k = from; k < p.length; k++) {
            String[] kv = p[k].split(":", 2);
            st[k - from] = new packets.data.StatData();
            st[k - from].statTypeNum = Integer.parseInt(kv[0]);
            st[k - from].statType = packets.data.enums.StatType.byOrdinal(st[k - from].statTypeNum);
            st[k - from].statValue = Integer.parseInt(kv[1]);
        }
        return st;
    }

    static String procLine(String line) {
        if (procs == null) {
            ProcWatch.clock = () -> procNow;
            ProcWatch.store = new ProcWatch.MemoryStore();
            ProcWatch.onProc = f -> procSaid.add("P:" + f.name());
            ProcWatch.onReady = f -> procSaid.add("R:" + f.name());
            procs = new ProcWatch(() -> procCharacter);
            procs.names = id -> procNames.getOrDefault(id, "");
            procs.cooldowns = (id, f) -> procCooldowns.getOrDefault(id, f.fallbackSeconds);
            procBus = new Bus();
            procs.register(procBus);
        }
        procSaid.clear();
        String[] p = line.split(" ");
        switch (p[0]) {
            case "I":
                procNames.put(Integer.parseInt(p[1]), unhex(p[2]));
                if (Integer.parseInt(p[3]) > 0) procCooldowns.put(Integer.parseInt(p[1]), Integer.parseInt(p[3]));
                return "";
            case "K":
                procCharacter = p[1].equals("-") ? null : unhex(p[1]);
                return "";
            case "C": {
                packets.incoming.CreateSuccessPacket c = new packets.incoming.CreateSuccessPacket();
                c.objectId = Integer.parseInt(p[1]);
                procBus.emit(c);
                break;
            }
            case "M":
                procBus.emit(new packets.incoming.MapInfoPacket());
                break;
            case "X":   // 2.34.70: you used an item
                procNow = Long.parseLong(p[1]);
                procs.used(Integer.parseInt(p[2]));
                break;
            case "U": {
                procNow = Long.parseLong(p[1]);
                packets.incoming.UpdatePacket u = new packets.incoming.UpdatePacket();
                packets.data.ObjectData o = new packets.data.ObjectData();
                o.status = new packets.data.ObjectStatusData();
                o.status.objectId = Integer.parseInt(p[2]);
                o.status.stats = procStats(p, 3);
                u.newObjects = new packets.data.ObjectData[]{o};
                procBus.emit(u);
                break;
            }
            case "T": {
                procNow = Long.parseLong(p[1]);
                packets.incoming.NewTickPacket t = new packets.incoming.NewTickPacket();
                if (p[2].equals("-")) {
                    t.status = new packets.data.ObjectStatusData[0];
                } else {
                    packets.data.ObjectStatusData o = new packets.data.ObjectStatusData();
                    o.objectId = Integer.parseInt(p[2]);
                    o.stats = procStats(p, 3);
                    t.status = new packets.data.ObjectStatusData[]{o};
                }
                procBus.emit(t);
                break;
            }
            case "R": {
                long now = Long.parseLong(p[1]);
                StringBuilder b = new StringBuilder("seen=" + procs.lastSeen() + " live=" + ProcWatch.live(procs.lastSeen(), now));
                for (ProcWatch.Row r : procs.rows())
                    b.append(" | ").append(r.itemId).append(',').append(r.family.name()).append(',').append(hex(r.name))
                        .append(',').append(r.procAt).append(',').append(r.until).append(',').append(r.totalMs)
                        .append(',').append(r.leftMs(now)).append(',').append(r.ready(now))
                        .append(',').append(String.format(Locale.ROOT, "%.6f", r.leftFraction(now)))
                        .append(',').append(ProcOverlay.clock(r.leftMs(now))).append(',').append(ProcOverlay.shortClock(r.leftMs(now)))
                        .append(',').append(hex(ProcOverlay.ago(now - r.procAt)));
                return b.toString();
            }
            default:
                return "?";
        }
        return String.join(" ", procSaid);
    }

    static String one(String cmd, String line, UpgradeWatch w) {
        switch (cmd) {
            case "procs":
                return procLine(line);
            case "enchant": {
                String e = unhex(line);
                Enchant.Code c = Enchant.read(e);
                String code = c == null ? "null" : (c.grade == 0 ? '-' : c.grade) + " " + c.keyMods;
                return Enchant.of(e).name() + " " + Enchant.slots(e) + " " + Enchant.unlockedSlots(e) + " " + code;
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
