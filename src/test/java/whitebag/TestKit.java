package whitebag;

import packets.data.ObjectData;
import packets.data.ObjectStatusData;
import packets.data.StatData;
import packets.data.WorldPosData;
import packets.incoming.CreateSuccessPacket;
import packets.incoming.MapInfoPacket;
import packets.incoming.NewTickPacket;
import packets.incoming.UpdatePacket;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.EnumSet;
import java.util.List;
import java.util.Set;

/** Helpers for the tests: fake game messages, a stand-in for the app, and pass/fail checks. No game files needed. */
final class TestKit {
    private TestKit() {
    }

    static int failures;

    static void expect(boolean ok, String what) {
        System.out.println((ok ? "  ok    " : "  FAIL  ") + what);
        if (!ok) failures++;
    }

    static void expectEq(Object want, Object got, String what) {
        expect(want == null ? got == null : want.equals(got), what + " (want " + want + ", got " + got + ")");
    }

    /** A stand-in for the app: records diary lines and contest upgrades; everything else does nothing. */
    static final class Host {
        final List<String> diary = new ArrayList<>();
        final List<String> upgrades = new ArrayList<>();
        /** How long each bag takes to handle (a slow screenshot), in ms. */
        long bagMs;
        final Account.Host proxy = (Account.Host) java.lang.reflect.Proxy.newProxyInstance(Account.class.getClassLoader(),
                new Class[]{Account.Host.class}, (p, m, args) -> {
                    switch (m.getName()) {
                        case "log": synchronized (diary) { diary.add((String) args[0]); } break;
                        case "contestUpgrade": UpgradeWatch.Upgrade u = (UpgradeWatch.Upgrade) args[1]; upgrades.add(u.from + "->" + u.to); break;
                        case "bag": if (bagMs > 0) Thread.sleep(bagMs); break;
                        default: break;
                    }
                    Class<?> r = m.getReturnType();
                    return r == boolean.class ? false : r == int.class ? 0 : r == long.class ? 0L
                            : r == Set.class ? EnumSet.allOf(BagType.class) : r == String.class ? "" : null;
                });
    }

    static MapInfoPacket map(String name) {
        MapInfoPacket m = new MapInfoPacket();
        m.name = name;
        m.displayName = name;
        return m;
    }

    static CreateSuccessPacket me(int objectId) {
        CreateSuccessPacket c = new CreateSuccessPacket();
        c.objectId = objectId;
        c.charId = 1;
        return c;
    }

    /** Your own character appearing, with its account id and name. */
    static UpdatePacket self(int objectId, String account, String name) {
        StatData acc = new StatData();
        acc.statTypeNum = 38;
        acc.stringStatValue = account;
        StatData nm = new StatData();
        nm.statTypeNum = 31;
        nm.stringStatValue = name;
        return object(objectId, 0x0310, acc, nm);
    }

    /** A loot bag appearing with these items. */
    static UpdatePacket bag(int objectId, int bagType, int... items) {
        StatData[] st = new StatData[items.length];
        for (int k = 0; k < items.length; k++) {
            st[k] = new StatData();
            st[k].statTypeNum = 8 + k;
            st[k].statValue = items[k];
        }
        return object(objectId, bagType, st);
    }

    static UpdatePacket object(int objectId, int type, StatData... stats) {
        UpdatePacket u = new UpdatePacket();
        ObjectData o = new ObjectData();
        o.objectType = type;
        o.status = new ObjectStatusData();
        o.status.objectId = objectId;
        o.status.pos = new WorldPosData();
        o.status.stats = stats;
        u.newObjects = new ObjectData[]{o};
        return u;
    }

    static NewTickPacket tick(int id, long serverMs, int objectId, StatData... mine) {
        NewTickPacket t = new NewTickPacket();
        t.tickId = id;
        t.serverRealTimeMS = serverMs;
        ObjectStatusData s = new ObjectStatusData();
        s.objectId = objectId;
        s.stats = mine;
        t.status = new ObjectStatusData[]{s};
        return t;
    }

    // ---------------------------------------------------------------- item rarity data (enchantment slots)

    /** One slot's rarity data: enchantment ids, -1 an empty unlocked slot, -3 a locked one. */
    static String enchants(int... ids) {
        byte[] b = new byte[3 + ids.length * 2];
        b[1] = 2;
        b[2] = 4;
        for (int i = 0; i < ids.length; i++) {
            b[3 + 2 * i] = (byte) ids[i];
            b[4 + 2 * i] = (byte) (ids[i] >> 8);
        }
        return Base64.getUrlEncoder().encodeToString(b);
    }

    static final String NONE = enchants(-3, -3, -3, -3), UNCOMMON = enchants(0x111, -3, -3, -3),
            UNCOMMON_EMPTY2 = enchants(0x111, -1, -3, -3), RARE = enchants(0x111, 0x5b1, -3, -3), RARE_OTHER = enchants(0x222, 0x333, -3, -3);

    static StatData slot(int s, int item) {
        StatData d = new StatData();
        d.statTypeNum = 8 + s;
        d.statValue = item;
        return d;
    }

    /** The rarity data for every slot: the given ones first, the rest plain. */
    static StatData rarity(String... first) {
        String[] r = new String[12];
        Arrays.fill(r, NONE);
        System.arraycopy(first, 0, r, 0, first.length);
        StatData d = new StatData();
        d.statTypeNum = 80;
        d.stringStatValue = String.join(",", r);
        return d;
    }
}
