package packets.packetcapture.sniff.assembly;

import java.util.concurrent.atomic.AtomicInteger;

/** Regression tests for the TCP stream backlog guard. */
public final class TcpStreamErrorHandlerTest {
    private TcpStreamErrorHandlerTest() {}

    public static void run() {
        TcpStreamErrorHandler handler = TcpStreamErrorHandler.INSTANCE;
        AtomicInteger resets = new AtomicInteger();
        AtomicInteger stops = new AtomicInteger();
        handler.setErrorStopHandler(stops::incrementAndGet);

        TcpStreamBuilder builder = new TcpStreamBuilder(resets::incrementAndGet, (data, address) -> {});
        builder.startAt(1);
        // A large contiguous batch is not a packet-loss event and must be left for the stream builder to drain.
        for (long seq = 1; seq <= 100; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        if (stops.get() != 0 || builder.packetMap.size() != 100) {
            throw new AssertionError("contiguous backlog must not stop the sniffer");
        }

        // A 100-segment backlog with the expected sequence missing is the actual recovery-limit case.
        builder.packetMap.clear();
        for (long seq = 2; seq <= 101; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        if (stops.get() != 1 || resets.get() != 1 || !builder.packetMap.isEmpty()) {
            throw new AssertionError("a 100-segment gap must stop once and reset the affected stream");
        }

        handler.setErrorStopHandler(null);
    }
}
