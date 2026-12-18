package packets.packetcapture.sniff.assembly;

import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Deterministic packet-loss simulation. Synthetic sequence numbers are inserted into the
 * same pending-packet map used by TcpStreamBuilder, so no live network traffic is touched.
 */
public final class TcpStreamErrorHandlerTest {
    private TcpStreamErrorHandlerTest() {}

    public static void run() {
        TcpStreamErrorHandler handler = TcpStreamErrorHandler.INSTANCE;
        AtomicInteger resets = new AtomicInteger();
        AtomicInteger stops = new AtomicInteger();
        AtomicInteger warnings = new AtomicInteger();
        AtomicInteger recoveryWarnings = new AtomicInteger();
        AtomicReference<String> lastWarning = new AtomicReference<>();
        handler.setErrorStopHandler(stops::incrementAndGet);
        handler.setErrorMessageHandler((message, dump) -> {
            if (message.startsWith("TCP capture backlog discarded")) {
                recoveryWarnings.incrementAndGet();
            }
            if (message.startsWith("Packets missing.")) {
                warnings.incrementAndGet();
                lastWarning.set(message);
            }
        });

        TcpStreamBuilder builder = new TcpStreamBuilder(resets::incrementAndGet, (data, address) -> {});
        builder.startAt(1);

        // 1. A large but contiguous arrival burst is healthy.
        for (long seq = 1; seq <= 100; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        check(stops.get() == 0 && builder.packetMap.size() == 100, "contiguous traffic must not be treated as packet loss");

        // 2. One dropped segment: advance to the next available sequence and warn once.
        builder.packetMap.clear();
        builder.startAt(1);
        for (long seq = 2; seq <= 97; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        handler.errorChecker(builder);
        check(builder.sequenseNumber == 2, "one missing segment should advance to the next available sequence");
        check(warnings.get() == 1, "one continuous missing-packet episode should emit one warning");
        check(lastWarning.get().contains("seq:1"), "gap diagnostic should report the skipped sequence distance");

        // 3. Multiple holes in succession should advance without log flooding.
        builder.packetMap.clear();
        builder.startAt(1);
        handler.errorChecker(builder); // clear the previous episode after the buffer empties
        warnings.set(0);
        for (long seq = 2; seq <= 97; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        builder.packetMap.remove(3L);
        builder.sequenseNumber = 3;
        for (long seq = 4; seq <= 99; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        handler.errorChecker(builder);
        check(builder.sequenseNumber == 4, "successive missing segments should be skipped");
        check(warnings.get() == 1, "successive holes in one backlog episode must not flood the log");

        // 4. An unresolved backlog beyond the search window resets only this stream; the sniffer keeps running.
        builder.packetMap.clear();
        builder.startAt(1);
        handler.errorChecker(builder);
        for (long seq = 200002; seq <= 200101; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        check(stops.get() == 0 && resets.get() == 1 && builder.packetMap.isEmpty(), "a 100-segment unresolved gap must reset only the stream without stopping the sniffer");
        check(recoveryWarnings.get() == 1, "discarding an unresolved backlog should emit one recovery warning");
        handler.errorChecker(builder);
        check(stops.get() == 0 && resets.get() == 1, "a reset stream must not repeatedly trigger recovery");

        // 5. A second out-of-window backlog also resets locally without stopping capture.
        builder.startAt(1);
        for (long seq = 100002; seq <= 100101; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        check(stops.get() == 0 && resets.get() == 2 && builder.packetMap.isEmpty(),
                "a full buffer outside the search window must reset locally and keep the sniffer running");
        check(recoveryWarnings.get() == 2, "each separate discarded backlog should be reported once");

        handler.setErrorMessageHandler(null);
        handler.setErrorStopHandler(null);
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}