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
        AtomicReference<String> lastWarning = new AtomicReference<>();
        handler.setErrorStopHandler(stops::incrementAndGet);
        handler.setErrorMessageHandler((message, dump) -> {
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

        // 4. Sustained loss beyond the hard limit stops and resets the affected stream.
        builder.packetMap.clear();
        builder.startAt(1);
        handler.errorChecker(builder);
        for (long seq = 2; seq <= 101; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        check(stops.get() == 1 && resets.get() == 1 && builder.packetMap.isEmpty(), "a 100-segment unresolved gap must stop once and reset the stream");
        handler.errorChecker(builder);
        check(stops.get() == 1, "a reset stream must not repeatedly trigger the hard stop");

        // 5. A full buffer must still stop when every queued sequence is beyond
        // the handler's bounded search window.
        builder.startAt(1);
        for (long seq = 100002; seq <= 100101; seq++) builder.packetMap.put(seq, null);
        handler.errorChecker(builder);
        check(stops.get() == 2 && resets.get() == 2 && builder.packetMap.isEmpty(),
                "a full buffer outside the search window must still stop and reset");

        handler.setErrorMessageHandler(null);
        handler.setErrorStopHandler(null);
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}