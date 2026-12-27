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
        lookReportStart();
        JsonObject me = new JsonObject();
        me.addProperty("name", name);
        int cls = a.me.myClassType();
        if (cls > 0) me.addProperty("cls", AboutMe.objectName(cls, ""));
        noteClass(cls);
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
        // 2.34.56: for femcore.gay's player pages (instead of RealmEye): stars, account fame, guild rank, skin, dyes, maxed stats
        MeTracker.Thing mine = a.me.character();
        looks(me, mine);
        int maxed = AboutMe.maxedCount(mine);
        if (maxed >= 0) me.addProperty("maxed", maxed);
        JsonArray chars = characters(a.key(), name, System.currentTimeMillis() / 1000);
        if (chars.size() > 0) me.add("chars", chars);
        extras(me, a, name, mine);
        graves(me);
        classes(me);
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
                if (done.add(n.toLowerCase(java.util.Locale.ROOT))) {
                    JsonObject one = seenOne(n, p.thing.objectType, where, server);
                    looks(one, p.thing);   // what the game shows of them: stars, account fame, guild rank, skin, dyes
                    seen.add(one);
                }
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
        noteClass(cls);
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

    /**
     * What the game shows of a player (2.34.56), for femcore.gay's player pages: stars, account fame, guild rank
     * (0 initiate, 10 member, 20 officer, 30 leader, 40 founder), the skin they're wearing and their two dyes. Only
     * what's known is added.
     */
    static void looks(JsonObject o, MeTracker.Thing t) {
        if (t == null) return;
        int stars = t.i(StatType.NUM_STARS_STAT, -1);
        if (stars >= 0) o.addProperty("stars", stars);
        int accountFame = t.i(StatType.FAME_STAT, -1);
        if (accountFame >= 0) o.addProperty("afame", accountFame);
        if (!t.s(StatType.GUILD_NAME_STAT).trim().isEmpty()) {
            int rank = t.i(StatType.GUILD_RANK_STAT, -1);
            if (rank >= 0) o.addProperty("grank", rank);
        }
        int skin = t.i(StatType.SKIN_ID, -1);
        if (skin > 0 && skin != t.objectType) o.addProperty("skin", skin);
        int tex1 = t.i(StatType.TEX1_STAT, 0), tex2 = t.i(StatType.TEX2_STAT, 0);
        if (tex1 != 0) o.addProperty("tex1", tex1);
        if (tex2 != 0) o.addProperty("tex2", tex2);
        String look = lookPng(o.has("name") ? o.get("name").getAsString() : "", t.objectType, Math.max(skin, 0) == t.objectType ? 0 : Math.max(skin, 0), tex1, tex2);
        if (look != null) o.addProperty("look", look);
    }

    /** Characters played in the last week show on femcore.gay; older ones drop off (2.34.56). */
    static final long CHAR_DAYS = 7;

    /**
     * This account's characters the pup has seen you play in the last week (Me > Characters), newest first, for the
     * Characters card on femcore.gay/player/<name>: class, level, fame, maxed stats, skin, gear, seasonal, and (at most
     * hourly) a small picture of it. At most 20.
     */
    static JsonArray characters(String account, String name, long nowSeconds) {
        JsonArray out = new JsonArray();
        if (account == null || account.isEmpty()) return out;
        for (CharacterBags.Char c : CharacterBags.of(account::equals)) {
            if (nowSeconds - c.at > CHAR_DAYS * 86400 || c.charId <= 0 || c.classType <= 0) continue;
            JsonObject o = new JsonObject();
            o.addProperty("id", c.charId);
            o.addProperty("cls", AboutMe.objectName(c.classType, ""));
            o.addProperty("at", c.at);
            if (c.level > 0) o.addProperty("lvl", c.level);
            if (c.fame >= 0) o.addProperty("fame", c.fame);
            int m = maxedOf(c.classType, c.stats);
            if (m >= 0) o.addProperty("maxed", m);
            if (c.skin > 0 && c.skin != c.classType) o.addProperty("skin", c.skin);
            if (c.seasonal) o.addProperty("seasonal", true);
            if (c.gear != null && c.gear.length == 4) {
                JsonArray g = new JsonArray();
                for (int id : c.gear) g.add(id);
                o.add("gear", g);
            }
            String look = lookPng(name + "#" + c.charId, c.classType, c.skin > 0 && c.skin != c.classType ? c.skin : 0, 0, 0);
            if (look != null) o.addProperty("look", look);
            out.add(o);
            if (out.size() >= 20) break;
        }
        return out;
    }

    /** When each account's exaltations, pets and skins last went out, and what they were (2.34.57). */
    private static final java.util.Map<String, Long> extrasAt = new java.util.concurrent.ConcurrentHashMap<>();
    private static final java.util.Map<String, Integer> extrasWas = new java.util.concurrent.ConcurrentHashMap<>();

    /**
     * For the Exaltations, Pets and Skins tabs on femcore.gay/player/<name> (2.34.57): every class's exaltations the
     * pup knows, the pets it has seen this account use (with their abilities), and every skin it has seen them wear.
     * Sent when something changed, else every 30 minutes, so most reports stay small.
     */
    static void extras(JsonObject me, Account a, String name, MeTracker.Thing current) {
        JsonObject x = new JsonObject();
        String acc = a.me.accountId();
        // exaltations: the latest saved for each class, and the character being played now
        java.util.Map<Integer, int[]> ex = new java.util.LinkedHashMap<>();
        for (History.Exalt e : History.exalts()) if (acc != null && e.account.equals(acc)) ex.put(e.cls, e.v);
        if (current != null) {
            int[] now = a.me.exalts(current.objectType);
            if (now != null) ex.put(current.objectType, now);
        }
        JsonObject exalts = new JsonObject();
        for (java.util.Map.Entry<Integer, int[]> e : ex.entrySet()) {
            String cls = AboutMe.objectName(e.getKey(), "");
            if (cls.isEmpty()) continue;
            JsonArray v = new JsonArray();
            for (int k = 0; k < 8; k++) v.add(k < e.getValue().length ? Math.max(0, Math.min(75, e.getValue()[k])) : 0);
            exalts.add(cls, v);
        }
        if (exalts.size() > 0) x.add("exalts", exalts);
        // pets this account has had out
        JsonArray pets = new JsonArray();
        java.util.Set<Integer> petIds = new java.util.LinkedHashSet<>();
        synchronized (PetInfo.class) {
            for (java.util.Map.Entry<String, Integer> e : PetInfo.petOfChar.entrySet())
                if (acc != null && e.getKey().startsWith(acc + ":")) petIds.add(e.getValue());
            for (int id : petIds) {
                PetInfo p = PetInfo.byInstance.get(id);
                if (p == null || pets.size() >= 10) continue;
                int look = p.skin > 0 && !AboutMe.objectName(p.skin, "").isEmpty() ? p.skin : p.type;
                JsonObject o = new JsonObject();
                o.addProperty("id", id);
                o.addProperty("kind", AboutMe.objectName(look, "Pet"));
                if (look > 0) o.addProperty("look", look);
                String r = AboutMe.rarity(p.rarity);
                if (!r.isEmpty()) o.addProperty("rarity", r);
                if (p.maxLevel > 0) o.addProperty("max", p.maxLevel);
                JsonArray ab = new JsonArray();
                for (int k = 0; k < 3; k++) {
                    if (p.abilityLevel[k] < 0) continue;
                    JsonObject b = new JsonObject();
                    b.addProperty("name", AboutMe.abilityName(p.abilityType[k], k));
                    b.addProperty("lvl", p.abilityLevel[k]);
                    ab.add(b);
                }
                if (ab.size() > 0) o.add("abilities", ab);
                java.util.List<String> chars = new java.util.ArrayList<>();
                for (java.util.Map.Entry<String, Integer> e : PetInfo.petOfChar.entrySet()) {
                    if (!e.getKey().startsWith(acc + ":") || e.getValue() != id) continue;
                    try {
                        CharacterBags.Char c = CharacterBags.get(a.key(), Integer.parseInt(e.getKey().substring(acc.length() + 1)));
                        if (c != null) chars.add(AboutMe.objectName(c.classType, ""));
                    } catch (NumberFormatException ignored) {
                    }
                }
                chars.removeIf(String::isEmpty);
                if (!chars.isEmpty()) o.addProperty("with", String.join(", ", new java.util.LinkedHashSet<>(chars)));
                pets.add(o);
            }
        }
        if (pets.size() > 0) x.add("pets", pets);
        // skins seen: on this account's characters, and the one worn now
        java.util.Map<Integer, Integer> skins = new java.util.LinkedHashMap<>();   // skin -> class
        if (current != null) {
            int sk = current.i(StatType.SKIN_ID, -1);
            if (sk > 0 && sk != current.objectType) skins.put(sk, current.objectType);
        }
        for (CharacterBags.Char c : CharacterBags.of(a.key()::equals))
            if (c.skin > 0 && c.skin != c.classType) skins.putIfAbsent(c.skin, c.classType);
        JsonArray sk = new JsonArray();
        for (java.util.Map.Entry<Integer, Integer> e : skins.entrySet()) {
            JsonObject o = new JsonObject();
            o.addProperty("id", e.getKey());
            o.addProperty("cls", AboutMe.objectName(e.getValue(), ""));
            String n = AboutMe.objectName(e.getKey(), "");
            if (!n.isEmpty()) o.addProperty("name", n);
            sk.add(o);
            if (sk.size() >= 60) break;
        }
        if (sk.size() > 0) x.add("skins", sk);
        if (x.size() == 0) return;
        // only when it changed, or every 30 minutes
        String key = a.key();
        int hash = x.toString().hashCode();
        long now = System.currentTimeMillis();
        Long last = extrasAt.get(key);
        boolean due = last == null || now - last >= 30 * 60_000L || !Integer.valueOf(hash).equals(extrasWas.get(key));
        // pictures: pets and skins (shared, so once for everyone), a few per report like the characters'. 2.34.59: tried on
        // every report, not only when the list goes out: the character pictures often filled that one report, so they were
        // skipped and not tried again for half an hour, again and again
        boolean pics = false;
        for (com.google.gson.JsonElement el : pets) {
            JsonObject o = el.getAsJsonObject();
            if (o.has("look")) {
                String pic = spritePng("pet#" + o.get("look").getAsInt(), o.get("look").getAsInt());
                if (pic != null) {
                    o.addProperty("pic", pic);
                    pics = true;
                }
            }
        }
        for (java.util.Map.Entry<Integer, Integer> e : skins.entrySet()) {
            String pic = lookPng("skin#" + e.getKey(), e.getValue(), e.getKey(), 0, 0);
            if (pic == null) continue;
            for (com.google.gson.JsonElement el : sk) {
                JsonObject o = el.getAsJsonObject();
                if (o.get("id").getAsInt() == e.getKey()) {
                    o.addProperty("pic", pic);
                    pics = true;
                }
            }
        }
        if (!due && !pics) return;
        extrasAt.put(key, now);
        extrasWas.put(key, hash);
        for (java.util.Map.Entry<String, com.google.gson.JsonElement> e : x.entrySet()) me.add(e.getKey(), e.getValue());
    }

    /**
     * 2.34.58: the game's default gravestones, drawn from its own files, for femcore.gay's graveyard: level 1, levels 2-19,
     * level 20 (0/8), then 1/8 to 8/8. Tier = index here. Shared pictures, so each is sent at most once an hour.
     */
    /**
     * 2.34.60: each class's plain picture, for femcore.gay members the pups know only by class (seen in passing, not
     * nearby), so they show as a Wizard rather than a heart. Classes are learned from the players the pup reports.
     */
    private static final java.util.Set<Integer> classesSeen = java.util.Collections.synchronizedSet(new java.util.TreeSet<>());

    static void noteClass(int cls) {
        if (cls > 0 && classesSeen.size() < 40) classesSeen.add(cls);
    }

    static void classes(JsonObject me) {
        JsonArray c = new JsonArray();
        Integer[] all;
        synchronized (classesSeen) {
            all = classesSeen.toArray(new Integer[0]);
        }
        for (int type : all) {
            String name = AboutMe.objectName(type, "");
            if (name.isEmpty()) continue;
            String pic = lookPng("class#" + type, type, 0, 0, 0);
            if (pic == null) continue;
            JsonObject o = new JsonObject();
            o.addProperty("cls", name);
            o.addProperty("pic", pic);
            c.add(o);
        }
        if (c.size() > 0) me.add("classes", c);
    }

    static final int[] GRAVES = {0x723, 0x724, 0x725, 0x726, 0x727, 0x728, 0x729, 0x72a, 0x72b, 0x734, 0x735};

    static void graves(JsonObject me) {
        JsonArray g = new JsonArray();
        for (int t = 0; t < GRAVES.length; t++) {
            if (!PlayersTracker.isGrave(GRAVES[t])) continue;   // not a gravestone in this game version: skip it
            String pic = spritePng("grave#" + GRAVES[t], GRAVES[t]);
            if (pic == null) continue;
            JsonObject o = new JsonObject();
            o.addProperty("tier", t);
            o.addProperty("pic", pic);
            g.add(o);
        }
        if (g.size() > 0) me.add("graves", g);
    }

    /** A sprite (a pet, say) as a small PNG in base64, under the same picture budget as lookPng. */
    static synchronized String spritePng(String key, int objectType) {
        key = key.toLowerCase(java.util.Locale.ROOT);
        long now = System.currentTimeMillis();
        Long last = lookSent.get(key);
        if (last != null && now - last < SHARED_EVERY) return null;
        if (lookPending.containsKey(key) || lookPending.size() >= LOOKS_PER_REPORT) return null;
        try {
            java.awt.image.BufferedImage img = LootImage.sprites.sprite(objectType);
            if (img == null || LootImage.isBlank(img) || img.getWidth() > 32 || img.getHeight() > 32) return null;
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            javax.imageio.ImageIO.write(img, "png", out);
            if (out.size() > 3000) return null;
            lookPending.put(key, String.valueOf(objectType));
            return java.util.Base64.getEncoder().encodeToString(out.toByteArray());
        } catch (Throwable e) {
            return null;
        }
    }

    /** How many of a character's 8 base stats are maxed for its class, or -1 when unknown. */
    static int maxedOf(int classType, int[] stats) {
        int[] max = ClassMax.of(classType);
        if (max == null || stats == null || stats.length < 8) return -1;
        int maxed = 0;
        for (int k = 0; k < 8; k++) {
            if (stats[k] < 0 || max[k] <= 0) return -1;
            if (stats[k] >= max[k]) maxed++;
        }
        return maxed;
    }

    /** Who we've sent a picture of lately, and of which look: once an hour each, or when the look changes. */
    private static final java.util.Map<String, Long> lookSent = new java.util.concurrent.ConcurrentHashMap<>();
    private static final java.util.Map<String, String> lookWas = new java.util.concurrent.ConcurrentHashMap<>();
    /**
     * 2.34.57: pictures in the report being built: at most LOOKS_PER_REPORT (the rest go in the next ones), and only
     * counted as sent once Biscuit took the report (lookAccepted), so a refused report doesn't hold them back an hour.
     */
    private static final java.util.Map<String, String> lookPending = new java.util.LinkedHashMap<>();
    static final int LOOKS_PER_REPORT = 12;
    /** Pets', skins' and gravestones' pictures are the same for everyone: again every 6 hours, in case Biscuit lost them. */
    static final long SHARED_EVERY = 6 * 3_600_000L;

    /** Starts a new report: pictures from one that never went out are forgotten (they'll be added again). */
    static synchronized void lookReportStart() {
        lookPending.clear();
    }

    /** Biscuit answered the report: on a yes its pictures count as sent. */
    static synchronized void lookAccepted(boolean ok) {
        if (ok) {
            long now = System.currentTimeMillis();
            for (java.util.Map.Entry<String, String> e : lookPending.entrySet()) {
                lookSent.put(e.getKey(), now);
                lookWas.put(e.getKey(), e.getValue());
            }
            if (lookSent.size() > 500) {
                lookSent.clear();
                lookWas.clear();
            }
        }
        lookPending.clear();
    }

    /**
     * The character as they look (skin and dyes), as a small PNG in base64 (a few hundred bytes), so femcore.gay's
     * player pages can show it: Biscuit can't draw dyes. Null when it was sent lately and hasn't changed.
     */
    static synchronized String lookPng(String name, int classType, int skin, int tex1, int tex2) {
        if (name.isEmpty() || classType <= 0) return null;
        String key = name.toLowerCase(java.util.Locale.ROOT), what = classType + "/" + skin + "/" + tex1 + "/" + tex2;
        long now = System.currentTimeMillis();
        Long last = lookSent.get(key);
        long every = key.contains("#") ? SHARED_EVERY : 3_600_000L;   // skin#: the same picture for everyone
        if (last != null && now - last < every && what.equals(lookWas.get(key))) return null;
        if (lookPending.containsKey(key) || lookPending.size() >= LOOKS_PER_REPORT) return null;   // the next report has room
        try {
            java.awt.image.BufferedImage img = LootImage.lookSprite(classType, skin, tex1, tex2);
            if (img == null || LootImage.isBlank(img) || img.getWidth() > 32 || img.getHeight() > 32) return null;
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            javax.imageio.ImageIO.write(img, "png", out);
            if (out.size() > 3000) return null;
            lookPending.put(key, what);
            return java.util.Base64.getEncoder().encodeToString(out.toByteArray());
        } catch (Throwable e) {
            return null;
        }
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
