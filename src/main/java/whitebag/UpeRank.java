package whitebag;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;

import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;

/**
 * Your place on the guild's UPE leaderboard, from Biscuit (the bot keeps the leaderboard; the pup only knows its own
 * points). Asked through your Biscuit link: GET /pup/upe-rank?code=...&name=..., about every two minutes while a contest
 * character is set. Needs Biscuit from 2026-11-29 or newer.
 */
final class UpeRank {
    private UpeRank() {
    }

    /** One answer from Biscuit. */
    static final class Info {
        final int rank, of, total;
        final String title, aheadName, behindName;
        final int aheadTotal, behindTotal;
        final long at = System.currentTimeMillis();
        /** The run Biscuit scored (character number), its items as {name, points, why} best first, or null from an older Biscuit. */
        final int charId;
        final java.util.List<String[]> items;

        Info(JsonObject o) {
            rank = num(o, "rank");
            of = num(o, "of");
            total = num(o, "total");
            title = str(o, "title");
            JsonObject a = obj(o, "ahead"), b = obj(o, "behind");
            aheadName = a == null ? "" : str(a, "name");
            aheadTotal = a == null ? 0 : num(a, "total");
            behindName = b == null ? "" : str(b, "name");
            behindTotal = b == null ? 0 : num(b, "total");
            charId = o.has("char") && !o.get("char").isJsonNull() ? num(o, "char") : -1;
            java.util.List<String[]> list = null;
            JsonElement it = o.get("items");
            if (it != null && it.isJsonArray()) {
                list = new java.util.ArrayList<>();
                for (JsonElement e : it.getAsJsonArray()) {
                    if (!e.isJsonObject()) continue;
                    JsonObject x = e.getAsJsonObject();
                    String why = str(x, "how");
                    boolean hand = x.has("hand") && x.get("hand").getAsBoolean();
                    if (hand) why = why.isEmpty() ? "added by hand" : why + ", added by hand";
                    list.add(new String[]{str(x, "name"), String.valueOf(num(x, "pts")), why});
                }
            }
            items = list;
        }

        /** "2nd place · 30 behind Moonpie", "UPE leader · 12 ahead of Sophie", "Not on the board yet". */
        String line() {
            if (rank <= 0) return "Not on the board yet";
            if (!aheadName.isEmpty()) return title + " · " + (aheadTotal - total) + " behind " + aheadName;
            if (!behindName.isEmpty()) return title + " · " + (total - behindTotal) + " ahead of " + behindName;
            return title;
        }
    }

    /** The UPE season Biscuit is running (start is Unix seconds, 0 = none known). Filled in with each answer. */
    static volatile String seasonName = "";
    static volatile long seasonStart;
    static volatile boolean seasonOpen = true, seasonKnown;

    private static volatile Info latest;
    private static volatile String latestFor = "";

    /** The last answer for this character (null if there isn't one yet). */
    static Info latest(String name) {
        return name != null && name.equalsIgnoreCase(latestFor) ? latest : null;
    }

    /** Asks Biscuit (call off the Swing thread). True if the answer changed. */
    static boolean refresh(String biscuitLink, String name) {
        String[] bc = ItemPictures.baseAndCode(biscuitLink);
        if (bc == null || name == null || name.isEmpty()) return false;
        try {
            HttpURLConnection con = (HttpURLConnection) new URL(bc[0] + "/pup/upe-rank?code=" + bc[1] + "&name="
                    + URLEncoder.encode(name, "UTF-8")).openConnection();
            try {
                con.setConnectTimeout(10_000);
                con.setReadTimeout(15_000);
                con.setRequestProperty("User-Agent", "WhiteBagPuppy/" + UpdateCheck.VERSION);
                if (con.getResponseCode() != 200) return false;
                String body;
                try (InputStream in = con.getInputStream()) {
                    java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
                    byte[] buf = new byte[4096];
                    for (int n; (n = in.read(buf)) > 0 && out.size() < 65536; ) out.write(buf, 0, n);
                    body = new String(out.toByteArray(), StandardCharsets.UTF_8);
                }
                JsonObject root = JsonParser.parseString(body).getAsJsonObject();
                JsonObject se = obj(root, "season");
                if (se != null) {
                    seasonName = str(se, "name");
                    try {
                        seasonStart = se.get("start").getAsLong();
                    } catch (Exception ex) {
                        seasonStart = 0;
                    }
                    try {
                        seasonOpen = se.get("open").getAsBoolean();
                    } catch (Exception ex) {
                        seasonOpen = true;
                    }
                    seasonKnown = true;
                }
                Info fresh = new Info(root);
                Info old = latest(name);
                latest = fresh;
                latestFor = name;
                return old == null || old.rank != fresh.rank || old.of != fresh.of || old.total != fresh.total || !old.line().equals(fresh.line())
                        || (old.items == null ? -1 : old.items.size()) != (fresh.items == null ? -1 : fresh.items.size());
            } finally {
                con.disconnect();
            }
        } catch (Exception e) {
            return false; // an older Biscuit, or it's down: the tile just says so
        }
    }

    private static int num(JsonObject o, String k) {
        try {
            JsonElement e = o.get(k);
            return e == null || e.isJsonNull() ? 0 : e.getAsInt();
        } catch (Exception ex) {
            return 0;
        }
    }

    private static String str(JsonObject o, String k) {
        try {
            JsonElement e = o.get(k);
            return e == null || e.isJsonNull() ? "" : e.getAsString();
        } catch (Exception ex) {
            return "";
        }
    }

    private static JsonObject obj(JsonObject o, String k) {
        JsonElement e = o.get(k);
        return e != null && e.isJsonObject() ? e.getAsJsonObject() : null;
    }
}
