package whitebag;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.function.BiConsumer;

/**
 * Checks for a newer release of White Bag Puppy: femcore.gay first (its feed has each file's SHA-256), then GitHub.
 * <p>
 * It only reads the newest release's tag, page and download address; the download itself is done by Updater.
 */
final class UpdateCheck {
    private UpdateCheck() {
    }

    /**
     * This build's version (never shown to users). Bump it for every release, and tag the GitHub release
     * the same: 1.0, 1.1, 1.2...
     */
    static final String VERSION = "3.1";

    /**
     * What a version is called: from 3.1 on, "V1", "V2" ... (3.1 is V1, 3.2 is V2, a test build 3.1.4 is V1.4). The
     * tag behind it keeps counting up, so older pups (which compare tags as numbers) still see each one as newer.
     * Older versions keep their own numbers (2.34.80).
     */
    static String name(String v) {
        String s = v == null ? "" : v.trim();
        if (s.startsWith("v") || s.startsWith("V")) s = s.substring(1);
        if (s.startsWith("3.") && s.length() > 2) return "V" + s.substring(2);
        return s;
    }

    /** This pup's version, as it's shown ("V1"). */
    static String name() {
        return name(VERSION);
    }

    /** The GitHub repository releases come from, as "owner/name". Can be changed in the settings file (update.repo). */
    static final String DEFAULT_REPO = "StupidSophie/WhiteBagPuppy";

    /**
     * Where updates come from first: femcore.gay keeps the newest release's files, with each one's SHA-256, so the
     * GitHub repo can be private. GitHub is the fallback (and the only place for a custom update.repo).
     */
    static final String FEED = "https://femcore.gay/pup/latest";
    static final String FEED_DOWNLOADS = "https://femcore.gay/pup/download/";

    /** The SHA-256 each update file must have, by its address (from the femcore.gay feed). */
    private static final java.util.Map<String, String> SHA = new java.util.concurrent.ConcurrentHashMap<>();

    /** The SHA-256 the file at this address must have, or null when the feed didn't say (a GitHub download). */
    static String sha256For(String url) {
        return url == null ? null : SHA.get(url);
    }

    /** The newest release as femcore.gay describes it. */
    static final class Feed {
        final String tag, page, jar;
        final java.util.Map<String, String> sha = new java.util.LinkedHashMap<>();

        Feed(String tag, String page, String jar) {
            this.tag = tag;
            this.page = page;
            this.jar = jar;
        }
    }

    /** Reads femcore.gay/pup/latest; null if it isn't a usable answer (no tag, or the jar isn't on femcore.gay). */
    static Feed parseFeed(String body) {
        try {
            JsonObject o = JsonParser.parseString(body).getAsJsonObject();
            String tag = str(o, "tag"), jar = str(o, "jar"), sha = str(o, "sha256");
            if (tag.isEmpty() || !jar.startsWith(FEED_DOWNLOADS) || !sha.matches("[0-9a-fA-F]{64}")) return null;
            String page = str(o, "page");
            Feed f = new Feed(tag, page.startsWith("https://") ? page : "https://femcore.gay/download", jar);
            f.sha.put(jar, sha.toLowerCase(java.util.Locale.ROOT));
            if (o.has("files") && o.get("files").isJsonObject()) {
                for (java.util.Map.Entry<String, com.google.gson.JsonElement> e : o.getAsJsonObject("files").entrySet()) {
                    if (!e.getValue().isJsonObject()) continue;
                    String u = str(e.getValue().getAsJsonObject(), "url"), h = str(e.getValue().getAsJsonObject(), "sha256");
                    if (u.startsWith(FEED_DOWNLOADS) && h.matches("[0-9a-fA-F]{64}")) f.sha.put(u, h.toLowerCase(java.util.Locale.ROOT));
                }
            }
            return f;
        } catch (Exception e) {
            return null;
        }
    }

    private static String str(JsonObject o, String k) {
        try {
            return o.has(k) && !o.get(k).isJsonNull() ? o.get(k).getAsString().trim() : "";
        } catch (Exception e) {
            return "";
        }
    }

    /** femcore.gay's answer, or null when it can't be reached or doesn't know yet (then GitHub is asked). */
    private static Feed fetchFeed() {
        try {
            HttpURLConnection c = (HttpURLConnection) new URL(FEED).openConnection();
            c.setConnectTimeout(8000);
            c.setReadTimeout(10000);
            c.setRequestProperty("Accept", "application/json");
            c.setRequestProperty("User-Agent", "WhiteBagPuppy");
            if (c.getResponseCode() != 200) return null;
            try (InputStream in = c.getInputStream()) {
                return parseFeed(readAll(in));
            }
        } catch (Exception e) {
            return null;
        }
    }

    private static String readAll(InputStream in) throws java.io.IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int n;
        while ((n = in.read(buf)) > 0) {
            out.write(buf, 0, n);
            if (out.size() > 4 * 1024 * 1024) throw new java.io.IOException("too big");
        }
        return new String(out.toByteArray(), StandardCharsets.UTF_8);
    }

    /** The repo to check: the update.repo setting, else the default. */
    static String repo(String setting) {
        String r = setting == null ? "" : setting.trim();
        return r.isEmpty() ? DEFAULT_REPO : r;
    }

    /** A newer release: its tag, its page, and the address of its WhiteBagPuppy.jar (for updating in the app). */
    interface Found {
        void found(String tag, String page, String jarUrl);
    }

    /** Calls back (on a background thread) with the newer version, if there is one. */
    static void check(String repo, Found newer, java.util.function.Consumer<String> problem) {
        check(repo, newer, () -> { }, problem);
    }

    /** Like above, and {@code upToDate} runs when there's nothing newer. */
    static void check(String repo, Found newer, Runnable upToDate, java.util.function.Consumer<String> problem) {
        if (repo == null || !repo.trim().matches("[\\w.-]+/[\\w.-]+")) return;
        Thread t = new Thread(() -> {
            if (DEFAULT_REPO.equalsIgnoreCase(repo.trim())) {
                Feed f = fetchFeed();
                if (f != null) {
                    SHA.putAll(f.sha);
                    if (isNewer(f.tag, VERSION)) newer.found(f.tag, f.page, f.jar);
                    else upToDate.run();
                    return;
                }
            }
            try {
                // every recent release, not just the one marked "Latest": the newest version with a WhiteBagPuppy.jar wins
                HttpURLConnection c = (HttpURLConnection) new URL("https://api.github.com/repos/" + repo.trim() + "/releases?per_page=20").openConnection();
                c.setConnectTimeout(8000);
                c.setReadTimeout(10000);
                c.setRequestProperty("Accept", "application/vnd.github+json");
                c.setRequestProperty("User-Agent", "WhiteBagPuppy");
                int code = c.getResponseCode();
                if (code == 404) {
                    upToDate.run();
                    return; // no releases yet
                }
                if (code != 200) {
                    // e.g. GitHub's hourly limit: the release page itself redirects to the latest tag
                    String tag = latestFromRedirect(repo.trim());
                    if (tag == null) throw new Exception("GitHub answered HTTP " + code);
                    if (isNewer(tag, VERSION)) newer.found(tag, "https://github.com/" + repo.trim() + "/releases/tag/" + tag,
                            "https://github.com/" + repo.trim() + "/releases/download/" + tag + "/WhiteBagPuppy.jar");
                    else upToDate.run();
                    return;
                }
                String body;
                try (InputStream in = c.getInputStream()) {
                    body = readAll(in);
                }
                String bestTag = null, bestPage = null, bestJar = null;
                for (com.google.gson.JsonElement re : JsonParser.parseString(body).getAsJsonArray()) {
                    JsonObject o = re.getAsJsonObject();
                    if (o.has("draft") && o.get("draft").getAsBoolean()) continue;
                    if (o.has("prerelease") && o.get("prerelease").getAsBoolean()) continue;
                    String tag = o.has("tag_name") ? o.get("tag_name").getAsString() : "";
                    String jar = null;
                    if (o.has("assets") && o.get("assets").isJsonArray()) {
                        for (com.google.gson.JsonElement a : o.getAsJsonArray("assets")) {
                            JsonObject ao = a.getAsJsonObject();
                            String n = ao.has("name") ? ao.get("name").getAsString() : "";
                            if (n.toLowerCase(java.util.Locale.ROOT).endsWith(".jar") && ao.has("browser_download_url")) {
                                jar = ao.get("browser_download_url").getAsString();
                                if (n.equalsIgnoreCase("WhiteBagPuppy.jar") || n.equalsIgnoreCase("WhiteBagPup.jar")) break;
                            }
                        }
                    }
                    if (jar == null) continue; // a release without the app attached can't be updated to
                    if (bestTag == null || isNewer(tag, bestTag)) {
                        bestTag = tag;
                        bestPage = o.has("html_url") ? o.get("html_url").getAsString() : "https://github.com/" + repo.trim() + "/releases";
                        bestJar = jar;
                    }
                }
                if (bestTag != null && isNewer(bestTag, VERSION)) newer.found(bestTag, bestPage, bestJar);
                else upToDate.run();
            } catch (Exception e) {
                problem.accept(e.getMessage());
            }
        }, "update-check");
        t.setDaemon(true);
        t.start();
    }

    /** github.com/owner/repo/releases/latest redirects to .../releases/tag/v53: read the tag from that. */
    private static String latestFromRedirect(String repo) {
        try {
            HttpURLConnection c = (HttpURLConnection) new URL("https://github.com/" + repo + "/releases/latest").openConnection();
            c.setInstanceFollowRedirects(false);
            c.setConnectTimeout(8000);
            c.setReadTimeout(10000);
            c.setRequestProperty("User-Agent", "WhiteBagPuppy");
            String loc = c.getHeaderField("Location");
            int i = loc == null ? -1 : loc.indexOf("/releases/tag/");
            return i < 0 ? null : java.net.URLDecoder.decode(loc.substring(i + "/releases/tag/".length()), "UTF-8");
        } catch (Exception e) {
            return null;
        }
    }

    /** "v53" is newer than "v52"; also handles "1.2.3" style tags. */
    static boolean isNewer(String tag, String mine) {
        int[] a = parts(tag), b = parts(mine);
        if (a.length == 0) return false;
        for (int i = 0; i < Math.max(a.length, b.length); i++) {
            int x = i < a.length ? a[i] : 0, y = i < b.length ? b[i] : 0;
            if (x != y) return x > y;
        }
        return false;
    }

    private static int[] parts(String v) {
        String s = v == null ? "" : v.replaceAll("[^0-9.]", "");
        if (s.isEmpty()) return new int[0];
        String[] p = s.split("\\.");
        int[] out = new int[p.length];
        for (int i = 0; i < p.length; i++) {
            try {
                out[i] = Integer.parseInt(p[i]);
            } catch (NumberFormatException e) {
                out[i] = 0;
            }
        }
        return out;
    }
}
