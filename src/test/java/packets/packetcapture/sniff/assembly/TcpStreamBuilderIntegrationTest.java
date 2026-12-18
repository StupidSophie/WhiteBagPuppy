package packets.packetcapture.sniff.assembly;

import packets.packetcapture.sniff.netpackets.Ip4Packet;
import packets.packetcapture.sniff.netpackets.TcpPacket;

import java.io.ByteArrayOutputStream;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Exercises TcpStreamBuilder with actual parsed IPv4/TCP packet objects.
 * Packets are synthetic byte frames; no live capture device or network is used.
 */
public final class TcpStreamBuilderIntegrationTest {
    private TcpStreamBuilderIntegrationTest() {}

    public static void run() {
        outOfOrderPacketsAreReassembled();
        ackOnlyPacketDoesNotAdvanceTheByteStream();
        realPacketsRecoverAfterOneMissingSegment();
    }

    private static void outOfOrderPacketsAreReassembled() {
        ByteArrayOutputStream received = new ByteArrayOutputStream();
        AtomicInteger resets = new AtomicInteger();
        TcpStreamBuilder builder = new TcpStreamBuilder(resets::incrementAndGet,
                (data, address) -> received.write(data, 0, data.length));
        builder.startAt(1000);

        // The later segment arrives first. It must wait until the earlier bytes arrive.
        builder.streamBuilder(packet(1003, 7, bytes("DEF")));
        check(received.size() == 0, "an out-of-order TCP segment must wait for the missing earlier segment");

        builder.streamBuilder(packet(1000, 6, bytes("ABC")));
        check(Arrays.equals(bytes("ABCDEF"), received.toByteArray()),
                "out-of-order TCP payloads must be emitted in sequence order exactly once");
        check(builder.sequenseNumber == 1006, "the stream sequence must advance by the total payload length");
        check(resets.get() == 0, "ordinary out-of-order delivery must not reset the stream");
    }

    private static void ackOnlyPacketDoesNotAdvanceTheByteStream() {
        ByteArrayOutputStream received = new ByteArrayOutputStream();
        AtomicInteger streamCalls = new AtomicInteger();
        TcpStreamBuilder builder = new TcpStreamBuilder(() -> { },
                (data, address) -> {
                    streamCalls.incrementAndGet();
                    received.write(data, 0, data.length);
                });
        builder.startAt(2000);

        builder.streamBuilder(packet(2000, 1, new byte[0]));
        check(builder.sequenseNumber == 2000, "an ACK-only packet must not advance the TCP byte sequence");
        check(received.size() == 0, "an ACK-only packet must not emit application payload");
        check(streamCalls.get() == 0, "an ACK-only packet must not call the application stream handler");

        builder.streamBuilder(packet(2000, 2, bytes("OK")));
        check(Arrays.equals(bytes("OK"), received.toByteArray()),
                "payload at the unchanged sequence must still be delivered");
        check(streamCalls.get() == 1, "only the packet carrying payload should reach the application stream handler");
        check(builder.sequenseNumber == 2002, "payload bytes must advance the sequence by their exact length");
    }

    private static void realPacketsRecoverAfterOneMissingSegment() {
        ByteArrayOutputStream received = new ByteArrayOutputStream();
        AtomicInteger warnings = new AtomicInteger();
        TcpStreamErrorHandler handler = TcpStreamErrorHandler.INSTANCE;
        handler.setErrorMessageHandler((message, dump) -> {
            if (message.startsWith("Packets missing.")) warnings.incrementAndGet();
        });
        handler.setErrorStopHandler(() -> { throw new AssertionError("a single missing segment must not stop capture"); });

        try {
            TcpStreamBuilder builder = new TcpStreamBuilder(() -> { },
                    (data, address) -> received.write(data, 0, data.length));
            builder.startAt(3000);

            // Sequence 3000 is deliberately absent. Feeding 96 real TCP packet objects
            // reaches LOG_AT and exercises the actual handler + builder drain path.
            for (int seq = 3001; seq <= 3096; seq++) {
                builder.streamBuilder(packet(seq, seq & 0xffff, new byte[] {(byte) (seq & 0xff)}));
            }

            byte[] expected = new byte[96];
            for (int i = 0; i < expected.length; i++) expected[i] = (byte) ((3001 + i) & 0xff);
            check(Arrays.equals(expected, received.toByteArray()),
                    "after a real packet-object gap, the builder must recover and emit every available payload in order");
            check(builder.sequenseNumber == 3097,
                    "recovered stream sequence must end immediately after the final delivered payload");
            check(warnings.get() == 1, "a real packet-object gap should produce one warning for the backlog episode");
        } finally {
            handler.setErrorMessageHandler(null);
            handler.setErrorStopHandler(null);
        }
    }

    /** Build a valid minimal IPv4 header and TCP header, then parse them through the production packet classes. */
    private static TcpPacket packet(long sequence, int identification, byte[] payload) {
        byte[] tcp = new byte[20 + payload.length];
        put16(tcp, 0, 12345);
        put16(tcp, 2, 2050);
        put32(tcp, 4, sequence);
        put32(tcp, 8, 0);
        tcp[12] = 0x50; // 20-byte TCP header
        tcp[13] = 0x10; // ACK
        put16(tcp, 14, 65535);
        System.arraycopy(payload, 0, tcp, 20, payload.length);

        byte[] ip = new byte[20 + tcp.length];
        ip[0] = 0x45; // IPv4, 20-byte header
        put16(ip, 2, ip.length);
        put16(ip, 4, identification);
        ip[8] = 64;
        ip[9] = 6; // TCP
        ip[12] = (byte) 192; ip[13] = 0; ip[14] = 2; ip[15] = 1;
        ip[16] = (byte) 198; ip[17] = 51; ip[18] = 100; ip[19] = 2;
        System.arraycopy(tcp, 0, ip, 20, tcp.length);

        Ip4Packet ipv4 = new Ip4Packet(ip, null);
        return new TcpPacket(tcp, tcp.length, ipv4);
    }

    private static void put16(byte[] data, int offset, int value) {
        data[offset] = (byte) (value >>> 8);
        data[offset + 1] = (byte) value;
    }

    private static void put32(byte[] data, int offset, long value) {
        data[offset] = (byte) (value >>> 24);
        data[offset + 1] = (byte) (value >>> 16);
        data[offset + 2] = (byte) (value >>> 8);
        data[offset + 3] = (byte) value;
    }

    private static byte[] bytes(String value) {
        return value.getBytes(java.nio.charset.StandardCharsets.US_ASCII);
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }
}
