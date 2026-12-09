package whitebag;

import assets.flattbuffer.AnimatedSprite;
import assets.flattbuffer.Position;
import assets.flattbuffer.Sprite;
import assets.flattbuffer.SpriteSheet;
import assets.flattbuffer.SpriteSheetRoot;

import java.awt.image.BufferedImage;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * A character drawn with its dyes, the way the game does it.
 *
 * <p>The game sends each player's dyes (TEX1/TEX2) as the dye item's id (0x1288 for a Large Crown Cloth), which is
 * looked up in the game's XML for that item's own Tex1/Tex2 value.
 *
 * <p>Each character sprite has a mask in characters_masks.png: red marks the clothing (TEX1), green the accessory
 * (TEX2), and the channel's strength is the shading. A dye value is {@code 0xSSIIIIII}: size 1 means a plain colour
 * ({@code II} = RGB); sizes 4, 5, 9 and 10 mean a cloth, pattern {@code I} of the "textile{S}x{S}" sheet, tiled
 * across the sprite. 0 means no dye.
 *
 * <p>Puppy's sprite reader skips the mask positions, so they're read here from the same spritesheetf. The sheets
 * themselves come through {@link assets.ImageBuffer}, which already holds them, so nothing big is loaded twice.
 * Anything missing gives null and the caller draws the plain sprite.
 */
final class DyedLook {
    private DyedLook() {
    }

    private static final String SHEET_FILE = "assets/flatbuffer/spritesheetf";
    /** Atlas ids in spritesheetf: 1 groundTiles, 2 characters, 3 characters_masks, 4 mapObjects. */
    static final int MASK_ATLAS = 3;

    /** Where a sprite is and where its mask is: {x, y, w, h, atlas, mx, my, mw, mh, maskAtlas}. */
    private static Map<String, int[]> spots;
    private static boolean tried;
    /** Goes up whenever the sheets are read again, so pictures made from the old ones aren't reused. */
    static volatile int generation;
    private static final Map<String, BufferedImage> cache = new LinkedHashMap<String, BufferedImage>(64, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<String, BufferedImage> e) {
            return size() > 300;
        }
    };
    private static final BufferedImage NONE = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB);

    /** The object's sprite (skin or class) recoloured with the dyes, unscaled, or null if it can't be made. */
    static synchronized BufferedImage sprite(int type, int tex1, int tex2) {
        if (type <= 0 || (tex1 == 0 && tex2 == 0)) return null;
        String key = type + ":" + tex1 + ":" + tex2;
        BufferedImage hit = cache.get(key);
        if (hit != null) return hit == NONE ? null : hit;
        BufferedImage out = null;
        StringBuilder why = new StringBuilder();
        try {
            out = make(type, tex1, tex2, why);
        } catch (Throwable e) {
            why.append("failed: ").append(e);
            out = null;
        }
        log(String.format("look 0x%x tex1 0x%x tex2 0x%x -> %s", type, tex1, tex2, out != null ? "dyed. " + why : why));
        cache.put(key, out == null ? NONE : out);
        return out;
    }

    // ------------------------------------------------------------------ dye-debug.txt

    private static final String DEBUG_FILE = "dye-debug.txt";
    private static final java.util.Set<String> logged = new java.util.HashSet<>();
    private static int debugLines;

    /** Notes a line in dye-debug.txt (once each, at most 400 a session), for working out why a dye doesn't show. */
    static synchronized void log(String line) {
        if (!logged.add(line) || debugLines++ > 400) return;
        try {
            if (debugLines == 1) {
                Files.write(Paths.get(DEBUG_FILE), ("White Bag Puppy " + UpdateCheck.VERSION + " dye check, "
                        + new java.util.Date() + "\n").getBytes(java.nio.charset.StandardCharsets.UTF_8));
            }
            Files.write(Paths.get(DEBUG_FILE), (line + "\n").getBytes(java.nio.charset.StandardCharsets.UTF_8),
                    java.nio.file.StandardOpenOption.CREATE, java.nio.file.StandardOpenOption.APPEND);
        } catch (Throwable ignored) {
        }
    }

    private static final java.util.Set<String> statsLogged = new java.util.HashSet<>();

    /**
     * Every stat a player arrives with (once per player), to find which one carries the dyes: the game's own dye values
     * are 0x01RRGGBB for colours and 0x04/05/09/0A000000 + n for cloths.
     */
    static synchronized void logStats(String who, packets.data.StatData[] stats) {
        if (stats == null || stats.length < 10 || !statsLogged.add(who) || statsLogged.size() > 40) return;
        StringBuilder sb = new StringBuilder("stats for ").append(who).append(':');
        for (packets.data.StatData d : stats) {
            if (d == null) continue;
            sb.append(' ').append(d.statTypeNum).append('=');
            if (d.stringStatValue != null && !d.stringStatValue.isEmpty()) {
                String v = d.stringStatValue.replace('\n', ' ');
                sb.append('"').append(v.length() > 40 ? v.substring(0, 40) + "..." : v).append('"');
            } else {
                sb.append("0x").append(Integer.toHexString(d.statValue));
                if (d.statValueTwo != 0) sb.append('/').append(d.statValueTwo);
            }
        }
        log(sb.toString());
    }

    /** A picture's pixels as hex rows (ARGB), for the debug file. */
    private static String grid(BufferedImage i) {
        StringBuilder sb = new StringBuilder();
        for (int y = 0; y < i.getHeight(); y++) {
            sb.append("\n    ");
            for (int x = 0; x < i.getWidth(); x++) sb.append(String.format("%08x ", i.getRGB(x, y)));
        }
        return sb.toString();
    }

    /** Forgets everything read, after the game files change. */
    static synchronized void reset() {
        spots = null;
        tried = false;
        dyeItems = null;
        cache.clear();
        generation++;
    }

    private static BufferedImage make(int type, int tex1, int tex2, StringBuilder why) throws Exception {
        if (!LootImage.gameSpritesReady) return fail(why, "game sprites not ready yet");
        String sheet = assets.IdToAsset.getObjectTextureName(type, 0);
        if (sheet == null) return fail(why, "no texture for this object");
        int index = assets.IdToAsset.getObjectTextureIndex(type, 0);
        int[] at = spot(sheet, index);
        if (spots == null) return fail(why, "couldn't read " + SHEET_FILE);
        if (at == null) return fail(why, "no sprite " + sheet + "#" + index);
        why.append(sheet).append('#').append(index).append(" at ").append(at[0]).append(',').append(at[1]).append(' ')
                .append(at[2]).append('x').append(at[3]).append(" atlas ").append(at[4]);
        if (at[6] < 0 || at[7] <= 0 || at[8] <= 0) return fail(why, ", no mask");
        why.append(", mask at ").append(at[5]).append(',').append(at[6]).append(' ').append(at[7]).append('x').append(at[8]);
        if (!Files.exists(Paths.get("assets/sprites/characters_masks.png"))) return fail(why, ", assets/sprites/characters_masks.png missing");
        BufferedImage src = cut(new int[]{at[0], at[1], at[2], at[3], at[4]});
        BufferedImage mask = cut(new int[]{at[5], at[6], at[7], at[8], at[9]});
        if (src == null || LootImage.isBlank(src)) return fail(why, ", sprite blank");
        if (mask == null) return fail(why, ", mask unreadable");
        int used = 0;
        for (int y = 0; y < mask.getHeight(); y++)
            for (int x = 0; x < mask.getWidth(); x++) if ((mask.getRGB(x, y) & 0xFFFF00) != 0) used++;
        why.append(", mask has ").append(used).append(" red/green pixels");
        BufferedImage t1 = texture(tex1), t2 = texture(tex2);
        if (tex1 != 0 && t1 == null) why.append(", clothing dye not understood");
        if (tex2 != 0 && t2 == null) why.append(", accessory dye not understood");
        if (debugGrids++ < 6) why.append("\n  sprite:").append(grid(src)).append("\n  mask:").append(grid(mask));
        if (used == 0) return fail(why, " (empty mask)");
        return recolour(src, mask, t1, t2);
    }

    private static int debugGrids;

    private static BufferedImage fail(StringBuilder why, String reason) {
        why.append(reason);
        return null;
    }

    /**
     * Recolours a sprite: where the mask's red is set the clothing texture shows, shaded by the red; where its green is
     * set, the accessory texture, shaded by the green. Pixels outside the mask keep their colour. A null texture leaves
     * that part as it is.
     */
    static BufferedImage recolour(BufferedImage src, BufferedImage mask, BufferedImage t1, BufferedImage t2) {
        int w = src.getWidth(), h = src.getHeight();
        BufferedImage out = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int p = src.getRGB(x, y);
                if ((p >>> 24) != 0 && x < mask.getWidth() && y < mask.getHeight()) {
                    int m = mask.getRGB(x, y); // its alpha isn't used: the red and green carry it
                    int r = (m >> 16) & 0xFF, g = (m >> 8) & 0xFF;
                    if (r > 0 && t1 != null) p = shade(p, sample(t1, x, y), r);
                    if (g > 0 && t2 != null) p = shade(p, sample(t2, x, y), g);
                }
                out.setRGB(x, y, p);
            }
        }
        return out;
    }

    private static int sample(BufferedImage t, int x, int y) {
        return t.getRGB(x % t.getWidth(), y % t.getHeight());
    }

    /** The texture colour times the mask's strength, keeping the sprite pixel's own alpha. */
    private static int shade(int pixel, int tex, int strength) {
        int r = ((tex >> 16) & 0xFF) * strength / 255;
        int g = ((tex >> 8) & 0xFF) * strength / 255;
        int b = (tex & 0xFF) * strength / 255;
        return (pixel & 0xFF000000) | (r << 16) | (g << 8) | b;
    }

    /** Dye and cloth item id -> its Tex1/Tex2 value, from the game's XML. */
    private static Map<Integer, Integer> dyeItems;

    /** The dye value for a TEX stat: an item id is looked up; anything else is taken as the value itself. */
    static int dyeValue(int stat) {
        if (stat == 0 || (stat >>> 24) != 0) return stat;
        if (dyeItems == null) dyeItems = readDyeItems(Paths.get("assets/xml"));
        Integer v = dyeItems.get(stat);
        return v == null ? 0 : v;
    }

    private static final java.util.regex.Pattern OBJECT = java.util.regex.Pattern.compile(
            "<Object\\s+type=\"(0x[0-9a-fA-F]+)\"[^>]*>(.*?)</Object>", java.util.regex.Pattern.DOTALL);
    private static final java.util.regex.Pattern TEX = java.util.regex.Pattern.compile("<Tex[12]>\\s*(0x[0-9a-fA-F]+)\\s*</Tex[12]>");

    /** Every item in the XML with a Tex1 or Tex2 (the dyes and cloths), by item id. */
    static Map<Integer, Integer> readDyeItems(Path folder) {
        Map<Integer, Integer> m = new HashMap<>();
        try (java.util.stream.Stream<Path> files = Files.list(folder)) {
            for (Path f : (Iterable<Path>) files::iterator) {
                if (!f.toString().endsWith(".xml")) continue;
                String s = new String(Files.readAllBytes(f), java.nio.charset.StandardCharsets.UTF_8);
                if (!s.contains("<Tex1>") && !s.contains("<Tex2>")) continue;
                java.util.regex.Matcher o = OBJECT.matcher(s);
                while (o.find()) {
                    java.util.regex.Matcher t = TEX.matcher(o.group(2));
                    if (t.find()) m.put(Integer.decode(o.group(1)), (int) Long.parseLong(t.group(1).substring(2), 16));
                }
            }
        } catch (Throwable e) {
            log("couldn't read the dyes from assets/xml: " + e);
        }
        log("dye items read from assets/xml: " + m.size());
        return m;
    }

    /** A dye value as a tile: a 1x1 colour or a cloth pattern, or null for none / unknown. */
    static BufferedImage texture(int stat) throws Exception {
        int tex = dyeValue(stat);
        if (tex == 0) return null;
        int size = (tex >>> 24) & 0xFF, idx = tex & 0xFFFFFF;
        if (size == 1) {
            BufferedImage c = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB);
            c.setRGB(0, 0, 0xFF000000 | idx);
            return c;
        }
        int[] at = spot("textile" + size + "x" + size, idx);
        if (at == null) return null;
        BufferedImage t = cut(new int[]{at[0], at[1], at[2], at[3], at[4]});
        return t == null || LootImage.isBlank(t) ? null : t;
    }

    /** {x, y, w, h, atlas} out of the sheet it lives on, through Puppy's own (cached) sheet reader. */
    private static BufferedImage cut(int[] d) throws Exception {
        java.lang.reflect.Method m = assets.ImageBuffer.class.getDeclaredMethod("getSprite", int[].class);
        m.setAccessible(true);
        return (BufferedImage) m.invoke(null, (Object) d);
    }

    private static int[] spot(String sheet, int index) {
        if (spots == null && !tried) {
            tried = true;
            spots = read(Paths.get(SHEET_FILE));
        }
        return spots == null ? null : spots.get(sheet + "#" + index);
    }

    /**
     * Every sprite's spot and its mask's, keyed "sheet#index". Like Puppy's reader, plain sprites first and then the
     * animated ones, the last frame listed winning, so the dyed picture is the same frame as the plain one.
     */
    static Map<String, int[]> read(Path file) {
        try {
            if (!Files.exists(file)) return null;
            SpriteSheetRoot root = SpriteSheetRoot.getRootAsSpriteSheetRoot(ByteBuffer.wrap(Files.readAllBytes(file)));
            Map<String, int[]> m = new HashMap<>();
            for (int i = 0; i < root.spritesLength(); i++) {
                SpriteSheet s = root.sprites(i);
                String name = s.name();
                for (int k = 0; k < s.spritesLength(); k++) {
                    Sprite sp = s.sprites(k);
                    m.put(name + "#" + sp.index(), spot(sp));
                }
            }
            for (int i = 0; i < root.animatedSpritesLength(); i++) {
                AnimatedSprite a = root.animatedSprites(i);
                m.put(a.name() + "#" + a.index(), spot(a.sprites()));
            }
            return m;
        } catch (Throwable e) {
            System.out.println("Couldn't read the sprite masks: " + e);
            return null;
        }
    }

    private static int[] spot(Sprite sp) {
        Position p = sp.position(), mk = sp.maskPosition();
        int[] o = {(int) p.x(), (int) p.y(), (int) p.w(), (int) p.h(), (int) sp.aId(), 0, -1, 0, 0, MASK_ATLAS};
        if (mk != null && mk.w() > 0 && mk.h() > 0) {
            o[5] = (int) mk.x();
            o[6] = (int) mk.y();
            o[7] = (int) mk.w();
            o[8] = (int) mk.h();
        }
        return o;
    }
}
