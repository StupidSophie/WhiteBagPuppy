import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import packets.Packet;
import packets.PacketType;
import packets.data.*;
import packets.incoming.*;
import packets.reader.BufferReader;
import packets.packetcapture.encryption.RC4;
import packets.packetcapture.encryption.RotMGRC4Keys;

/**
 * White Bag Puppy's Java parser as the reference for the Rust port: reads "kind hex" lines and prints each packet
 * the way rust/wbp-proto/tests/java_parity.rs prints it. With "keystream", prints the first bytes of both ciphers.
 * Run: java -cp WhiteBagPuppy.jar:. Parity <file>
 */
public class Parity {
    static String hex(byte[] b) {
        StringBuilder s = new StringBuilder();
        for (byte x : b) s.append(String.format("%02x", x & 0xff));
        return s.toString();
    }

    static String str(String s) {
        return s == null ? "-" : "s" + hex(s.getBytes(StandardCharsets.UTF_8));
    }

    static String f(float v) {
        return Integer.toString(Float.floatToRawIntBits(v));
    }

    static String pos(WorldPosData p) {
        return f(p.x) + "," + f(p.y);
    }

    static String status(ObjectStatusData o) {
        StringBuilder s = new StringBuilder("{" + o.objectId + " " + pos(o.pos) + " [");
        for (StatData d : o.stats) {
            s.append(d.statTypeNum).append(':')
                    .append(d.stringStatValue != null ? str(d.stringStatValue) : Integer.toString(d.statValue))
                    .append(':').append(d.statValueTwo).append(' ');
        }
        return s.append("]}").toString();
    }

    static String show(Packet p) {
        if (p instanceof UpdatePacket) {
            UpdatePacket u = (UpdatePacket) p;
            StringBuilder s = new StringBuilder("UPDATE " + pos(u.pos) + " " + u.levelType + " tiles[");
            for (GroundTileData t : u.tiles) s.append(t.x).append(',').append(t.y).append(',').append(t.type).append(' ');
            s.append("] objs[");
            for (ObjectData o : u.newObjects) s.append(o.objectType).append(status(o.status)).append(' ');
            s.append("] drops").append(Arrays.toString(u.drops));
            return s.toString();
        }
        if (p instanceof NewTickPacket) {
            NewTickPacket t = (NewTickPacket) p;
            StringBuilder s = new StringBuilder("NEWTICK " + t.tickId + " " + t.tickTime + " " + t.serverRealTimeMS + " " + t.serverLastTimeRTTMS + " [");
            for (ObjectStatusData o : t.status) s.append(status(o)).append(' ');
            return s.append(']').toString();
        }
        if (p instanceof MapInfoPacket) {
            MapInfoPacket m = (MapInfoPacket) p;
            return "MAPINFO " + m.width + " " + m.height + " " + str(m.name) + " " + str(m.displayName) + " " + str(m.realmName) + " "
                    + m.seed + " " + m.background + " " + f(m.difficulty) + " " + m.allowPlayerTeleport + " " + m.noSave + " "
                    + m.showDisplays + " " + m.maxPlayerCount + " " + m.gameOpenedTime + " " + str(m.versionNumber) + " "
                    + m.unknown1 + " " + m.viewDistance + " " + m.unknown2 + " " + m.unknownInt + " mods " + str(m.dungeonModifiers) + " "
                    + str(m.dungeonModifiers2) + " " + str(m.dungeonModifiers3) + " " + str(m.dungeonModifiers4) + " grade "
                    + str(m.dungeonGrade) + " " + m.bgColor + " " + m.maxRealmScore + " " + m.currentRealmScore;
        }
        if (p instanceof CreateSuccessPacket) {
            CreateSuccessPacket c = (CreateSuccessPacket) p;
            return "CREATE_SUCCESS " + c.objectId + " " + c.charId + " " + str(c.str);
        }
        return "OTHER";
    }

    public static void main(String[] a) throws Exception {
        if (a[0].equals("keystream")) {
            for (String key : new String[]{RotMGRC4Keys.INCOMING_STRING, RotMGRC4Keys.OUTGOING_STRING}) {
                RC4 c = new RC4(key);
                byte[] ks = new byte[Integer.parseInt(a[1])];
                c.decrypt(ks);
                System.out.println(hex(ks));
            }
            return;
        }
        for (String line : Files.readAllLines(Paths.get(a[0]))) {
            if (line.isEmpty()) continue;
            String[] parts = line.split(" ");
            int kind = Integer.parseInt(parts[0]);
            byte[] data = new byte[parts.length > 1 ? parts[1].length() / 2 : 0];
            for (int k = 0; k < data.length; k++) data[k] = (byte) Integer.parseInt(parts[1].substring(2 * k, 2 * k + 2), 16);
            try {
                Packet p = PacketType.getPacket(kind).factory();
                BufferReader r = new BufferReader(ByteBuffer.wrap(data));
                p.deserialize(r);
                System.out.println(show(p) + " used " + r.getIndex() + "/" + data.length);
            } catch (Throwable e) {
                System.out.println("ERROR");
            }
        }
    }
}
