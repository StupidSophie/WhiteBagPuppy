package whitebag;

import java.awt.*;
import java.awt.image.BufferedImage;
import java.util.HashMap;
import java.util.Map;

/**
 * The mascot as a real pixel-art sprite (like a RotMG pet), built from layers so moods can swap
 * the face, ears and tail, and the season can add a hat.
 */
final class PixelPup {
    private PixelPup() {
    }

    enum Face { OPEN, CLOSED, HAPPY, SAD }
    enum Ears { UP, DOWN }
    enum Tail { UP, SIDE, DOWN }
    enum Hat {
        NONE("No hat"), WITCH("Witch hat"), SANTA("Santa hat"), PARTY("Party hat"), BOW("Pink bow"), FLOWERS("Flower crown"),
        TOPHAT("Top hat"), VIKING("Viking helmet"), HALO("Halo"), CROWN("Crown"), NIGHTCAP("Nightcap"),
        BUNNY_EARS("Bunny ears"), HEART_BAND("Heart headband"), BEANIE("Cosy beanie"), CHEF("Chef hat"),
        PIRATE("Pirate hat"), WIZARD("Wizard hat"), CAT_EARS("Cat ears"), TIARA("Tiara"), ANTLERS("Reindeer antlers");
        final String label;

        Hat(String label) {
            this.label = label;
        }
    }

    enum Outfit {
        NONE("Just the collar"), BOWTIE("Bow tie"), BANDANA("Red bandana"), SCARF("Cosy scarf"), CAPE("Hero cape"),
        GOLD_COLLAR("Gold collar"), ROYAL_CAPE("Royal cape"), PYJAMAS("Pyjamas"),
        SWEATER("Festive jumper"), HOODIE("Pink hoodie"), ARMOR("Knight armour"), TUTU("Tutu"),
        PEARLS("Pearl necklace"), RAINBOW_SCARF("Rainbow scarf"), BELL_COLLAR("Bell collar");
        final String label;

        Outfit(String label) {
            this.label = label;
        }
    }

    /** Fur colours: the fur, its shade and the ears. */
    enum Fur {
        WHITE("White", 0xFFFFFF, 0xE6DDF0, 0xC98F64), CREAM("Cream", 0xFFF3DC, 0xEEDDBB, 0xD9A66E),
        GOLDEN("Golden", 0xF6CF7A, 0xDDB05B, 0xB97A3A), GINGER("Ginger", 0xF2A55B, 0xD9843D, 0xA8582A),
        CHOCOLATE("Chocolate", 0xA97452, 0x8A5A3C, 0x6B4029), GREY("Grey", 0xD3CFDC, 0xB3ADC2, 0x8E879F),
        CHARCOAL("Charcoal", 0x8A829C, 0x716A84, 0x575069), LAVENDER("Lavender", 0xE9DCFF, 0xD1C0F2, 0xB59AE0),
        PINK("Pink", 0xFFE0EC, 0xF5C2D6, 0xE79AB7), MINT("Mint", 0xDDF7EC, 0xBDE8D6, 0x86CDB0);
        final String label;
        final int main, shade, ear;
        final char cMain, cShade, cEar;

        Fur(String label, int main, int shade, int ear) {
            this.label = label;
            this.main = main;
            this.shade = shade;
            this.ear = ear;
            cMain = (char) (0xE000 + ordinal() * 3);
            cShade = (char) (cMain + 1);
            cEar = (char) (cMain + 2);
        }
    }

    /** Colours for the collar and outfits: a main colour and its shade. */
    enum Colour {
        RED("Red", 0xE5484D, 0xB02E3E), PINK("Pink", 0xFF8DBA, 0xE06A98), PURPLE("Purple", 0x8B55E0, 0x6438B5),
        BLUE("Blue", 0x4AA3E8, 0x2E78C0), TEAL("Teal", 0x2FB8A8, 0x1E8C80), GREEN("Green", 0x6CC56B, 0x4A9A48),
        YELLOW("Yellow", 0xFFCF5C, 0xD9A93A), ORANGE("Orange", 0xFF9A3C, 0xD9741E), BLACK("Black", 0x4A4558, 0x302C3C),
        WHITE("White", 0xF7F4FB, 0xD8D2E2);
        final String label;
        final int main, shade;
        final char cMain, cShade;

        Colour(String label, int main, int shade) {
            this.label = label;
            this.main = main;
            this.shade = shade;
            cMain = (char) (0xE100 + ordinal() * 2);
            cShade = (char) (cMain + 1);
        }
    }

    /** The pup's fur, collar colour (null: the usual pink) and each outfit's colour (missing: its usual one). */
    static volatile Fur wornFur = Fur.WHITE;
    static volatile Colour collarColour = null;
    static final Map<Outfit, Colour> outfitColours = new java.util.concurrent.ConcurrentHashMap<>();

    /** Outfits with a main colour that can be changed (gold, pearls, armour and the rainbow scarf keep their own). */
    static boolean recolourable(Outfit o) {
        switch (o) {
            case BOWTIE: case BANDANA: case SCARF: case CAPE: case ROYAL_CAPE: case PYJAMAS: case SWEATER: case HOODIE: case TUTU:
                return true;
            default:
                return false;
        }
    }

    /** What the pup is wearing (picked on the Wardrobe page). A null hat means the seasonal one. */
    static volatile Hat wornHat = null;
    static volatile Outfit wornOutfit = Outfit.NONE;
    /** True once you've picked an outfit yourself (even "Just the collar"): then dark mode doesn't add pyjamas. */
    static volatile boolean outfitPicked = false;

    /** The hat to show today: the one picked, or the seasonal one. */
    static Hat hatFor(java.time.LocalDate day) {
        Hat h = wornHat;
        return h != null ? h : seasonalHat(day);
    }

    /** What the pup wears right now: in dark mode it's in pyjamas until you pick an outfit yourself. */
    static Outfit outfitNow() {
        Outfit o = wornOutfit;
        return o == Outfit.NONE && Theme.DARK && !outfitPicked ? Outfit.PYJAMAS : o;
    }

    /** Canvas size in sprite pixels. The body sits 8 rows down to leave room for ears and hats. */
    static final int W = 22, H = 28;
    private static final int OX = 1, OY = 8;

    private static final Map<Character, Integer> PAL = new HashMap<>();

    static {
        PAL.put('k', 0xFF3A2B4E); // outline (same plum as the UI ink)
        PAL.put('w', 0xFFFFFFFF); // fur
        PAL.put('g', 0xFFE6DDF0); // fur shade
        PAL.put('b', 0xFFC98F64); // ear
        PAL.put('p', 0xFFFFA9C6); // pink: inner ear, blush, tongue
        PAL.put('r', 0xFFFF6FA8); // collar
        PAL.put('y', 0xFFFFCF5C); // tag
        PAL.put('e', 0xFF3A2B4E); // eye
        PAL.put('h', 0xFFFFFFFF); // eye shine
        PAL.put('t', 0xFF9CCBFF); // tear
        PAL.put('v', 0xFF7A55D9); // witch hat
        PAL.put('V', 0xFF5C3EB5); // witch hat shade
        PAL.put('o', 0xFFFF9A3C); // hat band
        PAL.put('R', 0xFFE04848); // santa red
        PAL.put('W', 0xFFFFFFFF); // santa trim
        PAL.put('P', 0xFF6EC6FF); // party blue
        PAL.put('G', 0xFFFFC93C); // gold
        PAL.put('D', 0xFFD69A1F); // gold shade
        PAL.put('j', 0xFFE84A6A); // ruby
        PAL.put('J', 0xFF4AA3E8); // sapphire
        PAL.put('m', 0xFFC9D2E0); // steel
        PAL.put('M', 0xFF8E9AB0); // steel shade
        PAL.put('f', 0xFFFF8DBA); // flower / bow pink
        PAL.put('l', 0xFF6CC56B); // leaf green
        PAL.put('c', 0xFFFFF09A); // halo glow
        PAL.put('n', 0xFF2E2A3A); // top hat
        PAL.put('N', 0xFF55506A); // top hat sheen
        PAL.put('x', 0xFFF3E6C8); // horn
        PAL.put('q', 0xFFE5484D); // bandana / cape red
        PAL.put('Q', 0xFFB02E3E); // red shade
        PAL.put('s', 0xFF2FB8A8); // scarf teal
        PAL.put('S', 0xFFFFE08A); // scarf stripe
        PAL.put('u', 0xFF7A3FD0); // royal purple
        PAL.put('U', 0xFF5A2BA0); // royal purple shade
        PAL.put('B', 0xFF8A5A3C); // antler brown
        PAL.put('z', 0xFFA9C1FF); // pyjamas
        PAL.put('Z', 0xFF7E97E6); // pyjama stripes
        for (Fur f : Fur.values()) {
            PAL.put(f.cMain, 0xFF000000 | f.main);
            PAL.put(f.cShade, 0xFF000000 | f.shade);
            PAL.put(f.cEar, 0xFF000000 | f.ear);
        }
        for (Colour c : Colour.values()) {
            PAL.put(c.cMain, 0xFF000000 | c.main);
            PAL.put(c.cShade, 0xFF000000 | c.shade);
        }
    }

    // ---- hats: 12 wide, drawn over the top of the head (the bottom row sits on the head's outline)
    private static final String[] PARTY = {
            ".....yy.....",
            ".....kk.....",
            "....kPPk....",
            "....kwwk....",
            "...kPPPPk...",
            "...kwwwwk...",
            "..kPPPPPPk..",
            "..kkkkkkkk..",
    };
    private static final String[] BOW = {
            ".kkk....kkk.",
            "kfffk..kfffk",
            "kffffkkffffk",
            "kfffkrrkfffk",
            "kffffkkffffk",
            ".kkk....kkk.",
            "............",
    };
    private static final String[] FLOWERS = {
            "..f...y...f.",
            ".fyf.yfy.fyf",
            "..fl.lyl.lf.",
            ".llllllllll.",
    };
    private static final String[] TOPHAT = {
            "...kkkkkk...",
            "...knnnnk...",
            "...knNnnk...",
            "...knNnnk...",
            "...kqqqqk...",
            "..kkkkkkkk..",
            ".knnnnnnnnk.",
            ".kkkkkkkkkk.",
    };
    private static final String[] VIKING = {
            "x..........x",
            "kx........xk",
            "kxk.kkkk.kxk",
            ".kxkmmmmkxk.",
            "..kmmMmmmk..",
            ".kmmmmmmmmk.",
            ".kGGGGGGGGk.",
            ".kkkkkkkkkk.",
    };
    private static final String[] HALO = {
            "..kkkkkkkk..",
            ".kcccccccck.",
            "..kkkkkkkk..",
            "............",
            "............",
    };
    private static final String[] CROWN = {
            ".k...kk...k.",
            "kGk.kGGk.kGk",
            "kGGkGGGGkGGk",
            "kGjGGJJGGjGk",
            "kDDDDDDDDDDk",
            "kkkkkkkkkkkk",
    };

    // ---- outfits
    /** A cape behind the body (q/Q are swapped for the cape's colours). */
    private static final String[] CAPE = {
            "..kqqqqqqqqqqqqqqk..",
            "..kqqqqqqqqqqqqQQk..",
            "..kqqqqqqqqqqqqqQk..",
            ".kqqqqqqqqqqqqqqQQk.",
            ".kqqqqqqqqqqqqqqqQk.",
            ".kqqqqqqqqqqqqqqqQk.",
            "kqqqqqqqqqqqqqqqqqQk",
            "kkkkkkkkkkkkkkkkkkkk",
    };
    private static final String[] BOWTIE = {
            "kk..kk",
            "kPkkPk",
            "kPPPPk",
            "kPkkPk",
            "kk..kk",
    };
    private static final String[] BANDANA = {
            "kqqqqqqqqqqk",
            ".kqqwqqqwqk.",
            "..kqqqqqqk..",
            "...kqwqqk...",
            "....kqqk....",
            ".....kk.....",
    };
    private static final String[] SCARF = {
            "kssSssSssSsk",
            "kssSssSssSsk",
            ".kkkkkkkskSk",
            "........kssk",
            "........kSsk",
            "........kssk",
            "........kkkk",
    };
    private static final String[] GOLD_COLLAR = {
            "kGGGGjjGGGGk",
            ".....kGGk...",
            ".....kjjk...",
            "......kk....",
    };
    /** Striped pyjamas over the lower body (rows 11-15 of the body). */
    private static final String[] PYJAMAS = {
            "....zZzzzyzzzZzZ....",
            "....zZzzzzzzzZzZ....",
            "....zZzzzyzzzZzZ....",
            "....zZz.zzzz.zZZ....",
            "....ZZZ.ZZZZ.ZZZ....",
    };
    private static final String[] NIGHTCAP = {
            "........kk..",
            ".......kyyk.",
            "......kzkk..",
            ".....kzZk...",
            "....kzzZk...",
            "...kzzzzZk..",
            "..kzZzzZzzk.",
            "kwwwwwwwwwwk",
            "kkkkkkkkkkkk",
    };
    private static final String[] BUNNY_EARS = {
            "..kk....kk..",
            ".kwwk..kwwk.",
            ".kwpk..kpwk.",
            ".kwpk..kpwk.",
            ".kwpk..kpwk.",
            ".kwpk..kpwk.",
            ".kwwk..kwwk.",
            "..kk....kk..",
    };
    private static final String[] HEART_BAND = {
            "kk.kk..kk.kk",
            "kfkfk..kfkfk",
            "kfffk..kfffk",
            ".kfk....kfk.",
            "..k......k..",
            "..k......k..",
            "kkkkkkkkkkkk",
            "krrrrrrrrrrk",
    };
    private static final String[] BEANIE = {
            ".....kk.....",
            "....kwwk....",
            "....kkkk....",
            "..kkppppkk..",
            ".kpppppppfk.",
            "kpppppppppfk",
            "kfpfpfpfpfpk",
            "kkkkkkkkkkkk",
    };
    private static final String[] CHEF = {
            "..kkk..kkk..",
            ".kwwwkkwwwk.",
            "kwwwwwwwwwgk",
            "kwwwwwwwwwgk",
            ".kwwwwwwwgk.",
            "..kwwwwwwk..",
            "..kwwwwwgk..",
            "..kkkkkkkk..",
    };
    private static final String[] PIRATE = {
            "....kkkk....",
            "..kknnnnkk..",
            ".knnnwwnnnk.",
            "knnnnwwnnnnk",
            "knnnnnnnnnnk",
            "kGGGGGGGGGGk",
            ".kkkkkkkkkk.",
    };
    private static final String[] WIZARD = {
            ".......kk...",
            "......kPk...",
            ".....kPyk...",
            ".....kPPJk..",
            "....kPyPPJk.",
            "...kPPPPyPJk",
            "kJJJJJJJJJJk",
            "kkkkkkkkkkkk",
    };
    private static final String[] CAT_EARS = {
            ".k........k.",
            "kpk......kpk",
            "kppk....kppk",
            "kpppk..kpppk",
            "kkkkkkkkkkkk",
            "knnnnnnnnnnk",
    };
    private static final String[] TIARA = {
            ".....kk.....",
            "....kmJk....",
            "..k.kmmk.k..",
            ".kmkmmmmkmk.",
            "kmmmmmmmmmmk",
            "kkkkkkkkkkkk",
    };
    private static final String[] ANTLERS = {
            ".k.k....k.k.",
            ".kBk....kBk.",
            "kBkBk..kBkBk",
            "kBBBk..kBBBk",
            ".kBk....kBk.",
            ".kBk....kBk.",
            "..k......k..",
    };
    /** Body outfits over the lower body (rows 11-15), like the pyjamas. */
    private static final String[] SWEATER = {
            "....RWRRRRRRRRWR....",
            "....RRWRWRRWRWRR....",
            "....RRRRRRRRRRRR....",
            "....RRR.RRRR.RRR....",
            "....WWW.WWWW.WWW....",
    };
    private static final String[] HOODIE = {
            "....pppppppppppf....",
            "....ppfffffffppf....",
            "....ppfppppppfpf....",
            "....ppp.pppp.ppf....",
            "....fff.ffff.fff....",
    };
    private static final String[] ARMOR = {
            "....mmmmMMmmmmmM....",
            "....mMmmmmmmmmMM....",
            "....GGGGGGGGGGGG....",
            "....mmm.mmmm.mmM....",
            "....MMM.MMMM.MMM....",
    };
    /** A ruffly skirt round the middle (rows 12-14), a bit wider than the body. */
    private static final String[] TUTU = {
            "...kffffffffffffk...",
            "..kfpfpfpfpfpfpfpk..",
            "...kkkkkkkkkkkkkk...",
    };
    private static final String[] PEARLS = {
            "kckckckckckk",
            ".....kjjk...",
            "......kk....",
    };
    private static final String[] RAINBOW_SCARF = {
            "krryyllPPvvk",
            "krryyllPPvvk",
            ".kkkkkkkvkPk",
            "........kllk",
            "........kyyk",
            "........krrk",
            "........kkkk",
    };
    private static final String[] BELL_COLLAR = {
            "kqqqqyyqqqqk",
            ".....kyyk...",
            ".....kGGk...",
            "......kk....",
    };
    private static final String[] ERMINE = {
            "kwwkwwwwwwkwwk",
            "kwwwwwkwwwwwwk",
            ".kkkkkkkkkkkk.",
    };

    /** The fur layers in another fur colour (fur, shade and ears). */
    private static String[] fur(String[] rows, Fur f) {
        if (f == Fur.WHITE) return rows;
        String[] out = new String[rows.length];
        for (int i = 0; i < rows.length; i++) out[i] = rows[i].replace('w', f.cMain).replace('g', f.cShade).replace('b', f.cEar);
        return out;
    }

    /** The collar in another colour (null: the usual pink). */
    private static String[] collar(String[] rows, Colour c) {
        if (c == null) return rows;
        String[] out = new String[rows.length];
        for (int i = 0; i < rows.length; i++) out[i] = rows[i].replace('r', c.cMain);
        return out;
    }

    /** An outfit layer in another colour: its main colour and its shade (null: as drawn). */
    private static String[] tint(String[] rows, Colour c, char main, char shade) {
        if (c == null) return rows;
        String[] out = new String[rows.length];
        for (int i = 0; i < rows.length; i++) out[i] = rows[i].replace(main, c.cMain).replace(shade, c.cShade);
        return out;
    }

    private static String[] recolour(String[] rows, char from, char to, char from2, char to2) {
        String[] out = new String[rows.length];
        for (int i = 0; i < rows.length; i++) out[i] = rows[i].replace(from, to).replace(from2, to2);
        return out;
    }

    // Sitting pup, 20 x 18, drawn at (OX, OY + 2) so rows 0-1 of the body layer are free for perked ears.
    private static final String[] BODY = {
            "......kkkkkkkk......",
            ".....kwwwwwwwwk.....",
            "....kwwwwwwwwwwk....",
            "...kwwwwwwwwwwwgk...",
            "...kwwwwwwwwwwwgk...",
            "...kwwwwwwwwwwwgk...",
            "...kwwwwwwwwwwwgk...",
            "...kwwwwwwwwwwwgk...",
            "....kwwwwwwwwwgk....",
            "....krrrryyrrrrk....",
            "....kwwwwyywwwwk....",
            "...kwwwwwwwwwwwgk...",
            "...kwwwwwwwwwwwgk...",
            "...kwwwwwwwwwwwgk...",
            "...kwwwkwwwwkwwgk...",
            "...kwwwkwwwwkwwgk...",
            "....kkk.kkkk.kkk....",
    };

    private static final String[] EAR_DOWN = {
            ".kkkk",
            "kbbbk",
            "kbpbk",
            "kbpbk",
            "kbpbk",
            "kbbbk",
            ".kbk.",
            "..k..",
    };

    // Raised floppy ear: lifted higher and further out than the resting ear, tip still folded.
    private static final String[] EAR_UP = {
            ".kkkk",
            "kbbbk",
            "kbpbk",
            "kbpbk",
            "kbbk.",
            ".kk..",
    };

    private static final String[] TAIL_UP = {
            "..kk",
            ".kwk",
            "kwk.",
            "kk..",
    };
    private static final String[] TAIL_SIDE = {
            "kkkk",
            "wwwk",
            "kkkk",
    };
    private static final String[] TAIL_DOWN = {
            "k...",
            "wk..",
            "kwk.",
            ".kk.",
    };

    private static final String[] WITCH = {
            ".......kk...",
            "......kvk...",
            ".....kvVk...",
            ".....kvvVk..",
            "....kvvvvVk.",
            "...kooooooko",
            "kvvvvvvvvvVk",
            "kkkkkkkkkkkk",
    };
    private static final String[] SANTA = {
            ".....kkk....",
            "....kWWWk...",
            "....kkRkk...",
            "....kRRRk...",
            "...kRRRRRk..",
            "..kRRRRRRRk.",
            "kkkkkkkkkkkk",
            "kWWWWWWWWWWk",
            "kkkkkkkkkkkk",
    };

    /** Renders one frame at 1 sprite pixel = 1 image pixel. */
    static BufferedImage frame(Face face, Ears ears, Tail tail, Hat hat) {
        return frame(face, ears, tail, hat, Outfit.NONE);
    }

    static BufferedImage frame(Face face, Ears ears, Tail tail, Hat hat, Outfit outfit) {
        Colour oc = outfit == null ? null : outfitColours.get(outfit);
        return frame(face, ears, tail, hat, outfit, wornFur, collarColour, oc);
    }

    /** One frame with a given fur, collar colour (null: usual) and outfit colour (null: the outfit's usual). */
    static BufferedImage frame(Face face, Ears ears, Tail tail, Hat hat, Outfit outfit, Fur fur, Colour collar, Colour outfitColour) {
        if (outfit == null) outfit = Outfit.NONE;
        Fur fu = fur == null ? Fur.WHITE : fur;
        Colour oc = recolourable(outfit) ? outfitColour : null;
        BufferedImage img = new BufferedImage(W, H, BufferedImage.TYPE_INT_ARGB);
        int bx = OX, by = OY + 2;          // top-left of the body layer
        // capes hang behind everything
        if (outfit == Outfit.CAPE) layer(img, tint(CAPE, oc, 'q', 'Q'), bx, by + 9);
        if (outfit == Outfit.ROYAL_CAPE) layer(img, tint(recolour(CAPE, 'q', 'u', 'Q', 'U'), oc, 'u', 'U'), bx, by + 9);
        // tail goes behind the body
        if (tail == Tail.UP) layer(img, fur(TAIL_UP, fu), bx + 15, by + 9);
        else if (tail == Tail.SIDE) layer(img, fur(TAIL_SIDE, fu), bx + 15, by + 12);
        else layer(img, fur(TAIL_DOWN, fu), bx + 15, by + 13);
        // perked ears sit behind the head
        layer(img, collar(fur(BODY, fu), collar), bx, by);
        if (outfit == Outfit.PYJAMAS) layer(img, tint(PYJAMAS, oc, 'z', 'Z'), bx, by + 11);
        if (outfit == Outfit.SWEATER) layer(img, tint(SWEATER, oc, 'R', 'R'), bx, by + 11);
        if (outfit == Outfit.HOODIE) layer(img, tint(HOODIE, oc, 'f', 'p'), bx, by + 11);
        if (outfit == Outfit.ARMOR) layer(img, ARMOR, bx, by + 11);
        if (outfit == Outfit.TUTU) layer(img, tint(TUTU, oc, 'f', 'p'), bx, by + 12);
        face(img, face, bx, by, fu);
        if (ears == Ears.UP) {
            layer(img, fur(EAR_UP, fu), bx, by - 1);
            layerMirrored(img, fur(EAR_UP, fu), bx + 15, by - 1);
        }
        if (ears == Ears.DOWN) {
            layer(img, fur(EAR_DOWN, fu), bx + 1, by + 1);
            layerMirrored(img, fur(EAR_DOWN, fu), bx + 14, by + 1);
        }
        // things worn around the neck go over the collar
        switch (outfit) {
            case BOWTIE: layer(img, tint(BOWTIE, oc, 'P', 'P'), bx + 7, by + 9); break;
            case BANDANA: layer(img, tint(BANDANA, oc, 'q', 'Q'), bx + 4, by + 9); break;
            case SCARF: layer(img, tint(SCARF, oc, 's', 's'), bx + 4, by + 9); break;
            case GOLD_COLLAR: layer(img, GOLD_COLLAR, bx + 4, by + 9); break;
            case CAPE: layer(img, new String[]{"kGGk"}, bx + 8, by + 9); break;
            case PEARLS: layer(img, PEARLS, bx + 4, by + 9); break;
            case RAINBOW_SCARF: layer(img, RAINBOW_SCARF, bx + 4, by + 9); break;
            case BELL_COLLAR: layer(img, BELL_COLLAR, bx + 4, by + 9); break;
            case ROYAL_CAPE:
                layer(img, ERMINE, bx + 3, by + 9);
                layer(img, new String[]{"kGGk", ".kk."}, bx + 8, by + 11);
                break;
            default:
        }
        String[] h = hatRows(hat);
        if (h != null) layer(img, h, bx + 4, by - h.length + 1);
        return img;
    }

    private static String[] hatRows(Hat hat) {
        if (hat == null) return null;
        switch (hat) {
            case WITCH: return WITCH;
            case SANTA: return SANTA;
            case PARTY: return PARTY;
            case BOW: return BOW;
            case FLOWERS: return FLOWERS;
            case TOPHAT: return TOPHAT;
            case VIKING: return VIKING;
            case HALO: return HALO;
            case CROWN: return CROWN;
            case NIGHTCAP: return NIGHTCAP;
            case BUNNY_EARS: return BUNNY_EARS;
            case HEART_BAND: return HEART_BAND;
            case BEANIE: return BEANIE;
            case CHEF: return CHEF;
            case PIRATE: return PIRATE;
            case WIZARD: return WIZARD;
            case CAT_EARS: return CAT_EARS;
            case TIARA: return TIARA;
            case ANTLERS: return ANTLERS;
            default: return null;
        }
    }

    private static void face(BufferedImage img, Face f, int bx, int by, Fur fur) {
        char shade = fur == null || fur == Fur.WHITE ? 'g' : fur.cShade;
        int ey = by + 4; // eye row
        switch (f) {
            case OPEN:
                // bean eyes, 2 x 3, with a shine in the top-left
                for (int dy = -1; dy <= 1; dy++) {
                    put(img, bx + 6, ey + dy, 'e'); put(img, bx + 7, ey + dy, 'e');
                    put(img, bx + 12, ey + dy, 'e'); put(img, bx + 13, ey + dy, 'e');
                }
                put(img, bx + 6, ey - 1, 'h');
                put(img, bx + 12, ey - 1, 'h');
                smileMouth(img, bx, by);
                break;
            case CLOSED:
                put(img, bx + 6, ey + 1, 'k'); put(img, bx + 7, ey + 1, 'k');
                put(img, bx + 12, ey + 1, 'k'); put(img, bx + 13, ey + 1, 'k');
                put(img, bx + 9, ey + 2, 'k'); put(img, bx + 10, ey + 2, 'k');
                break;
            case HAPPY:
                put(img, bx + 6, ey, 'k'); put(img, bx + 5, ey + 1, 'k'); put(img, bx + 7, ey + 1, 'k');
                put(img, bx + 13, ey, 'k'); put(img, bx + 12, ey + 1, 'k'); put(img, bx + 14, ey + 1, 'k');
                put(img, bx + 9, ey + 2, 'k'); put(img, bx + 10, ey + 2, 'k');
                put(img, bx + 8, ey + 3, 'k'); put(img, bx + 9, ey + 3, 'p'); put(img, bx + 10, ey + 3, 'p'); put(img, bx + 11, ey + 3, 'k');
                put(img, bx + 9, ey + 4, 'k'); put(img, bx + 10, ey + 4, 'k');
                break;
            case SAD:
                put(img, bx + 7, ey - 1, 'k'); put(img, bx + 6, ey - 2, 'k');   // worried brows, inner ends up
                put(img, bx + 12, ey - 1, 'k'); put(img, bx + 13, ey - 2, 'k');
                put(img, bx + 6, ey + 1, 'e'); put(img, bx + 7, ey + 1, 'e');
                put(img, bx + 12, ey + 1, 'e'); put(img, bx + 13, ey + 1, 'e');
                put(img, bx + 6, ey + 2, 't'); put(img, bx + 6, ey + 3, 't');   // little tear
                put(img, bx + 9, ey + 2, 'k'); put(img, bx + 10, ey + 2, 'k'); // nose
                put(img, bx + 9, ey + 4, 'k'); put(img, bx + 10, ey + 4, 'k'); // small wobbly mouth
                put(img, bx + 8, ey + 4, shade); put(img, bx + 11, ey + 4, shade);
                break;
        }
        if (f != Face.SAD) {
            put(img, bx + 4, ey + 2, 'p'); put(img, bx + 5, ey + 2, 'p');
            put(img, bx + 14, ey + 2, 'p'); put(img, bx + 15, ey + 2, 'p');
        }
    }

    private static void smileMouth(BufferedImage img, int bx, int by) {
        int ey = by + 4;
        put(img, bx + 9, ey + 2, 'k'); put(img, bx + 10, ey + 2, 'k');      // nose
        put(img, bx + 8, ey + 3, 'k'); put(img, bx + 11, ey + 3, 'k');      // smile corners
        put(img, bx + 9, ey + 4, 'k'); put(img, bx + 10, ey + 4, 'k');
    }

    private static void layer(BufferedImage img, String[] rows, int x, int y) {
        for (int r = 0; r < rows.length; r++)
            for (int c = 0; c < rows[r].length(); c++) put(img, x + c, y + r, rows[r].charAt(c));
    }

    private static void layerMirrored(BufferedImage img, String[] rows, int x, int y) {
        for (int r = 0; r < rows.length; r++) {
            int n = rows[r].length();
            for (int c = 0; c < n; c++) put(img, x + (n - 1 - c), y + r, rows[r].charAt(c));
        }
    }

    private static void put(BufferedImage img, int x, int y, char c) {
        Integer col = PAL.get(c);
        if (col == null || x < 0 || y < 0 || x >= img.getWidth() || y >= img.getHeight()) return;
        img.setRGB(x, y, col);
    }

    /** Draws a frame scaled up with crisp pixels. */
    static void draw(Graphics2D g, BufferedImage frame, int x, int y, int scale) {
        Object hint = g.getRenderingHint(RenderingHints.KEY_INTERPOLATION);
        g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_NEAREST_NEIGHBOR);
        g.drawImage(frame, x, y, frame.getWidth() * scale, frame.getHeight() * scale, null);
        if (hint != null) g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, hint);
    }

    /** The hat for this month: witch hat in October, Santa hat in December. */
    static Hat seasonalHat(java.time.LocalDate day) {
        switch (day.getMonth()) {
            case FEBRUARY: return Hat.HEART_BAND;
            case APRIL: return Hat.BUNNY_EARS;
            case OCTOBER: return Hat.WITCH;
            case DECEMBER: return Hat.SANTA;
            default: return Hat.NONE;
        }
    }

    /** Pixel heart, 7 x 6 sprite pixels. */
    static void heart(Graphics2D g, int x, int y, int scale, Color c) {
        String[] h = {".kk.kk.", "krrkrrk", "krrrrrk", ".krrrk.", "..krk..", "...k..."};
        for (int r = 0; r < h.length; r++)
            for (int col = 0; col < h[r].length(); col++) {
                char ch = h[r].charAt(col);
                if (ch == '.') continue;
                g.setColor(ch == 'k' ? Pixel.INK : c);
                g.fillRect(x + col * scale, y + r * scale, scale, scale);
            }
    }

    /** 32 x 32 paw cursor image: pink pads with an ink outline. */
    static BufferedImage pawCursorImage() {
        String[] paw = {
                "..kk....kk..",
                ".kppk..kppk.",
                ".kppk..kppk.",
                "kk.kk..kk.kk",
                "kpk..kk..kpk",
                "kpk.kppk.kpk",
                ".k.kppppk.k.",
                "...kppppk...",
                "..kppppppk..",
                "..kppppppk..",
                "...kkkkkk...",
        };
        BufferedImage img = new BufferedImage(32, 32, BufferedImage.TYPE_INT_ARGB);
        for (int r = 0; r < paw.length; r++)
            for (int c = 0; c < paw[r].length(); c++) {
                char ch = paw[r].charAt(c);
                if (ch == '.') continue;
                int col = ch == 'k' ? 0xFF3A2B4E : 0xFFFF8DBA;
                for (int dy = 0; dy < 2; dy++) for (int dx = 0; dx < 2; dx++) img.setRGB(c * 2 + dx + 2, r * 2 + dy + 2, col);
            }
        return img;
    }

    private static Cursor paw;

    static Cursor pawCursor() {
        if (paw == null) {
            try {
                paw = Toolkit.getDefaultToolkit().createCustomCursor(pawCursorImage(), new Point(10, 10), "paw");
            } catch (Throwable e) {
                paw = Cursor.getPredefinedCursor(Cursor.HAND_CURSOR);
            }
        }
        return paw;
    }
}
