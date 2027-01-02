package whitebag;

import assets.AssetExtractor;
import assets.IdToAsset;
import packets.packetcapture.PacketProcessor;
import packets.packetcapture.sniff.assembly.TcpStreamErrorHandler;
import puppy.version.Version;
import util.Util;

import javax.swing.*;
import javax.swing.border.EmptyBorder;
import java.awt.*;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.EnumMap;
import java.util.EnumSet;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.Set;

/**
 * Small desktop app: sniffs RotMG traffic with Puppy and posts a Discord webhook message
 * whenever a white bag (or any other selected bag) drops for you.
 */
public class WhiteBagNotifier {
    private static final String SETTINGS_FILE = "whitebag-notifier.properties";

    /** A yes/no setting, forgiving about spaces and capitals ("true", " True ", "yes", "on"). */
    private boolean yes(String key) {
        String v = settings.getProperty(key);
        if (v == null) return false;
        v = v.trim().toLowerCase(java.util.Locale.ROOT);
        return v.equals("true") || v.equals("yes") || v.equals("on") || v.equals("1");
    }



    private final Properties settings = new Properties();
    /** The running app (for tests). */
    static volatile WhiteBagNotifier current;
    private final DiscordWebhook webhook = new DiscordWebhook(this::log);
    /** The UPE contest (Loot > UPE Contest), the same scoring as Loot Puppy. */
    private final Contest contest = new Contest(settings, "upe-contest.txt");
    /** The mini UPE window (UPE tab > Mini UPE window). */
    private final UpeMini upeMini = new UpeMini(contest, settings, () -> saveSettings());
    private final ProcOverlay procOverlay = new ProcOverlay(settings, () -> saveSettings(), this::procRows);
    private final ContestPage.Ctl contestCtl = new ContestPage.Ctl() {
        @Override public void log(String line) {
            WhiteBagNotifier.this.log(line);
        }

        public Contest contest() { return contest; }
        public Properties settings() { return settings; }
        public void save() { saveSettings(); }
        public boolean pick(Account a) {
            askUpeRankSoon();
            int charId = a.me.charId();
            MeTracker.Thing ch = a.me.character();
            if (a.key() == null || charId < 0 || ch == null) return false;
            String name = DpsTracker.cleanName(ch.s(packets.data.enums.StatType.NAME_STAT));
            int lv = ch.i(packets.data.enums.StatType.LEVEL_STAT, -1), fm = ch.i(packets.data.enums.StatType.CURR_FAME_STAT, -1);
            String fresh = lv < 0 ? "" : "level " + lv + ", " + Math.max(0, fm) + " fame";
            contest.pick(a.key(), charId, name, AboutMe.objectName(ch.objectType, ""), fresh);
            settings.setProperty("contest.on", "true");
            saveSettings();
            log("*wags tail* UPE contest character set: " + contest.who() + ". Points start now!");
            refreshContest();
            return true;
        }
        public java.util.List<String> notFresh(Account a) {
            int charId = a.me.charId();
            MeTracker.Thing ch = a.me.character();
            if (a.key() == null || charId < 0 || ch == null) return java.util.Collections.emptyList();   // not loaded: pick says so
            int newest = -1;
            for (CharacterBags.Char c : CharacterBags.all()) if (a.key().equals(c.account)) newest = Math.max(newest, c.charId);
            java.util.List<ItemInfo> worn = new java.util.ArrayList<>();
            for (packets.data.enums.StatType t : new packets.data.enums.StatType[]{packets.data.enums.StatType.INVENTORY_0_STAT,
                    packets.data.enums.StatType.INVENTORY_1_STAT, packets.data.enums.StatType.INVENTORY_2_STAT, packets.data.enums.StatType.INVENTORY_3_STAT}) {
                int id = ch.i(t, -1);
                if (id > 0) worn.add(ItemInfo.of(id));
            }
            return Contest.freshProblems(ch.i(packets.data.enums.StatType.LEVEL_STAT, -1), ch.i(packets.data.enums.StatType.CURR_FAME_STAT, -1), charId, newest, worn);
        }
        public void postTotal() { postContestTotal(false); }
        public UpeMini mini() { return upeMini; }
        public boolean hasBiscuit() { return biscuitLink() != null; }
        public void test(String url) {
            if (url == null || url.trim().isEmpty()) url = BiscuitLinks.upeUrl(settings); // empty: the Biscuit link from Bag posts
            if (!DiscordWebhook.isValidUrl(url)) {
                CuteDialog.showMessageDialog(frame, "That doesn't look like a Discord webhook URL or a Biscuit link.\n\n"
                                + "Easiest: type /pup link in Discord and paste the link it gives you (here, or in Settings > Bag posts).\n\n"
                                + "Or a webhook: Server Settings > Integrations > Webhooks > New Webhook > Copy Webhook URL.",
                        "Contest webhook", JOptionPane.WARNING_MESSAGE);
                return;
            }
            log("*runs off to the contest channel with a test post*");
            webhook.sendTest(DiscordWebhook.forKind(url, "upe"), settings.getProperty("ping.userId", ""));
        }
    };


    /** Asks Biscuit for the contest character's place on the UPE leaderboard (off the Swing thread). */
    private void askUpeRankSoon() {
        askUpeRankLater(1500); // after pick() has saved the new character
    }

    /** Asks Biscuit for the contest character's place and score after a moment (off the Swing thread). */
    private void askUpeRankLater(long ms) {
        String link = biscuitLink();
        if (link == null || !contest.on()) return;
        Thread t = new Thread(() -> {
            try {
                Thread.sleep(ms);
            } catch (InterruptedException ignored) {
            }
            String name = contest.charName();
            boolean changed = UpeRank.refresh(link, name);
            // Biscuit's count for this run is the real one: use it when the pup's own count has drifted
            UpeRank.Info info = UpeRank.latest(name);
            if (info != null && info.rank > 0 && info.charId >= 0 && info.charId == contest.charId() && UpeRank.seasonOpen) {
                int old = contest.matchBiscuit(info.total);
                if (old >= 0) {
                    changed = true;
                    log("*tilts head* UPE: Biscuit counts " + info.total + " points for this run and I had " + old
                            + ", so I'm using Biscuit's total now.");
                    SwingUtilities.invokeLater(this::saveSettings);
                }
            }
            if (changed) refreshContest();
        }, "upe-rank");
        t.setDaemon(true);
        t.start();
    }

    private void refreshContest() {
        SwingUtilities.invokeLater(() -> { for (Account a : accounts) if (a.contestPage != null) a.contestPage.changed(); });
    }

    private void postContestTotal(boolean died) {
        log((died ? "Final UPE total: " : "UPE total: ") + contest.shownTotal() + " points" + (contest.biscuit() != null && contest.shownTotal() != contest.total() ? " (Biscuit's count; your pup counted " + contest.total() + ")" : "") + ".");
        String url = BiscuitLinks.upeUrl(settings);
        if (url.isEmpty()) return;
        // RIP: a picture of the game at that moment
        byte[] shot = died && !"false".equals(settings.getProperty("contest.ripShot")) ? GameShot.capture() : null;
        if (died && shot == null && GameShot.lastProblem != null) log("*tilts head* no RIP picture: " + GameShot.lastProblem + ".");
        webhook.sendJson(url, contest.summaryJson(died, shot != null),
                shot == null ? java.util.Collections.emptyMap() : java.util.Collections.singletonMap("game.jpg", shot), "contest total");
    }
    /** One per game account; the first exists from the start and is claimed by the first game seen. */
    private final List<Account> accounts = new java.util.concurrent.CopyOnWriteArrayList<>();
    /** The mini overlay (made with the Home page). */
    private MiniOverlay overlay;
    /** The widget bar under the header (gold, fame, dust...). */
    private WidgetBar widgetBar;
    private volatile Account selected;
    private AccountRouter router;
    private Pixel.Tabs tabs;
    private Sidebar sidebar;
    private boolean setupShowing;
    private Pixel.Check darkBox, heroDarkBox;
    private GroupPage homeGroup, lastSwitchOwner;
    private JLabel pageTitle, greeting;
    /** Settings > the Glass look switch (2.33). */
    private JComponent lookPicker;
    /** 2.34.71: the sleek looks' Home page and navigation (null in the Plushie and Glass looks). */
    private JPanel sleekSlot;
    private SleekNav sleekNav;
    /** When watching started, for the sleek looks' status line (0 when asleep). */
    private volatile long sleekWatchStart;
    private JPanel switchSlot;
    private JTextField searchBox;
    private JPanel topBar, titleRow, findBox;
    private int searchWide = -1;

    /** The search box takes what the title and its switch leave over (up to its usual width), or hides when that's too little. */
    private void fitTopBar() {
        if (topBar == null || searchBox == null) return;
        int room = topBar.getWidth() - titleRow.getPreferredSize().width - 14 - 24; // some slack, so the switch never wraps out of sight
        if (searchWide < 0) {
            searchWide = searchBox.getPreferredSize().width;
            searchBox.setColumns(0); // a box with columns ignores the width it's given
            searchBox.setPreferredSize(new Dimension(searchWide, searchBox.getPreferredSize().height));
        }
        boolean show = room >= 150;
        int w = Math.min(searchWide, Math.max(150, room));
        if (findBox.isVisible() != show || searchBox.getPreferredSize().width != w) {
            findBox.setVisible(show);
            searchBox.setPreferredSize(new Dimension(w, searchBox.getPreferredSize().height));
                searchBox.invalidate(); // its box measures it again too, not just the bar
            findBox.invalidate();
            topBar.revalidate();
        }
    }
    private String[] tabNames;
    private CardLayout pages;
    private Pixel.Sheet sheet;
    private volatile Set<BagType> watchedBags = EnumSet.of(BagType.WHITE, BagType.BOOSTED_WHITE);
    private final Account.Host host = new Account.Host() {
        @Override public void bag(Account a, BagDrop drop) { onBag(a, drop); }
        @Override public void badgesMaybe(Account a) { checkBadges(a); }
        @Override public void chat(Account a, ChatLog.Line line) { onChat(a, line); }
        @Override public void event(Account a, EventTracker.Entry e) { onEvent(a, e); }
        @Override public void log(String text) { WhiteBagNotifier.this.log(text); }
        @Override public void accountsChanged() { }
        @Override public synchronized String legacyOwner(String claimingKey) {
            String owner = settings.getProperty("accounts.legacyOwner", "");
            if (owner.isEmpty() && claimingKey != null) {
                owner = claimingKey;
                settings.setProperty("accounts.legacyOwner", owner);
                saveSettings();
            }
            return owner;
        }
        @Override public Set<BagType> watched() { return watchedBags; }
        @Override public void guildDeath(Account a, PlayersTracker.Gone g, String map) { onGuildDeath(a, g, map); }
        @Override public void myDeath(Account a, DeathLog.Death d, String gearData) { onMyDeath(a, d, gearData); }
        @Override public void deathNotice(Account a, DeathNotice n) { onDeathNotice(a, n); }
        @Override public void wormholes(Account a, String where, java.util.Map<String, Integer> seen, String fresh) {
            if (!Features.REALM_FEEDS) return;   // part of the Realms tab's wormhole pings, switched off for now
            java.util.List<String> parts = new java.util.ArrayList<>();
            for (java.util.Map.Entry<String, Integer> e : seen.entrySet()) parts.add(e.getKey() + (e.getValue() > 1 ? " \u00d7" + e.getValue() : ""));
            AttiFeed.myRealm = (where == null ? "your realm" : where) + ": " + String.join(", ", parts);
            log("*ears perk up* alien wormholes in " + (where == null ? "this realm" : where) + ": " + String.join(", ", parts)
                    + " (" + fresh + " just spotted; I only see the ones that come into view)");
            boolean ticked = false;
            for (String k : fresh.split(", ")) ticked |= AttiFeed.ticked(k + " Wormhole");
            if (ticked && AttiFeed.pings() && AttiFeed.sound()) Squeak.playEvent(fresh, "event");
        }

        @Override public void danger(Account a, String enemy, int deaths, int nearly) {
            if ("false".equals(settings.getProperty("danger.on", "true"))) return;
            java.util.List<String> why = new java.util.ArrayList<>(), shortWhy = new java.util.ArrayList<>();
            if (deaths > 0) {
                why.add(deaths == 1 ? "it killed you once" : "it's killed you " + deaths + " times");
                shortWhy.add(deaths == 1 ? "killed you once" : "killed you " + deaths + "×");
            }
            if (nearly > 0) {
                why.add(nearly == 1 ? "it nearly killed you once" : "it's nearly killed you " + nearly + " times");
                shortWhy.add(nearly == 1 ? "nearly killed you once" : "nearly killed you " + nearly + "×");
            }
            log((accounts.size() > 1 ? a.prefix() : "") + "*growls* careful! " + enemy + " is here (" + String.join(", and ", why) + ").");
            if ("true".equals(settings.getProperty("danger.sound", "false"))) Squeak.playDanger(); // off unless ticked (2.30.59)
            if (overlay != null) overlay.danger("Careful: " + enemy + " (" + String.join(", ", shortWhy) + ")");
        }
        @Override public ContestPage.Ctl contestCtl() { return contestCtl; }
        @Override public void contestBag(Account a, BagDrop drop) {
            if (!contest.on()) return;
            if (contest.charId() < 0) {
                // contest mode is on but no character is picked (after a RIP, say): say so instead of staying quiet
                java.util.List<String> ut = new java.util.ArrayList<>();
                for (ItemInfo it : drop.items()) if (Contest.counts(it)) ut.add(it.name);
                if (!ut.isEmpty()) log("*tilts head* UPE: " + String.join(", ", ut) + " dropped, but no UPE character is picked, so it wasn't counted. "
                        + "Press \"Use the character I'm on now\" on the UPE tab (then add this one with /upe add in Biscuit).");
                return;
            }
            MeTracker.Thing ch = a.me.character();
            java.util.List<Contest.Score> scores = contest.score(drop, a.dps.lastKill(20_000), ch == null ? -1 : ch.objectType);
            java.util.List<String> blueprints = Contest.blueprints(drop);
            java.util.List<String> shards = Contest.shards(drop, ch == null ? -1 : ch.objectType);
            java.util.List<String> chests = Contest.chests(drop);
            if (scores.isEmpty() && blueprints.isEmpty() && shards.isEmpty() && chests.isEmpty()) return; // nothing for the UPE
            String items = String.join(", ", drop.itemNames());
            if (a.me.charId() != contest.charId()) {
                log("*sniffs* " + drop.bagName + " bag with " + items + ", but you're not on your UPE character, so it doesn't count.");
                return;
            }
            if (contest.alreadyCounted(drop)) return;
            int sum = 0;
            for (Contest.Score s : scores) sum += s.points;
            contest.add(scores, drop);
            saveSettings();
            refreshContest();
            if (!blueprints.isEmpty()) log("*sniffs* UPE: logged " + String.join(", ", blueprints) + " (blueprints are 0 points).");
            if (!shards.isEmpty()) log("*sniffs* UPE: logged " + String.join(", ", shards) + " (ST set tokens are 0 points).");
            if (!chests.isEmpty()) log("*sniffs* UPE: logged " + String.join(", ", chests) + " (quest chests are 0 points).");
            if (sum == 0 && blueprints.isEmpty() && shards.isEmpty() && chests.isEmpty()) {
                log("*sniffs* UPE, no points: " + Contest.lines(scores).replace("\n", "; ") + ". Total: " + contest.total() + ".");
                return;
            }
            String why = Contest.lines(scores);
            if (!blueprints.isEmpty()) why = why.isEmpty() ? Contest.blueprintLines(blueprints) : why + "\n" + Contest.blueprintLines(blueprints);
            if (!shards.isEmpty()) why = why.isEmpty() ? Contest.shardLines(shards) : why + "\n" + Contest.shardLines(shards);
            if (!chests.isEmpty()) why = why.isEmpty() ? Contest.chestLines(chests) : why + "\n" + Contest.chestLines(chests);
            if (sum > 0) log("*BARK!* UPE +" + sum + " points: " + Contest.lines(scores).replace("\n", "; ") + ". Total: " + contest.total() + ".");
            if (sum > 0) ActivityFeed.add(items, drop.bagName + " bag · " + (drop.mapName == null || drop.mapName.isEmpty() ? "?" : drop.mapName)
                    + " · total " + contest.total(), ActivityFeed.Kind.UPE, "UPE +" + sum, new Color(0xE0A93B));
            String url = BiscuitLinks.upeUrl(settings);
            if (url.isEmpty()) return;
            // its own post for the contest channel (the normal bag post, if any, goes to your usual webhook)
            BagDrop post = drop.copy();
            post.note = contest.bagNote(sum);
            post.detail = why;
            boolean shot = shotBox != null && shotBox.isSelected();
            String postTo = BiscuitLinks.withGear(url, a);
            BAG_WORK.execute(() -> { // the screenshot and post, away from the game reading (2.34.26)
                if (shot) post.gameShot = drop.gameShot != null ? drop.gameShot : GameShot.capture();
                webhook.sendBag(postTo, "", post);
            });
            askUpeRankLater(10_000); // Biscuit's count, once it has read the post
        }
        @Override public void contestCraft(Account a, int itemId, boolean soulFire, Enchant enchant) {
            if (!contest.on() || contest.charId() < 0) return;
            if (a.me.charId() != contest.charId()) return;
            MeTracker.Thing ch = a.me.character();
            int before = contest.total();
            String line = contest.craft(ItemInfo.of(itemId), ch == null ? -1 : ch.objectType, soulFire, enchant);
            if (line == null) return;
            int got = contest.total() - before;
            saveSettings();
            refreshContest();
            log((got > 0 ? "*BARK!* UPE +" + got + " points: " : "*sniffs* UPE, no points: ") + line + ". Total: " + contest.total() + ".");
            String url = BiscuitLinks.upeUrl(settings);
            if (got > 0 && !url.isEmpty()) {
                String json = "{\"username\":" + DiscordWebhook.str(DiscordWebhook.username()) + ",\"embeds\":[{\"title\":" + DiscordWebhook.str(soulFire ? "Forged with Concentrated Soul Fire" : "Forged at the Forge")
                        + ",\"description\":" + DiscordWebhook.str("**" + contest.bagNote(got) + "**\n" + line) + ",\"color\":" + 0xE8742E + "}]}";
                webhook.sendJson(BiscuitLinks.withGear(url, a), json, java.util.Collections.emptyMap(), "forge post");
            }
        }
        @Override public void contestUpgrade(Account a, UpgradeWatch.Upgrade u) {
            if (!contest.on() || contest.charId() < 0 || a.me.charId() != contest.charId()) return;
            MeTracker.Thing ch = a.me.character();
            int before = contest.total();
            String line = contest.upgrade(ItemInfo.of(u.item), ch == null ? -1 : ch.objectType, u.to);
            if (line == null) return;
            int got = contest.total() - before;
            saveSettings();
            refreshContest();
            log("*BARK!* UPE +" + got + " points: " + line + ". Total: " + contest.total() + ".");
            String url = BiscuitLinks.upeUrl(settings);
            if (got > 0 && !url.isEmpty()) {
                String json = "{\"username\":" + DiscordWebhook.str(DiscordWebhook.username()) + ",\"embeds\":[{\"title\":" + DiscordWebhook.str("Upgraded an item")
                        + ",\"description\":" + DiscordWebhook.str("**" + contest.bagNote(got) + "**\n" + line) + ",\"color\":" + 0xB98CFF + "}]}";
                webhook.sendJson(BiscuitLinks.withGear(url, a), json, java.util.Collections.emptyMap(), "upgrade post");
            }
        }
        @Override public void contestDied(Account a, int charId, String killedBy) {
            String pre = accounts.size() > 1 ? a.prefix() : "";
            if (!contest.on()) return;
            if (contest.charId() < 0) {
                if (!killedBy.isEmpty() || charId >= 0) log(pre + "*sniff* saw a death (character #" + charId + "), but there's no UPE contest character picked right now.");
                return;
            }
            if (charId != contest.charId() && a.me.charId() != contest.charId()) { // not the contest character
                log(pre + "*sniff* a character died (#" + charId + (a.me.charId() >= 0 && a.me.charId() != charId ? ", playing #" + a.me.charId() : "")
                        + "), but your UPE character is " + contest.who() + ", so the run keeps going. If that was your UPE character, press Post my contest total, then pick your new one.");
                return;
            }
            log("*sad whimper* your UPE character died" + (killedBy.isEmpty() ? "" : " to " + killedBy) + ". Final total: " + contest.total() + " points.");
            synchronized (contest) {
                if (contest.charId() < 0) return; // already noticed (the death message and HP 0 can both arrive)
                contest.died(killedBy);
            }
            saveSettings();
            postContestTotal(true);
            refreshContest();
        }
        @Override public void loadedIn(Account a, String map) {
            // 2.34.80: a sound as you load into a dungeon
            if (RunLog.isDungeon(map) && "true".equals(settings.getProperty("dungeon.sound", "false"))) Squeak.playDungeon();
        }
        @Override public void entered(Account a, String map, String server, DungeonMods.Here mods) {
            if (!"true".equals(settings.getProperty("callout.on", "false")) || !RunLog.isDungeon(map)) return;
            String text = DungeonCallout.build(settings, map, server, mods);
            if (text == null) return;
            if (DungeonCallout.copy(text)) {
                log((accounts.size() > 1 ? a.prefix() : "") + "*wags* copied your " + map + " call: " + text + "  (Ctrl+V in game, then Enter)");
                if (!"false".equals(settings.getProperty("callout.toast", "true"))) DungeonCallout.showToast(map, text);
            } else {
                log("*tilts head* couldn't put the " + map + " call on your clipboard: " + text);
            }
        }
        @Override public void closeCall(Account a, CloseCalls.Call c) {
            log((accounts.size() > 1 ? a.prefix() : "") + "*phew* close call! Down to " + c.percent() + "% HP"
                    + (c.by.isEmpty() ? "" : " from " + c.by) + (c.where.isEmpty() ? "" : " in " + c.where)
                    + (c.escaped ? ", and you got out of there" : ", but you made it") + ". (Me > Characters > All characters > Close calls)");
        }
        @Override public void divine(Account a, BagDrop drop) {
            java.util.List<String> names = new java.util.ArrayList<>();
            for (ItemInfo it : drop.items()) if (it.enchant == Enchant.DIVINE) names.add(it.name);
            ActivityFeed.add(String.join(", ", names), drop.shownName() + " bag" + (drop.mapName == null || drop.mapName.isEmpty() ? "" : " · " + drop.mapName),
                    ActivityFeed.Kind.DIVINE, "Divine", new Color(0xA784F0));
            log((accounts.size() > 1 ? a.prefix() : "") + "*gasps* a Divine item! " + String.join(", ", names)
                    + " (" + drop.shownName().toLowerCase(java.util.Locale.ROOT) + " bag"
                    + (drop.mapName == null || drop.mapName.isEmpty() ? "" : ", " + drop.mapName) + ").");
            if (!"false".equals(settings.getProperty("divine.sound", "true"))) {
                // 2.34.66: after the bag's own sound, like the shiny and enchant alert sounds. Started together, Windows
                // could drop one of them (Java couldn't open a second sound while the first was starting), and it was this one.
                new javax.swing.Timer(1000, e -> Squeak.playDivine()) {{ setRepeats(false); }}.start();
            }
        }
        @Override public void quietBag(Account a, BagDrop drop) {
            EnchantAlerts.Match wanted = EnchantAlerts.match(EnchantAlerts.parse(settings.getProperty("enchant.alerts", "")), drop);
            if (wanted == null) return;
            log((accounts.size() > 1 ? a.prefix() : "") + "*sniff sniff* an enchant you wanted: " + wanted.line() + " (in a "
                    + drop.shownName().toLowerCase(java.util.Locale.ROOT) + " bag" + (drop.mapName == null || drop.mapName.isEmpty() ? "" : ", " + drop.mapName) + ")");
            String sound = wanted.rule.sound;
            new javax.swing.Timer(300, e -> EnchantAlerts.play(sound)) {{ setRepeats(false); }}.start();
        }
        @Override public void shiny(Account a, BagDrop drop, java.util.List<String> shinies) {
            log((accounts.size() > 1 ? a.prefix() : "") + "*sparkly zoomies* SHINY! " + String.join(", ", shinies) + " in " + (drop.mapName.isEmpty() ? "?" : drop.mapName) + "! (Loot > Collection > Shinies)");
            if (!"false".equals(settings.getProperty("shiny.sound", "true"))) {
                new javax.swing.Timer(900, e -> Squeak.playShiny()) {{ setRepeats(false); }}.start(); // after the bag's own sound
            }
            if (overlay != null) overlay.shiny();
            if (a.shinyPage != null) a.shinyPage.changed();
        }

        @Override public void shinyEquipped(Account a, String player, int charId, String characterClass,
                                            int itemId, int slot, int rarity, long at) {
            String link = BiscuitLinks.biscuitLinkIn(settings);
            if (link == null) return; // equipment reports use the member's existing private /pup link
            try {
                String url = DiscordWebhook.forKind(link, "shiny_equips")
                        + "&player=" + java.net.URLEncoder.encode(player, "UTF-8")
                        + "&character=" + charId
                        + "&class=" + java.net.URLEncoder.encode(characterClass == null ? "" : characterClass, "UTF-8")
                        + "&item=" + itemId + "&slot=" + slot + "&rarity=" + rarity
                        + "&at=" + at + "&event=" + java.net.URLEncoder.encode("shiny-" + charId + "-" + itemId, "UTF-8"); // the same event every time, so Biscuit posts it once
                webhook.sendJson(url, "{\"content\":\"A guild member equipped a shiny item.\"}",
                        java.util.Collections.emptyMap(), "shiny equipment");
            } catch (Exception e) {
                log("*whimper* couldn't queue the shiny equipment note: " + e.getMessage());
            }
        }
        @Override public void guildShinySeen(Account a, String player, String characterClass, int itemId, int slot, int rarity, long at) {
            String link = BiscuitLinks.biscuitLinkIn(settings);
            if (link == null) return; // only for Femcore pups with a Biscuit link
            try {
                String url = DiscordWebhook.forKind(link, "shiny_equips")
                        + "&seen=1&player=" + java.net.URLEncoder.encode(player, "UTF-8")
                        + "&character=-1"
                        + "&class=" + java.net.URLEncoder.encode(characterClass == null ? "" : characterClass, "UTF-8")
                        + "&item=" + itemId + "&slot=" + slot + "&rarity=" + rarity
                        + "&at=" + at + "&event=" + java.net.URLEncoder.encode("seen-" + player.toLowerCase(java.util.Locale.ROOT) + "-" + itemId, "UTF-8");
                webhook.sendJson(url, "{\"content\":\"A guild member is wearing a shiny item.\"}",
                        java.util.Collections.emptyMap(), "guildmate shiny");
            } catch (Exception e) {
                log("*whimper* couldn't queue the guildmate shiny note: " + e.getMessage());
            }
        }
    };
    private final Map<BagType, AbstractButton> bagBoxes = new EnumMap<>(BagType.class);

    private JFrame frame;
    private JTextField urlField;
    private JTextField pingField;
    private Pixel.Check autoStartBox;
    private Pixel.Check soundBox;
    private Pixel.Check shotBox;
    private Pixel.Button updateButton;
    private volatile String updateLink = "";
    private volatile String updateJar = null, updateTag = "";
    /** An update downloaded in the background, put in place when the pup closes (or on Restart now). */
    private volatile java.io.File pendingUpdate = null;
    private volatile String pendingTag = null, downloadingTag = null;
    private volatile boolean handedOver = false;
    private Pixel.Button startButton;
    private Pixel.Status status;
    private JLabel watchingLabel;
    private Cute.Header header;
    private JLabel patsDisplay;
    /** Biscuit pats since this app was launched; deliberately not persisted. */
    private long sessionPats;
    private volatile long guildPatsTotal = -1;
    private volatile long guildPatsCheckedAt;
    private JTextArea logArea;
    private PacketProcessor processor;
    private int bagsToday = 0;
    /** The background behind the app (Home), and what paints it. */
    private volatile Backgrounds.Preset backgroundPreset = Backgrounds.Preset.PLAIN;
    private JComponent backdropPanel;
    private java.awt.image.BufferedImage backgroundPicture;

    public static void main(String[] args) {
        // Java drops browser headers (sec-fetch-...) unless told not to; the Realms tab sends them for atti.network
        System.setProperty("sun.net.http.allowRestrictedHeaders", "true");
        try {
            if (Crash.relaunchInOwnFolder(args)) return;
            Crash.install("White Bag Puppy");
            launch(args);
        } catch (Throwable e) {
            Crash.report(e, true);
            System.exit(1);
        }
    }

    private static void launch(String[] args) {
        System.out.println("Java " + System.getProperty("java.version") + " (" + System.getProperty("sun.arch.data.model") + "-bit)");
        // already running? bring that pup to the front (2.34.3); started by Windows at sign-in, just leave it be
        if (!SingleInstance.claim(java.util.Arrays.asList(args).contains("--startup"))) {
            System.out.println("White Bag Puppy is already running: asked it to come to the front.");
            System.exit(0);
            return;
        }
        Util.setSaveLogs(false);
        // moved to the installed pup without your UPE run? bring it across from the old folder (2.34.19)
        final String rescued = OldPupData.rescue();
        if (rescued != null) System.out.println(rescued);
        Updater.launchArgs = args.clone();
        for (int i = 0; i < args.length - 1; i++) {
            if (args[i].equals("--path")) AssetExtractor.setRealmResPath(args[i + 1]);
        }
        System.setProperty("awt.useSystemAAFontSettings", "on");
        try {
            UIManager.setLookAndFeel(UIManager.getCrossPlatformLookAndFeelClassName());
        } catch (Exception ignored) {
        }
        Theme.installUi();
        WhiteBagNotifier app = new WhiteBagNotifier();
        current = app;
        DiarySync.start(); // drain any Bag Diary entries left queued by the previous run
        SwingUtilities.invokeLater(app::buildGui);
        SwingUtilities.invokeLater(Crash::started); // runs after the window is built
        if (rescued != null) SwingUtilities.invokeLater(() -> app.log(rescued));
        FreezeWatch.start(); // a stuck window writes freeze-report.txt (what each thread was doing)
        MemoryTrim.start(); // hand back memory Java isn't using (it kept ~1.7 GB on one PC for ~320 MB in use)
        HistoryWarmup.start(); // read the history files in the background, so the window never does it first
        Titles.whenLoaded = () -> { for (Account a : app.accounts) a.refreshPages(); }; // titles read in the background
        ItemXml.whenLoaded = () -> { // item names read in the background: drop what was worked out without them, then redraw
            LootBook.reset();
            Titles.reset();
            for (Account a : app.accounts) a.refreshPages();
        };
        app.loadAssets();
        SwingUtilities.invokeLater(app::checkForUpdate); // after the window (and settings) are ready
        SwingUtilities.invokeLater(app::askForBiscuitLink);
        SwingUtilities.invokeLater(app::startRecapTimer);
        BookPage.share = app::shareCollection;
        BadgesPage.moveAccount = (from, to) -> {
            try {
                int n = AccountMerge.move(from, to, app.settings);
                app.saveSettings();
                Badges.reload();
                app.log("*happy wiggle* moved " + n + " saved lines into this account: your badges are back! Close and reopen the pup so your bags and stats catch up too.");
                CuteDialog.showMessageDialog(app.frame, "Done! Your badges are back.\nClose and reopen the pup so the bags and stats catch up too.", "Badges", JOptionPane.INFORMATION_MESSAGE);
            } catch (Exception ex) {
                app.log("*whimper* couldn't move the account data: " + ex.getMessage() + ". Nothing is lost: there's a backup in the backups folder.");
            }
        };
        BadgesPage.posting = () -> !"false".equals(app.settings.getProperty("badges.post"));
        BadgesPage.setPosting = on -> {
            app.settings.setProperty("badges.post", String.valueOf(on));
            app.saveSettings();
        };
    }

    // ---------------------------------------------------------------- 2.34.80: the /pup link lock

    /** The window's real contents, shown again when the pup unlocks. */
    private JComponent mainContent;
    private JPanel lockPanel;
    private JLabel lockText;
    private JTextField lockField;
    private Pixel.Button lockButton;
    private javax.swing.Timer recheck;

    /** At start: no link locks it now; a link that worked lately opens and is checked quietly; else it waits for Biscuit. */
    private void gateAtStart() {
        String link = biscuitLink();
        long now = System.currentTimeMillis() / 1000;
        if (link == null) {
            lockPup(LinkGate.Why.NONE);
        } else if (LinkGate.recentlyOk(settings, link, now)) {
            askBiscuit(link, false);
        } else {
            lockPup(LinkGate.Why.CHECKING);
            askBiscuit(link, true);
        }
        recheck = new javax.swing.Timer(LinkGate.RECHECK_MS, e -> {
            String l = biscuitLink();
            if (l != null && !LinkGate.locked) askBiscuit(l, false);
        });
        recheck.start();
    }

    /** Asks Biscuit about a link in the background, then locks or unlocks. fromLock: the lock screen is waiting on it. */
    private void askBiscuit(String link, boolean fromLock) {
        Thread t = new Thread(() -> {
            int code = LinkGate.ask(link);
            SwingUtilities.invokeLater(() -> answered(link, code, fromLock));
        }, "link-check");
        t.setDaemon(true);
        t.start();
    }

    private void answered(String link, int code, boolean fromLock) {
        long now = System.currentTimeMillis() / 1000;
        LinkGate.Answer a = LinkGate.of(code);
        if (a == LinkGate.Answer.OK) {
            LinkGate.worked(settings, link, now);
            saveSettings();
        } else if (a == LinkGate.Answer.DEAD) {
            LinkGate.forget(settings);
            saveSettings();
        }
        LinkGate.Why why = LinkGate.decide(link, a, LinkGate.recentlyOk(settings, link, now));
        if (why == null) {
            if (a == LinkGate.Answer.NO_ANSWER) log("*tilts head* couldn't reach Biscuit to check your /pup link, but it worked lately, so carrying on.");
            if (LinkGate.locked) unlockPup();
        } else {
            log(why == LinkGate.Why.DEAD ? "*whimper* Biscuit isn't taking your /pup link any more: paste a new one to carry on."
                    : "*whimper* couldn't reach Biscuit to check your /pup link" + (code > 0 ? " (it answered " + code + ")" : "") + ".");
            lockPup(why);
        }
    }

    /** Covers the whole window with the lock screen, and stops watching. */
    private void lockPup(LinkGate.Why why) {
        LinkGate.locked = true;
        if (processor != null) stopSniffer();
        if (lockPanel == null) lockPanel = buildLockPanel();
        lockText.setText("<html><div style='width:380px'>" + LinkGate.message(why).replace("&", "&amp;").replace("<", "&lt;") + "</div></html>");
        boolean checking = why == LinkGate.Why.CHECKING;
        lockButton.setEnabled(!checking);
        lockButton.setText(why == LinkGate.Why.OFFLINE ? "Try again" : "Unlock");
        if (frame.getContentPane() != lockPanel) {
            frame.setContentPane(lockPanel);
            frame.revalidate();
            frame.repaint();
        }
        if (!frame.isVisible() && !checking) showWindow();
    }

    private void unlockPup() {
        LinkGate.locked = false;
        if (mainContent != null && frame.getContentPane() != mainContent) {
            frame.setContentPane(mainContent);
            frame.revalidate();
            frame.repaint();
        }
        log("*happy wiggle* Biscuit knows your /pup link. All unlocked!");
        boolean firstRun = !"true".equals(settings.getProperty("setup.done"));
        if (autoStartBox != null && autoStartBox.isSelected() && processor == null) startSniffer();
        else if (firstRun) showSetup();
    }

    /** The lock screen: what to do, a box for the link, Unlock and Quit. */
    private JPanel buildLockPanel() {
        JPanel outer = new JPanel(new GridBagLayout());
        outer.setBackground(Pixel.PAGE);
        JPanel card = new JPanel();
        card.setOpaque(false);
        card.setLayout(new BoxLayout(card, BoxLayout.Y_AXIS));
        card.add(new Pixel.Heading("pup link needed", 2));
        card.add(Box.createVerticalStrut(10));
        lockText = new JLabel();
        lockText.setFont(Cute.font(Font.PLAIN, 13));
        lockText.setForeground(Pixel.INK);
        lockText.setAlignmentX(Component.LEFT_ALIGNMENT);
        card.add(lockText);
        card.add(Box.createVerticalStrut(12));
        JLabel steps = new JLabel("<html><div style='width:380px'>1. In the Femcore Discord, type <b>/pup link</b><br>"
                + "2. Copy the link Biscuit gives you (only you can see it)<br>3. Paste it here and press <b>Unlock</b></div></html>");
        steps.setFont(Cute.font(Font.PLAIN, 13));
        steps.setForeground(Pixel.INK);
        steps.setAlignmentX(Component.LEFT_ALIGNMENT);
        card.add(steps);
        card.add(Box.createVerticalStrut(12));
        String now = biscuitLink();
        lockField = Pixel.field(now == null ? "" : now, 34, "https://femcore.gay/pup/post?code=...");
        lockField.setAlignmentX(Component.LEFT_ALIGNMENT);
        lockField.setMaximumSize(new Dimension(420, lockField.getPreferredSize().height));
        card.add(lockField);
        card.add(Box.createVerticalStrut(10));
        JPanel buttons = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        buttons.setOpaque(false);
        buttons.setAlignmentX(Component.LEFT_ALIGNMENT);
        lockButton = new Pixel.Button("Unlock", true);
        lockButton.addActionListener(e -> tryUnlock());
        lockField.addActionListener(e -> tryUnlock());
        Pixel.Button paste = new Pixel.Button("Paste", false);
        paste.addActionListener(e -> {
            try {
                Object c = java.awt.Toolkit.getDefaultToolkit().getSystemClipboard().getData(java.awt.datatransfer.DataFlavor.stringFlavor);
                if (c != null) lockField.setText(c.toString().trim());
            } catch (Exception ignored) {
            }
        });
        Pixel.Button quit = new Pixel.Button("Quit", false);
        quit.addActionListener(e -> quitPup());
        buttons.add(lockButton);
        buttons.add(Box.createHorizontalStrut(8));
        buttons.add(paste);
        buttons.add(Box.createHorizontalStrut(8));
        buttons.add(quit);
        card.add(buttons);
        outer.add(card);
        return outer;
    }

    /** Unlock (or Try again): checks the pasted link with Biscuit, saves it if it works. */
    private void tryUnlock() {
        String u = lockField.getText().trim();
        if (u.isEmpty() && biscuitLink() != null) u = biscuitLink();
        if (!DiscordWebhook.isBiscuitLink(u)) {
            lockText.setText("<html><div style='width:380px'>That isn't a /pup link. It looks like https://femcore.gay/pup/post?code=WBP-... "
                    + "Type /pup link in the Femcore Discord and copy the whole link.</div></html>");
            return;
        }
        lockButton.setEnabled(false);
        lockText.setText("<html><div style='width:380px'>" + LinkGate.message(LinkGate.Why.CHECKING) + "</div></html>");
        final String link = u;
        Thread t = new Thread(() -> {
            int code = LinkGate.ask(link);
            SwingUtilities.invokeLater(() -> {
                LinkGate.Answer a = LinkGate.of(code);
                if (a == LinkGate.Answer.OK) {
                    if (!link.equals(biscuitLink())) {
                        BiscuitLinks.preparePastedLink(settings, link, value -> {
                            if (urlField != null) urlField.setText(value);
                        });
                        if (DiscordWebhook.isDiscordWebhook(settings.getProperty("badges.url", ""))) settings.remove("badges.url");
                        LinkHealth.newLink();
                    }
                    LinkGate.worked(settings, link, System.currentTimeMillis() / 1000);
                    saveSettings();
                    unlockPup();
                } else {
                    lockPup(a == LinkGate.Answer.DEAD ? LinkGate.Why.DEAD : LinkGate.Why.OFFLINE);
                    if (a == LinkGate.Answer.DEAD) lockText.setText("<html><div style='width:380px'>Biscuit doesn't know that link "
                            + "(it may be an old one). Type /pup link again and paste the newest link.</div></html>");
                }
            });
        }, "link-unlock");
        t.setDaemon(true);
        t.start();
    }

    // ---------------------------------------------------------------- Biscuit link

    /** Once at start: asks anyone without a Biscuit link to get one with /pup link (unless they said not to). */
    private void askForBiscuitLink() {
        if (Boolean.getBoolean("puppy.noAsk")) return;
        if (LinkGate.locked) return;   // 2.34.80: the lock screen asks for it
        if (biscuitLink() != null) {
            boolean oldHook = false;
            for (String k : new String[]{"webhook.url", "deaths.url", "badges.url", "contest.webhook"}) {
                if (DiscordWebhook.isDiscordWebhook(settings.getProperty(k, ""))) oldHook = true;
            }
            if (oldHook && !"true".equals(settings.getProperty("biscuit.preferWebhooks"))) {
                log("*wags* your posts go through your /pup link now, so they show your Discord name and picture. "
                        + "(The old webhook in Settings isn't used while there's a /pup link.)");
            }
            return;
        }
        // "Don't ask again" from before 2.32.4 is asked once more: the /pup link now takes over from old webhooks
        boolean askedAgain = "true".equals(settings.getProperty("biscuit.askedAgain"));
        if ("true".equals(settings.getProperty("biscuit.dontAsk")) && askedAgain) return;
        if (!askedAgain) {
            settings.setProperty("biscuit.askedAgain", "true");
            settings.setProperty("biscuit.dontAsk", "false");
            saveSettings();
        }
        Timer later = new Timer(2000, e -> {
            String msg = "<html><body style='width:340px'>"
                    + "<b>Femcore member? Let Biscuit post your bags and badges for you!</b><br><br>"
                    + "1. In the Femcore Discord, type <b>/pup link</b><br>"
                    + "2. Copy the link Biscuit gives you (only you can see it)<br>"
                    + "3. Press <b>Paste my link</b> here<br><br>"
                    + "No webhooks needed: Biscuit posts in the right channels with your Discord name and picture.</body></html>";
            Object[] options = {"Paste my link", "Later", "Don't ask again"};
            int pick = CuteDialog.showOptionDialog(frame, msg, AppName.get(), JOptionPane.DEFAULT_OPTION,
                    JOptionPane.INFORMATION_MESSAGE, null, options, options[0]);
            if (pick == 2) {
                settings.setProperty("biscuit.dontAsk", "true");
                saveSettings();
                log("*nods* I won't ask about the Biscuit link again. You can still paste one in Settings > Bag posts.");
            } else if (pick == 0) {
                pasteBiscuitLink();
            }
        });
        later.setRepeats(false);
        later.start();
    }

    /** Asks for the /pup link link (already filled in if it's on the clipboard), saves it and sends a test post. */
    private void pasteBiscuitLink() {
        String clip = "";
        try {
            Object c = java.awt.Toolkit.getDefaultToolkit().getSystemClipboard().getData(java.awt.datatransfer.DataFlavor.stringFlavor);
            if (c != null && DiscordWebhook.isBiscuitLink(c.toString())) clip = c.toString().trim();
        } catch (Exception ignored) {
        }
        while (true) {
            Object got = CuteDialog.showInputDialog(frame, "Paste the link from /pup link:", "Biscuit link", JOptionPane.PLAIN_MESSAGE, null, null, clip);
            if (got == null) return;
            String u = got.toString().trim();
            if (DiscordWebhook.isBiscuitLink(u)) {
                // saveSettings() reads the text field, so update it before saving or the old value wins.
                BiscuitLinks.preparePastedLink(settings, u, value -> {
                    if (urlField != null) urlField.setText(value);
                });
                // badges go through Biscuit too (it picks the badge channel), unless they have their own webhook on purpose
                if (DiscordWebhook.isDiscordWebhook(settings.getProperty("badges.url", ""))) settings.remove("badges.url");
                saveSettings();
                log("*happy wiggle* Biscuit link saved! Your bags and badges go through Biscuit now. Sending a test post...");
                webhook.sendTest(u, settings.getProperty("ping.userId", ""));
                return;
            }
            CuteDialog.showMessageDialog(frame, "That isn't a Biscuit link. It looks like https://.../pup/post?code=WBP-...\n\n"
                    + "Type /pup link in the Femcore Discord and copy the whole link.", "Biscuit link", JOptionPane.WARNING_MESSAGE);
            clip = u;
        }
    }

    // ---------------------------------------------------------------- recaps

    /** The Recaps section on Home: their own webhook, how often, when, and post-now buttons. */
    private void buildRecaps(JPanel home) {
        section(home, new Pixel.Heading("recaps", 2), 22);
        JLabel intro = new JLabel("<html><div style='width:370px'>A daily or weekly summary for each account (your name and classes, bags, runs, fame "
                + "and time played), posted to its own channel, with pictures of the loot in one post. Only what happened while the app was running counts; "
                + "if it's closed when one is due, it's posted next time you open it.</div></html>");
        intro.setFont(Cute.font(Font.PLAIN, 12));
        intro.setForeground(Theme.BLACK);
        section(home, intro, 6);

        // recaps go through the Biscuit link from Bag posts (2.32.13: the separate recap link box is gone)
        JLabel via = Pixel.note("Recaps go through your Biscuit link (Settings > Bag posts). No link yet? Type /pup link in Discord.");
        via.setForeground(Theme.BLACK);
        section(home, via, 8);

        String[] modes = {"off", "daily", "weekly", "both"};
        int sel = Math.max(0, java.util.Arrays.asList(modes).indexOf(Recap.mode(settings)));
        JPanel modeRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        modeRow.setOpaque(false);
        modeRow.add(Pixel.label("Post  "));
        modeRow.add(new LogTabs.Segments(new String[]{"Off", "Daily", "Weekly", "Daily and weekly"}, sel, i -> {
            settings.setProperty("recap.mode", modes[i]);
            settings.remove("recap.last.daily");
            settings.remove("recap.last.weekly");
            saveSettings();
            log(i == 0 ? "*curls up* no more recaps." : "*wags* recaps on! The first one goes out at the next time it's due.");
        }));
        section(home, modeRow, 8);

        JPanel timeRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        timeRow.setOpaque(false);
        String[] days = {"Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"};
        JComboBox<String> day = new JComboBox<>(days);
        day.setSelectedIndex(Recap.day(settings) - 1);
        String[] hours = new String[24];
        for (int h = 0; h < 24; h++) hours[h] = (h % 12 == 0 ? 12 : h % 12) + (h < 12 ? " am" : " pm");
        JComboBox<String> hour = new JComboBox<>(hours);
        hour.setSelectedIndex(Recap.hour(settings));
        for (JComboBox<String> c : java.util.Arrays.asList(day, hour)) {
            c.setFont(Cute.font(Font.PLAIN, 13));
            c.addActionListener(e -> {
                settings.setProperty("recap.day", String.valueOf(day.getSelectedIndex() + 1));
                settings.setProperty("recap.hour", String.valueOf(hour.getSelectedIndex()));
                settings.remove("recap.last.daily");
                settings.remove("recap.last.weekly");
                saveSettings();
            });
        }
        timeRow.add(Pixel.label("Weekly on  "));
        timeRow.add(day);
        timeRow.add(Pixel.label("  at  "));
        timeRow.add(hour);
        timeRow.add(Pixel.label("   (daily: same time)"));
        section(home, timeRow, 8);

        // which bags go in the recap (counted and pictured)
        JPanel bagRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        bagRow.setOpaque(false);
        section(home, Pixel.label("Bags in recap"), 8);
        java.util.Set<BagType> recapBags = Recap.bagFilter(settings);
        for (BagType c : Recap.COLOURS) {
            String label = c == BagType.EGG ? "Egg" : c.displayName;
            Pixel.Check box = new Pixel.Check(label, recapBags.contains(c));
            box.addActionListener(e -> {
                java.util.Set<BagType> now = Recap.bagFilter(settings);
                if (box.isSelected()) now.add(c);
                else now.remove(c);
                Recap.setBagFilter(settings, now);
                saveSettings();
            });
            bagRow.add(box);
            bagRow.add(Box.createHorizontalStrut(4));
        }
        section(home, bagRow, 4);

        JPanel nowRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        nowRow.setOpaque(false);
        for (Recap.Period per : Recap.Period.values()) {
            Pixel.Button b = new Pixel.Button("Post " + per.label.toLowerCase(java.util.Locale.ROOT) + " recap now", false);
            b.addActionListener(e -> {
                String u = recapLink();
                if (!Recap.isValidUrl(u)) {
                    log("*tilts head* recaps need your Biscuit link: type /pup link in Discord and paste it in Settings > Bag posts.");
                    return;
                }
                for (Account a : accounts) a.me.checkpointPlay();
                int n = Recap.postNow(per, settings, (json, files, what) -> webhook.sendJson(u, json, files, what));
                log(n == 0 ? "*sniffs around* nothing to recap for the last " + (per == Recap.Period.DAILY ? "day" : "week") + " yet."
                        : "*runs off to Discord* sending the " + per.label.toLowerCase(java.util.Locale.ROOT) + " recap" + (n > 1 ? "s (" + n + " accounts)" : "") + "~");
            });
            nowRow.add(b);
            nowRow.add(Box.createHorizontalStrut(8));
        }
        section(home, nowRow, 10);

        // friends leaderboard (through the same bot as the recaps)
        Pixel.Check join = new Pixel.Check("Join the friends leaderboard", Boolean.parseBoolean(settings.getProperty("leaderboard.join", "true")));
        join.addActionListener(e -> {
            String u = botLink();
            if (join.isSelected() && !Recap.isBotUrl(u)) {
                // stays ticked: it starts sending once there's a Biscuit link
                settings.setProperty("leaderboard.join", "true");
                saveSettings();
                log("*tilts head* the friends leaderboard will start once there's a Biscuit link: type /pup link in Discord and paste it in Settings > Bag posts.");
                return;
            }
            settings.setProperty("leaderboard.join", String.valueOf(join.isSelected()));
            saveSettings();
            if (join.isSelected()) {
                log("*bounces* joined the friends leaderboard! Your in-game name and totals go to the bot every few minutes.");
                new Thread(() -> sendLeaderboard(true), "leaderboard").start();
            } else {
                log("*boop* left the friends leaderboard. (Your last totals stay on the board until the week ends.)");
            }
        });
        section(home, join, 12);
        JLabel joinNote = Pixel.note("Uses your Biscuit link. Shares your in-game name and totals with Biscuit.");
        joinNote.setForeground(Theme.BLACK);
        section(home, joinNote, 2);
    }

    /** The Badges section of the Webhooks tab: its own webhook (or the bag one), on/off, and a test post. */
    private void buildBadgeHook(JPanel hooks) {
        section(hooks, new Pixel.Heading("badges", 2), 26);
        JLabel intro = Pixel.note("New badges are posted here. Leave it empty to post them to the bag webhook.");
        intro.setForeground(Theme.BLACK);
        section(hooks, intro, 6);
        JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        row.setOpaque(false);
        JTextField field = Pixel.field(settings.getProperty("badges.url", ""), 24, "https://discord.com/api/webhooks/...");
        Pixel.Button save = new Pixel.Button("Save", false);
        save.addActionListener(e -> {
            String u = field.getText().trim();
            if (!u.isEmpty() && !DiscordWebhook.isValidUrl(u)) {
                log("*tilts head* that doesn't look like a Discord webhook URL (https://discord.com/api/webhooks/...).");
                return;
            }
            settings.setProperty("badges.url", u);
            saveSettings();
            log(u.isEmpty() ? "*boop* badge webhook cleared: badges go to the bag webhook." : "*boop* badge webhook saved!");
        });
        Pixel.Button test = new Pixel.Button("Send test post", false);
        test.addActionListener(e -> {
            String u = field.getText().trim();
            if (!u.isEmpty() && !DiscordWebhook.isValidUrl(u)) {
                log("*tilts head* that doesn't look like a Discord webhook URL (https://discord.com/api/webhooks/...).");
                return;
            }
            settings.setProperty("badges.url", u);
            saveSettings();
            String url = badgeUrl();
            if (!DiscordWebhook.isValidUrl(url)) {
                log("*tilts head* paste a badge webhook (or a bag webhook) first.");
                return;
            }
            log("*runs off to Discord with a test badge*");
            String who = selected != null && selected.key() != null ? History.titledNameOf(selected.key()) : "";
            postBadge(url, Badges.ALL.get(0), who, true);
        });
        row.add(Pixel.label("Badge webhook URL  "));
        row.add(field);
        section(hooks, row, 10);
        JPanel buttons = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        buttons.setOpaque(false);
        buttons.add(save);
        buttons.add(Box.createHorizontalStrut(8));
        buttons.add(test);
        section(hooks, buttons, 8);
        Pixel.Check post = new Pixel.Check("Post new badges to Discord", BadgesPage.posting.getAsBoolean());
        post.addActionListener(e -> BadgesPage.setPosting.accept(post.isSelected()));
        section(hooks, post, 8);
    }

    /** The Guild deaths section: post guildmates who die near you, live, and where to. */
    private void buildGuildDeathHook(JPanel hooks) {
        section(hooks, new Pixel.Heading("guild deaths", 2), 26);
        JLabel intro = Pixel.note("When someone in your guild dies (the game's gravestone message at the top left), it's posted straight away "
                + "with what killed them, and their class, fame and gear when they were near you. Leave the URL empty to post to the bag webhook "
                + "(with a Biscuit link, Biscuit posts them in its death channel). Your own deaths can be posted too.");
        intro.setForeground(Theme.BLACK);
        section(hooks, intro, 6);
        JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        row.setOpaque(false);
        JTextField field = Pixel.field(settings.getProperty("deaths.url", ""), 24, "https://discord.com/api/webhooks/...");
        Pixel.Button save = new Pixel.Button("Save", false);
        save.addActionListener(e -> {
            String u = field.getText().trim();
            if (!u.isEmpty() && !DiscordWebhook.isValidUrl(u)) {
                log("*tilts head* that doesn't look like a Discord webhook URL (https://discord.com/api/webhooks/...).");
                return;
            }
            settings.setProperty("deaths.url", u);
            saveSettings();
            log(u.isEmpty() ? "*boop* guild death webhook cleared: deaths go to the bag webhook." : "*boop* guild death webhook saved!");
        });
        Pixel.Button test = new Pixel.Button("Send test post", false);
        test.addActionListener(e -> {
            String u = field.getText().trim();
            if (!u.isEmpty() && !DiscordWebhook.isValidUrl(u)) {
                log("*tilts head* that doesn't look like a Discord webhook URL (https://discord.com/api/webhooks/...).");
                return;
            }
            settings.setProperty("deaths.url", u);
            saveSettings();
            if (!DiscordWebhook.isValidUrl(deathUrl())) {
                log("*tilts head* paste a guild death webhook (or a bag webhook) first.");
                return;
            }
            log("*runs off to Discord with a test death*");
            // your own character's look, if you're in game, so you can see your skin and dyes on the card
            MeTracker.Thing me = selected == null ? null : selected.me.character();
            int[] look = lookOf(me);
            postDeath(deathUrl(), "", "Test Pup", me != null && me.objectType > 0 ? me.objectType : 782, look, 20, 1677, 2695, "MV Pattern Helper 3", "3/8", "MV Pattern Helper 3 120, 95  \u00b7  something unseen 30  \u00b7  MV Pattern Helper 3 210", new int[]{3075, 5356, 3122, 2978},
                    new String[]{"AAIE_____w==", "", "AAIE_____w==", "AAIE__8="}, true); // a Wizard in Staff of Extreme Prejudice, Wandering Souls, Mad Scientist robe, Ring of the Pyramid
        });
        row.add(Pixel.label("Guild death webhook URL  "));
        row.add(field);
        section(hooks, row, 10);
        JPanel buttons = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        buttons.setOpaque(false);
        buttons.add(save);
        buttons.add(Box.createHorizontalStrut(8));
        buttons.add(test);
        section(hooks, buttons, 8);
        // 2.30.46: both start ticked, also for people who had them off before (once; unticking afterwards sticks)
        if (settings.getProperty("deaths.defaults46") == null) {
            settings.setProperty("deaths.defaults46", "1");
            settings.setProperty("deaths.on", "true");
            settings.setProperty("deaths.mine", "true");
            saveSettings();
        }
        Pixel.Check post = new Pixel.Check("Post guildmates' deaths", Boolean.parseBoolean(settings.getProperty("deaths.on", "true")));
        post.addActionListener(e -> {
            settings.setProperty("deaths.on", String.valueOf(post.isSelected()));
            saveSettings();
        });
        section(hooks, post, 8);
        Pixel.Check mine = new Pixel.Check("Post my own deaths (with what killed me)", Boolean.parseBoolean(settings.getProperty("deaths.mine", "true")));
        mine.addActionListener(e -> {
            settings.setProperty("deaths.mine", String.valueOf(mine.isSelected()));
            saveSettings();
        });
        section(hooks, mine, 8);
        Pixel.Check online = new Pixel.Check("Tell my guild's Biscuit when I'm online (for /online)",
                Boolean.parseBoolean(settings.getProperty("online.on", "true")));
        online.addActionListener(e -> {
            settings.setProperty("online.on", String.valueOf(online.isSelected()));
            saveSettings();
            if (!online.isSelected()) new Thread(this::sendOffline, "online").start();
        });
        section(hooks, online, 8);
        JLabel onlineNote = Pixel.note("Needs a Biscuit link. Shares your name, class, where you are and guildmates near you.");
        onlineNote.setForeground(Theme.BLACK);
        section(hooks, onlineNote, 2);
    }

    /**
     * The Biscuit link to tell who's on (deaths, bags, badges or the UPE box, whichever is a Biscuit link), or null. The
     * UPE box counts too (2.34.18): someone whose only link is there posts UPE runs through Biscuit, and the UPE
     * leaderboard's "What they're wearing" needs their gear from this report.
     */
    private String onlineUrl() {
        // Use the same link selection as bag posts and the other Biscuit features. Keeping a
        // separate order here can select a stale deaths link and make online reports return 401.
        return GuildOnline.urlFor(BiscuitLinks.biscuitLinkIn(settings));
    }

    /** Sends Biscuit the game's pictures of items femcore.gay is missing (ItemPictures). */
    private void shareItemPictures() {
        for (String u : new String[]{settings.getProperty("webhook.url", ""), settings.getProperty("deaths.url", ""), settings.getProperty("badges.url", ""),
                settings.getProperty("contest.webhook", "")}) {
            if (ItemPictures.baseAndCode(u) != null) {
                ItemPictures.share(u, this::log);
                return;
            }
        }
    }

    /** Names this pup said were online (account -> name), so it can say when they stop. */
    private final java.util.Map<Account, String> onlineSaid = new java.util.concurrent.ConcurrentHashMap<>();

    /** The last online report's HTTP status (0: none yet, -1: couldn't reach Biscuit) and when, for the Connection check. */
    private volatile int onlineLast;
    private volatile long onlineLastAt;

    /** About once a minute: tells Biscuit who's playing on each account, and who's stopped. */
    private void sendOnline() {
        if (!Boolean.parseBoolean(settings.getProperty("online.on", "true"))) return;
        String url = onlineUrl();
        if (url == null) return;
        for (Account a : accounts) {
            String report = GuildOnline.report(a);
            String said = onlineSaid.get(a);
            if (report != null) {
                int answer = GuildOnline.send(url, report);
                GuildOnline.lookAccepted(answer / 100 == 2);   // its pictures count as sent only if Biscuit took it
                onlineLast = answer;
                onlineLastAt = System.currentTimeMillis();
                if (answer / 100 == 2) onlineSaid.put(a, a.me.myName());
                if (said != null && !said.equalsIgnoreCase(a.me.myName())) GuildOnline.send(url, GuildOnline.offline(said));
            } else if (said != null) {
                GuildOnline.send(url, GuildOnline.offline(said));
                onlineSaid.remove(a);
            }
        }
    }

    /** Says everyone's gone (when the box is unticked or the pup closes). */
    private void sendOffline() {
        String url = onlineUrl();
        if (url != null) for (String name : onlineSaid.values()) GuildOnline.send(url, GuildOnline.offline(name));
        onlineSaid.clear();
    }

    /** Where guild deaths go: their own webhook, or the bag one. */
    private String deathUrl() {
        return postUrl(settings.getProperty("deaths.url", ""), "deaths");
    }

    /** A guildmate died near you: the diary, and a live post. */
    /** Deaths already posted from this pup (name -> when), so the notice and the gravestone don't both post. */
    private final java.util.Map<String, Long> deathsPosted = new java.util.HashMap<>();

    /** True the first time this death is seen (in the last few minutes). */
    private boolean firstDeath(String name) {
        synchronized (deathsPosted) {
            long now = System.currentTimeMillis();
            deathsPosted.values().removeIf(t -> now - t > 90_000); // the same person can die again soon after, on a new character
            return deathsPosted.putIfAbsent(name.toLowerCase(java.util.Locale.ROOT), now) == null;
        }
    }

    /** The game's death notice: the main way guild deaths are found (it comes from anywhere, with the killer). */
    private void onDeathNotice(Account a, DeathNotice n) {
        lastNoticeAt = System.currentTimeMillis();
        MeTracker.Thing t = a.players.find(n.name);
        // in view: if they're not in your guild, it's not a guild death
        String mine = a.me.myGuild();
        if (t != null && !mine.isEmpty() && !mine.equalsIgnoreCase(t.s(packets.data.enums.StatType.GUILD_NAME_STAT).trim())) return;
        if (!firstDeath(n.name)) return;
        String cls = t == null ? "" : AboutMe.objectName(t.objectType, "");
        int fame = t == null ? -1 : t.i(packets.data.enums.StatType.CURR_FAME_STAT, -1);
        String map = t == null ? "" : a.visitMap();
        String where = map == null || map.isEmpty() ? "" : RunLog.label(map);
        log("*howls softly* " + n.name + (cls.isEmpty() ? "" : " (" + cls + ")") + " from your guild died" + (n.level > 0 ? " at level " + n.level : "")
                + (n.killer.isEmpty() ? "" : ", killed by " + n.killer) + (where.isEmpty() ? "" : " in " + where) + ".");
        if (!Boolean.parseBoolean(settings.getProperty("deaths.on", "true"))) return;
        String url = deathUrl();
        if (!DiscordWebhook.isValidUrl(url)) return;
        int[] gear = {-1, -1, -1, -1};
        String[] data = null;
        if (t != null) {
            gear = gearOf(t);
            String raw = t.s(packets.data.enums.StatType.UNIQUE_DATA_STRING);
            if (!raw.isEmpty()) data = raw.split(",", -1);
        }
        int level = n.level > 0 ? n.level : t == null ? -1 : t.i(packets.data.enums.StatType.LEVEL_STAT, -1);
        postDeath(url, "", n.name, t == null ? -1 : t.objectType, lookOf(t), level, fame, -1, n.killer, "", "", gear, data, false);
    }

    private static int[] gearOf(MeTracker.Thing t) {
        packets.data.enums.StatType[] slots = {packets.data.enums.StatType.INVENTORY_0_STAT, packets.data.enums.StatType.INVENTORY_1_STAT, packets.data.enums.StatType.INVENTORY_2_STAT, packets.data.enums.StatType.INVENTORY_3_STAT};
        int[] gear = new int[4];
        for (int k = 0; k < 4; k++) gear[k] = t.i(slots[k], -1);
        return gear;
    }

    /** When the game's last death notice came (anyone's). */
    private volatile long lastNoticeAt;

    /** A gravestone where a guildmate stood: only used if the game's notice doesn't come (it usually comes first). */
    private void onGuildDeath(Account a, PlayersTracker.Gone g, String map) {
        // give the notice a few seconds: it has the killer
        javax.swing.Timer later = new javax.swing.Timer(5000, e -> {
            // 2.34.55: the game told us about a death just now (someone else's, or this one's would have been posted
            // already): the gravestone is that death's, and this guildmate only left at the same moment
            boolean posted;
            synchronized (deathsPosted) {
                posted = deathsPosted.containsKey(g.name.toLowerCase(java.util.Locale.ROOT));
            }
            if (posted) return; // the game's notice already posted it
            if (Math.abs(lastNoticeAt - g.at) < 15_000) {
                log("*sniffs* " + g.name + " vanished next to a gravestone, but the game says it was someone else's: not posting it.");
                return;
            }
            if (firstDeath(g.name)) guildDeathFromGrave(a, g, map);
        });
        later.setRepeats(false);
        later.start();
    }

    private void guildDeathFromGrave(Account a, PlayersTracker.Gone g, String map) {
        MeTracker.Thing t = g.thing;
        String cls = AboutMe.objectName(t.objectType, "");
        int level = t.i(packets.data.enums.StatType.LEVEL_STAT, -1), fame = t.i(packets.data.enums.StatType.CURR_FAME_STAT, -1);
        String where = map.isEmpty() ? "" : RunLog.label(map);
        log("*howls softly* " + g.name + (cls.isEmpty() ? "" : " (" + cls + ")") + " from your guild died" + (where.isEmpty() ? "" : " in " + where) + ".");
        if (!Boolean.parseBoolean(settings.getProperty("deaths.on", "true"))) return;
        String url = deathUrl();
        if (!DiscordWebhook.isValidUrl(url)) return;
        int[] gear = new int[4];
        packets.data.enums.StatType[] slots = {packets.data.enums.StatType.INVENTORY_0_STAT, packets.data.enums.StatType.INVENTORY_1_STAT, packets.data.enums.StatType.INVENTORY_2_STAT, packets.data.enums.StatType.INVENTORY_3_STAT};
        for (int k = 0; k < 4; k++) gear[k] = t.i(slots[k], -1);
        String[] data = null;
        String raw = t.s(packets.data.enums.StatType.UNIQUE_DATA_STRING);
        if (!raw.isEmpty()) data = raw.split(",", -1);
        postDeath(url, "", g.name, t.objectType, lookOf(t), level, fame, -1, "", "", "", gear, data, false);
    }

    /** One of your own characters died: posted with what killed it and the fame it got. */
    private void onMyDeath(Account a, DeathLog.Death d, String gearData) {
        if (!Boolean.parseBoolean(settings.getProperty("deaths.mine", "true"))) return;
        String url = deathUrl();
        if (!DiscordWebhook.isValidUrl(url)) return;
        int[] gear = new int[4];
        for (int k = 0; k < 4; k++) gear[k] = d.gear != null && k < d.gear.length ? d.gear[k] : -1;
        String[] data = gearData == null || gearData.isEmpty() ? null : gearData.split(",", -1);
        String name = d.name == null || d.name.isEmpty() ? a.me.myName() : d.name;
        int[] max = ClassMax.of(d.classType);
        String stats = "";
        if (max != null && d.stats != null && d.stats.length == 8 && d.stats[0] >= 0) {
            int maxed = 0;
            for (int k = 0; k < 8; k++) if (max[k] > 0 && d.stats[k] >= max[k]) maxed++;
            stats = maxed + "/8";
        }
        // what they died wearing, so Biscuit's /upe leaderboard can show it for the run that just ended
        String gearQuery = BiscuitLinks.deathGear(url, name, d.charId, d.classType, gear);
        postDeath(url, gearQuery, name.isEmpty() ? "Your character" : name, d.classType, new int[]{d.skin, d.tex1, d.tex2}, d.level, d.baseFame, d.totalFame, d.killedBy, stats,
                d.lastHits == null ? "" : d.lastHits, gear, data, false);
    }

    /** Biscuit's comfort notes (the same ones its graveyard posts use when its AI line isn't available). */
    private static final String[] COMFORT = {"*puts head on your lap* It's okay... you'll get 'em next time \uD83E\uDD7A",
            "*lies down next to you and sighs* \uD83D\uDC3E", "*brings you your favourite toy* \uD83E\uDDF8 Feel better?",
            "*gentle boop* You did your best \uD83D\uDC3D", "*curls up against you and stays very still* \uD83D\uDC9B",
            "*sits beside you quietly* I'm here \uD83D\uDC15", "*tiny whine* ...pats? \uD83D\uDC3E",
            "*licks your hand* Rest in pieces, little hero... \uD83E\uDD79", "*wags tail very gently* Next run will be better!! \uD83D\uDCAA",
            "*pushes a stick toward you* Wanna play something else? \uD83C\uDF33"};
    private static final String[] COMFORT_BIG = {"*sits very still and salutes* That was a REALLY good run... \uD83E\uDD79",
            "*howls softly* Awoooo... what a legend \uD83D\uDC3A", "*puts a flower on the grave* \uD83C\uDF3C What a run...",
            "*lowers head respectfully* So much fame... \uD83E\uDD7A\uD83D\uDC9B"};

    /** A death post laid out like Biscuit's graveyard posts: the text, then the character and its gear on a card. */
    private void postDeath(String url, String name, int classType, int level, int baseFame, int totalFame, String killer, String stats,
                           String lastHits, int[] gear, String[] data, boolean test) {
        postDeath(url, "", name, classType, new int[3], level, baseFame, totalFame, killer, stats, lastHits, gear, data, test);
    }

    /** The skin (0 = none) and dyes a player in view is wearing, as {skin, tex1, tex2}. */
    private static int[] lookOf(MeTracker.Thing t) {
        if (t == null) return new int[3];
        int sk = t.i(packets.data.enums.StatType.SKIN_ID, -1);
        return new int[]{sk > 0 && sk != t.objectType ? sk : 0, t.i(packets.data.enums.StatType.TEX1_STAT, 0), t.i(packets.data.enums.StatType.TEX2_STAT, 0)};
    }

    private void postDeath(String url, String gearQuery, String name, int classType, int[] look, int level, int baseFame, int totalFame, String killer, String stats,
                           String lastHits, int[] gear, String[] data, boolean test) {
        java.util.List<ItemInfo> items = new java.util.ArrayList<>();
        for (int k = 0; k < gear.length; k++) {
            if (gear[k] <= 0) continue;
            java.util.List<Integer> slots = Enchant.slots(data != null && k < data.length ? data[k] : null);
            Enchant en = slots != null && !slots.isEmpty() && slots.size() <= 4 ? Enchant.values()[slots.size()] : Enchant.NONE;
            items.add(ItemInfo.of(gear[k]).withEnchant(en));
        }
        StringBuilder c = new StringBuilder();
        if (test) c.append("-# A test post: deaths will look like this.\n");
        c.append("**Oh no!!** **").append(name).append("** died <t:").append(System.currentTimeMillis() / 1000).append(":R>");
        if (killer != null && !killer.isEmpty()) c.append("\n**Killed** by: ").append(killer);
        if (baseFame >= 0 || totalFame > 0) {
            c.append("\n");
            if (baseFame >= 0) c.append("**Base Fame**: ").append(baseFame);
            if (totalFame > 0) c.append(baseFame >= 0 ? " " : "").append("**Total Fame**: ").append(totalFame);
        }
        if (stats != null && !stats.isEmpty()) c.append("\n**Stats**: ").append(stats);
        // no "Last hits" line any more (December 2026): they stay in your own Graveyard (Me > Characters)
        String[] lines = totalFame >= 5000 ? COMFORT_BIG : COMFORT;
        c.append("\n-# ").append(lines[new java.util.Random().nextInt(lines.length)]);
        byte[] pic = LootImage.deathPng(classType, look[0], look[1], look[2], level, items); // the character as they looked (skin and dyes), then their gear
        String json = "{\"username\":" + DiscordWebhook.str(DiscordWebhook.username()) + ",\"allowed_mentions\":{\"parse\":[]},\"content\":" + DiscordWebhook.str(c.toString())
                + (pic != null ? ",\"attachments\":[{\"id\":0,\"filename\":\"death.png\"}]" : "") + "}";
        // several pups can see the same death: Biscuit posts it once
        // and keeps the details for /graveyard (what killed them, fame, class)
        String target = !DiscordWebhook.isBiscuitLink(url) ? url : url + "&key=" + urlEncode(name.toLowerCase(java.util.Locale.ROOT))
                + "&name=" + urlEncode(name) + (killer == null || killer.isEmpty() ? "" : "&killer=" + urlEncode(killer))
                + (baseFame >= 0 ? "&fame=" + baseFame : "") + (totalFame > 0 ? "&total=" + totalFame : "")
                + (classType > 0 ? "&cls=" + urlEncode(AboutMe.objectName(classType, "")) : "") + (level > 0 ? "&lvl=" + level : "")
                + (test ? "&test=1" : "") + (gearQuery == null ? "" : gearQuery);
        webhook.sendJson(target, json, pic != null ? java.util.Collections.singletonMap("death.png", pic) : java.util.Collections.emptyMap(), "death");
    }

    private static String urlEncode(String s) {
        try {
            return java.net.URLEncoder.encode(s, "UTF-8");
        } catch (Exception e) {
            return s;
        }
    }

    /** Where badges go: their own webhook, or the bag one. */
    private String badgeUrl() {
        return postUrl(settings.getProperty("badges.url", ""), "badges");
    }

    private void postBadge(String url, Badges.Badge b, String who, boolean test) {
        byte[] medal = BadgesPage.medalPng(b);
        String json = "{\"username\":" + DiscordWebhook.str(DiscordWebhook.username()) + ",\"allowed_mentions\":{\"parse\":[]},\"embeds\":[{\"title\":"
                + DiscordWebhook.str("\uD83C\uDFC5 Badge unlocked: " + b.name + (test ? " (test)" : ""))
                + ",\"description\":" + DiscordWebhook.str((test ? "A test post: new badges will look like this.\n" : "") + b.desc
                + (Wardrobe.unlockedBy(b.id) != null ? "\nUnlocks the pup's " + Wardrobe.unlockedBy(b.id) + "!" : "")
                + (AppIcon.unlockedBy(b.id) != null ? "\nUnlocks " + AppIcon.unlockedBy(b.id) + "!" : "")
                + (who.isEmpty() ? "" : "\n*good pup, " + who + "!* \uD83D\uDC3E"))
                + ",\"color\":" + (b.tier.color.getRGB() & 0xFFFFFF)
                + (medal != null ? ",\"thumbnail\":{\"url\":\"attachment://medal.png\"}" : "") + "}]}";
        webhook.sendJson(url, json, medal != null ? java.util.Collections.singletonMap("medal.png", medal) : java.util.Collections.emptyMap(), "badge");
    }

    /** Several badges in one post: the best one's medal, and the list. */
    private void postBadges(String url, java.util.List<Badges.Badge> list, String who) {
        Badges.Badge best = list.get(0);
        for (Badges.Badge b : list) if (b.tier.ordinal() > best.tier.ordinal()) best = b;
        StringBuilder d = new StringBuilder();
        int n = 0;
        for (Badges.Badge b : list) {
            if (n++ == 15) {
                d.append("...and ").append(list.size() - 15).append(" more\n");
                break;
            }
            d.append("\uD83C\uDFC5 **").append(b.name).append("**: ").append(b.desc);
            if (Wardrobe.unlockedBy(b.id) != null) d.append(" (unlocks the pup's ").append(Wardrobe.unlockedBy(b.id)).append("!)");
            if (AppIcon.unlockedBy(b.id) != null) d.append(" (unlocks ").append(AppIcon.unlockedBy(b.id)).append("!)");
            d.append("\n");
        }
        if (!who.isEmpty()) d.append("*good pup, ").append(who).append("!* \uD83D\uDC3E");
        byte[] medal = BadgesPage.medalPng(best);
        String json = "{\"username\":" + DiscordWebhook.str(DiscordWebhook.username()) + ",\"allowed_mentions\":{\"parse\":[]},\"embeds\":[{\"title\":"
                + DiscordWebhook.str("\uD83C\uDFC5 " + list.size() + " badges unlocked!")
                + ",\"description\":" + DiscordWebhook.str(d.toString())
                + ",\"color\":" + (best.tier.color.getRGB() & 0xFFFFFF)
                + (medal != null ? ",\"thumbnail\":{\"url\":\"attachment://medal.png\"}" : "") + "}]}";
        webhook.sendJson(url, json, medal != null ? java.util.Collections.singletonMap("medal.png", medal) : java.util.Collections.emptyMap(), "badge");
    }

    /** Unlocks any badges this account has just earned: a note in the log, a Discord post, and the Badges tab redrawn. */
    private void checkBadges(Account a) {
        String key = a.key();
        if (key == null) return;
        java.util.List<Badges.Badge> fresh;
        try {
            fresh = Badges.check(key, a::isMine);
        } catch (Throwable e) {
            e.printStackTrace();
            return;
        }
        if (fresh.isEmpty()) return;
        String who = History.titledNameOf(key);
        String url = badgeUrl();
        // lots at once (a first run somewhere often unlocks a few): one Discord post for the lot instead of a flood
        boolean together = fresh.size() > 3;
        for (Badges.Badge b : fresh) {
            log((accounts.size() > 1 ? a.prefix() : "") + "*happy howl* badge unlocked: " + b.name + "! (" + b.desc + ")");
            String gift = Wardrobe.unlockedBy(b.id);
            if (gift != null) log("*spins around* new in the Wardrobe (Me tab): the " + gift + "!");
            String icon = AppIcon.unlockedBy(b.id);
            if (icon != null) log("*sparkly eyes* unlocked " + icon + " (Home, under App icon)!");
            if (!together && BadgesPage.posting.getAsBoolean() && DiscordWebhook.isValidUrl(url)) postBadge(url, b, who, false);
        }
        if (together && BadgesPage.posting.getAsBoolean() && DiscordWebhook.isValidUrl(url)) postBadges(url, fresh, who);
        SwingUtilities.invokeLater(() -> {
            if (header != null) header.celebrate();
            if (a.badgesPage != null) a.badgesPage.changed();
        });
    }

    /** Settings > Accounts: move old data into the account you're playing (when the game gives it a new ID). */
    private void buildAccountMerge(JPanel page) {
        section(page, new Pixel.Heading("accounts", 2), 26);
        JLabel intro = Pixel.note("<html><div style='width:560px'>Badges, bags or stats gone after a name change or a fresh start? The pup keeps everything "
                + "under the game's account ID, and sometimes it starts seeing your account under a new one. This finds the old data "
                + "and moves it into the account you're playing now (a backup is made first).</div></html>");
        section(page, intro, 6);
        Pixel.Button find = new Pixel.Button("Find missing badges and data...", false);
        find.addActionListener(e -> mergeAccounts());
        JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        row.setOpaque(false);
        row.add(find);
        section(page, row, 10);
        // every account the pup has seen on this computer, each with a Forget button
        section(page, Pixel.label("Accounts the pup has seen"), 18);
        JLabel seenNote = Pixel.note("<html>Forget takes an account's name and its saved characters off the pup (Vault, Characters, recaps). "
                + "Its old bags and runs stay. If that account plays here again, the pup notices it again.</html>");
        section(page, seenNote, 4);
        accountList = new JPanel();
        accountList.setOpaque(false);
        accountList.setLayout(new BoxLayout(accountList, BoxLayout.Y_AXIS));
        accountList.setAlignmentX(Component.LEFT_ALIGNMENT);
        page.add(Box.createVerticalStrut(8));
        page.add(accountList);
        fillAccountList();
    }

    private JPanel accountList;

    /** The accounts on Settings > Accounts: name, how many characters are saved, and Forget. */
    private void fillAccountList() {
        if (accountList == null) return;
        accountList.removeAll();
        java.util.Map<String, String> names = History.allNames();
        java.util.Map<String, Integer> chars = new java.util.LinkedHashMap<>();
        for (CharacterBags.Char c : CharacterBags.all()) if (!c.account.isEmpty()) chars.merge(c.account, 1, Integer::sum);
        java.util.Set<String> all = new java.util.LinkedHashSet<>(names.keySet());
        all.addAll(chars.keySet());
        java.util.Set<String> playing = new java.util.HashSet<>();
        for (Account a : accounts) if (a.key() != null) playing.add(a.key());
        if (all.isEmpty()) {
            accountList.add(Pixel.note("None yet."));
        }
        for (String key : all) {
            String name = names.getOrDefault(key, "");
            int n = chars.getOrDefault(key, 0);
            JPanel row = new JPanel(new BorderLayout(12, 0));
            row.setOpaque(false);
            row.setAlignmentX(Component.LEFT_ALIGNMENT);
            row.setBorder(new EmptyBorder(4, 0, 4, 0));
            JLabel who = new JLabel("<html><b>" + (name.isEmpty() ? "No name yet" : name.replace("<", "&lt;")) + "</b>"
                    + (playing.contains(key) ? "  <span style='color:" + Theme.hex(0x2E9E68) + "'>playing now</span>" : "")
                    + "<br><span style='color:" + Theme.hex(0x6E6283) + "'>" + (n == 0 ? "no characters saved" : n + (n == 1 ? " character" : " characters"))
                    + "  ·  #" + Integer.toHexString(key.hashCode()) + "</span></html>");
            who.setFont(Cute.font(Font.PLAIN, 13));
            who.setForeground(Pixel.INK);
            row.add(who, BorderLayout.CENTER);
            Pixel.Button forget = new Pixel.Button("Forget", false);
            forget.setEnabled(!playing.contains(key));
            forget.setToolTipText(playing.contains(key) ? "You're playing on this account right now" : "Take this account off the pup");
            forget.addActionListener(e -> forgetAccount(key, name, n));
            JPanel b = new JPanel(new FlowLayout(FlowLayout.RIGHT, 0, 0));
            b.setOpaque(false);
            b.add(forget);
            row.add(b, BorderLayout.EAST);
            row.setMaximumSize(new Dimension(Integer.MAX_VALUE, row.getPreferredSize().height));
            accountList.add(row);
        }
        accountList.revalidate();
        accountList.repaint();
    }

    private void forgetAccount(String key, String name, int chars) {
        String who = name.isEmpty() ? "this account (#" + Integer.toHexString(key.hashCode()) + ")" : name;
        int ok = CuteDialog.showConfirmDialog(frame, "Forget " + who + "?\n\nIts name" + (chars > 0 ? " and " + chars + (chars == 1 ? " saved character" : " saved characters") : "")
                        + " come off the pup. Its old bags and runs stay.\nIf it plays on this computer again, the pup will notice it again.",
                "Forget an account", JOptionPane.OK_CANCEL_OPTION, JOptionPane.QUESTION_MESSAGE);
        if (ok != JOptionPane.OK_OPTION) return;
        History.forgetName(key);
        int gone = CharacterBags.forgetAccount(key);
        log("*nods* forgot " + who + (gone > 0 ? " and " + gone + (gone == 1 ? " character" : " characters") : "") + ".");
        fillAccountList();
        for (Account a : accounts) {
            if (a.charactersPage != null) a.charactersPage.changed();
            if (a.treasuryPage != null) a.treasuryPage.changed();
        }
    }

    private void mergeAccounts() {
        // the account you're playing, or else the one the pup saw most recently (no need to be in game)
        String now = selected == null ? null : selected.key();
        for (Account a : accounts) if (now == null && a.key() != null) now = a.key();
        java.util.List<AccountMerge.Found> all = AccountMerge.accounts();
        if (now != null) {
            boolean listed = false;
            for (AccountMerge.Found f : all) if (f.key.equals(now)) listed = true;
            if (!listed) {
                AccountMerge.Found f = new AccountMerge.Found(now);
                f.name = selected != null ? selected.label() : "";
                all.add(0, f);
            }
        }
        if (all.size() < 2) {
            CuteDialog.showMessageDialog(frame, all.isEmpty() ? "The pup hasn't saved any account data yet."
                            : "There's only one account in the saved data:\n" + all.get(0).label()
                            + "\n\nIf the badges are under a new ID, play for a minute with the pup watching (so it sees the new one), then try again.",
                    "Accounts", JOptionPane.INFORMATION_MESSAGE);
            return;
        }
        String[] labels = new String[all.size()];
        int into = 0, from = -1;
        for (int i = 0; i < labels.length; i++) {
            AccountMerge.Found f = all.get(i);
            labels[i] = f.label() + (f.key.equals(now) ? "  [playing now]" : "") + "  #" + Integer.toHexString(f.key.hashCode());
            if (f.key.equals(now)) into = i;
        }
        if (selected == null || selected.key() == null) { // not in game: the new account is the one with the fewest badges
            for (int i = 0; i < all.size(); i++) if (all.get(i).badges < all.get(into).badges) into = i;
        }
        for (int i = 0; i < all.size(); i++) // the old data: the account with the most badges that isn't the target
            if (i != into && (from < 0 || all.get(i).badges > all.get(from).badges)) from = i;
        JComboBox<String> fromBox = new JComboBox<>(labels), intoBox = new JComboBox<>(labels);
        fromBox.setSelectedIndex(from);
        intoBox.setSelectedIndex(into);
        JPanel box = new JPanel(new GridLayout(0, 1, 0, 6));
        box.add(new JLabel("Move the data from (the old one, with your badges):"));
        box.add(fromBox);
        box.add(new JLabel("Into (the account you play now):"));
        box.add(intoBox);
        box.add(new JLabel("<html><div style='width:460px'>Only do this if both are really yours (the same game account). "
                + "A backup is made first. Afterwards close and reopen the pup.</div></html>"));
        int ok = CuteDialog.showConfirmDialog(frame, box, "Move account data", JOptionPane.OK_CANCEL_OPTION, JOptionPane.PLAIN_MESSAGE);
        if (ok != JOptionPane.OK_OPTION) return;
        AccountMerge.Found f = all.get(fromBox.getSelectedIndex()), to = all.get(intoBox.getSelectedIndex());
        if (f == to) {
            CuteDialog.showMessageDialog(frame, "Pick two different accounts.", "Accounts", JOptionPane.WARNING_MESSAGE);
            return;
        }
        try {
            int n = AccountMerge.move(f.key, to.key, settings);
            saveSettings();
            log("*happy wiggle* moved " + n + " saved lines (" + f.label() + ") into " + to.label() + ". Close and reopen the pup to see them.");
            CuteDialog.showMessageDialog(frame, "Done! Moved " + n + " saved lines.\nClose and reopen the pup to see the badges and stats.", "Accounts", JOptionPane.INFORMATION_MESSAGE);
        } catch (Exception ex) {
            log("*whimper* couldn't move the account data: " + ex.getMessage() + ". Nothing is lost: there's a backup in the backups folder.");
        }
    }


    /** Discord status (Rich Presence): on/off, what it shows, and the application ID. */
    private void buildDiscordStatus(JPanel page) {
        section(page, new Pixel.Heading("discord status", 2), 26);
        JLabel intro = Pixel.note("Shows \"Playing White Bag Puppy\" on your Discord profile with what you're doing. Needs the Discord app open on this PC.");
        intro.setForeground(Theme.BLACK);
        section(page, intro, 6);
        Pixel.Check on = new Pixel.Check("Show my status on Discord", Boolean.parseBoolean(settings.getProperty("presence.on", "false")));
        JLabel state = Pixel.note("");
        JPanel parts = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        parts.setOpaque(false);
        String[][] what = {{"name", "Name"}, {"class", "Class"}, {"fame", "Fame"}, {"place", "Dungeon"}, {"time", "Time there"},
                {"party", "Party"}};
        for (String[] w : what) {
            Pixel.Check c = new Pixel.Check(w[1], !"false".equals(settings.getProperty("presence." + w[0], "true")));
            c.addActionListener(e -> {
                settings.setProperty("presence." + w[0], String.valueOf(c.isSelected()));
                saveSettings();
                DiscordPresence.poke();
            });
            parts.add(c);
            parts.add(Box.createHorizontalStrut(6));
        }
        on.addActionListener(e -> {
            settings.setProperty("presence.on", String.valueOf(on.isSelected()));
            saveSettings();
            DiscordPresence.poke();
            log(on.isSelected() ? "*wags* showing what you're up to on Discord." : "*nods* not showing anything on Discord any more.");
        });
        on.setAlignmentX(Component.LEFT_ALIGNMENT);
        section(page, on, 6);
        section(page, parts, 4);
        // the application ID: built in once there is one, but changeable (Discord shows that application's name)
        JPanel idRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        idRow.setOpaque(false);
        JTextField id = Pixel.field(settings.getProperty("presence.appId", ""), 22,
                DiscordPresence.DEFAULT_APP_ID.isEmpty() ? "Discord application ID" : "Discord application ID (optional)");
        Pixel.Button saveId = new Pixel.Button("Save", false);
        saveId.addActionListener(e -> {
            settings.setProperty("presence.appId", id.getText().replaceAll("[^0-9]", ""));
            id.setText(settings.getProperty("presence.appId"));
            saveSettings();
            DiscordPresence.poke();
        });
        idRow.add(id);
        idRow.add(Box.createHorizontalStrut(8));
        idRow.add(saveId);
        section(page, idRow, 6);
        section(page, state, 4);
        new javax.swing.Timer(2000, e -> state.setText("Status: " + DiscordPresence.status())).start();
        DiscordPresence.onStatus = st -> SwingUtilities.invokeLater(() -> log("*ears up* Discord status: " + st));
        DiscordPresence.start(() -> {
            // the account that's playing right now (the one ticking most recently), else the one you're looking at
            Account a = selected;
            try {
                for (Account x : accounts) if (a == null || x.lastTick > a.lastTick) a = x;
            } catch (Exception ignored) {
            }
            DiscordPresence.Info in = new DiscordPresence.Info();
            if (a == null) return in;
            long quiet = System.currentTimeMillis() - a.lastTick;
            in.inGame = quiet < 30_000 && !a.me.myName().isEmpty();
            in.why = a.lastTick == 0 ? "no game ticks seen yet"
                    : quiet >= 30_000 ? "no game ticks for " + quiet / 1000 + "s" : a.me.myName().isEmpty() ? "no character name yet" : "";
            in.name = a.me.myName();
            int cls = a.me.myClassType();
            in.cls = cls > 0 ? AboutMe.objectName(cls, "") : "";
            in.fame = a.me.fameNow();
            String map = a.visitMap();
            in.map = map == null ? "" : RunLog.label(map);
            in.since = a.visitStart();
            in.partySize = a.players.partySize();
            in.partyMax = a.players.partyMax();
            in.partyName = a.players.partyName();
            return in;
        }, (k, f) -> settings.getProperty(k, f));
    }

    // ---------------------------------------------------------------- the system tray (2.34.0)

    /** True when this run started straight in the tray (Start with Windows, or Start in the tray). */
    private boolean startedInTray;

    private Image trayImage() {
        return AppIcon.at(AppIcon.of(settings.getProperty("app.icon")), 64);
    }

    /** What the tray icon's menu does. */
    private final Tray.Host trayHost = new Tray.Host() {
        @Override public void open() { SwingUtilities.invokeLater(WhiteBagNotifier.this::showWindow); }

        @Override public boolean watching() { return processor != null; }

        @Override public void setWatching(boolean on) {
            SwingUtilities.invokeLater(() -> { if (on) startSniffer(); else stopSniffer(); });
        }

        @Override public boolean muted() { return !Squeak.enabled; }

        @Override public void setMuted(boolean muted) {
            SwingUtilities.invokeLater(() -> {
                Squeak.enabled = !muted;
                if (soundBox != null) soundBox.setSelected(!muted);
                saveSettings();
                log(muted ? "*shh* barks muted (tray menu)." : "*wags* barks are back on.");
            });
        }

        @Override public boolean overlayOn() { return overlay != null && overlay.isOn(); }

        @Override public void setOverlay(boolean on) {
            SwingUtilities.invokeLater(() -> { if (overlay != null) overlay.setOn(on); });
        }

        @Override public int bagsToday() { return bagsToday; }

        @Override public void quit() { SwingUtilities.invokeLater(WhiteBagNotifier.this::quitPup); }
    };

    /** Brings the window back from the tray (or from minimised) to the front. */
    private void showWindow() {
        frame.setVisible(true);
        if ((frame.getExtendedState() & Frame.ICONIFIED) != 0) frame.setExtendedState(frame.getExtendedState() & ~Frame.ICONIFIED);
        frame.toFront();
        // Windows only flashes the taskbar for a window that asks to come forward by itself: on top for a moment
        frame.setAlwaysOnTop(true);
        frame.setAlwaysOnTop(false);
        frame.requestFocus();
    }

    /** The window's close button: to the tray, quit, or ask (Settings > When I close the window). */
    private void closeWindow() {
        String action = settings.getProperty("close.action", "ask");
        if (!Tray.supported()) action = "quit";
        if (action.equals("ask")) {
            JPanel msg = new JPanel();
            msg.setLayout(new BoxLayout(msg, BoxLayout.Y_AXIS));
            msg.setOpaque(false);
            JLabel words = new JLabel("<html><div style='width:330px'>I can keep watching for bags from the system tray, by the clock, "
                    + "and come back when you double-click my icon. Or I can close all the way.</div></html>");
            words.setFont(Cute.font(Font.PLAIN, 13.5f));
            words.setForeground(Pixel.MUTED);
            words.setAlignmentX(Component.LEFT_ALIGNMENT);
            Pixel.Check remember = new Pixel.Check("Remember this (change it any time in Settings)", true);
            remember.setAlignmentX(Component.LEFT_ALIGNMENT);
            msg.add(words);
            msg.add(Box.createVerticalStrut(10));
            msg.add(remember);
            int pick = CuteDialog.showOptionDialog(frame, msg, "Keep sniffing in the tray?", JOptionPane.DEFAULT_OPTION, JOptionPane.QUESTION_MESSAGE, null,
                    new Object[]{"Keep it in the tray", "Quit the pup", "Cancel"}, "Keep it in the tray");
            if (pick != 0 && pick != 1) return; // closed the question or Cancel: stay open
            action = pick == 0 ? "tray" : "quit";
            if (remember.isSelected()) {
                settings.setProperty("close.action", action);
                saveSettings();
                if (closeChoice != null) closeChoice.run();
            }
        }
        if (action.equals("tray")) toTray();
        else quitPup();
    }

    /** Hides the window; the pup carries on from the tray. */
    private void toTray() {
        if (!Tray.show(trayHost, trayImage())) {
            log("*tilts head* this computer has no system tray, so I closed instead.");
            quitPup();
            return;
        }
        saveSettings();
        frame.setVisible(false);
        log("*curls up by the clock* I'm in the system tray" + (processor != null ? ", still watching for bags." : " (not watching: right-click my icon to start)."));
        if (!"true".equals(settings.getProperty("tray.told"))) {
            settings.setProperty("tray.told", "true");
            saveSettings();
            Tray.notify(AppName.get() + " is in the tray", processor != null ? "Still watching for bags. Double-click the pup to open it."
                    : "Right-click the pup to start watching, or double-click to open it.");
        }
    }

    /** Closes the pup for real (the tray menu's Quit, or the close button set to quit). */
    private void quitPup() {
        saveSettings();
        Tray.hide();
        frame.dispose();
        System.exit(0);
    }

    /** While the window is in the tray: a Windows pop-up for white bags. */
    private void trayBag(BagDrop drop) {
        Tray.refresh();
        if (!Tray.showing() || frame.isVisible() || !"true".equals(settings.getProperty("tray.notify", "false"))) return; // off unless ticked
        if (drop.type != BagType.WHITE && drop.type != BagType.BOOSTED_WHITE) return;
        String items = String.join(", ", drop.itemNames());
        Tray.notify("White bag!" + (items.isEmpty() ? "" : " " + items),
                (drop.mapName.isEmpty() ? "" : drop.mapName) + (drop.playerName == null || drop.playerName.isEmpty() ? "" : " · " + drop.playerName));
    }

    /** Refreshes the close-choice buttons in Settings after the question saved an answer. */
    private Runnable closeChoice;

    /** Settings > When I close the window: tray, quit or ask; start in the tray; start with Windows; white bag pop-ups. */
    private void buildClosing(JPanel home) {
        section(home, new Pixel.Heading("when I close the window", 2), 26);
        if (!Tray.supported()) {
            JLabel no = Pixel.note("This computer has no system tray, so closing the window quits the pup.");
            no.setForeground(Theme.BLACK);
            section(home, no, 6);
            return;
        }
        String[] actions = {"tray", "quit", "ask"};
        JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        row.setOpaque(false);
        int sel = Math.max(0, java.util.Arrays.asList(actions).indexOf(settings.getProperty("close.action", "ask")));
        final JComponent[] seg = new JComponent[1];
        seg[0] = new LogTabs.Segments(new String[]{"Keep it in the tray", "Quit the pup", "Ask me"}, sel, i -> {
            settings.setProperty("close.action", actions[i]);
            saveSettings();
        });
        row.add(seg[0]);
        closeChoice = () -> {
            row.removeAll();
            int now = Math.max(0, java.util.Arrays.asList(actions).indexOf(settings.getProperty("close.action", "ask")));
            row.add(new LogTabs.Segments(new String[]{"Keep it in the tray", "Quit the pup", "Ask me"}, now, i -> {
                settings.setProperty("close.action", actions[i]);
                saveSettings();
            }));
            row.revalidate();
            row.repaint();
        };
        section(home, row, 8);
        Pixel.Check startTray = new Pixel.Check("Start in the tray (open straight to the tray, watching)", "true".equals(settings.getProperty("tray.start")));
        startTray.addActionListener(e -> {
            settings.setProperty("tray.start", String.valueOf(startTray.isSelected()));
            saveSettings();
        });
        section(home, startTray, 6);
        if (Tray.windows()) {
            Pixel.Check withWindows = new Pixel.Check("Start with Windows (in the tray, watching)", Tray.startsWithWindows());
            withWindows.addActionListener(e -> {
                boolean on = withWindows.isSelected();
                withWindows.setEnabled(false);
                new Thread(() -> {
                    String problem = Tray.setStartWithWindows(on);
                    SwingUtilities.invokeLater(() -> {
                        withWindows.setEnabled(true);
                        if (problem != null) {
                            withWindows.setSelected(!on);
                            log("*whimper* Start with Windows: " + problem + ".");
                        } else {
                            log(on ? "*wags* I'll start with Windows now, in the tray and watching." : "*nods* I won't start with Windows any more.");
                        }
                    });
                }, "startup shortcut").start();
            });
            section(home, withWindows, 2);
        }
        Pixel.Check pop = new Pixel.Check("Pop-up for white bags while I'm in the tray", "true".equals(settings.getProperty("tray.notify")));
        pop.addActionListener(e -> {
            settings.setProperty("tray.notify", String.valueOf(pop.isSelected()));
            saveSettings();
        });
        section(home, pop, 2);
    }

    /** 2.33.1: "Something not working?": the Connection check and Copy debug info (Doctor). */
    private void buildHelp(JPanel home) {
        section(home, new Pixel.Heading("something not working?", 2), 26);
        JLabel intro = Pixel.note("Check Biscuit, the leaderboard and the game (nothing gets posted), or copy a summary to send Sophie.");
        intro.setForeground(Theme.BLACK);
        section(home, intro, 6);
        JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        row.setOpaque(false);
        Pixel.Button check = new Pixel.Button("Connection check", false);
        check.addActionListener(e -> connectionCheck(check));
        Pixel.Button copy = new Pixel.Button("Copy debug info", false);
        copy.addActionListener(e -> copyDebugInfo());
        row.add(check);
        row.add(Box.createHorizontalStrut(8));
        row.add(copy);
        section(home, row, 10);
        // 2.34.28: the troubleshooting files, off unless Sophie asks for them
        Pixel.Check debugFiles = new Pixel.Check("Save debug files (only if Sophie asks)", DebugFiles.on);
        debugFiles.addActionListener(e -> {
            DebugFiles.on = debugFiles.isSelected();
            settings.setProperty("debug.files", String.valueOf(DebugFiles.on));
            saveSettings();
        });
        section(home, debugFiles, 6);
    }

    /** What Doctor needs to know about this pup. */
    private final Doctor.Host doctorHost = new Doctor.Host() {
        @Override public String biscuitLink() { return WhiteBagNotifier.this.biscuitLink(); }

        @Override public String plainWebhook() {
            String u = settings.getProperty("webhook.url", "").trim();
            return DiscordWebhook.isValidUrl(u) && !DiscordWebhook.isBiscuitLink(u) ? u : null;
        }

        @Override public boolean watching() { return processor != null; }

        @Override public boolean leaderboardJoined() { return Boolean.parseBoolean(settings.getProperty("leaderboard.join", "true")); }

        @Override public String leaderboardProblem() { return leaderboardProblem; }

        @Override public boolean onlineOn() { return Boolean.parseBoolean(settings.getProperty("online.on", "true")); }

        @Override public int onlineLast() { return onlineLast; }

        @Override public long onlineLastAt() { return onlineLastAt; }

        @Override public String updateRepo() { return UpdateCheck.repo(settings.getProperty("update.repo")); }
    };

    /** Runs the Connection check in the background and shows what it found. */
    private void connectionCheck(Pixel.Button button) {
        saveSettings();
        if (button != null) { // null: from the sidebar's health chip (2.34.29)
            button.setEnabled(false);
            button.setText("Checking...");
        }
        log("*sniff sniff* running the connection check...");
        Thread t = new Thread(() -> {
            java.util.List<Doctor.Line> found;
            try {
                found = Doctor.run(doctorHost);
            } catch (Throwable ex) {
                found = java.util.Collections.singletonList(new Doctor.Line(Doctor.Mark.BAD, "The check itself tripped over", String.valueOf(ex)));
            }
            final java.util.List<Doctor.Line> lines = found;
            SwingUtilities.invokeLater(() -> {
                if (button != null) {
                    button.setEnabled(true);
                    button.setText("Connection check");
                }
                String sum = Doctor.summary(lines);
                log((sum.startsWith("everything") ? "*wags* connection check: " : "*tilts head* connection check: ") + sum);
                for (Doctor.Line l : lines) if (l.mark == Doctor.Mark.BAD || l.mark == Doctor.Mark.WARN) log("    " + l);
                boolean bad = false;
                for (Doctor.Line l : lines) bad |= l.mark == Doctor.Mark.BAD;
                int pick = CuteDialog.showOptionDialog(frame, Doctor.html(lines), "Connection check", JOptionPane.DEFAULT_OPTION,
                        bad ? JOptionPane.WARNING_MESSAGE : JOptionPane.INFORMATION_MESSAGE, null, new Object[]{"Close", "Copy debug info"}, "Close");
                if (pick == 1) copyDebugInfo();
            });
        }, "connection check");
        t.setDaemon(true);
        t.start();
    }

    /** Copies a summary for Sophie (links, codes and ids hidden) and saves it as debug-info.txt too. */
    private void copyDebugInfo() {
        saveSettings();
        java.util.List<String> names = new java.util.ArrayList<>();
        for (Account a : accounts) {
            String n = a.me.myName();
            if (n != null && !n.isEmpty()) names.add(n);
        }
        String text = Doctor.debugInfo(doctorHost, settings, logArea == null ? earlyLog.toString() : logArea.getText(), names);
        try {
            Toolkit.getDefaultToolkit().getSystemClipboard().setContents(new java.awt.datatransfer.StringSelection(text), null);
        } catch (Exception ex) {
            log("*whimper* couldn't copy to the clipboard: " + ex.getMessage());
        }
        try {
            java.nio.file.Files.write(java.nio.file.Paths.get("debug-info.txt"), text.getBytes(java.nio.charset.StandardCharsets.UTF_8));
        } catch (Exception ignored) {
        }
        log("*wags* debug info copied! Paste it to Sophie in Discord (it's also saved as debug-info.txt in the pup's folder). "
                + "Your links, codes and Discord ids are hidden" + (Doctor.last == null ? "; run the Connection check first to include its results too." : "."));
    }

    /** The Backups section on Home: back up now, restore, open the folder, and the weekly backup switch. */
    private void buildBackups(JPanel home) {
        section(home, new Pixel.Heading("backups", 2), 26);
        JLabel intro = Pixel.note("Your logs, badges, settings and sounds, zipped into the backups folder (the last " + Backup.KEEP + " are kept).");
        intro.setForeground(Theme.BLACK);
        section(home, intro, 6);
        JPanel row = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        row.setOpaque(false);
        Pixel.Button now = new Pixel.Button("Back up now", false);
        now.addActionListener(e -> {
            saveSettings();
            try {
                java.io.File b = Backup.backupNow("");
                log("*buries a bone* backup saved: backups\\" + b.getName());
            } catch (Exception ex) {
                log("*whimper* couldn't make a backup: " + ex.getMessage());
            }
        });
        Pixel.Button restore = new Pixel.Button("Restore...", false);
        restore.addActionListener(e -> restoreBackup());
        Pixel.Button open = new Pixel.Button("Open folder", false);
        open.addActionListener(e -> {
            try {
                if (!Backup.DIR.isDirectory()) Backup.DIR.mkdirs();
                Desktop.getDesktop().open(Backup.DIR.getAbsoluteFile());
            } catch (Exception ex) {
                log("*tilts head* couldn't open the folder. It's at " + Backup.DIR.getAbsolutePath());
            }
        });
        row.add(now);
        row.add(Box.createHorizontalStrut(8));
        row.add(restore);
        row.add(Box.createHorizontalStrut(8));
        row.add(open);
        section(home, row, 10);
        Pixel.Check weekly = new Pixel.Check("Back up every week by itself", !"false".equals(settings.getProperty("backup.weekly")));
        weekly.addActionListener(e -> {
            settings.setProperty("backup.weekly", String.valueOf(weekly.isSelected()));
            saveSettings();
        });
        section(home, weekly, 6);
        Pixel.Check autoUpdate = new Pixel.Check("Install updates by itself (when the pup closes)", !"false".equals(settings.getProperty("update.auto")));
        autoUpdate.addActionListener(e -> {
            settings.setProperty("update.auto", String.valueOf(autoUpdate.isSelected()));
            saveSettings();
        });
        section(home, new Pixel.Heading("updates", 2), 26);
        section(home, autoUpdate, 6);
        Pixel.Button checkNow = new Pixel.Button("Check for updates", false);
        checkNow.addActionListener(e -> {
            log("*sniffs around GitHub* checking for a new version...");
            checkForUpdate(true);
        });
        JPanel checkRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        checkRow.setOpaque(false);
        checkRow.add(checkNow);
        checkRow.add(Box.createHorizontalStrut(8));
        Pixel.Button reread = new Pixel.Button("Re-read game files", false);
        reread.setToolTipText("If items show as a ? or Item #12345 after a game update, this reads the game's files again");
        reread.addActionListener(e -> rereadGameFiles(true, ""));
        checkRow.add(reread);
        section(home, checkRow, 6);
        buildClosing(home);
        buildHelp(home);
        Pixel.Check dark = new Pixel.Check("Dark mode (the pup wears pyjamas)", Theme.DARK);
        darkBox = dark;
        dark.addActionListener(e -> {
            if (heroDarkBox != null) heroDarkBox.setSelected(dark.isSelected());
            settings.setProperty("theme.dark", String.valueOf(dark.isSelected()));
            saveSettings();
            if (dark.isSelected() == Theme.DARK) return;
            int ok = CuteDialog.showConfirmDialog(frame, "The pup needs to restart to switch to " + (dark.isSelected() ? "dark" : "light")
                    + " mode.\nRestart now?", "Dark mode", JOptionPane.YES_NO_OPTION);
            if (ok == JOptionPane.YES_OPTION) restartPup();
            else log("*nods* " + (dark.isSelected() ? "dark" : "light") + " mode starts next time you open the pup.");
        });
        // 2.33: the Glass look; 2.34.71: the Midnight look. Pick one (the usual Plushie look, Glass or Midnight); like
        // dark mode it needs a restart
        String[] looks = {"plushie", "glass", "midnight", "mono"};
        int lookNow = Theme.MONO ? 3 : Theme.MIDNIGHT ? 2 : Theme.GLASS ? 1 : 0;
        lookPicker = new LogTabs.Segments(new String[]{"Plushie (the usual)", "Glass", "Midnight", "Mono"}, lookNow, i -> {
            settings.setProperty("theme.look", looks[i]);
            if (i != 1 && "GLOW".equals(settings.getProperty("background.preset"))) settings.remove("background.preset");
            saveSettings();
            if (i == lookNow) return;
            String name = i == 3 ? "Mono" : i == 2 ? "Midnight" : i == 1 ? "Glass" : "Plushie";
            int ok = CuteDialog.showConfirmDialog(frame, "The pup needs to restart to switch to the " + name + " look.\nRestart now?",
                    "Look", JOptionPane.YES_NO_OPTION);
            if (ok == JOptionPane.YES_OPTION) restartPup();
            else log("*nods* the " + name + " look starts next time you open the pup.");
        });
        // the mini overlay: a small always-on-top window over the game
        overlay = new MiniOverlay(() -> accounts, new MiniOverlay.Settings() {
            @Override public String get(String key, String fallback) { return settings.getProperty(key, fallback); }
            @Override public void set(String key, String value) { settings.setProperty(key, value); saveSettings(); }
        });
        Pixel.Check overlayBox = new Pixel.Check("Mini overlay (a small window on top of the game: run timer, last white, fame per hour)", overlay.isOn());
        Pixel.Check overlayDungeons = new Pixel.Check("Only show the overlay in dungeons", overlay.onlyDungeons());
        overlay.watching = () -> processor != null;
        overlayBox.addActionListener(e -> overlay.setOn(overlayBox.isSelected()));
        overlayDungeons.addActionListener(e -> overlay.setOnlyDungeons(overlayDungeons.isSelected()));
        overlay.onClosed = () -> SwingUtilities.invokeLater(() -> {
            overlayBox.setSelected(false);
            log("*curls up* overlay hidden. Turn it back on under Home > Mini overlay.");
        });
        section(home, new Pixel.Heading("overlay", 2), 26);
        section(home, overlayBox, 6);
        Pixel.Check widgetsBox = new Pixel.Check("Widget bar under the header (gold, fame, rank, dust, forge; right-click it to choose)",
                Boolean.parseBoolean(settings.getProperty("widgets.on", "true")));
        widgetsBox.addActionListener(e -> {
            settings.setProperty("widgets.on", String.valueOf(widgetsBox.isSelected()));
            saveSettings();
            if (widgetBar != null) widgetBar.refresh();
        });
        section(home, overlayDungeons, 2);
        Pixel.Check overlayDps = new Pixel.Check("Show live DPS (top 3) on the overlay", overlay.showing("dps"));
        overlayDps.addActionListener(e -> overlay.show("dps", overlayDps.isSelected()));
        overlay.onRowChanged = (id, on) -> { if (id.equals("dps") && overlayDps.isSelected() != on) overlayDps.setSelected(on); };
        section(home, overlayDps, 2);
        Pixel.Check overlayFoldedDps = new Pixel.Check("Show my name, damage and DPS on the folded overlay", overlay.foldedDps());
        overlayFoldedDps.addActionListener(e -> overlay.setFoldedDps(overlayFoldedDps.isSelected()));
        overlay.onFoldedDpsChanged = on -> { if (overlayFoldedDps.isSelected() != on) overlayFoldedDps.setSelected(on); };
        section(home, overlayFoldedDps, 2);
        Pixel.Check dangerBox = new Pixel.Check("Danger warnings (the diary says so and the overlay flashes red when something that killed you before shows up)",
                !"false".equals(settings.getProperty("danger.on", "true")));
        Pixel.Check dangerSound = new Pixel.Check("Play a warning sound with danger warnings", "true".equals(settings.getProperty("danger.sound", "false")));
        dangerBox.addActionListener(e -> {
            settings.setProperty("danger.on", String.valueOf(dangerBox.isSelected()));
            saveSettings();
            dangerSound.setEnabled(dangerBox.isSelected());
        });
        dangerSound.setEnabled(dangerBox.isSelected());
        dangerSound.addActionListener(e -> {
            settings.setProperty("danger.sound", String.valueOf(dangerSound.isSelected()));
            saveSettings();
            if (dangerSound.isSelected()) Squeak.playDanger();
        });
        section(home, dangerBox, 2);
        section(home, dangerSound, 2);
        Pixel.Check shinyBox = new Pixel.Check("Sparkle sound when a shiny item drops", !"false".equals(settings.getProperty("shiny.sound", "true")));
        shinyBox.addActionListener(e -> {
            settings.setProperty("shiny.sound", String.valueOf(shinyBox.isSelected()));
            saveSettings();
            if (shinyBox.isSelected()) Squeak.playShiny();
        });
        section(home, shinyBox, 2);
        section(home, widgetsBox, 2);
        // accent colour (restarts, like dark mode)
        section(home, new Pixel.Heading("proc cooldowns", 2), 26);
        Pixel.Check procOn = new Pixel.Check("Show proc cooldowns (Protective Matrix, Amulet of Restoration, Coral Juice Refinery, Miniature Alien Generator)", procOverlay.isOn());
        procOn.addActionListener(e -> procOverlay.setOn(procOn.isSelected()));
        procOverlay.onClosed = () -> SwingUtilities.invokeLater(() -> procOn.setSelected(false));
        section(home, procOn, 6);
        Pixel.Check procCompact = new Pixel.Check("Compact layout (icons only, time on the icon)", procOverlay.compact());
        procCompact.addActionListener(e -> procOverlay.setCompact(procCompact.isSelected()));
        section(home, procCompact, 4);
        Pixel.Check procHide = new Pixel.Check("Hide items when they're ready (off: a pink outline shows they're ready)", procOverlay.hideReady());
        procHide.addActionListener(e -> procOverlay.setHideReady(procHide.isSelected()));
        section(home, procHide, 4);
        // 2.34.70: each item on its own: show it, its proc sound, its ready sound (sounds to pick: Alerts > Sounds)
        Object[][] procItems = {{ProcWatch.Family.MATRIX, "Protective Matrix"}, {ProcWatch.Family.AMULET, "Amulet of Restoration"},
                {ProcWatch.Family.REFINERY, "Coral Juice Refinery"}, {ProcWatch.Family.ALIEN, "Miniature Alien Generator"}};
        for (Object[] it : procItems) {
            ProcWatch.Family f = (ProcWatch.Family) it[0];
            JPanel line = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
            line.setOpaque(false);
            Pixel.Check show = new Pixel.Check((String) it[1], !"false".equals(settings.getProperty("proc.show." + f.name())));
            show.addActionListener(e -> {
                settings.setProperty("proc.show." + f.name(), String.valueOf(show.isSelected()));
                saveSettings();
            });
            line.add(show);
            if (!f.used) {   // the refinery and the alien generator have no proc sound: you press them yourself
                Pixel.Check ps = new Pixel.Check("Proc sound", procSetting(settings, "proc.sound", f));
                ps.addActionListener(e -> {
                    settings.setProperty("proc.sound." + f.name(), String.valueOf(ps.isSelected()));
                    saveSettings();
                    if (ps.isSelected()) Squeak.playProc(f); // a little preview
                });
                line.add(Box.createHorizontalStrut(14));
                line.add(ps);
            }
            Pixel.Check rs = new Pixel.Check("Ready sound", procSetting(settings, "proc.readySound", f));
            rs.addActionListener(e -> {
                settings.setProperty("proc.readySound." + f.name(), String.valueOf(rs.isSelected()));
                saveSettings();
                if (rs.isSelected()) Squeak.playProcReady(f); // a little preview
            });
            line.add(Box.createHorizontalStrut(14));
            line.add(rs);
            section(home, line, 4);
        }
        section(home, Pixel.note("Pick each item's sounds on Alerts > Sounds, or add your own, like proc-matrix.wav, proc-ready-refinery.wav or proc-ready-alien.wav."), 4);
        section(home, Pixel.note("Ready sounds don't play when a new area resets the Matrix or amulet."), 2);
        section(home, new Pixel.Heading("look and sounds", 2), 26);
        // the name the pup goes by (window, taskbar, tray, notifications, its own pages and its Discord posts)
        Pixel.Check ouppy = new Pixel.Check("Call me " + AppName.OUPPY, AppName.OUPPY.equals(AppName.get()));
        ouppy.addActionListener(e -> {
            AppName.set(ouppy.isSelected() ? AppName.OUPPY : AppName.DEFAULT);
            if (AppName.isCustom()) settings.setProperty("app.name", AppName.get());
            else settings.remove("app.name");
            saveSettings();
            log("*boop* I'm " + AppName.get() + " now!");
        });
        section(home, ouppy, 6);
        Pixel.Check chatBadge = new Pixel.Check("Show Chat notification badge", !"false".equals(settings.getProperty("ui.chatBadge", "true")));
        chatBadge.addActionListener(e -> {
            settings.setProperty("ui.chatBadge", String.valueOf(chatBadge.isSelected()));
            saveSettings();
            if (sidebar != null) sidebar.repaint();
        });
        section(home, chatBadge, 6);
        section(home, dark, 6);
        section(home, Pixel.label("Look"), 12);
        section(home, lookPicker, 4);
        section(home, Pixel.note("Midnight: a clean pro-tool look with a slim sidebar. Mono: black and white with one pink accent and a bar across the top. Both are always dark."), 4);
        section(home, Pixel.label("Accent colour"), 12);
        JPanel accents = new JPanel(new FlowLayout(FlowLayout.LEFT, 6, 0));
        accents.setOpaque(false);
        Theme.Accent[] picked = {Theme.Accent.of(settings.getProperty("theme.accent"))};
        for (Theme.Accent ac : Theme.Accent.values()) {
            JComponent sw = new JComponent() {
                {
                    setPreferredSize(new Dimension(46, 46));
                    setToolTipText(ac.label);
                    setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
                }

                @Override
                protected void paintComponent(Graphics g0) {
                    Graphics2D g = (Graphics2D) g0.create();
                    boolean on = picked[0] == ac;
                    Pixel.frame(g, 0, 0, getWidth(), getHeight(), Pixel.SHEET, on ? Pixel.INK : Pixel.LINE, on ? 3 : 2);
                    Cute.smooth(g);
                    g.setColor(new Color(ac.swatch));
                    g.fillOval(9, 9, getWidth() - 18, getHeight() - 18);
                    if (on) {
                        g.setColor(Color.WHITE);
                        g.setStroke(new BasicStroke(3f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
                        g.drawLine(16, 23, 21, 28);
                        g.drawLine(21, 28, 30, 18);
                    }
                    g.dispose();
                }
            };
            sw.addMouseListener(new java.awt.event.MouseAdapter() {
                @Override
                public void mousePressed(java.awt.event.MouseEvent e) {
                    if (picked[0] == ac) return;
                    picked[0] = ac;
                    for (Component component : accents.getComponents()) component.repaint();
                    settings.setProperty("theme.accent", ac.name());
                    saveSettings();
                    if (ac == Theme.ACCENT) {
                        log("*happy wiggle* " + ac.label + " is already the pup's current colour.");
                        return;
                    }
                    log("*paws up* switching to " + ac.label + "...");
                    int ok = CuteDialog.showConfirmDialog(frame, "The pup needs to restart to turn " + ac.label.toLowerCase(java.util.Locale.ROOT)
                            + ".\nRestart now?", "Accent colour", JOptionPane.YES_NO_OPTION);
                    if (ok == JOptionPane.YES_OPTION) restartPup();
                    else log("*nods* saved! the pup turns " + ac.label.toLowerCase(java.util.Locale.ROOT) + " next time you open it.");
                }
            });
            accents.add(sw);
        }
        section(home, accents, 6);

        // sound pack
        section(home, Pixel.label("Bag sounds"), 12);
        Squeak.Pack[] packs = Squeak.Pack.values();
        String[] packNames = new String[packs.length];
        for (int i = 0; i < packs.length; i++) packNames[i] = packs[i].label;
        JPanel packRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        packRow.setOpaque(false);
        LogTabs.Segments packChips = new LogTabs.Segments(packNames, Squeak.pack.ordinal(), i -> {
            Squeak.pack = packs[i];
            settings.setProperty("sound.pack", packs[i].name());
            saveSettings();
            Squeak.playDefault(BagType.WHITE); // a preview
        });
        packChips.setLayout(new GridLayout(2, 0, 4, 4)); // two neat rows
        packRow.add(packChips);
        section(home, packRow, 6);
        JPanel volRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        volRow.setOpaque(false);
        JLabel volLabel = Pixel.label("Volume  ");
        volRow.add(volLabel);
        volRow.add(new VolumeSlider(Squeak.volume, v -> Squeak.volume = v, v -> {
            settings.setProperty("sound.volume", String.valueOf(v));
            saveSettings();
            Squeak.playDefault(BagType.WHITE);
        }));
        section(home, volRow, 8);
        JLabel packNote = Pixel.note("Each bag colour has its own sound in every pack (press one to hear the white bag). "
                + "Your own sound files in the sounds folder still play instead, at this volume too.");
        section(home, packNote, 4);

        section(home, Pixel.label("Background"), 12);
        section(home, Backgrounds.picker(backgroundPreset, backgroundPicture != null, backgroundPicture, p -> {
            backgroundPreset = p;
            settings.setProperty("background.preset", p.name());
            saveSettings();
            if (frame != null) frame.repaint();
        }), 6);
        if (backgroundPicture == null) {
            section(home, Pixel.note("Put a picture called background.png next to the app (and restart) to use your own."), 4);
        }

        JLabel iconLabel = Pixel.label("App icon (window and taskbar)");
        section(home, iconLabel, 12);
        section(home, AppIcon.picker(AppIcon.of(settings.getProperty("app.icon")), p -> {
            settings.setProperty("app.icon", p.name());
            saveSettings();
            if (frame != null) frame.setIconImages(AppIcon.images(p));
            TaskbarIcon.apply(p); // the installed pup's shortcuts and taskbar pin use pup.ico
            log("*wags* new app icon: " + p.label.toLowerCase(java.util.Locale.ROOT) + "!");
        }), 6);
    }

    /** Closes and opens the pup again (onto a waiting update, if there is one). */
    private void restartPup() {
        java.io.File jar = Updater.runningJar();
        if (jar == null) {
            log("*tilts head* couldn't find the pup's jar to restart it. Close and open the pup to finish.");
            return;
        }
        try {
            saveSettings();
            handedOver = true;
            boolean update = pendingUpdate != null && pendingUpdate.isFile();
            Updater.handOver(jar, update ? pendingUpdate : null);
            log("*stretches* restarting the pup...");
            stopSniffer();
            new Timer(800, ev -> System.exit(0)).start();
        } catch (Exception ex) {
            handedOver = false;
            log("*whimper* couldn't restart: " + ex.getMessage() + ". Close and open the pup to finish.");
        }
    }

    /** Picks a backup and puts it back (after backing up what's there now), then closes so it opens fresh. */
    private void restoreBackup() {
        JFileChooser pick = new JFileChooser(Backup.DIR.isDirectory() ? Backup.DIR.getAbsoluteFile() : new java.io.File(".").getAbsoluteFile());
        pick.setDialogTitle("Pick a backup to restore");
        pick.setFileFilter(new javax.swing.filechooser.FileNameExtensionFilter("White Bag Puppy backups (.zip)", "zip"));
        if (pick.showOpenDialog(frame) != JFileChooser.APPROVE_OPTION) return;
        java.io.File zip = pick.getSelectedFile();
        int ok = CuteDialog.showConfirmDialog(frame,
                "Restore " + zip.getName() + "?\n\nWhat's there now is backed up first, so you can go back.\n"
                        + "The pup closes afterwards: open it again to load the restored files.",
                "Restore backup", JOptionPane.OK_CANCEL_OPTION, JOptionPane.QUESTION_MESSAGE);
        if (ok != JOptionPane.OK_OPTION) return;
        stopSniffer();
        try {
            int n = Backup.restore(zip);
            CuteDialog.showMessageDialog(frame, "Restored " + n + " files. The pup will close now: open it again.",
                    "Restore backup", JOptionPane.INFORMATION_MESSAGE);
            Runtime.getRuntime().halt(0); // skip the save-on-exit, so the restored logs stay as they were
        } catch (Exception ex) {
            log("*whimper* couldn't restore that backup: " + ex.getMessage() + ". Your files were backed up first (see the backups folder).");
        }
    }

    /** Posts the Collection tab's picture to the bag webhook. */
    private void shareCollection(byte[] png, String who) {
        String url = postUrl("", null);
        if (!DiscordWebhook.isValidUrl(url)) {
            log("*tilts head* paste your webhook URL on Settings first, then I can share your collection.");
            return;
        }
        String title = "\uD83D\uDCD6 " + (who.isEmpty() ? "My" : who + "'s") + " collection";
        String json = "{\"username\":" + DiscordWebhook.str(DiscordWebhook.username()) + ",\"allowed_mentions\":{\"parse\":[]},\"embeds\":[{\"title\":"
                + DiscordWebhook.str(title) + ",\"color\":" + 0xFF9EBB + ",\"image\":{\"url\":\"attachment://collection.png\"}}]}";
        webhook.sendJson(url, json, java.util.Collections.singletonMap("collection.png", png), "collection");
        log("*proudly trots off* sharing your collection on Discord~");
    }

    private int leaderboardTick = 0;
    private volatile String leaderboardProblem = null;

    /** The first Biscuit link (from /pup link) in the settings, or null. */
    private String biscuitLink() {
        return BiscuitLinks.biscuitLinkIn(settings);
    }

    /** Link used only by the redacted local Bag Log sync. */
    static String diarySyncLink() {
        WhiteBagNotifier app = current;
        if (app == null) return null;
        String link = app.biscuitLink();
        return DiscordWebhook.isBiscuitLink(link) ? link : null;
    }



    /**
     * Where a kind of post goes (2.32.4): the /pup link whenever there is one, so posts come from Biscuit with the
     * player's name and picture even if an old webhook is still saved. A plain webhook is only used without a /pup link
     * (or with biscuit.preferWebhooks=true). own is that kind's own box (empty: the bag box).
     */
    private String postUrl(String own, String kind) {
        String biscuit = biscuitLink();
        String mine = own == null ? "" : own.trim();
        if (!DiscordWebhook.isValidUrl(mine)) mine = settings.getProperty("webhook.url", "").trim();
        boolean webhooksFirst = "true".equals(settings.getProperty("biscuit.preferWebhooks"));
        String u = DiscordWebhook.isBiscuitLink(mine) || biscuit == null || webhooksFirst ? mine : biscuit;
        if (kind == null) return DiscordWebhook.isBiscuitLink(u) ? u.replaceFirst("&kind=\\w+$", "") : u;
        return DiscordWebhook.forKind(u, kind);
    }

    /**
     * Where recaps go: Biscuit through the Biscuit link (2.32.13: it wins over an old saved recap link, which there's no
     * box for any more), else a recap link saved in the settings file, else "".
     */
    private String recapLink() {
        String b = Recap.fromBiscuitLink(biscuitLink());
        if (b != null) return b;
        String u = settings.getProperty("recap.url", "").trim();
        return Recap.isValidUrl(u) ? u : "";
    }

    /** The bot for the friends leaderboard: made from the Biscuit link, else a bot recap link saved in the settings file, else "". */
    private String botLink() {
        String b = Recap.fromBiscuitLink(biscuitLink());
        if (b != null) return b;
        String u = settings.getProperty("recap.url", "").trim();
        return Recap.isBotUrl(u) ? u : "";
    }

    /** Sends each account's totals to the bot for the friends leaderboard (when joined and there's a bot to send to). */
    private void sendLeaderboard(boolean force) {
        if (!Boolean.parseBoolean(settings.getProperty("leaderboard.join", "true"))) return;
        String u = botLink();
        if (!force && !Recap.isBotUrl(u)) return; // ticked from the start, but nothing to send to until there's a bot link
        for (Account a : accounts) {
            if (a.key() == null) continue;
            String problem = Leaderboard.send(u, a.key(), a::isMine, force);
            if (problem != null && !problem.equals(leaderboardProblem)) log("*tilts head* friends leaderboard: " + problem + ".");
            if (problem == null && force) log("*wags* sent your totals to the friends leaderboard!");
            leaderboardProblem = problem;
        }
    }

    /** Checks every minute whether a recap is due. */
    private void startRecapTimer() {
        java.util.concurrent.ScheduledExecutorService t = java.util.concurrent.Executors.newSingleThreadScheduledExecutor(r -> {
            Thread th = new Thread(r, "recaps");
            th.setDaemon(true);
            return th;
        });
        t.scheduleWithFixedDelay(() -> {
            try {
                String u = recapLink();
                for (Account a : accounts) checkBadges(a);
                if (Recap.isDue(settings)) for (Account a : accounts) a.me.checkpointPlay();
                boolean changed = Recap.tick(settings, (json, files, what) -> webhook.sendJson(u, json, files, what), this::log);
                if (leaderboardTick++ % 10 == 0) sendLeaderboard(false);
                sendOnline();
                if (leaderboardTick % 30 == 3) shareItemPictures(); // a few minutes after starting, then every half hour
                for (Account a : accounts) a.noteCharacterItems();
                if (leaderboardTick % 360 == 0) SwingUtilities.invokeLater(this::checkForUpdate); // every 6 hours
                if (Backup.weeklyDue(settings)) {
                    try {
                        java.io.File b = Backup.backupNow("weekly");
                        log("*buries a bone* weekly backup saved: backups\\" + b.getName());
                    } catch (Exception e) {
                        // nothing to back up yet: try again next week
                    }
                    settings.setProperty("backup.last", String.valueOf(System.currentTimeMillis()));
                    changed = true;
                }
                if (changed) SwingUtilities.invokeLater(this::saveSettings);
            } catch (Throwable e) {
                e.printStackTrace();
            }
        }, 20, 60, java.util.concurrent.TimeUnit.SECONDS);
        // save fame and DPS in progress when the app closes, so recaps include them
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            flushSettings();
            for (Account a : accounts) {
                try {
                    a.me.flush();
                    a.dps.flush();
                } catch (Throwable ignored) {
                }
            }
            installPendingOnExit(); // a downloaded update goes in now, ready for next time
            if (!onlineSaid.isEmpty()) {
                // tell Biscuit you've gone (it would notice in 5 minutes anyway), without holding up closing for long
                Thread bye = new Thread(this::sendOffline, "online-bye");
                bye.setDaemon(true);
                bye.start();
                try {
                    bye.join(3000);
                } catch (InterruptedException ignored) {
                }
            }
        }, "save-on-exit"));
    }

    // ---------------------------------------------------------------- startup

    /**
     * Updates by itself: backs up, downloads the new version in the background, and puts it in place when the pup
     * closes (so it opens on the new version next time). The button at the top of Home restarts onto it straight away.
     */
    private void downloadInBackground(String tag, String url) {
        if (tag.equals(pendingTag) || tag.equals(downloadingTag)) return;
        java.io.File jar = Updater.runningJar();
        if (jar == null) return;
        downloadingTag = tag;
        Thread t = new Thread(() -> {
            try {
                try {
                    Backup.backupNow("before-update");
                } catch (java.io.IOException ignored) {
                    // nothing to back up yet
                }
                java.io.File got = Updater.download(url, jar);
                Updater.downloadLauncher(url, jar); // the small White Bag Puppy.exe too, when the exe installed the pup
                pendingUpdate = got;
                pendingTag = tag;
                SwingUtilities.invokeLater(() -> {
                    log("*wags* " + AppName.get() + " " + UpdateCheck.name(tag) + " is downloaded! It installs by itself next time you close the pup "
                            + "(or press the button at the top of Home to restart onto it now).");
                    if (updateButton != null) {
                        updateButton.setText(AppName.get() + " " + UpdateCheck.name(tag) + " is ready! Restart to update");
                        updateButton.setEnabled(true);
                        updateButton.setVisible(true);
                        updateButton.revalidate();
                    }
                });
            } catch (Exception ex) {
                SwingUtilities.invokeLater(() -> {
                    log("*whimper* couldn't download " + AppName.get() + " " + UpdateCheck.name(tag) + " by itself: " + ex.getMessage() + ". Press the button at the top of Home to try again.");
                    if (updateButton != null) {
                        updateButton.setText(AppName.get() + " " + UpdateCheck.name(tag) + " is out! Update now");
                        updateButton.setVisible(true);
                        updateButton.revalidate();
                    }
                });
            } finally {
                downloadingTag = null;
            }
        }, "update-download");
        t.setDaemon(true);
        t.start();
    }

    /** When the pup closes with an update waiting, put it in place for next time. */
    private void installPendingOnExit() {
        java.io.File jar = Updater.runningJar();
        if (pendingUpdate == null || handedOver || jar == null || !pendingUpdate.isFile()) return;
        try {
            handedOver = true;
            Updater.handOver(jar, pendingUpdate, false);
        } catch (Exception e) {
            System.out.println("Couldn't install the update: " + e.getMessage());
        }
    }

    /** Backs up, downloads the new jar, and hands over to the script that swaps it in and restarts the pup. */
    private void installUpdate() {
        java.io.File jar = Updater.runningJar();
        if (pendingUpdate != null && pendingUpdate.isFile() && jar != null) {
            // already downloaded: just restart onto it
            try {
                saveSettings();
                handedOver = true;
                Updater.handOver(jar, pendingUpdate);
                log("*wags* restarting on " + AppName.get() + " " + pendingTag + "...");
                stopSniffer();
                new Timer(800, ev -> System.exit(0)).start();
            } catch (Exception ex) {
                handedOver = false;
                log("*whimper* couldn't restart onto the update: " + ex.getMessage());
            }
            return;
        }
        int ok = CuteDialog.showConfirmDialog(frame,
                "Update to " + AppName.get() + " " + updateTag + "?\n\nThe pup backs up your files, downloads the update,\n"
                        + "then closes and opens again on the new version (your old one is kept as " + jar.getName() + ".old).",
                "Update", JOptionPane.OK_CANCEL_OPTION, JOptionPane.QUESTION_MESSAGE);
        if (ok != JOptionPane.OK_OPTION) return;
        updateButton.setEnabled(false);
        updateButton.setText("Updating...");
        log("*grabs the update* backing up and downloading " + updateTag + "...");
        String url = updateJar;
        Thread t = new Thread(() -> {
            try {
                saveSettingsLater();
                try {
                    Backup.backupNow("before-update");
                } catch (java.io.IOException ignored) {
                    // nothing to back up yet
                }
                java.io.File got = Updater.download(url, jar);
                Updater.downloadLauncher(url, jar); // the small White Bag Puppy.exe too, when the exe installed the pup
                Updater.handOver(jar, got);
                SwingUtilities.invokeLater(() -> {
                    log("*wags* got it! Restarting on the new version...");
                    stopSniffer();
                    new Timer(800, ev -> System.exit(0)).start();
                });
            } catch (Exception ex) {
                SwingUtilities.invokeLater(() -> {
                    log("*whimper* the update didn't work: " + ex.getMessage() + ". Opening the download page instead.");
                    updateButton.setEnabled(true);
                    updateButton.setText("A new version is out! Get the update");
                    updateJar = null;
                    try {
                        Desktop.getDesktop().browse(new java.net.URI(updateLink));
                    } catch (Exception ignored) {
                    }
                });
            }
        }, "update");
        t.setDaemon(true);
        t.start();
    }

    private void saveSettingsLater() throws Exception {
        SwingUtilities.invokeAndWait(this::saveSettings);
    }

    /** Asks GitHub (once) whether there's a newer White Bag Puppy, and shows a button if so. */
    private void checkForUpdate() {
        checkForUpdate(false);
    }

    /** {@code byHand}: the "Check for updates" button, which always says what it found. */
    private void checkForUpdate(boolean byHand) {
        String repo = UpdateCheck.repo(settings.getProperty("update.repo"));
        if (!byHand && Boolean.parseBoolean(settings.getProperty("update.off", "false"))) return;
        UpdateCheck.Found found = (tag, page, jar) -> SwingUtilities.invokeLater(() -> {
            if (tag.equals(pendingTag)) {
                if (byHand) log("*wags* " + AppName.get() + " " + tag + " is already downloaded: it installs when you close the pup (or press the button at the top of Home).");
                return;
            }
            if (tag.equals(updateTag) && !byHand) return; // already told (the check repeats every 6 hours)
            updateLink = page;
            updateJar = jar;
            updateTag = tag;
            boolean auto = jar != null && Updater.runningJar() != null;
            if (auto && !"false".equals(settings.getProperty("update.auto"))) {
                downloadInBackground(tag, jar);
                return;
            }
            log("*ears perk up* " + AppName.get() + " " + UpdateCheck.name(tag) + " is out! Press the button at the top of Home to "
                    + (auto ? "update (the pup backs up your files and restarts by itself)." : "get it."));
            if (updateButton != null) {
                updateButton.setText(auto ? AppName.get() + " " + UpdateCheck.name(tag) + " is out! Update now" : "A new version is out! Get the update");
                updateButton.setVisible(true);
                updateButton.revalidate();
            }
        });
        String fake = System.getProperty("whitebag.fakeUpdate"); // for testing the notice
        if (fake != null) found.found(fake, "https://github.com/", System.getProperty("whitebag.fakeUpdateJar"));
        else UpdateCheck.check(repo, found,
                () -> { if (byHand) SwingUtilities.invokeLater(() -> log("*wags tail* you're on the newest " + AppName.get() + " (" + UpdateCheck.name() + ").")); },
                problem -> {
                    System.out.println("Update check: " + problem);
                    // say so in the diary, so a stuck update isn't a mystery
                    SwingUtilities.invokeLater(() -> log("*tilts head* couldn't check for updates: " + problem
                            + (byHand ? "" : ". I'll try again later, or press Check for updates on Settings.")));
                });
    }

    /**
     * Says in the diary which shinies the game files list more than once (merged into one entry on the Collection
     * page), each with its dungeons. Only when that list changes, so it doesn't repeat every time the pup opens.
     */
    private void reportShinyMerges() {
        if (SwingUtilities.isEventDispatchThread()) { // it reads the game files: never on the window's thread
            Thread t = new Thread(() -> {
                ItemXml.ids(); // read the game files first, without holding LootBook (the window needs it meanwhile)
                reportShinyMerges();
            }, "shiny merges");
            t.setDaemon(true);
            t.start();
            return;
        }
        try {
            java.util.List<String> merged = LootBook.shinyMerges();
            String sig = String.valueOf(String.join("|", merged).hashCode());
            if (merged.isEmpty() || sig.equals(settings.getProperty("shiny.mergesLogged"))) return;
            settings.setProperty("shiny.mergesLogged", sig);
            saveSettings();
            log("*sniffs* the game files list " + merged.size() + (merged.size() == 1 ? " shiny" : " shinies")
                    + " more than once, so each is one entry in Loot > Collection now: " + String.join("; ", merged) + ".");
        } catch (Throwable ignored) {
        }
    }

    private volatile boolean rereading;
    private volatile long unknownCheckAt;

    /**
     * Reads the game files again in the background, if the game has updated (or always, by hand), then refreshes every
     * page so new items get their names and pictures. Also checked every few minutes, and when an unknown item turns up.
     */
    private void rereadGameFiles(boolean byHand, String why) {
        if (rereading) return;
        rereading = true;
        Thread t = new Thread(() -> {
            try {
                if (!byHand && !AssetExtractor.needsUpdate(Version.VERSION)) return;
                java.util.Set<Integer> itemsBefore = NewItems.snapshot();
                log(byHand ? "*sniff sniff* reading the game files again..." : "*perks up* " + why + ", reading the game's new files...");
                if (!AssetExtractor.updateQuietly(Version.VERSION, byHand)) {
                    log("*tilts head* couldn't find the game's files to read. If the game is somewhere unusual, start the pup with --path.");
                    return;
                }
                IdToAsset.reloadAssets();
                LootImage.gameSpritesReady = new java.io.File("assets/flatbuffer/spritesheetf").exists();
                if (LootImage.gameSpritesReady) {
                    LootImage.reloadSprites();
                    PackedSheets.warm();
                }
                ItemXml.reset();
                DungeonMods.reload();
                LootBook.reset();
                Titles.reset();
                SwingUtilities.invokeLater(() -> { for (Account a : accounts) a.refreshPages(); });
                log("*happy wiggle* got the new game files: new items have their names and pictures now.");
                String news = NewItems.report(NewItems.since(itemsBefore));
                if (news != null) log(news);
                SwingUtilities.invokeLater(this::reportShinyMerges); // after the settings are loaded
            } catch (Throwable e) {
                log("*whimper* couldn't read the new game files (" + e.getClass().getSimpleName() + ": " + e.getMessage() + "). Try Re-read game files on Settings after closing the game.");
            } finally {
                rereading = false;
            }
        }, "reread-game-files");
        t.setDaemon(true);
        t.start();
    }

    private void loadAssets() {
        // the game files are saved next to the app; check Windows lets us write here first
        java.io.File here = new java.io.File(".").getAbsoluteFile().getParentFile();
        try {
            java.io.File probe = new java.io.File("assets");
            if (!probe.isDirectory() && !probe.mkdirs()) throw new java.io.IOException("can't create the assets folder");
            java.io.File t = java.io.File.createTempFile("write-test", ".tmp", probe);
            if (!t.delete()) t.deleteOnExit();
        } catch (Exception e) {
            log("*whimper* Windows won't let me save files in " + here + " (" + e.getMessage() + "). "
                    + "Item names and pictures need that. Fix: move the app to a plain folder like C:\\WhiteBagPuppy "
                    + "(not inside a zip file, OneDrive, Program Files or a protected Desktop/Documents folder), "
                    + "or allow Java under Windows Security > Virus & threat protection > Ransomware protection > Controlled folder access.");
        }
        try {
            // the game updated: read its files again by itself (asking only when the game can't be found)
            boolean quiet = false;
            java.util.Set<Integer> itemsBefore = AssetExtractor.needsUpdate(Version.VERSION) ? NewItems.snapshot() : null;
            try {
                if (AssetExtractor.needsUpdate(Version.VERSION)) {
                    log("*sniff sniff* the game has updated, reading its new files (new items get their names and pictures)...");
                    quiet = AssetExtractor.updateQuietly(Version.VERSION, false);
                    if (quiet) MemoryTrim.trimIfWasteful(); // re-reading the game files is the busiest moment of all
                }
            } catch (Throwable e) {
                System.out.println("Quiet asset update failed: " + e);
            }
            if (!quiet) AssetExtractor.checkForExtraction(Version.VERSION);
            IdToAsset.reloadAssets();
            LootImage.gameSpritesReady = new java.io.File("assets/flatbuffer/spritesheetf").exists();
            if (LootImage.gameSpritesReady) PackedSheets.warm(); // pack the sprite sheets before the window wants them
            // pages drawn before the game files were read showed item numbers: read again and redraw
            ItemXml.reset();
            DungeonMods.reload();
            LootBook.reset();
            Titles.reset();
            for (Account a : accounts) a.refreshPages();
            Badges.ready = true;
            if (!LootImage.gameSpritesReady) log("*tilts head* found item names but no sprite sheets, so posts will be text only.");
            log("*sniffs the game files* ...got all the item names and pictures!");
            if (itemsBefore != null) {
                String news = NewItems.report(NewItems.since(itemsBefore));
                if (news != null) log(news);
            }
            SwingUtilities.invokeLater(this::reportShinyMerges); // after the settings are loaded
            // the game can update while the pup is open: look again every 5 minutes, and soon after an unknown item turns up
            ItemInfo.onUnknown = id -> {
                long now = System.currentTimeMillis();
                if (now - unknownCheckAt < 120_000) return;
                unknownCheckAt = now;
                rereadGameFiles(false, "found an item I don't know (#" + id + ") and the game has updated");
            };
            javax.swing.Timer watchGame = new javax.swing.Timer(5 * 60_000, e -> rereadGameFiles(false, "the game has updated"));
            watchGame.start();
        } catch (Throwable e) {
            Badges.ready = true;
            log("*whimper* couldn't read the game files (" + e.getClass().getSimpleName() + "), so posts will show item numbers instead of names and pictures. "
                    + "If the game is installed somewhere unusual, start with: java -jar WhiteBagPuppy.jar --path \"<path to resources.assets>\"");
        }
    }

    private void buildGui() {
        loadSettings();
        Updater.adoptLauncher(UpdateCheck.repo(settings.getProperty("update.repo"))); // Task Manager name, once (see there)
        AppName.set(AppName.OUPPY.equals(settings.getProperty("app.name")) ? AppName.OUPPY : AppName.DEFAULT);
        AppName.onChange = () -> SwingUtilities.invokeLater(() -> {
            if (frame != null) {
                frame.setTitle(AppName.get());
                frame.repaint();
            }
            Tray.renamed();
        });
        upeMini.start();
        procOverlay.start();
        ProcWatch.onProc = f -> {
            if (procSetting(settings, "proc.sound", f)) Squeak.playProc(f);
        };
        ProcWatch.onReady = f -> {
            if (procSetting(settings, "proc.readySound", f)) Squeak.playProcReady(f);
        };
        GroupPage.prefs = settings; // the pages remember where you were
        GroupPage.save = this::saveSettings;
        Squeak.prepareSoundFolder();
        // Each game client gets its own connection; the router sends its packets to the right account.
        router = new AccountRouter(accounts, this::addAccount);
        AccountRouter.log = this::log;
        AccountRouter.onPlaying = a -> SwingUtilities.invokeLater(() -> showAccount(a));
        if (PcHealth.oldJavaJar()) { // 2.34.28
            log("*tilts head* you're running the jar on Java " + System.getProperty("java.version") + ". The White Bag Puppy exe from "
                    + "femcore.gay is faster and uses less memory (it brings its own newer Java), and it keeps all your data.");
        }
        BadgesPage.diagnose = () -> {
            StringBuilder sb = new StringBuilder("*sniffs around* accounts: ");
            for (Account x : accounts) sb.append("page ").append(x.index + 1).append(x == selected ? " (showing)" : "")
                    .append(x.claimed() ? " known #" + Integer.toHexString(x.key().hashCode()) : " unknown").append(", ");
            java.util.Set<String> saved = AccountRouter.knownKeys.get();
            sb.append(saved.size()).append(" saved (");
            int i = 0;
            for (String k : saved) sb.append(i++ > 0 ? " " : "").append("#").append(Integer.toHexString(k.hashCode()));
            sb.append("). ").append(router == null ? "not watching" : router.describe()).append(".");
            log(sb.toString());
        };
        AccountRouter.knownKeys = () -> {
            java.util.Set<String> keys = new java.util.HashSet<>();
            for (Badges.Unlock u : Badges.unlocks()) if (!u.account.isEmpty()) keys.add(u.account);
            return keys;
        };
        packets.packetcapture.ConnectionRouter.setHandler(router);
        packets.packetcapture.ConnectionRouter.setClosedHandler(router);
        // realm events on every server from RealmStock (only if turned on in the Events tab)
        RealmStockFeed.onPing = e -> {
            if (RealmStockFeed.sound()) Squeak.playEvent(e.name, RealmStockFeed.soundNames(e)[1]);
            String d = RealmStockFeed.details(e);
            log("*ears up* [" + e.source + "] " + RealmStockFeed.headline(e) + " in " + RealmStockFeed.where(e) + (d.isEmpty() ? "" : " (" + d.replace("  ·  ", ", ") + ")"));
        };
        RealmStockFeed.start();
        // realm bosses, invasion wormholes and closing realms on every server from atti.network (ticked in the Realms tab)
        AttiFeed.onPing = s -> {
            if (AttiFeed.sound()) Squeak.playEvent(s.name, s.kind == AttiFeed.Kind.CLOSING ? "realm-closed" : "event");
            log("*ears up* [atti] " + s.name + " in " + s.where() + (s.detail.isEmpty() ? "" : " (" + s.detail.replace("  ·  ", ", ") + ")")
                    + (s.players >= 0 ? ", " + s.players + " players" : ""));
        };
        TcpStreamErrorHandler.INSTANCE.setErrorMessageHandler((error, dump) -> log("*whimper* sniffer error: " + error));
        TcpStreamErrorHandler.INSTANCE.setErrorStopHandler(() -> SwingUtilities.invokeLater(this::stopSniffer));

        frame = new JFrame(AppName.get());
        frame.setDefaultCloseOperation(WindowConstants.DO_NOTHING_ON_CLOSE); // 2.34.0: closing can go to the tray instead
        frame.addWindowListener(new java.awt.event.WindowAdapter() {
            @Override
            public void windowClosing(java.awt.event.WindowEvent e) {
                closeWindow();
            }
        });
        frame.setIconImages(AppIcon.images(AppIcon.of(settings.getProperty("app.icon"))));
        TaskbarIcon.apply(AppIcon.of(settings.getProperty("app.icon"))); // updating puts the default pup.ico back

        // Background picture: put "background.png" next to the jar. Falls back to the plain colour if it's missing.
        final java.awt.image.BufferedImage bg = loadBackground();
        if (bg != null) {
            // How solid the white card is over the picture: 0 = fully see-through, 100 = solid white.
            int opacity = 45;
            try {
                opacity = Integer.parseInt(settings.getProperty("card.opacity", "45").trim());
            } catch (NumberFormatException ignored) {
            }
            settings.setProperty("card.opacity", String.valueOf(opacity));
            Pixel.setCardOpacity(opacity);
        } else if (Theme.GLASS) { // the Glass look: frosted cards over the glow
            Pixel.setCardOpacity(Theme.DARK ? 88 : 62);
        }
        // How the picture fits the window (whitebag-notifier.properties):
        //   background.fit      = fill (cover the window, trim the overflow) | fit (show the whole picture) | stretch
        //   background.position = center | top | bottom | left | right   (which part stays in view)
        final String fit = bg == null ? "" : settings.getProperty("background.fit", "fill").trim().toLowerCase(java.util.Locale.ROOT);
        final String pos = bg == null ? "" : settings.getProperty("background.position", "center").trim().toLowerCase(java.util.Locale.ROOT);
        if (bg != null) {
            settings.setProperty("background.fit", fit);
            settings.setProperty("background.position", pos);
        }
        // The backdrop paints the picture (or a built-in background) and stays still; the window's contents scroll over it.
        backgroundPreset = Backgrounds.Preset.of(settings.getProperty("background.preset"), bg != null);
        JPanel backdrop = new JPanel(new BorderLayout()) {
            private java.awt.image.BufferedImage scaled; // picture already resized for the current window size

            @Override
            protected void paintComponent(Graphics g0) {
                super.paintComponent(g0); // paints Pixel.PAGE first (shows around the picture in "fit" mode)
                if (backgroundPreset != Backgrounds.Preset.PICTURE) {
                    Backgrounds.paint((Graphics2D) g0, backgroundPreset, getWidth(), getHeight());
                    return;
                }
                if (bg == null) return;
                int W = getWidth(), H = getHeight();
                if (W <= 0 || H <= 0) return;
                int w, h;
                if (fit.equals("stretch")) {
                    w = W;
                    h = H;
                } else {
                    double sx = W / (double) bg.getWidth(), sy = H / (double) bg.getHeight();
                    double s = fit.equals("fit") ? Math.min(sx, sy) : Math.max(sx, sy);
                    w = (int) Math.ceil(bg.getWidth() * s);
                    h = (int) Math.ceil(bg.getHeight() * s);
                }
                if (scaled == null || scaled.getWidth() != w || scaled.getHeight() != h) scaled = scalePicture(bg, w, h);
                int x = (W - w) / 2, y = (H - h) / 2;
                if (pos.equals("top")) y = 0;
                else if (pos.equals("bottom")) y = H - h;
                else if (pos.equals("left")) x = 0;
                else if (pos.equals("right")) x = W - w;
                g0.drawImage(scaled, x, y, null);
                if (Theme.DARK) { // dim the picture so light text reads over it
                    g0.setColor(new Color(0x16, 0x12, 0x1D, 150));
                    g0.fillRect(0, 0, W, H);
                }
            }
        };
        backdrop.setBackground(Pixel.PAGE);
        backdropPanel = backdrop;
        backgroundPicture = bg;
        JPanel root = new FitPanel();
        root.setOpaque(false);
        root.setLayout(new BoxLayout(root, BoxLayout.Y_AXIS));
        root.setBorder(new EmptyBorder(20, 26, 18, 26));

        // what the pup is wearing (Wardrobe page)
        Wardrobe.load(settings);
        Wardrobe.save = (k, v) -> {
            settings.setProperty(k, v);
            saveSettings();
            if (header != null) header.repaint();
            if (frame != null && AppIcon.of(settings.getProperty("app.icon")) == AppIcon.Preset.PUP) // the pup icon wears it too
                frame.setIconImages(AppIcon.images(AppIcon.Preset.PUP));
        };
        header = new Cute.Header();
        header.setAlignmentX(Component.LEFT_ALIGNMENT);
        header.setOnPet(() -> {
            Squeak.boop();
            // Count this in the same local + guild-synced total as a sidebar puppy pat.
            petBiscuit();
            // pets count towards the puppy badges
            Account a = selected;
            Badges.note(a == null ? null : a.key(), "pet");
            long pets = Badges.count(a == null ? null : a.key(), "pet");
            if (a != null && (pets == 25 || pets == 500)) checkBadges(a); // only when a pet badge could unlock
        });
        header.setLastWhite(lastDrop("white"));
        // the page's title, its switch (Watch / Settings...) and the search box along the top
        JPanel topBar = new JPanel(new BorderLayout(14, 0)) {
            @Override
            public Dimension getMaximumSize() {
                return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
            }
        };
        topBar.setOpaque(false);
        topBar.setAlignmentX(Component.LEFT_ALIGNMENT);
        topBar.setBorder(new EmptyBorder(0, 0, 14, 0));
        JPanel titleRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        titleRow.setOpaque(false);
        pageTitle = new JLabel("Home");
        pageTitle.setFont(Cute.heavy(24));
        pageTitle.setForeground(Pixel.INK);
        pageTitle.setBorder(new EmptyBorder(0, 0, 0, 16));
        // Home says hello: "Good afternoon, Sophie" over "Who's a good pup?"
        greeting = new JLabel(" ");
        greeting.setFont(Cute.font(Font.BOLD, 12.5f));
        greeting.setForeground(Pixel.MUTED);
        greeting.setVisible(false);
        JPanel titleStack = new JPanel();
        titleStack.setLayout(new BoxLayout(titleStack, BoxLayout.Y_AXIS));
        titleStack.setOpaque(false);
        titleStack.add(greeting);
        titleStack.add(pageTitle);
        titleRow.add(titleStack);
        switchSlot = new JPanel(new BorderLayout());
        switchSlot.setOpaque(false);
        titleRow.add(switchSlot);
        topBar.add(titleRow, BorderLayout.CENTER);
        root.add(topBar);
        widgetBar = new WidgetBar(() -> selected == null ? null : selected.me, () -> selected == null ? null : selected.mods, new WidgetBar.Settings() {
            @Override public String get(String key, String fallback) { return settings.getProperty(key, fallback); }
            @Override public void set(String key, String value) { settings.setProperty(key, value); saveSettings(); }
        });
        widgetBar.setAlignmentX(Component.LEFT_ALIGNMENT);
        // the chips, with the search box at the end of the row
        JPanel chipRow = new JPanel(new BorderLayout(10, 0)) {
            @Override
            public Dimension getMaximumSize() {
                return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
            }
        };
        chipRow.setOpaque(false);
        chipRow.setAlignmentX(Component.LEFT_ALIGNMENT);
        chipRow.add(widgetBar, BorderLayout.CENTER);
        chipRow.setBorder(new EmptyBorder(0, 0, 10, 0));
        JTextField find = Pixel.field("", 20, "Find an item, dungeon or player");
        find.setToolTipText("Press Enter: bags you've had with it, the collection, or the player");
        find.addActionListener(e -> findThing(find.getText()));
        searchBox = find;
        new SearchPopup(find, this::searchResults);
        JPanel findBox = new JPanel(new FlowLayout(FlowLayout.RIGHT, 0, 0));
        findBox.setOpaque(false);
        findBox.add(find);
        topBar.add(findBox, BorderLayout.EAST);
        this.topBar = topBar;
        this.titleRow = titleRow;
        this.findBox = findBox;
        topBar.addComponentListener(new java.awt.event.ComponentAdapter() {
            @Override
            public void componentResized(java.awt.event.ComponentEvent e) {
                fitTopBar();
            }
        });
        root.add(chipRow);

        // Folder tabs on top of one white sheet; each tab shows a page on the sheet.
        pages = new CardLayout();
        sheet = new Pixel.Sheet(pages);
        sheet.setAlignmentX(Component.LEFT_ALIGNMENT);
        tabNames = new String[]{"home", "loot", "fights", "me", "chat", "alerts", "UPE"};
        tabs = new Pixel.Tabs(tabNames, i -> showPage());
        // account switcher (only shown once a second game account turns up)
        // the tabs are picked from the sidebar now; the old folder tabs stay out of sight and keep count of what's new
        tabs.setAlignmentX(Component.LEFT_ALIGNMENT);
        root.add(sheet);

        JPanel home = new JPanel();
        home.setLayout(new BoxLayout(home, BoxLayout.Y_AXIS));
        home.setOpaque(false);
        home.putClientProperty("pixel.bare", true); // Home is laid out as its own cards
        // Settings: every Discord webhook (bag posts, recaps and badges), then backups, updates and how the pup looks
        JPanel hooks = new JPanel();
        hooks.setLayout(new BoxLayout(hooks, BoxLayout.Y_AXIS));
        hooks.setOpaque(false);
        // 2.34.71: the sleek looks have their own Home page (filled in once the diary exists, below)
        if (Theme.SLEEK) {
            sleekSlot = new JPanel(new BorderLayout());
            sleekSlot.setOpaque(false);
            sleekSlot.putClientProperty("pixel.bare", true);
        }
        homeGroup = new GroupPage(new String[]{"Watch", "Settings"}, Theme.SLEEK ? sleekSlot : home, hooks);
        sheet.add(homeGroup, "home");
        // 2.34.63: Alerts: enchant alerts and the dungeon callout, one page each
        JPanel enchantPage = new JPanel();
        enchantPage.setLayout(new BoxLayout(enchantPage, BoxLayout.Y_AXIS));
        enchantPage.setOpaque(false);
        section(enchantPage, new Pixel.Heading("enchant alerts", 2), 0);
        section(enchantPage, new EnchantAlertsPanel(settings, this::saveSettings), 8);
        // Divine items (moved here from Watch in 2.34.63; the same setting)
        section(enchantPage, Pixel.label("Divine items"), 20);
        JPanel divineRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 10, 0));
        divineRow.setOpaque(false);
        Pixel.Check divineSound = new Pixel.Check("Play a sound when a Divine item drops",
                !"false".equals(settings.getProperty("divine.sound", "true")));
        divineSound.setToolTipText("Alerts for Divine items in any bag colour, even bags you don't post to Discord.");
        divineSound.addActionListener(e -> {
            settings.setProperty("divine.sound", String.valueOf(divineSound.isSelected()));
            saveSettings();
            if (divineSound.isSelected()) Squeak.playDivine(); // a little preview
        });
        Pixel.Button hearDivine = new Pixel.Button("Woof", false);
        hearDivine.setToolTipText("Hear the Divine sound (your own divine.wav in the sounds folder plays instead, if you add one)");
        hearDivine.addActionListener(e -> Squeak.playDivine());
        divineRow.add(divineSound);
        divineRow.add(hearDivine);
        section(enchantPage, divineRow, 6);
        section(enchantPage, Pixel.note("Any Divine item, in any bag colour, even bags you don't post to Discord."), 4);
        JPanel calloutPage = new JPanel();
        calloutPage.setLayout(new BoxLayout(calloutPage, BoxLayout.Y_AXIS));
        calloutPage.setOpaque(false);
        section(calloutPage, new Pixel.Heading("dungeon callout", 2), 0);
        section(calloutPage, new DungeonCalloutPanel(settings, this::saveSettings), 8);
        JPanel eventsAlertPage = new JPanel();
        eventsAlertPage.setLayout(new BoxLayout(eventsAlertPage, BoxLayout.Y_AXIS));
        eventsAlertPage.setOpaque(false);
        section(eventsAlertPage, new Pixel.Heading("realm events", 2), 0);
        section(eventsAlertPage, new RealmEventsPanel(settings, this::saveSettings, () -> selected == null ? null : selected.events), 8);
        JPanel soundsPage = new JPanel();
        soundsPage.setLayout(new BoxLayout(soundsPage, BoxLayout.Y_AXIS));
        soundsPage.setOpaque(false);
        section(soundsPage, new Pixel.Heading("sounds", 2), 0);
        section(soundsPage, new SoundsPanel(settings, this::saveSettings), 8);
        alertsGroup = new GroupPage(new String[]{"Enchant alerts", "Dungeon callout", "Realm events", "Sounds"},
                enchantPage, calloutPage, eventsAlertPage, soundsPage);
        sheet.add(alertsGroup, "alerts");
        selected = addAccount(); // the first account's pages, ready before any game is seen

        // ---- update notice (hidden until GitHub has a newer release)
        updateButton = new Pixel.Button("", true);
        updateButton.setVisible(false);
        updateButton.addActionListener(e -> {
            if (updateJar != null && Updater.runningJar() != null) {
                installUpdate();
                return;
            }
            try {
                Desktop.getDesktop().browse(new java.net.URI(updateLink));
            } catch (Exception ex) {
                log("*tilts head* couldn't open the browser. The new version is at " + updateLink);
            }
        });
        section(home, updateButton, 0);

        // ---- 2.34.57: Biscuit turned the link off (a newer /pup link replaced it): say so where it's seen
        Pixel.Button deadLink = new Pixel.Button("*whimper* Biscuit isn't taking your link any more. Type /pup link in Discord, "
                + "then click here and paste it.", true);
        deadLink.setVisible(false);
        deadLink.addActionListener(e -> pasteBiscuitLink());
        LinkHealth.onChange = () -> SwingUtilities.invokeLater(() -> {
            deadLink.setVisible(LinkHealth.dead());
            home.revalidate();
            home.repaint();
            if (!LinkHealth.dead()) return;
            if (!LinkGate.locked) {   // 2.34.80: a link Biscuit turned off locks the pup until a new one is pasted
                LinkGate.forget(settings);
                saveSettings();
                lockPup(LinkGate.Why.DEAD);
            }
            if (LinkGate.locked) return;
            log("*whimper* Biscuit isn't taking your link any more (a newer /pup link turns the old one off). "
                    + "Type /pup link in Discord and paste it into Home > Settings.");
            // a popup once each time it stops working (it only changes back after a post gets through or a new link)
            String msg = "<html><body style='width:330px'><b>Biscuit isn't taking your link any more.</b><br><br>"
                    + "Each new <b>/pup link</b> turns the old one off, so your bags, deaths and online status aren't reaching "
                    + "Biscuit right now.<br><br>1. In the Femcore Discord, type <b>/pup link</b><br>"
                    + "2. Copy the link Biscuit gives you<br>3. Press <b>Paste my new link</b> here</body></html>";
            Object[] options = {"Paste my new link", "Later"};
            int pick = CuteDialog.showOptionDialog(frame, msg, AppName.get(), JOptionPane.DEFAULT_OPTION,
                    JOptionPane.WARNING_MESSAGE, null, options, options[0]);
            if (pick == 0) pasteBiscuitLink();
        });
        section(home, deadLink, 0);


        // ---- Discord
        section(hooks, new Pixel.Heading("bag posts", 2), 0);
        section(hooks, Pixel.note("Watched bags (and collections you share) are posted to this webhook."), 6);
        JPanel discord = new JPanel(new GridBagLayout());
        discord.setOpaque(false);
        GridBagConstraints c = new GridBagConstraints();
        c.anchor = GridBagConstraints.WEST;
        urlField = Pixel.field(settings.getProperty("webhook.url", ""), 34, "a Discord webhook, or your Biscuit link from /pup link");
        pingField = Pixel.field(settings.getProperty("ping.userId", ""), 16, "e.g. 1234567890");
        pingField.setToolTipText("Discord: Settings > Advanced > Developer Mode, then right-click your name > Copy User ID");
        c.gridx = 0; c.gridy = 0; c.insets = new Insets(0, 0, 8, 14); discord.add(Pixel.label("Webhook URL"), c);
        c.gridx = 1; c.fill = GridBagConstraints.HORIZONTAL; c.weightx = 1; c.insets = new Insets(0, 0, 8, 0);
        discord.add(urlField, c);
        c.gridx = 0; c.gridy = 1; c.fill = GridBagConstraints.NONE; c.weightx = 0; c.insets = new Insets(0, 0, 8, 14);
        discord.add(Pixel.label("Ping me"), c);
        JPanel pingRow = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        pingRow.setOpaque(false);
        pingRow.add(pingField);
        pingRow.add(Box.createHorizontalStrut(10));
        pingRow.add(Pixel.note("Your Discord user ID (optional)."));
        c.gridx = 1; c.insets = new Insets(0, 0, 8, 0); discord.add(pingRow, c);
        JPanel discordButtons = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        discordButtons.setOpaque(false);
        Pixel.Button save = new Pixel.Button("Save", false);
        save.addActionListener(e -> { if (saveSettings()) log("*boop* saved!"); });
        Pixel.Button test = new Pixel.Button("Send test post", false);
        test.addActionListener(e -> sendTest());
        // on/off button for adding a picture of the game to bag posts (pink when on)
        boolean picsOn = Boolean.parseBoolean(settings.getProperty("screenshot", "false"));
        shotBox = new Pixel.Check("", picsOn);
        Pixel.Button pics = new Pixel.Button(picsOn ? "Game pictures: On" : "Game pictures: Off", picsOn);
        pics.setToolTipText("When a bag you're watching drops, add a picture of the RotMG window to the Discord post.");
        pics.addActionListener(e -> {
            boolean on = !shotBox.isSelected();
            shotBox.setSelected(on);
            pics.setText(on ? "Game pictures: On" : "Game pictures: Off");
            pics.setPrimary(on);
            saveSettings();
            log(on ? "*grabs the camera* bag posts will include a picture of the game. Send a test post to try it."
                    : "*puts the camera away* no more game pictures in bag posts.");
        });
        discordButtons.add(save);
        discordButtons.add(Box.createHorizontalStrut(8));
        discordButtons.add(test);
        discordButtons.add(Box.createHorizontalStrut(8));
        discordButtons.add(pics);
        c.gridx = 1; c.gridy = 2; c.insets = new Insets(4, 0, 0, 0); discord.add(discordButtons, c);
        section(hooks, discord, 12);
        buildRecaps(hooks);
        buildBadgeHook(hooks);

        // ---- Bags to watch: an inventory grid of the real bag sprites, on its own card
        Pixel.Card bagsCard = Pixel.Card.column().withEars();
        section(bagsCard, new Pixel.Heading("bags to sniff for", 2), 0);
        watchingLabel = Pixel.note("Watching for White bags"); // real text comes from applyWatched below
        section(bagsCard, watchingLabel, 4);
        JPanel grid = new JPanel(new TileGrid(7, 10)); // 7 across, fewer on a narrow window
        grid.setOpaque(false);
        BagType[] order = {BagType.WHITE, BagType.RED, BagType.ORANGE, BagType.GOLD, BagType.EGG, BagType.CYAN, BagType.BLUE,
                BagType.BOOSTED_WHITE, BagType.BOOSTED_RED, BagType.BOOSTED_ORANGE, BagType.BOOSTED_GOLD, BagType.BOOSTED_EGG, BagType.BOOSTED_CYAN, BagType.BOOSTED_BLUE};
        for (BagType type : order) {
            boolean on = Boolean.parseBoolean(settings.getProperty(type.settingKey(), String.valueOf(type.defaultOn)));
            Pixel.BagSlot slot = new Pixel.BagSlot(type, on);
            slot.addActionListener(e -> {
                applyWatched();
                saveSettings();
                if (slot.isSelected()) Squeak.play(type); // preview this bag's sound
            });
            bagBoxes.put(type, slot);
            // a box under each bag to turn its built-in sound off
            boolean soundOn = Boolean.parseBoolean(settings.getProperty(type.soundKey(), "true"));
            if (!soundOn) Squeak.muted.add(type);
            Pixel.SoundToggle sound = new Pixel.SoundToggle("Sound", soundOn);
            sound.setToolTipText("Play the pup's " + type.displayName + " bag sound (your own sound file still plays if it's off)");
            sound.addActionListener(e -> {
                if (sound.isSelected()) Squeak.muted.remove(type); else Squeak.muted.add(type);
                settings.setProperty(type.soundKey(), String.valueOf(sound.isSelected()));
                saveSettings();
                if (sound.isSelected()) Squeak.playDefault(type);
            });
            JPanel cell = new JPanel(new BorderLayout(0, 2));
            cell.setOpaque(false);
            JPanel slotWrap = new JPanel(new FlowLayout(FlowLayout.CENTER, 0, 0));
            slotWrap.setOpaque(false);
            slotWrap.add(slot);
            cell.add(slotWrap, BorderLayout.CENTER);
            cell.add(sound, BorderLayout.SOUTH);
            grid.add(cell);
        }
        grid.setAlignmentX(Component.LEFT_ALIGNMENT);
        bagsCard.add(Box.createVerticalStrut(14));
        bagsCard.add(fitsWidth(grid));
        applyWatched();   // (the Divine item sound moved to Alerts > Enchant alerts in 2.34.63)

        // only post bags to Discord with an item of at least this rarity (enchantment slots)
        JLabel rarityLabel = Pixel.label("Post to Discord only when an item is at least");
        section(bagsCard, rarityLabel, 16);
        JPanel rarityRow = new JPanel(new BorderLayout());
        rarityRow.setOpaque(false);
        int minR = minRarity();
        BagTracker.shinyAnyBag = minR == SHINY_ONLY;
        LogTabs.Segments rarityChips;
        rarityRow.add(rarityChips = new LogTabs.Segments(new String[]{"Any", "Uncommon", "Rare", "Legendary", "Divine", "Shiny only"}, minR, i -> {
            settings.setProperty("discord.minRarity", String.valueOf(i));
            BagTracker.shinyAnyBag = i == SHINY_ONLY;
            saveSettings();
            log(i == 0 ? "*wags* every watched bag goes to Discord again."
                    : i == SHINY_ONLY ? "*sparkly eyes* only bags with a shiny item go to Discord now, from every bag colour (the rest still show here)."
                    : "*sniffs carefully* only bags with a " + Enchant.values()[i].label + " or better item go to Discord now (the rest still show here).");
        }), BorderLayout.CENTER);
        rarityChips.setLayout(new WidgetBar.WrapLayout(6, 3)); // onto a second line on a narrow window
        rarityRow.setAlignmentX(Component.LEFT_ALIGNMENT);
        bagsCard.add(Box.createVerticalStrut(6));
        bagsCard.add(fitsWidth(rarityRow));

        // ---- Start / stop
        JPanel controls = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        controls.setOpaque(false);
        startButton = new Pixel.Button("Start watching", true);
        startButton.setFont(Cute.font(Font.BOLD, 14));
        startButton.setBorder(new EmptyBorder(10, 22, 13, 22));
        startButton.addActionListener(e -> { if (processor == null) startSniffer(); else stopSniffer(); });
        autoStartBox = new Pixel.Check("Start watching when the app opens", Boolean.parseBoolean(settings.getProperty("autostart", "false")));
        autoStartBox.addActionListener(e -> saveSettings());
        status = new Pixel.Status();
        status.set("Asleep", false);
        Squeak.enabled = Boolean.parseBoolean(settings.getProperty("sounds", "true"));
        SoundsPanel.load(settings);   // the sound picked for each alert (Alerts > Sounds)
        Squeak.pack = Squeak.Pack.of(settings.getProperty("sound.pack"));
        ChatPings.words = ChatPings.parse(settings.getProperty("chat.pings", ""));
        ChatPings.name = Boolean.parseBoolean(settings.getProperty("chat.pingName", "true"));
        ChatPings.whispers = Boolean.parseBoolean(settings.getProperty("chat.pingWhispers", "true"));
        ChatPings.saver = () -> {
            settings.setProperty("chat.pings", ChatPings.wordsText());
            settings.setProperty("chat.pingName", String.valueOf(ChatPings.name));
            settings.setProperty("chat.pingWhispers", String.valueOf(ChatPings.whispers));
            saveSettings();
        };
        try {
            Squeak.volume = Math.max(0, Math.min(100, Integer.parseInt(settings.getProperty("sound.volume", "100").trim())));
        } catch (NumberFormatException e) {
            Squeak.volume = 100;
        }
        Squeak.dungeonVolume = DungeonCalloutPanel.savedDungeonVolume(settings);
        soundBox = new Pixel.Check("Squeaks and boops", Squeak.enabled);
        soundBox.addActionListener(e -> { Squeak.enabled = soundBox.isSelected(); saveSettings(); if (Squeak.enabled) Squeak.boop(); });
        JPanel options = new JPanel();
        options.setLayout(new BoxLayout(options, BoxLayout.Y_AXIS));
        options.setOpaque(false);
        autoStartBox.setAlignmentX(Component.LEFT_ALIGNMENT);
        soundBox.setAlignmentX(Component.LEFT_ALIGNMENT);
        options.add(autoStartBox);
        if (WinStartup.supported()) {
            WinStartup.refresh(); // keeps it pointing at this folder if the pup was moved
            Pixel.Check withWindows = new Pixel.Check("Open " + AppName.get() + " when Windows starts", WinStartup.isOn());
            withWindows.setToolTipText("Tick \"Start watching when the app opens\" too, and it starts watching by itself");
            withWindows.addActionListener(e -> {
                String err = WinStartup.set(withWindows.isSelected());
                if (err != null) {
                    withWindows.setSelected(WinStartup.isOn());
                    log("*whimper* couldn't change starting with Windows: " + err);
                } else {
                    log(withWindows.isSelected() ? "*wags* I'll open by myself when Windows starts." : "*nods* I won't open by myself when Windows starts any more.");
                }
            });
            withWindows.setAlignmentX(Component.LEFT_ALIGNMENT);
            options.add(withWindows);
        }
        options.add(soundBox);
        // the same dark mode switch as on Settings
        heroDarkBox = new Pixel.Check("Dark mode", Theme.DARK);
        heroDarkBox.addActionListener(e -> {
            if (darkBox != null && darkBox.isSelected() != heroDarkBox.isSelected()) darkBox.doClick();
        });
        heroDarkBox.setAlignmentX(Component.LEFT_ALIGNMENT);
        options.add(heroDarkBox);
        Pixel.Check showPatsBox = new Pixel.Check("Show puppy pats", Boolean.parseBoolean(settings.getProperty("home.showPats", "false")));
        showPatsBox.setAlignmentX(Component.LEFT_ALIGNMENT);
        showPatsBox.setToolTipText("Show your personal Biscuit pats and the combined guild total above the watching button.");
        showPatsBox.addActionListener(e -> {
            settings.setProperty("home.showPats", String.valueOf(showPatsBox.isSelected()));
            saveSettings();
            if (patsDisplay != null) patsDisplay.setVisible(showPatsBox.isSelected());
            if (showPatsBox.isSelected()) fetchGuildPats();
        });
        options.add(showPatsBox);
        Pixel.Check sessionPatsBox = new Pixel.Check("Per-session pats only", Boolean.parseBoolean(settings.getProperty("home.patsSessionOnly", "false")));
        sessionPatsBox.setAlignmentX(Component.LEFT_ALIGNMENT);
        sessionPatsBox.setToolTipText("Show only how many times you've petted Biscuit since opening " + AppName.get() + ".");
        sessionPatsBox.addActionListener(e -> {
            settings.setProperty("home.patsSessionOnly", String.valueOf(sessionPatsBox.isSelected()));
            saveSettings();
            refreshPatsDisplay();
        });
        options.add(sessionPatsBox);
        // ---- the pup's own card: the pup, Start / Stop and the everyday switches
        Pixel.Card hero = Pixel.Card.column().withEars();
        header.setHero(true);
        header.setAlignmentX(Component.CENTER_ALIGNMENT);
        hero.add(Box.createVerticalGlue());
        hero.add(header);
        hero.add(Box.createVerticalStrut(6));
        patsDisplay = new JLabel();
        patsDisplay.setFont(Cute.font(Font.BOLD, 12));
        patsDisplay.setForeground(Pixel.PINK_INK);
        patsDisplay.setAlignmentX(Component.CENTER_ALIGNMENT);
        patsDisplay.setVisible(Boolean.parseBoolean(settings.getProperty("home.showPats", "false")));
        refreshPatsDisplay();
        hero.add(patsDisplay);
        hero.add(Box.createVerticalStrut(6));
        controls.setLayout(new FlowLayout(FlowLayout.CENTER, 0, 0));
        controls.add(startButton);
        controls.setAlignmentX(Component.CENTER_ALIGNMENT);
        controls.setMaximumSize(new Dimension(Integer.MAX_VALUE, controls.getPreferredSize().height));
        hero.add(controls);
        hero.add(Box.createVerticalStrut(12));
        JPanel optionsWrap = new JPanel(new FlowLayout(FlowLayout.CENTER, 0, 0));
        optionsWrap.setOpaque(false);
        optionsWrap.add(options);
        optionsWrap.setAlignmentX(Component.CENTER_ALIGNMENT);
        optionsWrap.setMaximumSize(new Dimension(Integer.MAX_VALUE, optionsWrap.getPreferredSize().height));
        hero.add(optionsWrap);
        hero.add(Box.createVerticalGlue());

        // side by side when there's room, the pup's card under the bags when the window is narrow
        JPanel topRow = new JPanel(new SideBySide(16, 1.35));
        topRow.setOpaque(false);
        topRow.add(bagsCard);
        topRow.add(hero);
        topRow.setAlignmentX(Component.LEFT_ALIGNMENT);
        topRow.addComponentListener(new java.awt.event.ComponentAdapter() {
            private int was = -1;

            @Override
            public void componentResized(java.awt.event.ComponentEvent e) {
                int h = topRow.getPreferredSize().height;
                if (h != was) { // it just stacked (or went back side by side): the page needs measuring again
                    was = h;
                    SwingUtilities.invokeLater(() -> {
                        topRow.revalidate();
                        sheet.revalidate();
                    });
                }
            }
        });
        home.add(topRow);

        buildGuildDeathHook(hooks);
        buildDiscordStatus(hooks);
        buildBackups(hooks);
        buildAccountMerge(hooks);
        cardify(hooks);

        // ---- Diary, with a few of today's numbers above it
        Pixel.Card diary = Pixel.Card.column();
        JPanel stats = new JPanel(new GridLayout(1, 3, 10, 0));
        stats.setOpaque(false);
        JLabel[] statNums = new JLabel[3];
        String[] statNames = {"white bags found", "UPE points", "guildmates here"};
        for (int i = 0; i < 3; i++) {
            final int si = i;
            // big pastel tiles (pink, peach, mint) with a little icon in a white circle
            final Color tileBg = i == 0 ? Pixel.PINK_SOFT : i == 1 ? Pixel.PEACH_SOFT : Pixel.MINT_SOFT;
            final Color tileInk = i == 0 ? Pixel.PINK_INK : i == 1 ? Pixel.PEACH_INK : Pixel.MINT_INK;
            final String tileIcon = i == 0 ? "bone" : i == 1 ? "upe" : "heart";
            JPanel tile = new JPanel(new BorderLayout(0, 0)) {
                @Override
                protected void paintComponent(Graphics g0) {
                    Graphics2D g = (Graphics2D) g0.create();
                    Cute.smooth(g);
                    g.setColor(tileBg);
                    g.fill(Pixel.round(0, 0, getWidth(), getHeight(), 24));
                    g.setColor(Pixel.SHEET);
                    g.fill(new java.awt.geom.Ellipse2D.Double(14, (getHeight() - 40) / 2.0, 40, 40));
                    Sidebar.icon(g, tileIcon, 24, (getHeight() - 20) / 2, tileInk, 20);
                    g.dispose();
                }
            };
            tile.setOpaque(false);
            tile.setBorder(new EmptyBorder(12, 66, 12, 13));
            statNums[i] = new JLabel("0");
            statNums[i].setFont(Cute.heavy(26));
            statNums[i].setForeground(tileInk);
            JLabel name = Pixel.note(statNames[i]);
            name.setFont(Cute.font(Font.BOLD, 11.5f));
            name.setForeground(tileInk);
            tile.add(statNums[i], BorderLayout.CENTER);
            tile.add(name, BorderLayout.SOUTH);
            stats.add(tile);
        }
        Timer statTimer = new Timer(2000, e -> {
            statNums[0].setText(String.valueOf(bagsToday));
            statNums[1].setText(String.valueOf(contest.total()));
            statNums[2].setText(String.valueOf(guildmatesHere()));
        });
        statTimer.setInitialDelay(0);
        statTimer.start();
        // Refresh the guild-wide Biscuit pat count while its display is enabled.
        Timer puppyPatsTimer = new Timer(60_000, e -> {
            if (Boolean.parseBoolean(settings.getProperty("home.showPats", "false"))) fetchGuildPats();
        });
        puppyPatsTimer.setInitialDelay(0);
        puppyPatsTimer.start();
        Timer upeRankTimer = new Timer(120_000, e -> askUpeRankSoon()); // the UPE page's guild rank, from Biscuit
        upeRankTimer.setInitialDelay(8000);
        upeRankTimer.start();
        section(diary, stats, 0);
        section(diary, new Pixel.Heading("pup diary", 2), 16);
        logArea = new JTextArea(7, 50);
        logArea.setEditable(false);
        logArea.setLineWrap(true);
        logArea.setWrapStyleWord(true);
        logArea.setFont(Cute.font(Font.PLAIN, 12));
        logArea.setForeground(Pixel.INK);
        logArea.setBackground(Pixel.SHEET);
        logArea.setBorder(new EmptyBorder(8, 10, 8, 10));
        logArea.setBorder(new EmptyBorder(4, 0, 4, 4));
        JScrollPane scroll = Pixel.scroll(logArea);
        scroll.setBorder(null);
        scroll.setAlignmentX(Component.LEFT_ALIGNMENT);
        diary.add(Box.createVerticalStrut(6));
        diary.add(scroll);
        diary.setAlignmentX(Component.LEFT_ALIGNMENT);
        home.add(Box.createVerticalStrut(16));
        home.add(diary);
        if (Theme.SLEEK) sleekSlot.add(new SleekHome(sleekCtl()), BorderLayout.CENTER);

        // Scroll the whole window when it's smaller than its contents (small screens, display scaling).
        JScrollPane windowScroll = new JScrollPane(root);
        windowScroll.setBorder(null);
        windowScroll.setOpaque(false);
        windowScroll.getViewport().setOpaque(false);
        windowScroll.getViewport().setScrollMode(JViewport.SIMPLE_SCROLL_MODE); // keeps the still background clean while scrolling
        windowScroll.setHorizontalScrollBarPolicy(ScrollPaneConstants.HORIZONTAL_SCROLLBAR_NEVER);
        windowScroll.getVerticalScrollBar().setUnitIncrement(24);
        windowScroll.getHorizontalScrollBar().setUnitIncrement(24);
        windowScroll.getVerticalScrollBar().setUI(new Pixel.ThinBar());
        windowScroll.getHorizontalScrollBar().setUI(new Pixel.ThinBar());
        windowScroll.getVerticalScrollBar().setOpaque(false);
        windowScroll.getHorizontalScrollBar().setOpaque(false);
        windowScroll.getVerticalScrollBar().setPreferredSize(new Dimension(12, 0));
        windowScroll.getHorizontalScrollBar().setPreferredSize(new Dimension(0, 12));
        backdrop.add(windowScroll, BorderLayout.CENTER);
        sidebar = new Sidebar(tabs, new String[]{"Home", "Loot", "Fights", "Me", "Chat", "Alerts", "UPE"}, header::currentFrame,
                () -> status == null ? "" : status.text(),
                this::sidebarDetail,
                () -> processor != null,
                () -> tabs.selected() == 0 && homeGroup.shown() == 1,
                () -> !"false".equals(settings.getProperty("ui.chatBadge", "true")),
                () -> { if (tabs.selected() != 0) tabs.select(0); else if (setupShowing) showPage(); homeGroup.jump(1); },
                () -> { if (tabs.selected() != 0) tabs.select(0); else if (setupShowing) showPage(); homeGroup.jump(0); },
                this::petBiscuit, () -> settings.getProperty("pup.pets", "0"));
        sidebar.onStatusClick = () -> connectionCheck(null);
        if (Theme.SLEEK) { // 2.34.71: the sleek looks' own navigation instead of the sidebar
            sleekNav = new SleekNav(Theme.MONO ? SleekNav.Mode.TOP : SleekNav.Mode.SIDE, tabs,
                    new String[]{"Home", "Loot", "Fights", "Me", "Chat", "Alerts", "UPE"},
                    () -> tabs.selected() == 0 && homeGroup.shown() == 1, () -> processor != null,
                    () -> { if (tabs.selected() != 0) tabs.select(0); else if (setupShowing) showPage(); homeGroup.jump(0); },
                    () -> { if (tabs.selected() != 0) tabs.select(0); else if (setupShowing) showPage(); homeGroup.jump(1); },
                    () -> { if (processor == null) startSniffer(); else stopSniffer(); },
                    () -> { if (findBox != null) findBox.requestFocusInWindow(); },
                    this::sleekStatusLine, header::currentFrame);
            backdrop.add(sleekNav, Theme.MONO ? BorderLayout.NORTH : BorderLayout.WEST);
        } else {
            backdrop.add(sidebar, BorderLayout.WEST);
        }
        // a narrow window gets the icons-only sidebar, and the search box shrinks (or steps aside) so the page's switch fits
        backdrop.addComponentListener(new java.awt.event.ComponentAdapter() {
            @Override
            public void componentResized(java.awt.event.ComponentEvent e) {
                sidebar.setCompact(backdrop.getWidth() < 940);
                if (sleekNav != null) sleekNav.setCompact(backdrop.getWidth() < (Theme.MONO ? 860 : 940));
                fitTopBar();
            }
        });
        GroupPage.onShow = () -> SwingUtilities.invokeLater(this::refreshTopBar);

        refreshTopBar();
        frame.setContentPane(backdrop);
        frame.pack();
        // Never open bigger than the screen; the contents scroll instead of getting squashed.
        Rectangle screen = GraphicsEnvironment.getLocalGraphicsEnvironment().getMaximumWindowBounds();
        boolean tooTall = frame.getHeight() > screen.height;
        int extra = tooTall ? windowScroll.getVerticalScrollBar().getPreferredSize().width : 0; // room for the scrollbar
        frame.setSize(Math.min(frame.getWidth() + extra, screen.width), Math.min(frame.getHeight(), screen.height));
        frame.setMinimumSize(new Dimension(Math.min(frame.getWidth(), 640), 280));
        frame.setLocationRelativeTo(null);
        root.setFocusable(true);
        int lastTab = java.util.Arrays.asList(tabNames).indexOf(settings.getProperty("ui.tab", "home"));
        if (lastTab > 0) {
            tabs.select(lastTab);
            showPage();
        }
        mainContent = backdrop;
        // 2.34.80: only with a working /pup link (locks the whole window until there is one)
        gateAtStart();
        // a fresh install starts with the first-time setup
        boolean firstRun = !"true".equals(settings.getProperty("setup.done")) && settings.getProperty("webhook.url", "").trim().isEmpty();
        if (firstRun && !LinkGate.locked) showSetup();
        // started by Windows (Start with Windows) or "Start in the tray": straight to the tray, watching
        boolean fromStartup = java.util.Arrays.asList(Updater.launchArgs == null ? new String[0] : Updater.launchArgs).contains("--startup");
        startedInTray = !firstRun && !LinkGate.locked && (fromStartup || "true".equals(settings.getProperty("tray.start"))) && Tray.show(trayHost, trayImage());
        if (!startedInTray) frame.setVisible(true);
        SingleInstance.ready(this::showWindow); // opening the pup again brings this one to the front
        if (overlay != null) overlay.start();
        root.requestFocusInWindow();

        flushEarlyLog();
        if (bg != null) {
            log("*sniff* found background.png in " + new File("").getAbsolutePath() + " (fit: " + settings.getProperty("background.fit") + ", position: " + settings.getProperty("background.position") + ", card opacity " + settings.getProperty("card.opacity") + "%)");
        } else {
            log("*tilts head* no background.png in " + new File("").getAbsolutePath() + ", so using the plain colour.");
        }
        log("*wags tail* " + AppName.get() + " " + UpdateCheck.name() + " is awake!");
        log("*wags tail* hi! press Start watching when you're ready (Settings > Connection check tests your /pup link).");
        packets.packetcapture.PacketProcessor.onBadDeath = () -> log("*tilts head* a death message came in that I couldn't fully read (the game may have changed it). Checking it anyway...");
        packets.packetcapture.PacketProcessor.onBadDeathBytes = (bytes, stoppedAt) -> {
            java.io.File f = DeathBytes.save(bytes, stoppedAt);
            if (f != null) log("*sniff* saved that death message for Sophie as " + f.getName() + " in the pup's folder (your account id is blanked out).");
        };
        int fix = contest.loadFix();
        if (fix > 0) {
            log("*happy wiggle* fixed your UPE total with the updated scoring rules: " + fix + (fix == 1 ? " missing point" : " missing points") + " added back. New total: " + contest.total() + " points.");
            saveSettings();
        }
        int joinFix = contest.repairJoinedRun();
        if (joinFix != 0) {
            log("*tilts head* UPE: I checked your put-back run again and " + (joinFix > 0 ? "gave back " + joinFix : "took off " + (-joinFix))
                    + (Math.abs(joinFix) == 1 ? " point" : " points") + ". New total: " + contest.total() + " points.");
            saveSettings();
        }
        int reskinFix = contest.loadReskinFix();
        if (reskinFix > 0) {
            log("*tilts head* UPE: reskins now count as their original item, and reskins of tiered gear don't count, so I took "
                    + reskinFix + (reskinFix == 1 ? " point" : " points") + " off your total. New total: " + contest.total() + " points (same as Biscuit's).");
            saveSettings();
        }
        if (autoStartBox.isSelected() || startedInTray) startSniffer();
        watchForStalls();
        if (startedInTray) log("*curls up by the clock* started in the tray and watching for bags. Double-click my tray icon to open me.");
    }

    /** Holds the window's contents: fills the window when there's room, scrolls when there isn't. */
    private static class FitPanel extends JPanel implements Scrollable {
        @Override public Dimension getPreferredScrollableViewportSize() { return getPreferredSize(); }
        @Override public int getScrollableUnitIncrement(Rectangle r, int o, int d) { return 24; }
        @Override public int getScrollableBlockIncrement(Rectangle r, int o, int d) { return o == SwingConstants.VERTICAL ? r.height - 40 : r.width - 40; }
        // Always fill the window's width (no sideways scrolling). Switching between the two made the
        // scrollbars appear and disappear in a loop, which flashed.
        @Override public boolean getScrollableTracksViewportWidth() {
            return true;
        }
        @Override public boolean getScrollableTracksViewportHeight() {
            return getParent() instanceof JViewport && getParent().getHeight() >= getPreferredSize().height;
        }
    }

    /** Smoothly resizes the picture (in steps when shrinking a lot, so it stays sharp instead of grainy). */
    static java.awt.image.BufferedImage scalePicture(java.awt.image.BufferedImage src, int w, int h) {
        java.awt.image.BufferedImage cur = src;
        int cw = src.getWidth(), ch = src.getHeight();
        do {
            cw = Math.max(w, cw / 2);
            ch = Math.max(h, ch / 2);
            if (cw < w) cw = w;
            if (ch < h) ch = h;
            if (cur.getWidth() <= w * 2 && cur.getHeight() <= h * 2) { cw = w; ch = h; }
            java.awt.image.BufferedImage next = new java.awt.image.BufferedImage(cw, ch, java.awt.image.BufferedImage.TYPE_INT_ARGB);
            Graphics2D g = next.createGraphics();
            g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR);
            g.setRenderingHint(RenderingHints.KEY_RENDERING, RenderingHints.VALUE_RENDER_QUALITY);
            g.drawImage(cur, 0, 0, cw, ch, null);
            g.dispose();
            cur = next;
        } while (cw != w || ch != h);
        return cur;
    }

    /**
     * Loads background.png from the folder the app runs in, or returns null if there isn't one. A picture bigger than
     * your biggest screen is shrunk once to just cover it: the window can never show more than that, and the picture
     * stays in memory the whole time the pup runs (a big photo is 50-100 MB at full size).
     */
    private static java.awt.image.BufferedImage loadBackground() {
        try {
            File f = new File("background.png");
            if (!f.exists()) return null;
            java.awt.image.BufferedImage img = javax.imageio.ImageIO.read(f);
            if (img == null) return null;
            int sw = 0, sh = 0;
            try {
                for (GraphicsDevice d : GraphicsEnvironment.getLocalGraphicsEnvironment().getScreenDevices()) {
                    java.awt.DisplayMode m = d.getDisplayMode();   // real pixels, whatever the Windows scaling
                    sw = Math.max(sw, m.getWidth());
                    sh = Math.max(sh, m.getHeight());
                }
            } catch (Throwable ignored) {
            }
            return shrinkToCover(img, sw, sh);
        } catch (Exception ignored) {
        }
        return null;
    }

    /** The picture shrunk (keeping its shape) to just cover a w x h screen; unchanged if it's no bigger than that. */
    static java.awt.image.BufferedImage shrinkToCover(java.awt.image.BufferedImage img, int w, int h) {
        if (img == null || w <= 0 || h <= 0) return img;
        double k = Math.max(w / (double) img.getWidth(), h / (double) img.getHeight());
        if (k >= 1) return img;
        int nw = Math.max(1, (int) Math.ceil(img.getWidth() * k)), nh = Math.max(1, (int) Math.ceil(img.getHeight() * k));
        return scalePicture(img, nw, nh);
    }

    /**
     * Proc cooldowns for the overlay, from the account you're playing now (the one the game spoke to last). The game
     * updates you several times a second in every area, so 8 s of quiet means it's closed (or you logged out): hide.
     */
    private java.util.List<ProcWatch.Row> procRows() {
        Account best = null;
        for (Account a : accounts) if (a.procs != null && (best == null || a.procs.lastSeen() > best.procs.lastSeen())) best = a;
        if (best == null || !ProcWatch.live(best.procs.lastSeen(), System.currentTimeMillis())) return new java.util.ArrayList<>();
        return shownProcs(best.procs.rows(), settings);
    }

    /** 2.34.70: only the items switched on to show ("proc.show.MATRIX" and so on, all on unless turned off). */
    static java.util.List<ProcWatch.Row> shownProcs(java.util.List<ProcWatch.Row> rows, java.util.Properties s) {
        java.util.List<ProcWatch.Row> out = new java.util.ArrayList<>();
        for (ProcWatch.Row r : rows) if (!"false".equals(s.getProperty("proc.show." + r.family.name()))) out.add(r);
        return out;
    }

    /**
     * 2.34.70: a sound switch for one item ("proc.sound.MATRIX"): your choice for that item, else the old shared switch
     * ("proc.sound"), so nothing changes until you set them one by one.
     */
    static boolean procSetting(java.util.Properties s, String key, ProcWatch.Family f) {
        String own = s.getProperty(key + "." + f.name());
        return own != null ? "true".equals(own) : "true".equals(s.getProperty(key));
    }

    private static void section(JPanel page, JComponent c, int gapAbove) {
        if (gapAbove > 0) page.add(Box.createVerticalStrut(gapAbove));
        c.setAlignmentX(Component.LEFT_ALIGNMENT);
        c.setMaximumSize(new Dimension(Integer.MAX_VALUE, c.getPreferredSize().height));
        page.add(c);
    }

    // ---------------------------------------------------------------- actions

    private void applyWatched() {
        Set<BagType> on = EnumSet.noneOf(BagType.class);
        for (Map.Entry<BagType, AbstractButton> e : bagBoxes.entrySet()) if (e.getValue().isSelected()) on.add(e.getKey());
        watchedBags = on;
        for (Account a : accounts) a.bags.setWatched(on);
        if (watchingLabel != null) {
            List<String> names = new java.util.ArrayList<>();
            for (BagType t : BagType.values()) if (on.contains(t)) names.add(t.displayName);
            String list = names.size() <= 1 ? String.join("", names)
                    : String.join(", ", names.subList(0, names.size() - 1)) + " and " + names.get(names.size() - 1);
            watchingLabel.setText(names.isEmpty() ? "Not watching any bags. Pick at least one." : "Watching for " + list + " bags.");
        }
    }

    private void sendTest() {
        String url = urlField.getText().trim();
        if (!checkUrl(url)) return;
        saveSettings();
        log("*runs off to Discord with a test post*");
        byte[] shot = null;
        if (shotBox != null && shotBox.isSelected()) {
            shot = GameShot.capture();
            if (shot == null) log("*tilts head* no game picture in the test post: " + GameShot.lastProblem + ". Open the game and try again.");
        }
        webhook.sendTest(url, pingField.getText().trim(), shot);
    }

    private boolean checkUrl(String url) {
        if (DiscordWebhook.isValidUrl(url)) return true;
        CuteDialog.showMessageDialog(frame,
                "That doesn't look like a Discord webhook URL.\n\n"
                        + "In Discord: Server Settings > Integrations > Webhooks > New Webhook > Copy Webhook URL.\n"
                        + "It should start with https://discord.com/api/webhooks/\n\n"
                        + "Or type /pup link in Discord and paste the Biscuit link it gives you.",
                "Webhook URL", JOptionPane.WARNING_MESSAGE);
        return false;
    }

    private void startSniffer() {
        if (processor != null) return;
        if (LinkGate.locked) {   // 2.34.80: no watching without a working /pup link
            showWindow();
            return;
        }
        saveSettings();
        if (!DiscordWebhook.isValidUrl(urlField.getText().trim())) {
            log("*tilts head* no webhook URL yet, so i'll only bark in here, not in Discord.");
        }
        router.reset();
        processor = new PacketProcessor();
        processor.setDaemon(true);
        processor.start();
        startButton.setText("Stop watching");
        sleekWatchStart = System.currentTimeMillis();
        header.setWatching(true);
        status.set(bagsToday == 0 ? "Watching" : foundText(), true);
        log("*sniff sniff* watching for bags. If you're already in game, change area once (the Nexus works) so I can catch up.");
        Tray.refresh();
        // can't see the game after a while? work out why
        final PacketProcessor watching = processor;
        final long since = System.currentTimeMillis();
        Thread check = new Thread(() -> {
            try {
                Thread.sleep(45_000);
            } catch (InterruptedException e) {
                return;
            }
            if (processor != watching || PacketProcessor.lastPacketAt >= since) return;
            log("*tilts head* I've been watching for 45 seconds and haven't seen the game yet. Checking why...");
            for (String l : NetCheck.run()) log("*sniff* " + l);
        }, "net check");
        check.setDaemon(true);
        check.start();
    }

    /**
     * The capture listens on every network adapter at first, then keeps only the one the game's traffic came through.
     * If that adapter goes quiet (Wi-Fi switched, a VPN turned on or off, the PC woke from sleep) the pup would sit on
     * it for hours seeing nothing while the game carries on. So: when it's watching, has seen the game before, hasn't
     * seen a packet for 90 seconds and the game is still running, it starts listening again on every adapter. Once
     * per stall, then again every 10 minutes if that didn't help (the game sitting on its login screen sends nothing).
     */
    private void watchForStalls() {
        Thread t = new Thread(() -> {
            long kicked = 0;
            while (true) {
                try {
                    Thread.sleep(15_000);
                } catch (InterruptedException e) {
                    return;
                }
                final PacketProcessor p = processor;
                long seen = PacketProcessor.lastPacketAt;
                long now = System.currentTimeMillis();
                if (p == null || seen == 0 || now - seen < 90_000) continue;
                if (kicked > seen && now - kicked < 10 * 60_000) continue;
                if (!NetCheck.gameRunning()) continue;
                kicked = now;
                final long quiet = (now - seen) / 1000;
                SwingUtilities.invokeLater(() -> {
                    if (processor != p) return;
                    log("*perks ears* the game's open but I haven't heard from it for " + (quiet >= 120 ? quiet / 60 + " minutes" : quiet + " seconds")
                            + " (maybe your internet changed, or the PC slept). Listening again on all your network adapters: "
                            + "change area once if I don't pick you up.");
                    try {
                        p.stopSniffer();
                    } catch (Exception e) {
                        // it was stuck anyway
                    }
                    router.reset();
                    processor = new PacketProcessor();
                    processor.setDaemon(true);
                    processor.start();
                });
            }
        }, "capture watchdog");
        t.setDaemon(true);
        t.start();
    }

    private void stopSniffer() {
        if (processor == null) return;
        try {
            processor.stopSniffer();
        } catch (Exception e) {
            log("*whimper* trouble stopping: " + e);
        }
        processor = null;
        startButton.setText("Start watching");
        sleekWatchStart = 0;
        header.setWatching(false);
        status.set("Asleep", false);
        log("*curls up* nap time~ zzz");
        Tray.refresh();
    }

    private String foundText() {
        return "Watching, " + bagsToday + (bagsToday == 1 ? " bag" : " bags") + " found";
    }

    private void onBag(Account account, BagDrop drop) {
        drop.note = droughtNote(drop);
        // 2.34.63: an enchant from your enchant alerts
        EnchantAlerts.Match wanted = EnchantAlerts.match(EnchantAlerts.parse(settings.getProperty("enchant.alerts", "")), drop);
        if (wanted != null) {
            drop.enchantAlert = wanted.line();
            if (!"false".equals(settings.getProperty("enchant.discord", "true"))) {
                String line = "\u2728 **Enchant you wanted:** " + wanted.line();
                drop.detail = drop.detail == null || drop.detail.isEmpty() ? line : drop.detail + "\n" + line;
            }
        }
        if (overlay != null) overlay.noteBag(drop);
        SwingUtilities.invokeLater(() -> header.setLastWhite(lastDrop("white")));
        String items = String.join(", ", drop.itemNames());
        boolean whiteBag = drop.type == BagType.WHITE || drop.type == BagType.BOOSTED_WHITE;
        ActivityFeed.add(items.isEmpty() ? drop.bagName + " bag" : items,
                drop.bagName + " bag · " + (drop.mapName.isEmpty() ? "?" : drop.mapName) + (drop.newToCollection.isEmpty() ? "" : " · new for you"),
                whiteBag ? ActivityFeed.Kind.WHITE : ActivityFeed.Kind.BAG, whiteBag ? "White" : drop.bagName, new Color(drop.type.color));
        log((accounts.size() > 1 ? account.prefix() : "") + "*BARK BARK!* " + drop.bagName + " bag in " + (drop.mapName.isEmpty() ? "?" : drop.mapName) + "!!" + (items.isEmpty() ? "" : " " + items)
                + (drop.note == null ? "" : "\n    " + drop.note)
                + (drop.newToCollection.isEmpty() ? "" : "\n    *gasp* new for your collection: " + String.join(", ", drop.newToCollection) + "!"), account);
        SwingUtilities.invokeLater(() -> {
            bagsToday++;
            if (processor != null) status.set(foundText(), true);
            if (header != null) header.celebrate();
            if (account.bagLog != null) {
                account.bagLog.add(drop);
                bumpTab(account, java.util.Arrays.asList(tabNames).indexOf("loot"));
            }
        });
        String url = postUrl("", null);
        // UPE "Contest only": while the contest runs, the normal bag posts take a break (the contest posts carry on)
        if (contest.on() && contest.charId() >= 0 && "true".equals(settings.getProperty("contest.only"))) url = "";
        int min = minRarity();
        boolean rareEnough = min == 0;
        for (ItemInfo it : drop.items()) {
            if (min == SHINY_ONLY ? LootBook.isShiny(it.id) : it.enchant.ordinal() >= min && it.enchant != Enchant.NONE) rareEnough = true;
        }
        if (!rareEnough && DiscordWebhook.isValidUrl(url)) {
            log(min == SHINY_ONLY ? "*sniffs* no shiny item in it, so it stays off Discord."
                    : "*sniffs* nothing " + Enchant.values()[min].label + " or better in it, so it stays off Discord.");
        }
        // the sound first: the screenshot and post can take a moment (2.34.26)
        Squeak.play(drop.type);
        if (wanted != null) {
            log("*ears perk up* an enchant you wanted: " + wanted.line() + "!");
            String sound = wanted.rule.sound;
            new javax.swing.Timer(700, e -> EnchantAlerts.play(sound)) {{ setRepeats(false); }}.start(); // after the bag's own sound
        }
        trayBag(drop);
        if (rareEnough && DiscordWebhook.isValidUrl(url)) {
            String postTo = url;
            boolean shot = shotBox != null && shotBox.isSelected();
            BAG_WORK.execute(() -> {
                if (shot) {
                    drop.gameShot = GameShot.capture();
                    if (drop.gameShot == null && GameShot.lastProblem != null) {
                        log("*tilts head* no game picture this time: " + GameShot.lastProblem + ".");
                    }
                }
                webhook.sendBag(postTo, settings.getProperty("ping.userId", ""), drop);
            });
        }
        checkBadges(account);
    }

    /** Bag screenshots and posts, one at a time, away from the game reading. */
    private static final java.util.concurrent.ExecutorService BAG_WORK = java.util.concurrent.Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "bag posts");
        t.setDaemon(true);
        return t;
    });

    /** The rarity filter's last choice: only bags with a shiny item. */
    private static final int SHINY_ONLY = 5;

    private int minRarity() {
        try {
            int v = Integer.parseInt(settings.getProperty("discord.minRarity", "0"));
            return v >= 0 && v <= SHINY_ONLY ? v : 0;
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    private void onChat(Account account, ChatLog.Line line) {
        String why = ChatPings.reason(line, account.chat.myName());
        if (why != null) {
            ChatPings.chime();
            String where = line.kind == ChatLog.Kind.GUILD ? " in guild chat" : line.kind == ChatLog.Kind.PARTY ? " in party chat" : "";
            String who = line.kind == ChatLog.Kind.WHISPER ? line.other : line.name;
            log((accounts.size() > 1 ? account.prefix() : "") + "*ears perk* " + (who.isEmpty() ? "Someone" : who)
                    + (why.equals("a whisper") ? " whispered you" : " said " + why + where));
        }
        SwingUtilities.invokeLater(() -> {
            if (account.chatPanel == null) return;
            account.chatPanel.added(line);
            if (line.kind == ChatLog.Kind.WHISPER || line.kind == ChatLog.Kind.GUILD || line.kind == ChatLog.Kind.PARTY) bumpTab(account, java.util.Arrays.asList(tabNames).indexOf("chat"));
        });
    }

    /** A realm event: listed on the Events tab; the ones you ticked also squeak and go in the diary. */
    private void onEvent(Account account, EventTracker.Entry e) {
        if ("false".equals(settings.getProperty("realm.events.on", "true")) || !EventTracker.pings(e.name)) return;
        e.pinged = true;
        RealmEventsPanel.play(settings.getProperty("realm.events.sound", "Howl"), e.name);
        if (!"false".equals(settings.getProperty("realm.events.toast", "true"))) {
            String how = e.how.isEmpty() ? "" : e.how.iterator().next();
            String why = how.equals("your quest arrow") ? "Your quest arrow points to it" : how.equals("came into view") ? "It's on your screen"
                    : how.equals("Oryx announced it") ? "Oryx announced it" : how.equals("game notification") ? "The game announced it" : "Spotted";
            DungeonCallout.showToast(e.name + " is up!", why + (e.map.isEmpty() ? "" : " · " + e.map), false);
        }
        log((accounts.size() > 1 ? account.prefix() : "") + "*ears up* " + e.name + "!" + (e.map.isEmpty() ? "" : " in " + e.map)
                + " (" + String.join(", ", e.how) + ")");
        SwingUtilities.invokeLater(() -> bumpTab(account, java.util.Arrays.asList(tabNames).indexOf("chat")));
    }

    // ---------------------------------------------------------------- accounts

    /** Makes another account with its own pages (from any thread). */
    private Account addAccount() {
        Account a = new Account(accounts.size(), host);
        Runnable ui = () -> {
            a.buildPanels();
            for (JComponent page : new JComponent[]{a.bagLog, a.chatPanel, a.dpsPanel, a.aboutPanel, a.questsPanel, a.vaultPage, a.lootPage, a.bookPage, a.finderPage, a.dungeonPage, a.killsPage, a.puzzlePage, a.badgesPage, a.wardrobePage, a.titlesPage, a.eventsPage, a.famePage, a.tradesPage, a.chestPage, a.holidayPage, a.fameBonusPage, a.playersPage, a.treasuryPage, a.dpsCalcPage, a.charactersPage, a.lootHistoryPage, a.shinyPage, a.contestPage, a.realmsPage}) {
                if (page == null) continue;   // a tab that's switched off (Features)
                page.putClientProperty("pixel.ownScroll", Boolean.TRUE); // these scroll inside themselves
            }
            // related pages share a tab, with a switch along the top
            // related pages share a tab, with a switch along the top (and a second switch for close relatives)
            GroupPage bags = a.bagsGroup = new GroupPage(new String[]{"This session", "History"}, a.bagLog, a.lootHistoryPage);
            GroupPage collection = a.collectionGroup = new GroupPage(new String[]{"Items", "Shinies", "Dungeons", "Holidays", "Quest Chests"},
                    a.bookPage, a.shinyPage, a.dungeonPage, a.holidayPage, a.chestPage);
            a.lootGroup = new GroupPage(new String[]{"Bags", "Stats", "Collection", "Item finder", "Total loot"}, bags, a.lootPage, collection,
                    a.finderPage, a.totalPage);
            a.totalPage.showBags = name -> {   // click an item: those bags, in Bags > History
                a.lootGroup.jump(0);
                a.bagsGroup.jump(1);
                a.lootHistoryPage.search(name);
            };
            a.finderPage.showInCollection = q -> {
                a.lootGroup.jump(2);
                a.collectionGroup.jump(0);
                a.bookPage.search(q);
            };
            a.fightsGroup = new GroupPage(new String[]{"DPS", "History", "Boss Kills", "DPS Calc", "Puzzle"}, a.dpsPanel, a.fightHistoryPage, a.killsPage, a.dpsCalcPage, a.puzzlePage);
            a.badgesPage.checkNow = () -> checkBadges(a); // opening Badges unlocks anything newly earned
            GroupPage chars = new GroupPage(new String[]{"This character", "All characters"}, a.aboutPanel, a.charactersPage);
            GroupPage fame = new GroupPage(new String[]{"Fame", "Fame Bonuses"}, a.famePage, a.fameBonusPage);
            GroupPage badges = new GroupPage(new String[]{"Badges", "Titles", "Wardrobe"}, a.badgesPage, a.titlesPage, a.wardrobePage);
            a.meGroup = new GroupPage(new String[]{"Characters", "Quests", "Fame", "Vault", "Badges"}, chars, a.questsPanel, fame, a.treasuryPage, badges);
            a.chatGroup = Features.REALM_FEEDS
                    ? new GroupPage(new String[]{"Chat", "Trades", "Players", "Events", "Realms"}, a.chatPanel, a.tradesPage, a.playersPage, a.eventsPage, a.realmsPage)
                    : new GroupPage(new String[]{"Chat", "Trades", "Players"}, a.chatPanel, a.tradesPage, a.playersPage);
            for (JComponent page : new JComponent[]{bags, collection, chars, fame, badges, a.lootGroup, a.fightsGroup, a.meGroup, a.chatGroup}) {
                page.putClientProperty("pixel.ownScroll", Boolean.TRUE);
            }
            sheet.add(a.lootGroup, "loot@" + a.index);
            sheet.add(a.fightsGroup, "fights@" + a.index);
            sheet.add(a.meGroup, "me@" + a.index);
            sheet.add(a.chatGroup, "chat@" + a.index);
            sheet.add(a.contestPage, "UPE@" + a.index);
        };
        if (SwingUtilities.isEventDispatchThread()) ui.run();
        else {
            try {
                SwingUtilities.invokeAndWait(ui);
            } catch (Exception e) {
                e.printStackTrace();
            }
        }
        accounts.add(a);
        if (a.index > 0) log("*ears perk up* another game account! The pup shows whichever one you're playing.");
        return a;
    }

    /** The header search: bags you've had with it (Loot > Bags > All time), else the collection, else the player. */
    /** What the search box's drop-down lists for what you've typed so far. */
    private java.util.List<SearchPopup.Result> searchResults(String q) {
        java.util.List<SearchPopup.Result> out = new java.util.ArrayList<>();
        Account a = selected;
        if (a == null) return out;
        String lower = q.toLowerCase(java.util.Locale.ROOT);
        int loot = java.util.Arrays.asList(tabNames).indexOf("loot");
        for (ItemInfo it : Contest.find(q, 4)) {
            final String name = it.name;
            boolean had = a.lootHistoryPage.has(name);
            java.awt.image.BufferedImage pic = null;
            try {
                pic = AboutMe.sprite(it.id, 32);
            } catch (RuntimeException ignored) {
            }
            out.add(new SearchPopup.Result("Items", name, had ? "You've had this one" + (it.rarity.isEmpty() ? "" : " · " + it.rarity)
                    : "In the collection" + (it.rarity.isEmpty() ? "" : " · " + it.rarity), had ? "Loot" : "Collection", pic, () -> {
                tabs.select(loot);
                if (had) {
                    a.lootGroup.jump(0);
                    a.bagsGroup.jump(1);
                    a.lootHistoryPage.search(name);
                } else {
                    a.lootGroup.jump(2);
                    a.collectionGroup.jump(0);
                    a.bookPage.search(name);
                }
            }));
        }
        int n = 0;
        for (PlayersTracker.Player p : a.players.players()) {
            String name = p.name();
            if (name.isEmpty() || !name.toLowerCase(java.util.Locale.ROOT).contains(lower) || n >= 4) continue;
            n++;
            String cls = AboutMe.objectName(p.thing.objectType, "");
            java.awt.image.BufferedImage pic = null;
            try {
                pic = AboutMe.sprite(p.thing.objectType, 32);
            } catch (RuntimeException ignored) {
            }
            out.add(new SearchPopup.Result("Players", name, "Near you now" + (cls.isEmpty() ? "" : " · " + cls), "Players", pic, () -> {
                tabs.select(java.util.Arrays.asList(tabNames).indexOf("chat"));
                a.chatGroup.jump(2);
            }));
        }
        java.util.List<Object[]> roots = new java.util.ArrayList<>();
        java.util.List<String> order = java.util.Arrays.asList(tabNames);
        Object[][] tabsHere = {{"home", homeGroup}, {"alerts", alertsGroup}, {"loot", a.lootGroup}, {"fights", a.fightsGroup},
                {"me", a.meGroup}, {"chat", a.chatGroup}};
        for (Object[] t : tabsHere) {
            int i = order.indexOf((String) t[0]);
            if (i >= 0 && t[1] instanceof JComponent) roots.add(new Object[]{i, i < TITLES.length ? TITLES[i] : (String) t[0], t[1]});
        }
        for (SettingsSearch.Hit h : SettingsSearch.find(q, roots, 4)) {
            out.add(new SearchPopup.Result("Settings", h.text, h.where, "Settings", null, () -> {
                tabs.select(h.tab);
                SettingsSearch.go(h);
            }));
        }
        out.add(new SearchPopup.Result("Everything", "Search for \"" + q + "\"", "Your loot history, the collection and dungeons", "Loot", null,
                () -> findThing(q)));
        return out;
    }

    private void findThing(String text) {
        String q = text == null ? "" : text.trim();
        if (q.isEmpty() || selected == null) return;
        Account a = selected;
        String lower = q.toLowerCase(java.util.Locale.ROOT);
        for (PlayersTracker.Player p : a.players.players()) {
            if (p.name().toLowerCase(java.util.Locale.ROOT).contains(lower)) {
                tabs.select(java.util.Arrays.asList(tabNames).indexOf("chat"));
                a.chatGroup.jump(2);
                return;
            }
        }
        tabs.select(java.util.Arrays.asList(tabNames).indexOf("loot"));
        if (a.lootHistoryPage.has(q)) {
            a.lootGroup.jump(0);
            a.bagsGroup.jump(1);
            a.lootHistoryPage.search(q);
        } else {
            a.lootGroup.jump(2);
            a.collectionGroup.jump(0);
            a.bookPage.search(q);
        }
    }

    /** Counts something new on a tab, on the account's own badges if another account is showing (Swing thread). */
    private void bumpTab(Account account, int tab) {
        if (account == selected) {
            tabs.bump(tab);
        } else {
            account.unread[tab] = Math.min(99, account.unread[tab] + 1);
        }
    }

    /**
     * Turns a long page of headed sections into a card per section, with a list of the sections down the left that
     * jumps to each one (Settings).
     */
    private static void cardify(JPanel page) {
        java.util.List<Pixel.Card> cards = new java.util.ArrayList<>();
        java.util.List<String> names = new java.util.ArrayList<>();
        Pixel.Card cur = null;
        Component[] kids = page.getComponents();
        for (int i = 0; i < kids.length; i++) {
            Component k = kids[i];
            boolean nextIsHeading = i + 1 < kids.length && kids[i + 1] instanceof Pixel.Heading;
            if (k instanceof Box.Filler && (nextIsHeading || cur == null)) continue; // the gap before a heading becomes the gap between cards
            if (k instanceof Pixel.Heading || cur == null) {
                cur = Pixel.Card.column();
                cur.setAlignmentX(Component.LEFT_ALIGNMENT);
                cards.add(cur);
                names.add(k instanceof Pixel.Heading ? Pixel.titleCase(((Pixel.Heading) k).headingText()) : "General");
            }
            // a row of things side by side wraps onto another line on a narrow window, instead of being cut off
            if (k instanceof JPanel && ((JPanel) k).getLayout() != null && ((JPanel) k).getLayout().getClass() == FlowLayout.class) {
                FlowLayout fl = (FlowLayout) ((JPanel) k).getLayout();
                ((JPanel) k).setLayout(new WidgetBar.WrapLayout(fl.getHgap(), Math.max(4, fl.getVgap())));
                k.setMaximumSize(null);
            }
            cur.add(k);
        }
        page.removeAll();
        JPanel column = new JPanel();
        column.setOpaque(false);
        column.setLayout(new BoxLayout(column, BoxLayout.Y_AXIS));
        Pixel.Card nav = Pixel.Card.column();
        nav.setBorder(new EmptyBorder(10, 8, 12, 8));
        java.util.List<JComponent> links = new java.util.ArrayList<>();
        for (int i = 0; i < cards.size(); i++) {
            Pixel.Card c = cards.get(i);
            if (i > 0) column.add(Box.createVerticalStrut(14));
            column.add(c);
            final String name = names.get(i);
            JComponent link = new JComponent() {
                boolean over;

                {
                    setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
                    setAlignmentX(LEFT_ALIGNMENT);
                    setToolTipText(null);
                    addMouseListener(new java.awt.event.MouseAdapter() {
                        @Override public void mouseEntered(java.awt.event.MouseEvent e) { over = true; repaint(); }
                        @Override public void mouseExited(java.awt.event.MouseEvent e) { over = false; repaint(); }
                        @Override public void mousePressed(java.awt.event.MouseEvent e) {
                            Squeak.boop();
                            c.scrollRectToVisible(new Rectangle(0, -10, c.getWidth(), Math.min(c.getHeight() + 10, 600)));
                        }
                    });
                }

                @Override public Dimension getPreferredSize() { return new Dimension(170, 34); }
                @Override public Dimension getMaximumSize() { return new Dimension(Integer.MAX_VALUE, 34); }

                @Override
                protected void paintComponent(Graphics g0) {
                    Graphics2D g = (Graphics2D) g0.create();
                    Cute.smooth(g);
                    if (over) {
                        g.setColor(Pixel.LAV_SOFT);
                        g.fill(Pixel.round(0, 0, getWidth(), getHeight(), 10));
                    }
                    g.setFont(Cute.font(Font.BOLD, 13));
                    g.setColor(over ? Pixel.INK : Pixel.MUTED);
                    FontMetrics fm = g.getFontMetrics();
                    g.drawString(name, 12, (getHeight() - fm.getHeight()) / 2 + fm.getAscent());
                    g.dispose();
                }
            };
            links.add(link);
            nav.add(link);
        }
        page.setLayout(new BorderLayout(16, 0));
        JPanel navWrap = new JPanel(new BorderLayout());
        navWrap.setOpaque(false);
        navWrap.add(nav, BorderLayout.NORTH);
        page.add(navWrap, BorderLayout.WEST);
        page.add(column, BorderLayout.CENTER);
        page.putClientProperty("pixel.bare", true);
        // on a narrow window the cards need the whole width: the list of sections steps aside
        page.addComponentListener(new java.awt.event.ComponentAdapter() {
            @Override
            public void componentResized(java.awt.event.ComponentEvent e) {
                boolean show = page.getWidth() >= 860;
                if (navWrap.isVisible() != show) navWrap.setVisible(show);
                // wrapped rows measure their height from their new width: lay out again once they have it
                SwingUtilities.invokeLater(() -> {
                    invalidateAll(page);
                    page.revalidate();
                    SwingUtilities.invokeLater(() -> {
                        invalidateAll(page);
                        page.revalidate();
                    });
                });
            }
        });
    }

    /**
     * Lets something that wraps (the bag grid, the rarity chips) take the width it's given and be as tall as that
     * makes it, measuring again when the window is resized.
     */
    private JComponent fitsWidth(JComponent c) {
        c.addComponentListener(new java.awt.event.ComponentAdapter() {
            private int was = -1;

            @Override
            public void componentResized(java.awt.event.ComponentEvent e) {
                int h = c.getPreferredSize().height;
                if (h != was) {
                    was = h;
                    SwingUtilities.invokeLater(() -> {
                        for (Container p = c; p != null; p = p.getParent()) {
                            p.invalidate();
                            if (p == sheet) break;
                        }
                        sheet.revalidate();
                        sheet.repaint();
                    });
                }
            }
        });
        JPanel holder = new JPanel(new BorderLayout()) {
            @Override
            public Dimension getMaximumSize() {
                return new Dimension(Integer.MAX_VALUE, getPreferredSize().height);
            }

            @Override
            public Dimension getMinimumSize() {
                return new Dimension(0, getPreferredSize().height);
            }
        };
        holder.setOpaque(false);
        holder.add(c, BorderLayout.CENTER);
        holder.setAlignmentX(Component.LEFT_ALIGNMENT);
        return holder;
    }

    /** Marks a whole tree of components as needing measuring again (revalidate only goes upwards). */
    private static void invalidateAll(Component c) {
        c.invalidate();
        if (c instanceof Container) for (Component k : ((Container) c).getComponents()) invalidateAll(k);
    }

    /** Players from your guild in view right now (for the number on Home). */
    private int guildmatesHere() {
        Account a = selected;
        if (a == null || processor == null) return 0;
        String guild = a.me.myGuild();
        if (guild == null || guild.isEmpty()) return 0;
        String me = a.me.myName();
        int n = 0;
        try {
            for (PlayersTracker.Player p : a.players.players())
                if (guild.equals(p.thing.s(packets.data.enums.StatType.GUILD_NAME_STAT).trim()) && !p.name().equals(me)) n++;
        } catch (RuntimeException ignored) {
        }
        return n;
    }

    /** The line under "Watching" in the sidebar: who, which server and where. */
    private String sidebarDetail() {
        Account a = selected;
        if (processor == null) return "Press Start watching";
        java.util.List<String> bits = new java.util.ArrayList<>();
        if (a != null) {
            if (!a.label().startsWith("Account ")) bits.add(a.label());
            if (a.server != null && !a.server.isEmpty()) bits.add(a.server);
            String place = a.visitMap();
            if (place != null && !place.isEmpty()) bits.add(place);
        }
        return bits.isEmpty() ? "Waiting for the game" : String.join(" · ", bits);
    }

    private static final String[] TITLES = {"Home", "Loot", "Fights", "Me", "Chat", "Alerts", "UPE"};
    /** The Alerts tab's pages (for the settings search). */
    private GroupPage alertsGroup;

    /** The page title and its switch in the top bar, for the page on show. */
    private void refreshTopBar() {
        if (pageTitle == null || tabs == null) return;
        int t = tabs.selected();
        boolean homeWatch = !setupShowing && t == 0 && (homeGroup == null || homeGroup.shown() == 0);
        if (homeWatch && Theme.SLEEK) {
            pageTitle.setText("Home");
        } else if (homeWatch) {
            String pup = Integer.toHexString(Pixel.PRIMARY.getRGB() & 0xFFFFFF);
            while (pup.length() < 6) pup = "0" + pup;
            pageTitle.setText("<html>Who's a good <font color='#" + pup + "'>pup</font>?</html>");
            greeting.setText(greetingText());
        } else {
            pageTitle.setText(setupShowing ? "Welcome!" : t == 0 && homeGroup != null && homeGroup.shown() == 1 ? "Settings" : t < TITLES.length ? TITLES[t] : tabNames[t]);
        }
        greeting.setVisible(homeWatch && !Theme.SLEEK);
        Component shown = null;
        for (Component c : sheet.getComponents()) if (c.isVisible()) shown = c;
        JPanel sw = shown instanceof GroupPage ? ((GroupPage) shown).switcher() : null;
        if (switchSlot.getComponentCount() == 0 || switchSlot.getComponent(0) != sw) {
            // put the last page's switch back where it came from, then bring this one up
            if (switchSlot.getComponentCount() > 0) {
                Component old = switchSlot.getComponent(0);
                switchSlot.removeAll();
                if (old instanceof JPanel && lastSwitchOwner != null) {
                    lastSwitchOwner.add(old, BorderLayout.NORTH);
                    lastSwitchOwner.revalidate();
                }
            }
            lastSwitchOwner = null;
            if (sw != null) {
                for (Component k : sw.getComponents()) if (k instanceof LogTabs.Segments) ((LogTabs.Segments) k).setTrack(true);
                sw.setBorder(null);
                switchSlot.add(sw, BorderLayout.CENTER);
                lastSwitchOwner = (GroupPage) shown;
            }
            switchSlot.revalidate();
            switchSlot.repaint();
        }
        fitTopBar();
        if (t == 0 && homeGroup != null && homeGroup.shown() == 1 && !setupShowing) fillAccountList(); // who's "playing now" may have changed
        if (sidebar != null) sidebar.repaint();
        if (sleekNav != null) sleekNav.repaint();
    }

    /** "USEast · Realm · 2:14:08" for the sleek looks' status (empty when not in game). */
    private String sleekStatusLine() {
        Account a = selected;
        if (processor == null || a == null) return "";
        String server = a.server == null ? "" : a.server;
        String title = a.me.mapTitle();
        String map = title == null || title.isEmpty() ? "" : RunLog.label(title);
        long secs = sleekWatchStart > 0 ? (System.currentTimeMillis() - sleekWatchStart) / 1000 : 0;
        String t = secs / 3600 + ":" + String.format(java.util.Locale.ROOT, "%02d:%02d", secs / 60 % 60, secs % 60);
        StringBuilder b = new StringBuilder();
        for (String p : new String[]{server, map, secs > 0 ? t : ""}) if (!p.isEmpty()) b.append(b.length() == 0 ? "" : " · ").append(p);
        return b.toString();
    }

    /** What the sleek Home page shows. */
    private SleekHome.Ctl sleekCtl() {
        return new SleekHome.Ctl() {
            @Override public String[][] stats() {
                long dayStart = java.time.LocalDate.now().atStartOfDay(java.time.ZoneId.systemDefault()).toEpochSecond();
                int runs = 0;
                for (RunLog.Run r : RunLog.all()) if (r.at >= dayStart && RunLog.isRun(r.map)) runs++;
                String fame = "-", fameNote = "";
                Account a = selected;
                long[] fs = a == null ? null : a.me.fameSession();
                if (fs != null && fs[1] > 60_000) {
                    fame = String.format(java.util.Locale.ROOT, "%,d", Math.round(fs[0] / (fs[1] / 3_600_000.0)));
                    fameNote = String.format(java.util.Locale.ROOT, "%+,d this session", fs[0]);
                }
                String server = a == null || a.server == null ? "" : a.server;
                return new String[][]{{"White bags", String.valueOf(bagsToday), "this session"}, {"Runs today", String.valueOf(runs), ""},
                        {"Fame / hour", fame, fameNote}, {"Guildmates here", String.valueOf(guildmatesHere()), server}};
            }

            @Override public java.util.List<SleekHome.Bag> bags() {
                java.util.List<SleekHome.Bag> out = new java.util.ArrayList<>();
                for (BagType t : BagType.values()) {
                    if (t.name().startsWith("BOOSTED_")) continue;
                    AbstractButton b = bagBoxes.get(t), boosted = bagBoxes.get(BagType.valueOf("BOOSTED_" + t.name()));
                    if (b == null) continue;
                    out.add(new SleekHome.Bag(t == BagType.EGG ? "Pink" : t.displayName, new Color(t.color), b.isSelected(),
                            boosted != null && boosted.isSelected(), b::doClick));
                }
                return out;
            }

            @Override public String[] upe() {
                if (contest.charId() < 0) return null;
                return new String[]{String.valueOf(contest.shownTotal()), contest.who(), contest.fresh().isEmpty() ? "" : "fresh ✓"};
            }

            @Override public java.util.List<ProcWatch.Row> procs() { return procRows(); }

            @Override public boolean watching() { return processor != null; }

            @Override public void toggleWatch() { if (processor == null) startSniffer(); else stopSniffer(); }

            @Override public void postTotal() { postContestTotal(false); }

            @Override public javax.swing.text.Document diary() { return logArea.getDocument(); }

            @Override public String postsLine() {
                int m = minRarity();
                return m == 0 ? "Posts every watched bag to Discord" : m == SHINY_ONLY ? "Posts bags with a shiny item"
                        : "Posts at " + Enchant.values()[m].label + " and up";
            }
        };
    }

    /**
     * 2.32.17: turns on "Join the friends leaderboard" and "Tell my guild's Biscuit when I'm online" once, for everyone
     * (they're on for new pups already). Anyone can untick them again on Settings; this never runs a second time.
     */
    private void tickSharingOnce() {
        if ("true".equals(settings.getProperty("sharing.ticked.2_32_17"))) return;
        boolean changed = !"true".equals(settings.getProperty("leaderboard.join", "true")) || !"true".equals(settings.getProperty("online.on", "true"));
        settings.setProperty("leaderboard.join", "true");
        settings.setProperty("online.on", "true");
        settings.setProperty("sharing.ticked.2_32_17", "true");
        try {   // the window isn't built yet, so save directly
            storeSettings(settings);
        } catch (Exception e) {
            log("*whimper* couldn't save settings: " + e);
        }
        if (changed) {
            log("*wags* this update ticked \"Join the friends leaderboard\" and \"Tell my guild's Biscuit when I'm online\" for you, "
                    + "so you show up on femcore.gay and in /online. You can untick them on Settings any time.");
        }
    }

    /** "Good morning, Sophie" (the name of the character you're on, if there is one). */
    private String greetingText() {
        int h = java.time.LocalTime.now().getHour();
        String hi = h < 5 ? "Hi, night owl" : h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening";
        String name = null;
        try {
            if (selected != null) name = selected.me.myName();
        } catch (RuntimeException ignored) {
        }
        return name == null || name.trim().isEmpty() ? hi + "!" : hi + ", " + name.trim();
    }

    /** Shows the first-time setup in place of the page (until it's finished, skipped or you pick a page). */
    private void showSetup() {
        SetupWizard w = new SetupWizard(new SetupWizard.Host() {
            @Override public String link() { return urlField.getText(); }
            @Override public void saveLink(String link) {
                urlField.setText(link);
                if (saveSettings()) log("*boop* saved your link! Send a test post from Settings any time.");
            }
            @Override public boolean bagOn(BagType t) { AbstractButton b = bagBoxes.get(t); return b != null && b.isSelected(); }
            @Override public void setBag(BagType t, boolean on) {
                for (BagType k : new BagType[]{t, BagType.valueOf("BOOSTED_" + t.name())}) {
                    AbstractButton b = bagBoxes.get(k);
                    if (b != null && b.isSelected() != on) {
                        b.setSelected(on);
                        applyWatched();
                    }
                }
                saveSettings();
            }
            @Override public boolean autoStart() { return autoStartBox.isSelected(); }
            @Override public void setAutoStart(boolean on) { autoStartBox.setSelected(on); saveSettings(); }
            @Override public void startWatching() { if (processor == null) startSniffer(); }
            @Override public void done() {
                settings.setProperty("setup.done", "true");
                saveSettings();
                showPage();
            }
        });
        sheet.add(w, "setup");
        pages.show(sheet, "setup");
        setupShowing = true;
        refreshTopBar();
    }

    private void showPage() {
        if (setupShowing) {
            setupShowing = false;
            for (Component c : sheet.getComponents()) if (c instanceof SetupWizard) sheet.remove(c);
        }
        String name = tabNames[tabs.selected()];
        pages.show(sheet, name.equals("home") || name.equals("alerts") ? name : name + "@" + selected.index);
        refreshTopBar();
        if (!name.equals(settings.getProperty("ui.tab", "home"))) {
            settings.setProperty("ui.tab", name); // opens here next time
            saveSettings();
        }
        sheet.revalidate(); // the sheet is as tall as the page on show
        sheet.repaint();
    }

    /**
     * 2.34.28: shows the account you're playing (only one game can run at a time, so there's no account switcher).
     * Each game account still keeps its own badges, collection and logs.
     */
    private void showAccount(Account a) {
        if (a == null || a == selected || tabs == null) return;
        int[] mine = tabs.unread();
        System.arraycopy(mine, 0, selected.unread, 0, Math.min(mine.length, selected.unread.length));
        selected = a;
        tabs.setUnread(selected.unread);
        java.util.Arrays.fill(selected.unread, 0);
        showPage();
    }

    /**
     * Drought tracker: remembers when each bag colour last dropped (saved in the settings file, so it
     * survives restarts) and returns a celebration line after a long gap, or for the very first one.
     */
    private long lastDrop(String colour) {
        try {
            return Long.parseLong(settings.getProperty("lastDrop." + colour, "0").trim());
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    private String droughtNote(BagDrop drop) {
        String colour = drop.bagName.replace("Boosted ", "").toLowerCase(java.util.Locale.ROOT);
        String key = "lastDrop." + colour.replace(' ', '_');
        String prev = settings.getProperty(key);
        settings.setProperty(key, String.valueOf(drop.droppedAt));
        SwingUtilities.invokeLater(this::saveSettings);
        if (prev == null) return "*happy howl* your very first " + colour + " bag with me!! \uD83C\uDF89";
        long gap;
        try {
            gap = drop.droppedAt - Long.parseLong(prev.trim());
        } catch (NumberFormatException e) {
            return null;
        }
        return droughtLine(colour, gap);
    }

    static String droughtLine(String colour, long gapSeconds) {
        long day = 86_400;
        if (gapSeconds >= 2 * day) return "*happy howl* first " + colour + " bag in " + (gapSeconds / day) + " days!!";
        if (gapSeconds >= day) return "*happy howl* first " + colour + " bag in " + (gapSeconds / 3600) + " hours!!";
        return null;
    }


    // ---------------------------------------------------------------- settings

    private void loadSettings() {
        File f = new File(SETTINGS_FILE);
        if (!f.exists()) return;
        try {
            // Notepad can save with a byte-order mark or as UTF-16 ("Unicode"): read it either way
            byte[] b = java.nio.file.Files.readAllBytes(f.toPath());
            String text;
            if (b.length >= 2 && (b[0] & 0xFF) == 0xFF && (b[1] & 0xFF) == 0xFE) text = new String(b, 2, b.length - 2, java.nio.charset.StandardCharsets.UTF_16LE);
            else if (b.length >= 2 && (b[0] & 0xFF) == 0xFE && (b[1] & 0xFF) == 0xFF) text = new String(b, 2, b.length - 2, java.nio.charset.StandardCharsets.UTF_16BE);
            else if (b.length >= 3 && (b[0] & 0xFF) == 0xEF && (b[1] & 0xFF) == 0xBB && (b[2] & 0xFF) == 0xBF) text = new String(b, 3, b.length - 3, java.nio.charset.StandardCharsets.UTF_8);
            else text = null;
            if (text != null) settings.load(new java.io.StringReader(text));
            else try (InputStream in = new FileInputStream(f)) {
                settings.load(in);
            }
        } catch (Exception e) {
            log("*whimper* couldn't read " + SETTINGS_FILE + ": " + e);
        }
        moveBiscuitLinks();
        tickSharingOnce();
        DryStreak.skipFrom(settings);
        DebugFiles.on = Boolean.parseBoolean(settings.getProperty("debug.files", "false"));
        Recap.linkOf = p -> recapLink(); // an empty recap link means "through the Biscuit link"
    }

;


    /** Biscuit moved: point every saved link (bags, badges, deaths, recaps, contest) at the new address, once. */
    private void moveBiscuitLinks() {
        int moved = 0;
        for (String key : settings.stringPropertyNames()) {
            String value = settings.getProperty(key, "");
            String updated = BiscuitLinks.movedBiscuit(value);
            if (!updated.equals(value)) {
                settings.setProperty(key, updated);
                moved++;
            }
        }
        if (moved == 0) return;
        try {   // the window isn't built yet, so save directly
            storeSettings(settings);
        } catch (Exception e) {
            log("*whimper* couldn't save the new Biscuit address: " + e);
        }
        log("*wags tail* fixed up your " + moved + " Biscuit link" + (moved == 1 ? "" : "s") + " (new address, or a missing https://), so posts reach Biscuit.");
    }

    private void refreshPatsDisplay() {
        if (patsDisplay == null) return;
        long mine;
        try { mine = Math.max(0, Long.parseLong(settings.getProperty("pup.pets", "0"))); }
        catch (NumberFormatException ignored) { mine = 0; }
        String guild = guildPatsTotal < 0 ? "loading…" : String.format(java.util.Locale.ROOT, "%,d", guildPatsTotal);
        if (Boolean.parseBoolean(settings.getProperty("home.patsSessionOnly", "false"))) {
            patsDisplay.setText("This session: " + String.format(java.util.Locale.ROOT, "%,d", sessionPats));
        } else {
            patsDisplay.setText("Your pats: " + String.format(java.util.Locale.ROOT, "%,d", mine) + "   |   Guild total: " + guild);
        }
        patsDisplay.setVisible(Boolean.parseBoolean(settings.getProperty("home.showPats", "false")));
        patsDisplay.revalidate();
        patsDisplay.repaint();
    }

    /** Fetch the public Femcore guild-wide total off the Swing thread. */
    private void fetchGuildPats() {
        long now = System.currentTimeMillis();
        if (now - guildPatsCheckedAt < 60_000) { refreshPatsDisplay(); return; }
        guildPatsCheckedAt = now;
        Thread t = new Thread(() -> {
            java.net.HttpURLConnection conn = null;
            try {
                conn = (java.net.HttpURLConnection) new java.net.URL("https://femcore.gay/pup/pets").openConnection();
                conn.setConnectTimeout(4000);
                conn.setReadTimeout(4000);
                try (java.io.InputStream in = conn.getInputStream();
                     java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream()) {
                    byte[] buf = new byte[1024]; int n;
                    while ((n = in.read(buf)) >= 0) out.write(buf, 0, n);
                    String body = out.toString(java.nio.charset.StandardCharsets.UTF_8.name());
                    java.util.regex.Matcher m = java.util.regex.Pattern.compile("\\\"total\\\"\\s*:\\s*(\\d+)").matcher(body);
                    if (m.find()) guildPatsTotal = Long.parseLong(m.group(1));
                }
            } catch (Exception ignored) {
                // Keep the last good value; retry on the next refresh.
            } finally {
                if (conn != null) conn.disconnect();
                SwingUtilities.invokeLater(this::refreshPatsDisplay);
            }
        }, "guild-puppy-pats");
        t.setDaemon(true);
        t.start();
    }

    /** Counts deliberate clicks on Biscuit's sidebar portrait; stored in local settings. */
    private void petBiscuit() {
        long count;
        try { count = Long.parseLong(settings.getProperty("pup.pets", "0")); }
        catch (NumberFormatException ignored) { count = 0; }
        if (count < 0) count = 0;
        if (count < Long.MAX_VALUE) count++;
        if (sessionPats < Long.MAX_VALUE) sessionPats++;
        settings.setProperty("pup.pets", Long.toString(count));
        saveSettings();
        if (sidebar != null) sidebar.repaint();
        refreshPatsDisplay();
        // Sync the cumulative total in the background; retries cannot double-count.
        final long total = count;
        final String link = biscuitLink();
        if (link != null && DiscordWebhook.isBiscuitLink(link)) {
            Thread sync = new Thread(() -> {
                java.net.HttpURLConnection conn = null;
                try {
                    String endpoint = link.replace("/pup/post", "/pup/pets");
                    endpoint += (endpoint.contains("?") ? "&" : "?") + "total=" + total;
                    conn = (java.net.HttpURLConnection) new java.net.URL(endpoint).openConnection();
                    conn.setRequestMethod("POST");
                    conn.setConnectTimeout(5000);
                    conn.setReadTimeout(5000);
                    conn.getResponseCode();
                } catch (Exception ignored) {
                    // The local total is safe; a later pat will retry the latest value.
                } finally {
                    if (conn != null) conn.disconnect();
                }
            }, "Biscuit-pat-sync");
            sync.setDaemon(true);
            sync.start();
        }
    }

    private synchronized boolean saveSettings() {
        String url = urlField.getText().trim();
        String ping = pingField.getText().trim();
        if (!ping.isEmpty() && !DiscordWebhook.isValidDiscordId(ping)) {
            log("*tilts head* the ping user ID should be a number like 123456789012345678. i won't use it until it's fixed.");
        }
        if (!url.equals(settings.getProperty("webhook.url", ""))) LinkHealth.newLink();
        settings.setProperty("webhook.url", url);
        settings.setProperty("ping.userId", ping);
        // a link pasted without its https:// (Discord sometimes copies it that way) still works
        for (String k : new String[]{"webhook.url", "deaths.url", "badges.url", "contest.webhook", "recap.url"}) {
            String v = settings.getProperty(k);
            if (v != null && !v.equals(DiscordWebhook.withScheme(v))) settings.setProperty(k, DiscordWebhook.withScheme(v));
        }
        settings.setProperty("autostart", String.valueOf(autoStartBox != null && autoStartBox.isSelected()));
        if (soundBox != null) settings.setProperty("sounds", String.valueOf(soundBox.isSelected()));
        if (shotBox != null) settings.setProperty("screenshot", String.valueOf(shotBox.isSelected()));
        for (Map.Entry<BagType, AbstractButton> e : bagBoxes.entrySet()) {
            settings.setProperty(e.getKey().settingKey(), String.valueOf(e.getValue().isSelected()));
        }
        // written on a background thread: opening the file can stall for a long time when Windows is busy with the
        // folder (OneDrive syncing it, antivirus scanning while the game files are re-read), and the window mustn't wait
        Properties copy = new Properties();
        copy.putAll(settings);
        settingsToWrite.set(copy);
        try {
            settingsWriter.execute(this::writeSettings);
        } catch (java.util.concurrent.RejectedExecutionException closing) {
            writeSettings(); // the pup is closing: just write it
        }
        return true;
    }

    /** The newest settings waiting to be written (older ones are skipped: only the latest matters). */
    private final java.util.concurrent.atomic.AtomicReference<Properties> settingsToWrite = new java.util.concurrent.atomic.AtomicReference<>();
    private final java.util.concurrent.ExecutorService settingsWriter = java.util.concurrent.Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "settings writer");
        t.setDaemon(true);
        return t;
    });

    private void writeSettings() {
        Properties p = settingsToWrite.getAndSet(null);
        if (p == null) return;
        try {
            storeSettings(p);
        } catch (Exception e) {
            log("*whimper* couldn't save settings: " + e);
        }
    }

    /**
     * 2.34.57: saves the settings safely: into a new file next to them, which then takes the old one's place. Before,
     * the file was emptied and rewritten in place, so a crash, a power cut or Windows shutting down mid-save could leave
     * it empty: every setting gone, your Biscuit link with them.
     */
    static void storeSettings(Properties p) throws java.io.IOException {
        storeSettings(p, new File(SETTINGS_FILE));
    }

    static void storeSettings(Properties p, File file) throws java.io.IOException {
        File dir = file.getAbsoluteFile().getParentFile();
        File tmp = new File(dir, file.getName() + ".saving");
        try (OutputStream out = new FileOutputStream(tmp)) {
            p.store(out, "White Bag Notifier settings (keep your webhook URL private)");
            if (out instanceof FileOutputStream) ((FileOutputStream) out).getFD().sync(); // really on the disk before the swap
        }
        try {
            java.nio.file.Files.move(tmp.toPath(), file.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING,
                    java.nio.file.StandardCopyOption.ATOMIC_MOVE);
        } catch (java.nio.file.AtomicMoveNotSupportedException e) {
            java.nio.file.Files.move(tmp.toPath(), file.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        }
    }

    /** Waits (briefly) for settings still being written, so closing the pup doesn't lose a change. */
    private void flushSettings() {
        settingsWriter.shutdown();
        try {
            settingsWriter.awaitTermination(5, java.util.concurrent.TimeUnit.SECONDS);
        } catch (InterruptedException ignored) {
        }
        writeSettings(); // anything still waiting
    }

    // ---------------------------------------------------------------- logging

    private final StringBuilder earlyLog = new StringBuilder();

    private void log(String msg) {
        log(msg, selected);
    }

    /** Keep the source account's RotMG character with account-specific diary entries. */
    private void log(String msg, Account account) {
        String line = "[" + new SimpleDateFormat("HH:mm:ss").format(new Date()) + "] " + LogTabs.noEmoji(msg) + "\n";
        System.out.print(line);
        String character = "";
        try {
            if (account != null) character = account.me.myName();
        } catch (RuntimeException ignored) {
        }
        LogFile.add(LogTabs.noEmoji(msg), character);
        SwingUtilities.invokeLater(() -> {
            if (logArea == null) {
                earlyLog.append(line);
                return;
            }
            logArea.append(line);
            logArea.setCaretPosition(logArea.getDocument().getLength());
        });
    }

    private void flushEarlyLog() {
        if (earlyLog.length() > 0) {
            logArea.append(earlyLog.toString());
            earlyLog.setLength(0);
        }
    }
}
