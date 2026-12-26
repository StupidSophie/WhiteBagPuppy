package whitebag;

import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Properties;

/**
 * 2.34.80: the pup only works with a Femcore /pup link. At start (and every few hours) it asks Biscuit whether the
 * link is still on (GET /pup/check, the same check as Settings > Connection check). A link Biscuit turned off, or no
 * link at all, locks the pup until a working one is pasted. If Biscuit can't be reached, a link that worked in the
 * last few days keeps working, so an outage doesn't lock everyone out.
 */
final class LinkGate {
    private LinkGate() {
    }

    /** How long a link that worked keeps working while Biscuit can't be reached (seconds). */
    static final long GRACE = 3 * 86400L;
    /** How often a running pup asks again (ms). */
    static final int RECHECK_MS = 6 * 3600 * 1000;

    /** Why it's locked. */
    enum Why {
        NONE, CHECKING, DEAD, OFFLINE
    }

    /** What an answer from Biscuit means. */
    enum Answer {
        OK, DEAD, NO_ANSWER
    }

    /** Biscuit's answer: 200 the link is on, 401/403 it's off; anything else (or no connection, -1) says nothing. */
    static Answer of(int code) {
        if (code / 100 == 2) return Answer.OK;
        if (code == 401 || code == 403) return Answer.DEAD;
        return Answer.NO_ANSWER;
    }

    /** True while the pup is locked (nothing watches or posts). */
    static volatile boolean locked;

    /** Remembers that this link worked just now. */
    static void worked(Properties s, String link, long now) {
        s.setProperty("link.okAt", String.valueOf(now));
        s.setProperty("link.okFor", fingerprint(link));
    }

    /** Forgets a link that Biscuit turned off, so the grace time can't carry it on. */
    static void forget(Properties s) {
        s.remove("link.okAt");
        s.remove("link.okFor");
    }

    /** Whether this link worked within the grace time (so it keeps working while Biscuit can't be reached). */
    static boolean recentlyOk(Properties s, String link, long now) {
        if (link == null || !fingerprint(link).equals(s.getProperty("link.okFor", ""))) return false;
        try {
            long at = Long.parseLong(s.getProperty("link.okAt", "0").trim());
            return at > 0 && at <= now + 60 && now - at <= GRACE;
        } catch (NumberFormatException e) {
            return false;
        }
    }

    /** What to do with an answer: null to stay open, else why it's locked. */
    static Why decide(String link, Answer a, boolean recentlyOk) {
        if (link == null) return Why.NONE;
        if (a == Answer.OK) return null;
        if (a == Answer.DEAD) return Why.DEAD;
        return recentlyOk ? null : Why.OFFLINE;
    }

    /** The lock screen's words for each reason. */
    static String message(Why why) {
        switch (why) {
            case CHECKING:
                return "Checking your /pup link with Biscuit...";
            case DEAD:
                return "Biscuit isn't taking your link any more (each new /pup link turns the old one off). Type /pup link again and paste the new one.";
            case OFFLINE:
                return "Couldn't reach Biscuit to check your link. Check your internet, then press Try again.";
            default:
                return "White Bag Puppy is for Femcore members. Type /pup link in the Femcore Discord and paste the link Biscuit gives you.";
        }
    }

    /** Asks Biscuit about a link: the HTTP status, -1 if it couldn't connect or the link is broken. */
    static int ask(String link) {
        String[] bc = Doctor.baseAndCode(link == null ? "" : link);
        if (bc == null) return -1;
        try {
            HttpURLConnection c = (HttpURLConnection) new URL(bc[0] + "/pup/check?code=" + bc[1]).openConnection();
            c.setConnectTimeout(8000);
            c.setReadTimeout(10000);
            c.setRequestProperty("User-Agent", "WhiteBagPuppy/" + UpdateCheck.VERSION);
            int code = c.getResponseCode();
            c.disconnect();
            return code;
        } catch (Exception e) {
            return -1;
        }
    }

    /** A short hash of the link, so the saved "it worked" is for this link only (and the link isn't saved twice). */
    static String fingerprint(String link) {
        try {
            byte[] h = MessageDigest.getInstance("SHA-256").digest(link.trim().getBytes(StandardCharsets.UTF_8));
            StringBuilder b = new StringBuilder();
            for (int i = 0; i < 8; i++) b.append(String.format("%02x", h[i]));
            return b.toString();
        } catch (Exception e) {
            return "";
        }
    }
}
