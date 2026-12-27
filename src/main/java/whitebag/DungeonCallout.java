package whitebag;

import javax.swing.*;
import java.awt.*;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.ThreadLocalRandom;

/**
 * 2.34.63: the dungeon callout. When you load into a dungeon, the pup builds a short call for it, like
 * "/p USE snake 25% lb 10% db synd bork bork awoooo good luck friend", and puts it on your clipboard: you paste it in
 * game and press Enter yourself (the pup never types or sends anything). A little card says it's copied.
 * <p>
 * The nicknames and modifier calls are the ones players use, after RealmHound's dungeon callouts (MIT licence).
 * Settings: callout.on, callout.to (p / g / none), callout.join ("Join" after the channel), callout.name (short / full / none), callout.server, callout.loot,
 * callout.dust, callout.mods, callout.min (smallest boost worth calling, in percent), callout.puppy, callout.toast (the
 * "copied" pop-up in the corner; the log says it either way).
 */
final class DungeonCallout {
    private DungeonCallout() {
    }

    /** The game's chat limit. */
    static final int MAX = 128;

    static final String[] PUPPY = {
            "bork bork awoooo good luck friend",
            "woof woof, stay safe!",
            "*wags tail* let's gooo",
            "arf! don't forget to pot",
            "awoo! white bags only pls",
            "*zoomies* see you at the boss",
            "sniff sniff, smells like loot",
            "yip yip! party time",
            "*happy tail wiggles*",
            "bark bark, loot incoming",
            "awooo~ may your bags be white",
            "*boops your nose* good luck",
            "woof! stay close to the priest",
            "arf arf, no dying allowed",
            "*tippy taps* hurry hurry",
            "bork! the loot fairy is watching",
            "*sniffs the portal* smells good",
            "woof woof, i believe in you",
            "yip! don't tank it with your face",
            "awoo awoo, boss time",
            "*fetches your pots*",
            "bork bork, ready set go",
            "arf! pet the puppy for luck",
            "*wags* this one feels lucky",
            "woof! careful with the dodges",
            "*happy bark* hi friends",
            "sniff sniff, white bag nearby?",
            "awooo let's clear it",
            "*rolls over* belly rubs after",
            "bark! stay in the group",
            "yip yip, hold the line",
            "*chases its tail* ok focus",
            "woof, shinies only today",
            "arf arf, i packed snacks",
            "*nose boop* you got this",
            "bork! no leaving early",
            "awoo~ good puppers clear fast",
            "*ears perk up* loot sounds",
            "woof woof, protect the healer",
            "yip! watch the shotguns",
            "*wiggles excitedly* gogogo",
            "bark bark, vault space ready?",
            "awooo, bring it home",
            "*paw five* team!",
            "arf! the pup is cheering",
            "sniff, i smell a divine",
            "woof! slow and steady",
            "*sits nicely* waiting for loot",
            "bork bork, dps check",
            "yip yip, keep your hp up",
            "*tail helicopter* lets go",
            "awoo! no one gets left behind",
            "bark! the boss looks tasty",
            "*licks your face* good luck",
            "woof woof, stay hydrated",
            "arf, careful it bites back",
            "*play bow* ready to rumble",
            "bork! may rng love you",
            "yip! heal pls heal pls",
            "*zoom zoom* to the boss",
            "awooo, legendary vibes",
            "woof! pop those abilities",
            "*happy wiggle* friends!",
            "bark bark, nexus is for later",
            "arf arf, keep it clean",
            "*sniffs around* all clear",
            "yip! the puppy blessed this run",
            "woof, one more run after?",
            "*soft woof* be careful",
            "bork bork, loot goblin mode",
            "awoo, enchants pls",
            "*wags at you* hi hi hi",
            "bark! group up at the door",
            "yip yip, sharing is caring",
            "*tiny bark* go team go",
            "woof! white bag energy",
            "arf! no greed, just loot",
            "*nuzzles* stay safe out there",
            "bork, the floor is lava",
            "awooo, clear and dear",
            "woof woof, bring a bag back",
            "yip! dodge left, dodge right",
            "*proud puppy* you did great already",
            "bark bark, loot loot loot",
            "arf, the pup is drooling",
            "*happy howl* awoooo",
            "woof! keep the cleanse ready",
            "sniff sniff, shiny smells",
            "yip yip, fast and fluffy",
            "*wag wag wag* good luck",
            "bork! hold your ground",
            "awoo~ see you on the other side",
            "*brings you a stick* for luck",
            "woof, mind the minions",
            "arf arf, potions up",
            "*snuggles* come back safe",
            "bark! may the bag gods smile",
            "yip! puppy approved run",
            "*hops around* yay dungeon",
            "woof woof, gg in advance"
    };

    /** Dungeon nicknames players call (anything else uses its full name). */
    static final Map<String, String> NICK = new HashMap<>();

    static {
        String[][] n = {
                {"Lost Halls", "halls"}, {"Kogbold Steamworks", "kog"}, {"Advanced Kogbold Steamworks", "akog"},
                {"Fungal Cavern", "fungal"}, {"Primordial Cavern", "primordial"}, {"The Nest", "nest"}, {"Plagued Nest", "pnest"}, {"The Shatters", "shatts"},
                {"Spectral Penitentiary", "spen"}, {"Tomb of the Ancients", "tomb"}, {"Ocean Trench", "ot"},
                {"Parasite Chambers", "para"}, {"Woodland Labyrinth", "wlab"}, {"The Crawling Depths", "cdepths"},
                {"Deadwater Docks", "ddocks"}, {"Sulfurous Wetlands", "sulf"}, {"High Tech Terror", "htt"},
                {"Puppet Master's Encore", "encore"}, {"Lair of Shaitan", "shait"}, {"Cnidarian Reef", "reef"},
                {"Secluded Thicket", "thicket"}, {"Infernal Abyss of Demons", "inf abyss"}, {"Heroic Undead Lair", "hudl"},
                {"Abyss of Demons", "abyss"}, {"Undead Lair", "udl"}, {"Snake Pit", "snake"}, {"Manor of the Immortals", "manor"},
                {"Sprite World", "sprite"}, {"Magic Woods", "mw"}, {"Cursed Library", "clib"}, {"Mad Lab", "lab"},
                {"Toxic Sewers", "sew"}, {"Puppet Master's Theatre", "puppet"}, {"Ancient Ruins", "ruins"},
                {"Cave of a Thousand Treasures", "tcave"}, {"The Machine", "machine"}, {"Haunted Cemetery", "cem"},
                {"Lair of Draconis", "LOD"}, {"Queen Bunny Chamber", "QBC"}, {"Battle for the Nexus", "BFN"},
                {"Belladonna's Garden", "bella"}, {"Candyland Hunting Grounds", "cland"}, {"Davy Jones' Locker", "davy"},
                {"Forbidden Jungle", "jungle"}, {"Forest Maze", "fmaze"}, {"Ice Tomb", "ice tomb"}, {"The Ivory Wyvern", "ivory"},
                {"The Trials of Cronus", "trials"}, {"Mad God Mayhem", "mayhem"}, {"Mountain Temple", "MT"},
                {"Pirate Cave", "pcave"}, {"Rainbow Road", "rroad"}, {"Spider Den", "sden"}, {"The Hive", "hive"},
                {"The Third Dimension", "3D"}, {"The Tavern", "tavern"}, {"Oryx's Sanctuary", "o3"}, {"Oryx's Castle", "castle"},
                {"Oryx's Chamber", "chamber"}, {"Wine Cellar", "cellar"}, {"The Void", "void"}, {"Cultist Hideout", "cult"},
                {"Ice Cave", "ice cave"}, {"Crystal Cavern", "crystal"}, {"Moonlight Village", "moonlight"},
                {"The Crawling Depths", "cdepths"}, {"Malogia", "malogia"}, {"Forax", "forax"}, {"Katalund", "katalund"},
                {"Untaris", "untaris"}, {"Beachzone", "beach"}, {"Puppet Master's Theater", "puppet"}};
        for (String[] e : n) NICK.put(e[0].toLowerCase(Locale.ROOT), e[1]);
    }

    /** Modifier calls (by the start of their game id; tiered ones like SOUVENIR_1 count too). */
    static final String[][] MOD_CALLS = {
            {"MERCA", "synd"}, {"MERCB", "synd"}, {"MERCC", "synd"}, {"MERCD", "synd"}, {"NOBLEBOSS", "court"},
            {"PRISMIMIC", "prismimic"}, {"SPIRITSNAKESWARM", "snakes"}, {"NILDROPS", "nildrop"}, {"ALIENWORMHOLES", "alien portal"},
            {"LANTERNLIGHT", "troom activated"}, {"CRABRAVE", "crab rave"}, {"SOULBOOST", "soul boost"}, {"SQUARED", "squared"},
            {"SHATTERSACCEL", "lingering magi"}, {"GENEROUS", "generous"}, {"FOOUNDTREASURE", "troom"}, {"SOUVENIR", "souv"},
            {"EXALTEDBANNER", "banner"}, {"KEYFAIRY", "keyf"}, {"SKINHUNTER", "skinhunt"}, {"MYSTERYSKIN", "skin token"}};

    /** "Work it out", then the servers to pick from in the callout settings (any other name can be typed). */
    static final String WORK_IT_OUT = "Work it out";
    static final String[] SERVERS = {"USEast", "USEast2", "USEast3", "USWest", "USWest3", "USWest4", "USSouth", "USSouth3",
            "USSouthWest", "USMidWest", "USMidWest2", "USNorthWest", "EUWest", "EUWest2", "EUNorth", "EUEast", "EUSouthWest",
            "EUSouth", "Asia", "Australia"};

    /** The server as players write it: USEast is USE, EUWest2 is EUW2, USSouthWest is USSW; Asia and Australia stay. */
    static String serverShort(String server) {
        if (server == null || server.isEmpty()) return "";
        StringBuilder b = new StringBuilder();
        for (char c : server.toCharArray()) if (Character.isUpperCase(c) || Character.isDigit(c)) b.append(c);
        int caps = 0;
        for (char c : server.toCharArray()) if (Character.isUpperCase(c)) caps++;
        return caps < 2 ? server : b.toString();
    }

    /** The calls for the modifiers players care about, in the dungeon's order, each once. */
    static List<String> modCalls(List<String> tokens) {
        List<String> out = new ArrayList<>();
        for (String t : tokens) {
            String c = DungeonMods.canonical(t);
            for (String[] m : MOD_CALLS) {
                boolean hit = c.equals(m[0]) || (c.startsWith(m[0]) && c.substring(m[0].length()).chars().allMatch(Character::isDigit));
                if (hit && !out.contains(m[1])) out.add(m[1]);
            }
        }
        return out;
    }

    private static final String[] ROMAN = {"", "I", "II", "III", "IV", "V", "VI", "VII", "VIII"};

    /** True if this modifier already has a call word (synd, souv...), so its name isn't needed too. */
    private static boolean hasCall(String token) {
        String c = DungeonMods.canonical(token);
        for (String[] m : MOD_CALLS)
            if (c.equals(m[0]) || (c.startsWith(m[0]) && c.substring(m[0].length()).chars().allMatch(Character::isDigit))) return true;
        return false;
    }

    /**
     * The modifiers' own names, like the game shows them ("Resilient IV", "Vigorous I"), in the dungeon's order, each
     * once; ones with a call word are left out when those are on. With tiers off, just "Resilient".
     */
    static List<String> modNames(List<String> tokens, boolean skipCalled, boolean tiers) {
        List<String> out = new ArrayList<>();
        for (String t : tokens) {
            if (t == null || t.trim().isEmpty() || (skipCalled && hasCall(t))) continue;
            String name = DungeonMods.lookup(t).name.trim();
            String tier = "";
            java.util.regex.Matcher m = java.util.regex.Pattern.compile("^(.*?)\\s+([IVX]+|\\d+)$").matcher(name);
            if (m.matches()) {
                name = m.group(1);
                tier = m.group(2);
            } else {
                java.util.regex.Matcher d = java.util.regex.Pattern.compile("[_\\s-]?(\\d+)$").matcher(t.trim());
                if (d.find()) {
                    try {
                        int n = Integer.parseInt(d.group(1));
                        tier = n > 0 && n < ROMAN.length ? ROMAN[n] : String.valueOf(n);
                    } catch (NumberFormatException ignored) {
                    }
                }
            }
            String label = tiers && !tier.isEmpty() ? name + " " + tier : name;
            if (!label.isEmpty() && !out.contains(label)) out.add(label);
        }
        return out;
    }

    /** Joins the names to fit in room: with tiers, then without, then the first ones and "+N more". "" if none fit. */
    static String fitNames(List<String> tokens, boolean skipCalled, int room) {
        List<String> full = modNames(tokens, skipCalled, true);
        if (full.isEmpty() || room <= 0) return "";
        String all = String.join(", ", full);
        if (all.length() <= room) return all;
        List<String> bare = modNames(tokens, skipCalled, false);
        String plain = String.join(", ", bare);
        if (plain.length() <= room) return plain;
        for (int k = bare.size() - 1; k >= 1; k--) {
            String part = String.join(", ", bare.subList(0, k)) + " +" + (bare.size() - k) + " more";
            if (part.length() <= room) return part;
        }
        return "";
    }

    /** The call without a puppy line, or null when there's nothing to call (the dungeon name left out and no extras). */
    static String call(Properties s, String map, String server, List<String> tokens, int loot, int dust) {
        List<String> parts = new ArrayList<>();
        String to = s.getProperty("callout.to", "p");
        if ("p".equals(to)) parts.add("/p");
        else if ("g".equals(to)) parts.add("/g");
        // 2.34.69: "/p Join USE Snake Pit": says what the call is for (on by default)
        if (!"false".equals(s.getProperty("callout.join", "true"))) parts.add("Join");
        if ("true".equals(s.getProperty("callout.server", "false"))) {
            // 2.34.78: the server you picked, else the one the pup worked out (which needs the realm list, off for now)
            String picked = s.getProperty("callout.serverName", "").trim();
            String sv = serverShort(picked.isEmpty() ? server : picked);
            if (!sv.isEmpty()) parts.add(sv);
        }
        String nameStyle = s.getProperty("callout.name", "short");
        int body = parts.size();
        if (!"none".equals(nameStyle) && map != null && !map.isEmpty()) {
            String nick = "short".equals(nameStyle) ? NICK.get(map.toLowerCase(Locale.ROOT)) : null;
            parts.add(nick != null ? nick : map);
        }
        int min = 10;
        try {
            min = Integer.parseInt(s.getProperty("callout.min", "10"));
        } catch (NumberFormatException ignored) {
            // keep 10
        }
        if (!"false".equals(s.getProperty("callout.loot", "true")) && loot > 0 && loot >= min) parts.add(loot + "% lb");
        if ("true".equals(s.getProperty("callout.dust", "false")) && dust > 0 && dust >= min) parts.add(dust + "% db");
        boolean calls = !"false".equals(s.getProperty("callout.mods", "true"));
        if (calls) parts.addAll(modCalls(tokens));
        if (!"false".equals(s.getProperty("callout.modnames", "true"))) {
            int room = MAX - String.join(" ", parts).length() - 1;
            String names = fitNames(tokens, calls, room);
            if (!names.isEmpty()) parts.add(names);
        }
        if (parts.size() == body) return null;
        return String.join(" ", parts);
    }

    private static int lastPuppy = -1;

    /** A random puppy line that fits after the call (never the same one twice running), or "" if none fits. */
    static String puppyLine(String call) {
        int room = MAX - call.length() - 1;
        List<Integer> fits = new ArrayList<>();
        for (int i = 0; i < PUPPY.length; i++) if (PUPPY[i].length() <= room && i != lastPuppy) fits.add(i);
        if (fits.isEmpty()) return "";
        lastPuppy = fits.get(ThreadLocalRandom.current().nextInt(fits.size()));
        return PUPPY[lastPuppy];
    }

    /** The whole callout for where you are, or null. */
    static String build(Properties s, String map, String server, DungeonMods.Here here) {
        List<String> tokens = new ArrayList<>();
        int loot = 0, dust = 0;
        if (here != null) {
            for (DungeonMods.Mod m : here.mods) tokens.add(m.token);
            loot = here.loot;
            dust = here.dust;
        }
        String c = call(s, map, server, tokens, loot, dust);
        if (c == null) return null;
        if (!"false".equals(s.getProperty("callout.puppy", "true"))) {
            String p = puppyLine(c);
            if (!p.isEmpty()) c = c + " " + p;
        }
        return c.length() > MAX ? c.substring(0, MAX) : c;
    }

    /** Puts it on the clipboard. True if that worked. */
    static boolean copy(String text) {
        try {
            Toolkit.getDefaultToolkit().getSystemClipboard().setContents(new java.awt.datatransfer.StringSelection(text), null);
            return true;
        } catch (Exception | Error e) {
            return false;
        }
    }

    private static JWindow toast;

    /**
     * The little "copied" card in the bottom-right corner for a few seconds. It never takes focus, so your game keeps
     * the keyboard.
     */
    static void showToast(String dungeon, String text) {
        showToast(dungeon + " call copied!  Ctrl+V in game", text, true);
    }

    /** The same little card for anything: a bold line, and a quieter one under it (in a typewriter font if mono). */
    static void showToast(String title, String text, boolean mono) {
        SwingUtilities.invokeLater(() -> {
            if (toast != null) toast.dispose();
            JWindow w = new JWindow();
            w.setFocusableWindowState(false);
            w.setAlwaysOnTop(true);
            w.setBackground(new Color(0, 0, 0, 0));
            JComponent card = new JComponent() {
                @Override
                protected void paintComponent(Graphics g0) {
                    Graphics2D g = (Graphics2D) g0.create();
                    Cute.smooth(g);
                    int cw = getWidth();
                    g.setColor(Pixel.LAV);
                    g.fill(Pixel.round(0, 3, cw, getHeight() - 3, 20));
                    g.setColor(Pixel.SHEET);
                    g.fill(Pixel.round(0, 0, cw, getHeight() - 6, 20));
                    g.setColor(Pixel.PINK_SOFT);
                    g.fill(Pixel.round(10, 9, 44, 44, 14));
                    g.setColor(Pixel.PINK);
                    Pixel.paw(g, 32, 33, 22);
                    g.setFont(Cute.heavy(14));
                    g.setColor(Pixel.INK);
                    g.drawString(title, 66, 27);
                    g.setFont(mono ? new Font(Font.MONOSPACED, Font.PLAIN, 12) : Cute.font(Font.PLAIN, 12));
                    g.setColor(Pixel.MUTED);
                    FontMetrics fm = g.getFontMetrics();
                    String t = text;
                    while (t.length() > 4 && fm.stringWidth(t) > cw - 80) t = t.substring(0, t.length() - 2);
                    g.drawString(t.equals(text) ? t : t + "…", 66, 47);
                    g.dispose();
                }
            };
            int width = 480;
            card.setPreferredSize(new Dimension(width, 68));
            w.setContentPane(card);
            w.pack();
            Rectangle screen = GraphicsEnvironment.getLocalGraphicsEnvironment().getMaximumWindowBounds();
            w.setLocation(screen.x + screen.width - width - 24, screen.y + screen.height - 68 - 24);
            w.setVisible(true);
            toast = w;
            new Timer(4500, e -> w.dispose()) {{
                setRepeats(false);
            }}.start();
        });
    }
}
