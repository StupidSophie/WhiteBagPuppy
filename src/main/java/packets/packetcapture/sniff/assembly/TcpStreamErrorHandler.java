package packets.packetcapture.sniff.assembly;

import packets.packetcapture.sniff.netpackets.RawPacket;
import packets.packetcapture.sniff.netpackets.TcpPacket;

import java.util.Arrays;

/**
 * Handles gaps in the TCP stream. This source copy overrides the older version bundled in puppy-lib.jar.
 */
public class TcpStreamErrorHandler {
    public static final TcpStreamErrorHandler INSTANCE = new TcpStreamErrorHandler();
    private static final int LOG_AT = 96;
    private static final int STOP_AT = 100;
    private static final int SEARCH_LIMIT = 100000;
    private static final int LOG_SIZE = 500;

    private static int index;
    private static final RawPacket[] logList = new RawPacket[LOG_SIZE];
    private static PErrorMessage errorMessage;
    private static PErrorStop errorStop;

    /** A warning is emitted once for a continuous backlog episode, not once per captured packet. */
    private final java.util.Set<TcpStreamBuilder> warned =
            java.util.Collections.newSetFromMap(new java.util.WeakHashMap<>());

    public synchronized void logTCPPacket(RawPacket tcp) {
        logList[index] = tcp;
        index = (index + 1) % LOG_SIZE;
    }

    public void dumpData(String error) {
        errorMessage(error, error + "\n" + getRawPacketDump());
    }

    /**
     * Only treat a large buffer as a gap when the next expected sequence is actually absent.
     * The old handler logged whenever the map was large, even when the expected packet was present;
     * its >=100 stop branch was also unreachable because the >95 branch came first.
     */
    synchronized void errorChecker(TcpStreamBuilder builder) {
        int pending = builder.packetMap.size();
        if (pending < LOG_AT) {
            warned.remove(builder);
            return;
        }

        // A large but contiguous burst is healthy; let TcpStreamBuilder drain it.
        if (builder.packetMap.containsKey(builder.sequenseNumber)) {
            warned.remove(builder);
            return;
        }

        long expected = builder.sequenseNumber;
        long next = expected;
        int searched = 0;
        while (searched < SEARCH_LIMIT && !builder.packetMap.containsKey(next)) {
            next++;
            searched++;
        }
        if (searched == SEARCH_LIMIT || !builder.packetMap.containsKey(next)) {
            if (pending < STOP_AT) return;
            // The missing range is too large to scan safely. Drop this direction's
            // stale backlog rather than terminating the entire sniffer session.
            warned.remove(builder);
            builder.reset();
            errorMessage("TCP capture backlog discarded; continuing to sniff.", "TCP capture backlog discarded.");
            return;
        }

        builder.sequenseNumber = next;
        TcpPacket packet = builder.packetMap.get(next);
        String error = packet == null
                ? "Packets missing. seq:" + (next - expected) + " outgoing:unknown"
                : "Packets missing. id:" + (builder.idNumber - packet.getIp4Packet().getIdentification())
                    + " seq:" + (next - expected)
                    + " outgoing:" + (packet.getDstPort() == 2050);
        if (warned.add(builder) || pending >= STOP_AT) {
            errorMessage(error + (pending >= STOP_AT ? " (large backlog; continuing)" : ""), error);
        }
    }

    private void stop() {
        String error = "Error! Sniffer lost 100 packets from unknown reasons. Shutting down.";
        errorMessage(error, error + "\n" + getRawPacketDump());
        errorStop();
    }

    private synchronized String getRawPacketDump() {
        StringBuilder sb = new StringBuilder("Packet logger printing logs for possible error handling.\n");
        for (int i = 0; i < LOG_SIZE; i++) {
            int j = (index + i) % LOG_SIZE;
            RawPacket packet = logList[j];
            if (packet != null) sb.append(Arrays.toString(packet.getPayload())).append(' ').append(j).append('\n');
        }
        return sb.toString();
    }

    public void setErrorMessageHandler(PErrorMessage handler) { errorMessage = handler; }
    public void setErrorStopHandler(PErrorStop handler) { errorStop = handler; }

    public void errorMessage(String message, String dump) {
        PErrorMessage handler = errorMessage;
        if (handler != null) handler.errorLogs(message, dump);
    }

    public void errorStop() {
        PErrorStop handler = errorStop;
        if (handler != null) handler.errorStop();
    }
}
