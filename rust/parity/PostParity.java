package whitebag;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * The pup's posts as the reference for rust/wbp-post: reads inputs written by wbp-post/tests/java_parity.rs and
 * prints what the Java makes, one line each. Run in a folder whose assets/xml holds the item fixture.
 *
 *   links <file>   each line a link (hex): isValidUrl isDiscordWebhook isBiscuitLink withScheme forKind(badges) isValidDiscordId
 *   hints <file>   each line "discord code bytes": hint
 *   bags <file>    each line a bag: "objectId bagType droppedAt mention map player flags note detail newItems items"
 *                  (text as hex, - for none; flags bag/loot/icon as 0/1; items "id:entry,..." with entries as hex)
 *   multipart <file>  each line "boundary json files" (files "name:hex,..."): the body, as hex
 *   icons <file>   each line "box w h argbhex": LootImage.gameIcon(sprite, box, no glow) as "w h argbhex"
 *   deaths <file>  each line a death: "n url gearQuery name classType level baseFame totalFame killer stats lastHits gear data test
 *                  sprites look" (text as hex, - for none; gear "a,b,c,d"; data "hex,hex,..." or -; sprites "id=w.h.argb;...";
 *                  look "skin,tex1,tex2", 2.34.54)
 *                  through WhiteBagNotifier.postDeath: "url json" (hex), writing death-n.png if it has a picture
 *   diary <file>   each line "home msg" (hex): what LogFile.add syncs to the Bag Diary, without the time stamp
 *                  (Doctor.redact(LogTabs.noEmoji(msg)) on one line, with user.home set to home)
 *   cards <file>   each line a card: "n bagType bagSprite items", items "id:name:badge:rgb:enchant:sprite;..."
 *                  (sprites "w.h.argbhex" or -); writes card-n.png, bag-n.png, icon-n.png beside the file
 */
public class PostParity {
    static String unhex(String h) {
        if (h.equals("-")) return null;
        return new String(bytes(h), StandardCharsets.UTF_8);
    }

    static byte[] bytes(String h) {
        byte[] b = new byte[h.length() / 2];
        for (int i = 0; i < b.length; i++) b[i] = (byte) Integer.parseInt(h.substring(2 * i, 2 * i + 2), 16);
        return b;
    }

    static String hex(String s) {
        return s == null ? "-" : hex(s.getBytes(StandardCharsets.UTF_8));
    }

    static String hex(byte[] b) {
        StringBuilder out = new StringBuilder();
        for (byte x : b) out.append(String.format("%02x", x & 0xff));
        return out.toString();
    }

    public static void main(String[] a) throws Exception {
        if (a[0].equals("bags") || a[0].equals("deaths")) {
            // the game files, as the pup reads them
            Method m = assets.AssetExtractor.class.getDeclaredMethod("extractAssetsFromXML");
            m.setAccessible(true);
            m.invoke(null);
            assets.IdToAsset.reloadAssets();
            ItemXml.ids();
        }
        cardsDir = Paths.get(a[1]).toAbsolutePath().getParent().toString();
        StringBuilder out = new StringBuilder();
        for (String line : Files.readAllLines(Paths.get(a[1]))) {
            String r;
            try {
                r = one(a[0], line);
            } catch (Throwable e) {
                r = "THROWS " + e;
            }
            out.append(r).append('\n');
        }
        System.out.print(out);
        System.out.flush();
        System.exit(0);
    }

    static String one(String cmd, String line) throws Exception {
        String[] p = line.split(" ", -1);
        switch (cmd) {
            case "links": {
                String u = unhex(p[0]);
                return DiscordWebhook.isValidUrl(u) + " " + DiscordWebhook.isDiscordWebhook(u) + " " + DiscordWebhook.isBiscuitLink(u)
                        + " " + hex(DiscordWebhook.withScheme(u)) + " " + hex(DiscordWebhook.forKind(u, "badges")) + " "
                        + DiscordWebhook.isValidDiscordId(u) + " " + hex(BiscuitLinks.movedBiscuit(u));
            }
            case "diary": {
                System.setProperty("user.home", unhex(p[0]));
                return hex(Doctor.redact(LogTabs.noEmoji(unhex(p[1]))).replace('\n', ' ').replace('\r', ' '));
            }
            case "hints":
                return hex(DiscordWebhook.hint(p[0].equals("1"), Integer.parseInt(p[1]), Integer.parseInt(p[2])));
            case "multipart": {
                java.util.Map<String, byte[]> files = new java.util.LinkedHashMap<>();
                if (!p[2].isEmpty()) for (String f : p[2].split(",")) {
                    String[] nv = f.split(":", 2);
                    files.put(unhex(nv[0]), bytes(nv[1]));
                }
                return hex(DiscordWebhook.multipart(unhex(p[0]), unhex(p[1]), files));
            }
            case "icons": {
                java.awt.image.BufferedImage img = image(p[1] + "." + p[2] + "." + p[3]);
                java.awt.image.BufferedImage out = LootImage.gameIcon(img, Integer.parseInt(p[0]), null);
                return out == null ? "null" : out.getWidth() + " " + out.getHeight() + " " + argb(out);
            }
            case "posturl": {
                // settings: webhook.url deaths.url badges.url contest.webhook biscuit.preferWebhooks, then own and kind
                Object pup = notifier();
                Field sf = WhiteBagNotifier.class.getDeclaredField("settings");
                sf.setAccessible(true);
                java.util.Properties s = new java.util.Properties();
                String[] keys = {"webhook.url", "deaths.url", "badges.url", "contest.webhook", "biscuit.preferWebhooks"};
                for (int k = 0; k < keys.length; k++) if (!p[k].equals("-")) s.setProperty(keys[k], unhex(p[k]));
                sf.set(pup, s);
                Method m = WhiteBagNotifier.class.getDeclaredMethod("postUrl", String.class, String.class);
                m.setAccessible(true);
                return hex((String) m.invoke(pup, unhex(p[5]), unhex(p[6])));
            }
            case "deaths": {
                final java.util.Map<Integer, java.awt.image.BufferedImage> sprites = new java.util.HashMap<>();
                if (!p[14].isEmpty()) for (String sp : p[14].split(";")) {
                    String[] kv = sp.split("=", 2);
                    sprites.put(Integer.parseInt(kv[0]), image(kv[1]));
                }
                LootImage.sprites = sprites::get;
                String[] gs = p[11].split(",");
                int[] gear = new int[gs.length];
                for (int k = 0; k < gs.length; k++) gear[k] = Integer.parseInt(gs[k]);
                String[] data = null;
                if (!p[12].equals("-")) {
                    String[] hs = p[12].split(",", -1);
                    data = new String[hs.length];
                    for (int k = 0; k < hs.length; k++) data[k] = unhex(hs[k]);
                }
                final String[] got = new String[3];
                final byte[][] pic = new byte[1][];
                DiscordWebhook capture = new DiscordWebhook(m -> { }) {
                    @Override
                    public void sendJson(String url, String json, java.util.Map<String, byte[]> files, String what) {
                        got[0] = url;
                        got[1] = json;
                        got[2] = what;
                        pic[0] = files.get("death.png");
                    }
                };
                Object pup = notifier();
                Field wf = WhiteBagNotifier.class.getDeclaredField("webhook");
                wf.setAccessible(true);
                wf.set(pup, capture);
                String[] lk = p[15].split(",");
                int[] look = {Integer.parseInt(lk[0]), Integer.parseInt(lk[1]), Integer.parseInt(lk[2])};
                Method pd = WhiteBagNotifier.class.getDeclaredMethod("postDeath", String.class, String.class, String.class, int.class, int[].class,
                        int.class, int.class, int.class, String.class, String.class, String.class, int[].class, String[].class, boolean.class);
                pd.setAccessible(true);
                pd.invoke(pup, unhex(p[1]), unhex(p[2]), unhex(p[3]), Integer.parseInt(p[4]), look, Integer.parseInt(p[5]), Integer.parseInt(p[6]),
                        Integer.parseInt(p[7]), unhex(p[8]), unhex(p[9]), unhex(p[10]), gear, data, p[13].equals("1"));
                if (pic[0] != null) Files.write(Paths.get(cardsDir).resolve("death-" + p[0] + ".png"), pic[0]);
                return hex(got[0]) + " " + hex(got[1]) + " " + got[2];
            }
            case "cards": {
                java.nio.file.Path dir = Paths.get(cardsDir);
                final java.util.Map<Integer, java.awt.image.BufferedImage> sprites = new java.util.HashMap<>();
                int bagType = Integer.parseInt(p[1]);
                if (!p[2].equals("-")) sprites.put(bagType, image(p[2]));
                List<ItemInfo> list = new ArrayList<>();
                if (!p[3].isEmpty()) for (String it : p[3].split(";")) {
                    String[] f = it.split(":", -1);
                    int id = Integer.parseInt(f[0]);
                    if (!f[5].equals("-")) sprites.put(id, image(f[5]));
                    ItemInfo info = new ItemInfo(id, unhex(f[1]), unhex(f[2]), new java.awt.Color(Integer.parseInt(f[3], 16)), Enchant.valueOf(f[4]));
                    list.add(info);
                }
                LootImage.sprites = sprites::get;
                byte[] card = LootImage.lootPng(list), bag = LootImage.bagPng(bagType), icon = LootImage.bagIconPng(bagType);
                if (card != null) Files.write(dir.resolve("card-" + p[0] + ".png"), card);
                if (bag != null) Files.write(dir.resolve("bag-" + p[0] + ".png"), bag);
                if (icon != null) Files.write(dir.resolve("icon-" + p[0] + ".png"), icon);
                return (card != null) + " " + (bag != null) + " " + (icon != null);
            }
            default: {
                int objectId = Integer.parseInt(p[0]);
                BagType type = BagType.byObjectType(Integer.parseInt(p[1]));
                long droppedAt = Long.parseLong(p[2]);
                String mention = unhex(p[3]);
                BagDrop d = new BagDrop(objectId, type, unhex(p[4]), unhex(p[5]));
                Field at = BagDrop.class.getDeclaredField("droppedAt");
                at.setAccessible(true);
                at.setLong(d, droppedAt);
                boolean bag = p[6].charAt(0) == '1', loot = p[6].charAt(1) == '1', icon = p[6].charAt(2) == '1';
                d.mapGuessed = p[6].length() > 3 && p[6].charAt(3) == '1'; // 2.34.34: "Secluded Thicket (guessed)"
                d.note = unhex(p[7]);
                d.detail = unhex(p[8]);
                if (!p[9].equals("-")) {
                    List<String> fresh = new ArrayList<>();
                    for (String n : p[9].split(",", -1)) fresh.add(unhex(n));
                    d.newToCollection = fresh;
                }
                // the first 8 items in the bag's slots, the rest from its overflow bag
                String[] items = p[10].isEmpty() ? new String[0] : p[10].split(",");
                d.applyStats(stats(Arrays.copyOfRange(items, 0, Math.min(8, items.length))));
                if (items.length > 8) {
                    BagDrop over = new BagDrop(objectId + 1, type, "", "");
                    over.applyStats(stats(Arrays.copyOfRange(items, 8, items.length)));
                    d.absorb(over);
                }
                return DiscordWebhook.bagJson(mention, d, d.items(), bag, loot, icon);
            }
        }
    }

    static String cardsDir = ".";
    static Object notifier;

    /** The pup's main class without running its constructor (no window): only for its post-making methods. */
    static Object notifier() throws Exception {
        if (notifier != null) return notifier;
        Field f = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
        f.setAccessible(true);
        Object unsafe = f.get(null);
        notifier = unsafe.getClass().getMethod("allocateInstance", Class.class).invoke(unsafe, WhiteBagNotifier.class);
        return notifier;
    }

    /** A sprite from "w.h.argbhex". */
    static java.awt.image.BufferedImage image(String s) {
        String[] f = s.split("\\.");
        int w = Integer.parseInt(f[0]), h = Integer.parseInt(f[1]);
        java.awt.image.BufferedImage img = new java.awt.image.BufferedImage(w, h, java.awt.image.BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++)
                img.setRGB(x, y, (int) Long.parseLong(f[2].substring((y * w + x) * 8, (y * w + x) * 8 + 8), 16));
        return img;
    }

    static String argb(java.awt.image.BufferedImage img) {
        StringBuilder s = new StringBuilder();
        for (int y = 0; y < img.getHeight(); y++)
            for (int x = 0; x < img.getWidth(); x++) s.append(String.format("%08x", img.getRGB(x, y)));
        return s.toString();
    }

    /** Slot stats and the rarity data for up to 8 items ("id:entryhex"). */
    static packets.data.StatData[] stats(String[] items) {
        packets.data.StatData[] st = new packets.data.StatData[items.length + 1];
        StringBuilder unique = new StringBuilder();
        for (int k = 0; k < items.length; k++) {
            String[] iv = items[k].split(":", 2);
            st[k] = new packets.data.StatData();
            st[k].statTypeNum = 8 + k;
            st[k].statValue = Integer.parseInt(iv[0]);
            if (k > 0) unique.append(',');
            unique.append(unhex(iv[1]));
        }
        st[items.length] = new packets.data.StatData();
        st[items.length].statTypeNum = 80;
        st[items.length].stringStatValue = unique.toString();
        return st;
    }
}
