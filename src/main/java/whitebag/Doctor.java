package whitebag;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;

import java.io.File;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.Properties;
import java.util.TreeSet;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Settings > Something not working? (2.33.1): the Connection check (is Biscuit answering, does it know your link,
 * are the leaderboard and online status getting through, can the pup see the game, is it up to date, can it save)
 * and Copy debug info (a summary to paste to Sophie, with links, codes, Discord ids and your Windows user name hidden).
 * Neither one posts anything to Discord.
 */
final class Doctor {
    private Doctor() {
    }

    enum Mark { OK, WARN, BAD, INFO }

    static final class Line {
        final Mark mark;
        final String title, detail;

        Line(Mark mark, String title, String detail) {
            this.mark = mark;
            this.title = title;
            this.detail = detail == null ? "" : detail;
        }

        @Override
        public String toString() {
            return "[" + mark + "] " + title + (detail.isEmpty() ? "" : " - " + detail);
        }
    }

    /** What the check needs from the pup. */
    interface Host {
        String biscuitLink();

        /** The Discord webhook in Settings > Bag posts when there's no Biscuit link, or null. */
        String plainWebhook();

        boolean watching();

        boolean leaderboardJoined();

        /** The last friends-leaderboard problem, or null if the last send went fine. */
        String leaderboardProblem();

        boolean onlineOn();

        /** The HTTP status of the last online report (-1: couldn't reach Biscuit, 0: none sent yet). */
        int onlineLast();

        long onlineLastAt();

        String updateRepo();
    }

    /** The last check this session (for Copy debug info), or null. */
    static volatile List<Line> last;
    static volatile long lastAt;

    /** Runs every check (takes a few seconds: call it off the Swing thread). */
    static List<Line> run(Host h) {
        List<Line> out = new ArrayList<>();
        biscuit(h, out);
        leaderboard(h, out);
        online(h, out);
        int waiting = Outbox.waiting();
        out.add(waiting > 0
                ? new Line(Mark.WARN, waiting + (waiting == 1 ? " post is" : " posts are") + " waiting to send",
                "Biscuit didn't answer when they were made. They send by themselves once it does (kept for 2 days).")
                : new Line(Mark.OK, "No posts stuck waiting", null));
        game(h, out);
        update(h, out);
        pc(out);
        folder(out);
        last = out;
        lastAt = System.currentTimeMillis();
        return out;
    }

    // ---------------------------------------------------------------- the checks

    private static void biscuit(Host h, List<Line> out) {
        String link = h.biscuitLink();
        if (link == null) {
            String hook = h.plainWebhook();
            if (hook == null) {
                out.add(new Line(Mark.WARN, "No Biscuit link yet",
                        "Bags only show in the pup. Type /pup link in the Femcore Discord and paste it in Settings > Bag posts."));
                return;
            }
            int code = get(hook, null);
            if (code / 100 == 2) out.add(new Line(Mark.OK, "Your Discord webhook works",
                    "Tip: a Biscuit link (/pup link) posts with your Discord name and picture, and the leaderboard needs it."));
            else if (code == 401 || code == 404) out.add(new Line(Mark.BAD, "Discord says your webhook was deleted",
                    "Type /pup link in the Femcore Discord and paste the Biscuit link in Settings > Bag posts."));
            else out.add(new Line(Mark.BAD, "Couldn't reach Discord", code < 0 ? "Check your internet connection." : "Discord answered " + code + "."));
            return;
        }
        String[] bc = baseAndCode(link);
        if (bc == null) {
            out.add(new Line(Mark.BAD, "Your Biscuit link looks broken", "Type /pup link in Discord and paste the new link in Settings > Bag posts."));
            return;
        }
        StringBuilder body = new StringBuilder();
        int code = get(bc[0] + "/pup/check?code=" + bc[1], body);
        if (code == 200) {
            try {
                JsonObject j = JsonParser.parseString(body.toString()).getAsJsonObject();
                String name = str(j, "name");
                List<String> where = new ArrayList<>();
                String bags = str(j, "bags"), deaths = str(j, "deaths"), upe = str(j, "upe");
                where.add("bags go to " + (bags.isEmpty() ? "no channel yet (an admin can set one with /pup channel)" : bags));
                if (!deaths.isEmpty()) where.add("guild deaths to " + deaths);
                where.add(upe.isEmpty() ? "you don't have a UPE channel yet" : "UPE posts to " + upe);
                out.add(new Line(bags.isEmpty() ? Mark.WARN : Mark.OK,
                        "Biscuit knows your link" + (name.isEmpty() ? "" : " (it's " + name + "'s)"), cap(String.join(", ", where)) + "."));
            } catch (Exception e) {
                out.add(new Line(Mark.OK, "Biscuit knows your link", null));
            }
        } else if (code == 403) {
            out.add(new Line(Mark.BAD, "Biscuit doesn't know your link any more",
                    "It was replaced or removed. Type /pup link in Discord and paste the new link in Settings > Bag posts."));
        } else if (code == 404) {
            out.add(new Line(Mark.OK, "Biscuit is answering", "It's an older Biscuit, so it couldn't say more than that."));
        } else if (code == 429) {
            out.add(new Line(Mark.INFO, "Biscuit is answering", "You checked a lot just now: try again in a minute for the details."));
        } else if (code < 0) {
            out.add(new Line(Mark.BAD, "Couldn't reach Biscuit (" + host(bc[0]) + ")",
                    "Check your internet connection. If other sites work, Biscuit may be restarting: femcore.gay/status says whether it's up."));
        } else {
            out.add(new Line(Mark.BAD, "Biscuit answered with a problem (" + code + ")", "Try again in a few minutes (femcore.gay/status says whether Biscuit is up), or Copy debug info and send it to Sophie."));
        }
    }

    private static void leaderboard(Host h, List<Line> out) {
        if (!h.leaderboardJoined()) {
            out.add(new Line(Mark.INFO, "You're not on the friends leaderboard", "Tick \"Join the friends leaderboard\" in Settings to be on femcore.gay."));
            return;
        }
        String problem = h.leaderboardProblem();
        long at = Leaderboard.lastSentAt();
        if (problem != null) out.add(new Line(Mark.WARN, "Friends leaderboard: " + problem, null));
        else if (at > 0) out.add(new Line(Mark.OK, "Friends leaderboard got your totals " + ago(at), null));
        else if (h.biscuitLink() == null) out.add(new Line(Mark.WARN, "The friends leaderboard needs a Biscuit link", "Type /pup link in Discord."));
        else out.add(new Line(Mark.INFO, "Nothing sent to the friends leaderboard yet", "It sends once you've played a bit with the pup watching."));
    }

    private static void online(Host h, List<Line> out) {
        if (!h.onlineOn()) {
            out.add(new Line(Mark.INFO, "Telling Biscuit when you're online is off", null));
            return;
        }
        int code = h.onlineLast();
        if (code / 100 == 2) out.add(new Line(Mark.OK, "Biscuit got your online status " + ago(h.onlineLastAt()), null));
        else if (code == 0) out.add(new Line(Mark.INFO, "Online status hasn't been sent yet", "It goes about once a minute while you're in game."));
        else if (code < 0) out.add(new Line(Mark.WARN, "Online status couldn't reach Biscuit " + ago(h.onlineLastAt()), null));
        else out.add(new Line(Mark.WARN, "Biscuit refused your online status (" + code + ")", code == 403 ? "Type /pup link in Discord for a fresh link." : null));
    }

    private static void game(Host h, List<Line> out) {
        boolean windows = System.getProperty("os.name", "").toLowerCase(Locale.ROOT).contains("win");
        if (windows && !npcapInstalled()) {
            out.add(new Line(Mark.BAD, "Npcap isn't installed",
                    "The pup needs it to see the game. Get it from npcap.com and tick \"WinPcap API-compatible mode\", then restart your PC."));
            return;
        }
        if (!h.watching()) {
            out.add(new Line(Mark.WARN, "The pup isn't watching", "Press Start watching on Home."));
            return;
        }
        long seen = packets.packetcapture.PacketProcessor.lastPacketAt;
        if (seen > 0 && System.currentTimeMillis() - seen < 90_000) {
            out.add(new Line(Mark.OK, "The pup can see the game", "Last heard from it " + ago(seen) + "."));
            return;
        }
        List<String> why = windows ? NetCheck.run() : new ArrayList<>();
        out.add(new Line(Mark.BAD, seen > 0 ? "The pup hasn't seen the game since " + ago(seen) : "The pup can't see the game yet",
                why.isEmpty() ? "Log in to a character, change area once (the Nexus works), then check again." : cap(String.join(" ", why))));
    }

    private static void update(Host h, List<Line> out) {
        String[] newer = new String[1];
        String[] problem = new String[1];
        CountDownLatch done = new CountDownLatch(1);
        UpdateCheck.check(h.updateRepo(), (tag, page, jar) -> {
            newer[0] = tag;
            done.countDown();
        }, done::countDown, p -> {
            problem[0] = p;
            done.countDown();
        });
        try {
            done.await(15, TimeUnit.SECONDS);
        } catch (InterruptedException ignored) {
        }
        if (newer[0] != null) out.add(new Line(Mark.WARN, AppName.get() + " " + UpdateCheck.name(newer[0]) + " is out (you have " + UpdateCheck.name() + ")",
                "Press the update button at the top of Home."));
        else if (problem[0] != null || done.getCount() > 0) out.add(new Line(Mark.INFO, "Couldn't check for updates right now",
                "You have " + UpdateCheck.name() + "."));
        else out.add(new Line(Mark.OK, "Up to date (" + UpdateCheck.name() + ")", null));
    }

    /** 2.34.28: the PC's memory, and the jar on an old Java. */
    private static void pc(List<Line> out) {
        int used = PcHealth.memoryPercent();
        if (used >= PcHealth.HIGH_PERCENT) {
            out.add(new Line(Mark.WARN, "Your PC is low on memory (" + used + "% used, " + PcHealth.memoryText() + ")",
                    "The game, the pup and everything else slow down when memory is this full. Close Chrome and other apps you're not "
                            + "using while you play, turn off Discord's hardware acceleration, and restart the game every few hours."));
        } else if (used >= 0) {
            out.add(new Line(Mark.OK, "Your PC has memory to spare (" + used + "% used)", null));
        }
        if (PcHealth.oldJavaJar()) {
            out.add(new Line(Mark.WARN, "You're running the jar on Java " + System.getProperty("java.version"),
                    "The White Bag Puppy exe from femcore.gay is faster and uses less memory. It brings its own newer Java and keeps all your data."));
        }
    }

    private static void folder(List<Line> out) {
        File dir = new File("").getAbsoluteFile();
        try {
            File t = File.createTempFile("pupcheck", ".tmp", dir);
            Files.delete(t.toPath());
            out.add(new Line(Mark.OK, "The pup can save in its folder", null));
        } catch (Exception e) {
            out.add(new Line(Mark.BAD, "The pup can't save in its folder",
                    "Settings and logs won't stick. Move the pup's folder somewhere like Documents (not Program Files) and open it from there."));
        }
    }

    // ---------------------------------------------------------------- showing it

    /** The results as HTML for CuteDialog. */
    static String html(List<Line> lines) {
        StringBuilder b = new StringBuilder("<html><div style='width:420px'>");
        for (Line l : lines) {
            String colour = l.mark == Mark.OK ? "#3E9E68" : l.mark == Mark.WARN ? "#C98A14" : l.mark == Mark.BAD ? "#D6455F" : "#8A7FA0";
            String sign = l.mark == Mark.OK ? "\u2714" : l.mark == Mark.WARN ? "!" : l.mark == Mark.BAD ? "\u2716" : "\u2022";
            b.append("<p style='margin-bottom:7px'><font face='Dialog' color='").append(colour).append("'><b>").append(sign)
                    .append("</b></font>&nbsp; <b>").append(esc(l.title)).append("</b>");
            if (!l.detail.isEmpty()) b.append("<br>").append(esc(l.detail));
            b.append("</p>");
        }
        return b.append("</div></html>").toString();
    }

    /** "3 problems, 1 thing to look at" style summary for the log. */
    static String summary(List<Line> lines) {
        int bad = 0, warn = 0;
        for (Line l : lines) {
            if (l.mark == Mark.BAD) bad++;
            if (l.mark == Mark.WARN) warn++;
        }
        if (bad == 0 && warn == 0) return "everything looks good!";
        List<String> p = new ArrayList<>();
        if (bad > 0) p.add(bad + (bad == 1 ? " problem" : " problems"));
        if (warn > 0) p.add(warn + (warn == 1 ? " thing" : " things") + " to look at");
        return String.join(" and ", p) + ".";
    }

    // ---------------------------------------------------------------- debug info

    private static final String[] HIDDEN_KEYS = {"url", "webhook", "ping", "code", "key", "token", "pass", "secret", "email",
            "atti.ua", "user.home"};

    /** The text Copy debug info puts on the clipboard. Links, codes and personal bits are hidden. */
    static String debugInfo(Host h, Properties settings, String log, List<String> accounts) {
        StringBuilder b = new StringBuilder();
        b.append("White Bag Puppy debug info (").append(new java.text.SimpleDateFormat("yyyy-MM-dd HH:mm").format(new Date())).append(")\n");
        b.append("Version: ").append(UpdateCheck.name()).append(UpdateCheck.name().equals(UpdateCheck.VERSION) ? "" : " (" + UpdateCheck.VERSION + ")").append(Theme.MONO ? ", Mono" : Theme.MIDNIGHT ? ", Midnight" : Theme.GLASS ? ", Glass" : ", Plushie").append(Theme.DARK ? ", dark" : ", light").append('\n');
        b.append("System: ").append(System.getProperty("os.name")).append(' ').append(System.getProperty("os.version"))
                .append(", Java ").append(System.getProperty("java.version")).append(" (").append(System.getProperty("os.arch")).append(")\n");
        b.append("Running from: ").append(redact(new File("").getAbsolutePath())).append(Updater.runningJar() == null ? " (not the jar)" : "").append('\n');
        b.append("Npcap: ").append(npcapInstalled() ? "installed" : "NOT found").append('\n');
        long seen = packets.packetcapture.PacketProcessor.lastPacketAt;
        b.append("Watching: ").append(h.watching() ? "yes" : "no").append(", game last seen: ").append(seen > 0 ? ago(seen) : "never").append('\n');
        b.append("Characters: ").append(accounts.isEmpty() ? "none yet" : String.join(", ", accounts)).append('\n');
        String link = h.biscuitLink();
        b.append("Posts: ").append(link != null ? "Biscuit link (" + host(link) + ")" : h.plainWebhook() != null ? "Discord webhook" : "nowhere (no link)").append('\n');
        b.append("Leaderboard: ").append(h.leaderboardJoined() ? "joined" : "not joined");
        if (h.leaderboardProblem() != null) b.append(", problem: ").append(redact(h.leaderboardProblem()));
        else if (Leaderboard.lastSentAt() > 0) b.append(", last sent ").append(ago(Leaderboard.lastSentAt()));
        b.append('\n');
        b.append("Online status: ").append(h.onlineOn() ? "on" : "off");
        if (h.onlineLast() != 0) b.append(", last answer ").append(h.onlineLast() < 0 ? "none (couldn't reach)" : String.valueOf(h.onlineLast())).append(' ').append(ago(h.onlineLastAt()));
        b.append('\n');
        b.append("Posts waiting: ").append(Outbox.waiting()).append('\n');
        int mem = PcHealth.memoryPercent();
        if (mem >= 0) b.append("PC memory: ").append(mem).append("% used (").append(PcHealth.memoryText()).append(")\n");
        if (MeTracker.mostBehindMs > 0) b.append("Most behind the game: ").append(MeTracker.mostBehindMs / 1000.0).append(" s\n");

        List<Line> check = last;
        if (check != null) {
            b.append("\nConnection check (").append(ago(lastAt)).append("):\n");
            for (Line l : check) b.append("  ").append(redact(l.toString())).append('\n');
        }

        b.append("\nSettings (links and ids hidden):\n");
        for (String k : new TreeSet<>(settings.stringPropertyNames())) {
            String v = settings.getProperty(k, "");
            if (k.startsWith("lastDrop.") || k.startsWith("recap.last.") || k.startsWith("atti.") || k.equals("chat.pings")) continue;
            boolean hide = false;
            for (String s : HIDDEN_KEYS) if (k.toLowerCase(Locale.ROOT).contains(s)) hide = true;
            if (hide) v = v.trim().isEmpty() ? "(empty)" : "(set)";
            else v = redact(v);
            if (v.length() > 80) v = v.substring(0, 80) + "...";
            b.append("  ").append(k).append(" = ").append(v).append('\n');
        }

        String crash = crashTail();
        if (crash != null) b.append("\nLast crash report (end):\n").append(redact(crash)).append('\n');

        if (log != null && !log.isEmpty()) {
            String[] lines = log.split("\n");
            int from = Math.max(0, lines.length - 80);
            b.append("\nLog (last ").append(lines.length - from).append(" lines):\n");
            for (int i = from; i < lines.length; i++) b.append(redact(lines[i])).append('\n');
        }
        return b.toString();
    }

    private static final Pattern URL = Pattern.compile("https?://([^/\\s?#]+)[^\\s)\"']*");
    private static final Pattern BARE_LINK = Pattern.compile("(?i)\\b((?:[\\w-]+\\.)+(?:gay|com|app|net|org|dev|io))/(?:pup|recap|api)[^\\s)\"']*");
    private static final Pattern CODE = Pattern.compile("(?i)\\b(code|key|token)=[\\w.-]+");
    private static final Pattern WBP_CODE = Pattern.compile("\\bWBP-[\\w-]+");
    private static final Pattern EMAIL = Pattern.compile("[\\w.+-]+@[\\w-]+\\.[\\w.]+");
    private static final Pattern SNOWFLAKE = Pattern.compile("\\b\\d{17,20}\\b");

    /** Hides links (keeps the site's name), link codes, keys, email addresses, Discord ids and the Windows user name. */
    static String redact(String s) {
        if (s == null) return "";
        String home = System.getProperty("user.home", "");
        if (home.length() > 3) s = s.replace(home, "%USERPROFILE%");
        s = s.replaceAll("(?i)([A-Z]:\\\\Users\\\\)[^\\\\\\s]+", "$1<you>").replaceAll("(/home/|/Users/)[^/\\s]+", "$1<you>");
        Matcher m = URL.matcher(s);
        StringBuffer sb = new StringBuffer();
        while (m.find()) m.appendReplacement(sb, Matcher.quoteReplacement(m.group(1) + "/(hidden)"));
        m.appendTail(sb);
        s = BARE_LINK.matcher(sb.toString()).replaceAll("$1/(hidden)");
        s = CODE.matcher(s).replaceAll("$1=(hidden)");
        s = WBP_CODE.matcher(s).replaceAll("WBP-(hidden)");
        s = EMAIL.matcher(s).replaceAll("(email hidden)");
        s = SNOWFLAKE.matcher(s).replaceAll("(id hidden)");
        return s;
    }

    private static String crashTail() {
        for (File f : new File[]{new File("crash-report.txt"), Crash.jarFolder() == null ? null : new File(Crash.jarFolder(), "crash-report.txt")}) {
            if (f == null || !f.isFile()) continue;
            try {
                List<String> l = Files.readAllLines(f.toPath(), StandardCharsets.UTF_8);
                StringBuilder b = new StringBuilder("  (" + ago(f.lastModified()) + ")\n");
                for (int i = Math.max(0, l.size() - 30); i < l.size(); i++) b.append("  ").append(l.get(i)).append('\n');
                return b.toString().replaceAll("\n$", "");
            } catch (Exception ignored) {
            }
        }
        return null;
    }

    // ---------------------------------------------------------------- helpers

    static boolean npcapInstalled() {
        if (!System.getProperty("os.name", "").toLowerCase(Locale.ROOT).contains("win")) return true;
        String root = System.getenv().getOrDefault("SystemRoot", "C:\\Windows");
        return new File(root, "System32\\Npcap\\wpcap.dll").isFile() || new File(root, "System32\\wpcap.dll").isFile();
    }

    /** {"https://host", "code"} from a Biscuit link, or null. */
    static String[] baseAndCode(String link) {
        Matcher m = Pattern.compile("^(https?://[^/?#\\s]+)/pup/post\\?code=([\\w-]+)").matcher(link.trim());
        return m.find() ? new String[]{m.group(1), m.group(2)} : null;
    }

    /** GET: the HTTP status (-1 if it couldn't connect); the answer goes in body if given. */
    private static int get(String url, StringBuilder body) {
        try {
            HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
            c.setConnectTimeout(8000);
            c.setReadTimeout(10000);
            c.setRequestProperty("User-Agent", "WhiteBagPuppy/" + UpdateCheck.VERSION);
            int code = c.getResponseCode();
            if (body != null && code / 100 == 2) {
                try (InputStream in = c.getInputStream()) {
                    java.io.ByteArrayOutputStream all = new java.io.ByteArrayOutputStream();
                    byte[] buf = new byte[4096];
                    int n;
                    while ((n = in.read(buf)) > 0 && all.size() < 20_000) all.write(buf, 0, n);
                    body.append(new String(all.toByteArray(), StandardCharsets.UTF_8));
                }
            }
            return code;
        } catch (Exception e) {
            return -1;
        }
    }

    private static String str(JsonObject j, String k) {
        return j.has(k) && !j.get(k).isJsonNull() ? j.get(k).getAsString() : "";
    }

    private static String host(String url) {
        Matcher m = Pattern.compile("^https?://([^/?#\\s]+)").matcher(url.trim());
        return m.find() ? m.group(1) : "?";
    }

    static String ago(long at) {
        long s = Math.max(0, (System.currentTimeMillis() - at) / 1000);
        if (s < 60) return s <= 1 ? "just now" : s + " seconds ago";
        if (s < 3600) return (s / 60) + (s / 60 == 1 ? " minute ago" : " minutes ago");
        if (s < 86400) return (s / 3600) + (s / 3600 == 1 ? " hour ago" : " hours ago");
        return (s / 86400) + (s / 86400 == 1 ? " day ago" : " days ago");
    }

    private static String cap(String s) {
        return s.isEmpty() ? s : Character.toUpperCase(s.charAt(0)) + s.substring(1);
    }

    private static String esc(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }
}
