package whitebag;

import javax.imageio.ImageIO;
import java.awt.image.BufferedImage;
import java.io.File;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.zip.DataFormatException;
import java.util.zip.Deflater;
import java.util.zip.Inflater;

/**
 * The game's sprite sheets, kept small. Puppy's own loader keeps each sheet fully unpacked for as long as the pup runs
 * (characters and map objects are 8192x4096: 128 MB each), though the pup only ever draws small pieces of them. Here
 * each sheet is read once, cut into tiles, and every tile with anything in it is kept compressed; a sprite unpacks just
 * the tiles it covers. A few recent tiles stay unpacked and the cut sprites are cached, so drawing stays quick.
 */
final class PackedSheets {
    private PackedSheets() {
    }

    static final int TILE = 256;
    /** Atlas ids in spritesheetf, and their files. */
    private static final String[] FILES = {null, "groundTiles", "characters", "characters_masks", "mapObjects"};

    private static final class Sheet {
        int width, height, cols;
        byte[][] tiles; // compressed ARGB, row by row; null where the tile is fully see-through
    }

    private static final Map<Integer, Sheet> sheets = new java.util.HashMap<>();
    private static final Map<Integer, Boolean> missing = new java.util.HashMap<>();
    private static final Map<Long, int[]> openTiles = new LinkedHashMap<Long, int[]>(32, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<Long, int[]> e) {
            return size() > 24; // ~6 MB unpacked at most
        }
    };
    private static final Map<String, BufferedImage> cut = new LinkedHashMap<String, BufferedImage>(256, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<String, BufferedImage> e) {
            return size() > 6000;
        }
    };
    private static final int[] EMPTY_TILE = new int[0];
    private static assets.SpriteFlatBuffer flat;

    /** An object's sprite (as the game draws it at rest), or null if the game files don't have one. */
    static BufferedImage of(int objectType) {
        try {
            String name = assets.IdToAsset.getObjectTextureName(objectType, 0);
            if (name == null) return null;
            int index = assets.IdToAsset.getObjectTextureIndex(objectType, 0);
            int[] d;
            synchronized (PackedSheets.class) {
                if (flat == null) flat = new assets.SpriteFlatBuffer();
                d = flat.getSpriteData(name, index);
            }
            return d == null ? null : cut(d);
        } catch (Throwable e) {
            return null;
        }
    }

    /** The piece {x, y, w, h, atlas} of a sheet, or null if that sheet can't be read. */
    static synchronized BufferedImage cut(int[] d) {
        if (d == null || d.length < 5 || d[2] <= 0 || d[3] <= 0) return null;
        String key = d[0] + "," + d[1] + "," + d[2] + "," + d[3] + "," + d[4];
        BufferedImage hit = cut.get(key);
        if (hit != null) return hit;
        Sheet s = sheet(d[4]);
        if (s == null) return null;
        int x0 = d[0], y0 = d[1], w = d[2], h = d[3];
        BufferedImage out = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        for (int y = 0; y < h; y++) {
            int sy = y0 + y;
            if (sy < 0 || sy >= s.height) continue;
            for (int x = 0; x < w; x++) {
                int sx = x0 + x;
                if (sx < 0 || sx >= s.width) continue;
                int[] t = tile(d[4], s, sx / TILE, sy / TILE);
                if (t != EMPTY_TILE) out.setRGB(x, y, t[(sy % TILE) * TILE + (sx % TILE)]);
            }
        }
        cut.put(key, out);
        return out;
    }

    /**
     * Reads and packs the characters and map-object sheets in the background, so the first picture the window asks
     * for doesn't wait the second or two that takes. Packing happens outside the lock; then memory is handed back.
     */
    static void warm() {
        Thread t = new Thread(() -> {
            for (int atlas : new int[]{4, 2}) {
                synchronized (PackedSheets.class) {
                    if (sheets.containsKey(atlas) || missing.containsKey(atlas)) continue;
                }
                Sheet s = null;
                try {
                    BufferedImage img = ImageIO.read(new File("assets/sprites/" + FILES[atlas] + ".png"));
                    if (img != null) s = pack(img);
                } catch (Throwable ignored) {
                }
                if (s == null) continue;
                synchronized (PackedSheets.class) {
                    if (!sheets.containsKey(atlas)) sheets.put(atlas, s);
                }
            }
            MemoryTrim.trimIfWasteful(); // the unpacked sheets were thrown away: hand that memory back
        }, "pack sprite sheets");
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY);
        t.start();
    }

    /** Forgets everything (after the game files are read again). */
    static synchronized void clear() {
        sheets.clear();
        missing.clear();
        openTiles.clear();
        cut.clear();
        flat = null;
    }

    /** About how much the packed sheets take, in bytes (for checking). */
    static synchronized long packedBytes() {
        long n = 0;
        for (Sheet s : sheets.values()) for (byte[] t : s.tiles) if (t != null) n += t.length;
        return n;
    }

    private static Sheet sheet(int atlas) {
        Sheet s = sheets.get(atlas);
        if (s != null || missing.containsKey(atlas)) return s;
        if (atlas < 1 || atlas >= FILES.length) return null;
        try {
            BufferedImage img = ImageIO.read(new File("assets/sprites/" + FILES[atlas] + ".png"));
            if (img == null) throw new java.io.IOException("unreadable");
            s = pack(img);
            sheets.put(atlas, s);
            return s;
        } catch (Throwable e) {
            missing.put(atlas, true);
            return null;
        }
    }

    /** Cuts a sheet into compressed tiles (the full picture can be thrown away afterwards). */
    static Sheet pack(BufferedImage img) {
        Sheet s = new Sheet();
        s.width = img.getWidth();
        s.height = img.getHeight();
        s.cols = (s.width + TILE - 1) / TILE;
        int rows = (s.height + TILE - 1) / TILE;
        s.tiles = new byte[s.cols * rows][];
        int[] px = new int[TILE * TILE];
        byte[] raw = new byte[TILE * TILE * 4];
        Deflater def = new Deflater(Deflater.BEST_SPEED);
        byte[] buf = new byte[raw.length + 1024];
        try {
            for (int ty = 0; ty < rows; ty++) {
                for (int tx = 0; tx < s.cols; tx++) {
                    java.util.Arrays.fill(px, 0);
                    int w = Math.min(TILE, s.width - tx * TILE), h = Math.min(TILE, s.height - ty * TILE);
                    img.getRGB(tx * TILE, ty * TILE, w, h, px, 0, TILE);
                    boolean any = false;
                    for (int p : px) {
                        if (p != 0) {
                            any = true;
                            break;
                        }
                    }
                    if (!any) continue;
                    for (int i = 0, j = 0; i < px.length; i++) {
                        int p = px[i];
                        raw[j++] = (byte) (p >>> 24);
                        raw[j++] = (byte) (p >>> 16);
                        raw[j++] = (byte) (p >>> 8);
                        raw[j++] = (byte) p;
                    }
                    def.reset();
                    def.setInput(raw);
                    def.finish();
                    int n = def.deflate(buf);
                    s.tiles[ty * s.cols + tx] = java.util.Arrays.copyOf(buf, n);
                }
            }
        } finally {
            def.end();
        }
        return s;
    }

    private static int[] tile(int atlas, Sheet s, int tx, int ty) {
        long key = ((long) atlas << 40) | ((long) ty << 20) | tx;
        int[] t = openTiles.get(key);
        if (t != null) return t;
        byte[] z = s.tiles[ty * s.cols + tx];
        if (z == null) {
            t = EMPTY_TILE;
        } else {
            byte[] raw = new byte[TILE * TILE * 4];
            Inflater inf = new Inflater();
            try {
                inf.setInput(z);
                inf.inflate(raw);
            } catch (DataFormatException e) {
                t = EMPTY_TILE;
            } finally {
                inf.end();
            }
            if (t == null) {
                t = new int[TILE * TILE];
                for (int i = 0, j = 0; i < t.length; i++, j += 4) {
                    t[i] = ((raw[j] & 0xFF) << 24) | ((raw[j + 1] & 0xFF) << 16) | ((raw[j + 2] & 0xFF) << 8) | (raw[j + 3] & 0xFF);
                }
            }
        }
        openTiles.put(key, t);
        return t;
    }
}
