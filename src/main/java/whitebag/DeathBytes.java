package whitebag;

/**
 * 2.34.56: a death message the game changed the shape of, saved so the reader can be fixed: the raw bytes as hex,
 * with the account id (the first text in it) blanked to zeros. Only with "Save debug files" on, at most 5 files.
 */
final class DeathBytes {
    private DeathBytes() {
    }

    private static int saved;

    /** The bytes with the leading account id zeroed (a 2-byte length, then that many bytes of text). */
    static byte[] blankAccount(byte[] b) {
        byte[] out = b.clone();
        int start = 5; // the packet's 4-byte length and 1-byte type come first
        if (out.length < start + 2) return out;
        int len = ((out[start] & 0xFF) << 8) | (out[start + 1] & 0xFF);
        for (int i = start + 2; i < Math.min(out.length, start + 2 + len); i++) out[i] = 0;
        return out;
    }

    static synchronized java.io.File save(byte[] bytes, int stoppedAt) {
        if (!DebugFiles.on || saved >= 5 || bytes == null) return null;
        saved++;
        byte[] b = blankAccount(bytes);
        StringBuilder sb = new StringBuilder();
        sb.append("White Bag Puppy ").append(UpdateCheck.VERSION).append(": a death message I couldn't read\r\n");
        sb.append(b.length).append(" bytes, reading stopped at ").append(stoppedAt).append("\r\n\r\n");
        for (int i = 0; i < b.length; i++) {
            sb.append(String.format("%02x", b[i] & 0xFF)).append((i + 1) % 32 == 0 ? "\r\n" : " ");
        }
        sb.append("\r\n");
        java.io.File f = new java.io.File("death-message-" + new java.text.SimpleDateFormat("yyyy-MM-dd-HH.mm.ss").format(new java.util.Date()) + ".txt");
        try {
            java.nio.file.Files.write(f.toPath(), sb.toString().getBytes(java.nio.charset.StandardCharsets.US_ASCII));
            return f;
        } catch (Exception e) {
            return null;
        }
    }
}
