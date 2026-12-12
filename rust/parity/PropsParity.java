import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

/**
 * The settings file as the Java pup reads and writes it (java.util.Properties), for wbp-app's settings test.
 *
 *   load  <dir>   each case-N.bin read as WhiteBagNotifier.loadSettings reads it: its keys and values, then the error
 *   store <dir>   each case-N.txt (lines of hex key, tab, hex value) written as the pup writes it, the date line removed
 *
 * Text is printed as the hex of its UTF-8 bytes.
 */
public class PropsParity {
    static String hex(String s) {
        // half a character (a \uD83D with no \uDE00 after it) can't be held in Rust's text: it's U+FFFD there
        StringBuilder t = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (Character.isHighSurrogate(c) && i + 1 < s.length() && Character.isLowSurrogate(s.charAt(i + 1))) {
                t.append(c).append(s.charAt(++i));
            } else t.append(Character.isSurrogate(c) ? '\uFFFD' : c);
        }
        s = t.toString();
        StringBuilder b = new StringBuilder();
        for (byte x : s.getBytes(StandardCharsets.UTF_8)) b.append(String.format("%02x", x & 0xFF));
        return b.length() == 0 ? "-" : b.toString();
    }

    static String unhex(String h) {
        if (h.equals("-")) return "";
        byte[] b = new byte[h.length() / 2];
        for (int i = 0; i < b.length; i++) b[i] = (byte) Integer.parseInt(h.substring(2 * i, 2 * i + 2), 16);
        return new String(b, StandardCharsets.UTF_8);
    }

    static List<Path> cases(String dir, String ext) throws IOException {
        List<Path> out = new ArrayList<>();
        for (int n = 0; ; n++) {
            Path p = Paths.get(dir, "case-" + n + ext);
            if (!Files.exists(p)) return out;
            out.add(p);
        }
    }

    public static void main(String[] a) throws Exception {
        PrintStream out = new PrintStream(new BufferedOutputStream(System.out), false, "UTF-8");
        if (a[0].equals("load")) {
            for (Path f : cases(a[1], ".bin")) {
                Properties settings = new Properties();
                String error = "";
                try {
                    // WhiteBagNotifier.loadSettings
                    byte[] b = Files.readAllBytes(f);
                    String text;
                    if (b.length >= 2 && (b[0] & 0xFF) == 0xFF && (b[1] & 0xFF) == 0xFE) text = new String(b, 2, b.length - 2, StandardCharsets.UTF_16LE);
                    else if (b.length >= 2 && (b[0] & 0xFF) == 0xFE && (b[1] & 0xFF) == 0xFF) text = new String(b, 2, b.length - 2, StandardCharsets.UTF_16BE);
                    else if (b.length >= 3 && (b[0] & 0xFF) == 0xEF && (b[1] & 0xFF) == 0xBB && (b[2] & 0xFF) == 0xBF) text = new String(b, 3, b.length - 3, StandardCharsets.UTF_8);
                    else text = null;
                    if (text != null) settings.load(new StringReader(text));
                    else try (InputStream in = new ByteArrayInputStream(b)) {
                        settings.load(in);
                    }
                } catch (Exception e) {
                    error = e.getMessage();
                }
                out.println("case " + f.getFileName());
                for (String k : new TreeSet<>(settings.stringPropertyNames())) out.println(hex(k) + " " + hex(settings.getProperty(k)));
                if (!error.isEmpty()) out.println("error " + error);
            }
        } else {
            for (Path f : cases(a[1], ".txt")) {
                Properties p = new Properties();
                for (String l : Files.readAllLines(f, StandardCharsets.UTF_8)) {
                    if (l.isEmpty()) continue;
                    String[] kv = l.split("\t", -1);
                    p.setProperty(unhex(kv[0]), unhex(kv[1]));
                }
                ByteArrayOutputStream b = new ByteArrayOutputStream();
                p.store(b, "White Bag Notifier settings (keep your webhook URL private)");
                // the date line (the second) is the time it was written
                String s = new String(b.toByteArray(), StandardCharsets.ISO_8859_1);
                String nl = System.lineSeparator();
                int first = s.indexOf(nl), second = s.indexOf(nl, first + nl.length());
                s = s.substring(0, first + nl.length()) + s.substring(second + nl.length());
                StringBuilder h = new StringBuilder();
                for (char c : s.toCharArray()) h.append(String.format("%02x", (int) c));
                out.println("case " + f.getFileName() + " " + h);
            }
        }
        out.flush();
    }
}
