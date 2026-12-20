package whitebag;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import packets.data.enums.StatType;

import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * Who's on, for Biscuit's /online: about once a minute while you're playing, the pup tells the guild's Biscuit your
 * name, class, server, where you are and your party, plus the guildmates it can see near you (so people without the pup show
 * up too). When you stop playing it says so once. Only with a Biscuit link, and only when ticked in Settings.
 */
final class GuildOnline {
    private GuildOnline() {
    }

    /** The /pup/online address for a Biscuit link (https://.../pup/post?code=X), or null. */
    static String urlFor(String biscuitLink) {
        if (!DiscordWebhook.isBiscuitLink(biscuitLink)) return null;
        return biscuitLink.trim().replaceFirst("&kind=\\w+$", "").replaceFirst("/pup/post\\?", "/pup/online?");
    }

    /** What this account is doing, or null when it isn't in game. */
    static String report(Account a) {
        String name = a.me.myName();
        if (name.isEmpty() || System.currentTimeMillis() - a.lastTick > 30_000) return null;
        JsonObject me = new JsonObject();
        me.addProperty("name", name);
        int cls = a.me.myClassType();
        if (cls > 0) me.addProperty("cls", AboutMe.objectName(cls, ""));
        int fame = a.me.fameNow();
        if (fame >= 0) me.addProperty("fame", fame);
        String map = a.visitMap();
        String where = map == null ? "" : RunLog.label(map);
        if (!where.isEmpty()) me.addProperty("map", where);
        String server = a.server;
        if (!server.isEmpty()) me.addProperty("server", server);
        // what you're wearing and on which character (2.34.7): Biscuit's /online and /upe leaderboard show the icons
        int[] gear = a.me.equipped();
        if (gear != null) {
            JsonArray g = new JsonArray();
            for (int id : gear) g.add(id);
            me.add("gear", g);
            int[] rar = a.me.equippedRarity();   // 2.34.10: how enchanted each is (0 none, 1 uncommon ... 4 divine), for the coloured borders
            if (rar != null) {
                JsonArray r = new JsonArray();
                for (int v : rar) r.add(v);
                me.add("rar", r);
            }
        }
        int charId = a.me.charId();
        if (charId > 0) me.addProperty("char", charId);
        if (a.players.partySize() > 0) {
            me.addProperty("party", a.players.partySize());
            me.addProperty("pmax", a.players.partyMax());
        }
        JsonObject o = new JsonObject();
        o.add("me", me);
        // guildmates in view now, and those who walked past since the last update (same guild as you)
        String guild = a.me.myGuild();
        JsonArray seen = new JsonArray();
        java.util.Set<String> done = new java.util.HashSet<>();
        done.add(name.toLowerCase(java.util.Locale.ROOT));
        List<PlayersTracker.Passer> passed = a.players.takePassed();
        if (!guild.isEmpty()) {
            for (PlayersTracker.Player p : a.players.players()) {
                String n = p.name();
                if (n.isEmpty() || !guild.equals(p.thing.s(StatType.GUILD_NAME_STAT).trim())) continue;
                if (done.add(n.toLowerCase(java.util.Locale.ROOT))) seen.add(seenOne(n, p.thing.objectType, where, server));
                if (seen.size() >= 40) break;
            }
            for (int i = passed.size() - 1; i >= 0 && seen.size() < 40; i--) { // newest first
                PlayersTracker.Passer p = passed.get(i);
                if (!guild.equals(p.guild) || !done.add(p.name.toLowerCase(java.util.Locale.ROOT))) continue;
                seen.add(seenOne(p.name, p.cls, p.map.isEmpty() ? where : RunLog.label(p.map), server));
            }
        }
        if (seen.size() > 0) o.add("seen", seen);
        return o.toString();
    }

    private static JsonObject seenOne(String name, int cls, String where, String server) {
        JsonObject s = new JsonObject();
        s.addProperty("name", name);
        if (cls > 0) s.addProperty("cls", AboutMe.objectName(cls, ""));
        if (where != null && !where.isEmpty()) s.addProperty("map", where);
        if (!server.isEmpty()) s.addProperty("server", server);
        return s;
    }

    static String offline(String name) {
        JsonObject me = new JsonObject();
        me.addProperty("name", name);
        me.addProperty("offline", true);
        JsonObject o = new JsonObject();
        o.add("me", me);
        return o.toString();
    }

    /** Sends it; the HTTP status, or -1 when Biscuit couldn't be reached. */
    static int send(String url, String json) {
        HttpURLConnection con = null;
        try {
            byte[] body = json.getBytes(StandardCharsets.UTF_8);
            con = (HttpURLConnection) new URL(url).openConnection();
            con.setRequestMethod("POST");
            con.setConnectTimeout(10_000);
            con.setReadTimeout(15_000);
            con.setDoOutput(true);
            con.setFixedLengthStreamingMode(body.length);
            con.setRequestProperty("Content-Type", "application/json; charset=utf-8");
            con.setRequestProperty("User-Agent", "WhiteBagPuppy/" + UpdateCheck.VERSION);
            try (OutputStream os = con.getOutputStream()) {
                os.write(body);
            }
            int code = con.getResponseCode();
            LinkHealth.answered(url, code);   // every minute, so a link turned off shows on Home quickly
            return code;
        } catch (Exception e) {
            return -1;
        } finally {
            if (con != null) con.disconnect();
        }
    }
}
