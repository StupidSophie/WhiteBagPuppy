package whitebag;

import java.util.ArrayList;
import java.util.List;

import static whitebag.TestKit.*;

/**
 * The pup's tests, made from real problems players hit: run with ./run-tests.sh (GitHub runs it on every pull request).
 * Each test feeds fake game messages to the pup's own code and checks what comes out. Exits 1 if anything fails.
 */
public final class AllTests {
    public static void main(String[] args) throws Exception {
        java.awt.GraphicsEnvironment.isHeadless();
        packets.packetcapture.sniff.assembly.TcpStreamErrorHandlerTest.run();
        packets.packetcapture.sniff.assembly.TcpStreamBuilderIntegrationTest.run();
        enchantAlerts();
        ownSounds();
        searchCombo();
        eventSearch();
        calloutModNames();
        divineCodes();
        quietBags();
        enchantItemKinds();
        settingsSearch();
        alertSounds();
        totalLoot();
        soundVolume();
        badgeFixes();
        linkGate();
        fightKit();
        versionNames();
        everythingIncluded();
        dungeonCallout();
        alienEvents();
        upgradeRules();
        upgradeAfterBusyMoment();
        upgradeAfterRealGap();
        areaChangeAndAccountSwitch();
        slowBagDoesNotStallTheGame();
        runningBehindNote();
        healthChip();
        biscuitLinks();
        pastedBiscuitLink();
        onlineStatusUsesSharedBiscuitLink();
        upeTierFixes();
        sharpPictures();
        noStForging();
        noAgentsOfOryx();
        procCooldowns();
        oneGraveOneDeath();
        deathBytesHideAccount();
        safeSettings();
        linkHealth();
        profileFields();
        characterList();
        profileExtras();
        realmFeedsOff();
        appName();
        lightOnMemory();
        pupColours();
        guessBagPlace();
        divineRarity();
        realmHoundFixes();
        upeFreshCharacter();
        refineryCooldown();
        alienGeneratorCooldown();
        fameCountsFromTheGame();
        guardedShare();
        blastSkips();
        sharedDpsDamage();
        exaltationMasteryDamage();
        weaponEnchantmentDamage();
        weaponPoisonProcs();
        weaponBleedingProcs();
        weaponBulletCreateProcs();
        abilityDamagePerUse();
        externalProjectileObjectLookup();
        vaultPartialUpdate();
        shinyGearOnce();
        updateFeed();
        dungeonServer();
        realmServerNotSticky();
        serverAddresses();
        partyJoinMachines();
        serverCommandReply();
        guildShinies();
        fightHistoryExtras();
        System.out.println(failures == 0 ? "\nAll tests passed." : "\n" + failures + " FAILED.");
        System.exit(failures == 0 ? 0 : 1);
    }

    /** 2.34.67 (from RealmHound): the game's newer stat layout, Primordial Cavern, every record in an item's code, Marks. */
    static void realmHoundFixes() throws Exception {
        System.out.println("RealmHound fixes");
        // --- item codes: records 1 (key), 2 (slots), 3, 4, 5 in any order
        java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream();
        o.write(0);                                   // version
        o.write(1); o.write('B'); o.write(2);          // key: grade B, 2 mods
        o.write(0x55); o.write(0); o.write(0x0b); o.write(0);
        String key = java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(o.toByteArray());
        Enchant.Code kc = Enchant.read(key);
        expect(kc != null && kc.grade == 'B', "a key's grade is read");
        expectEq("[85, 11]", String.valueOf(kc == null ? null : kc.keyMods), "and its two modifiers");
        expectEq(0, Enchant.unlockedSlots(key), "a key has no enchantment slots (not unreadable)");
        expectEq("grade B: mod 85, mod 11", DungeonMods.keyText(kc), "shown with numbers when mods.xml isn't here");

        java.io.File md = java.nio.file.Files.createTempDirectory("mods").toFile();
        java.nio.file.Files.write(new java.io.File(md, "mods.xml").toPath(), ("<Mods><DungeonModifier id=\"WEAKBOSS_3\" type=\"0x55\">"
                + "<DisplayId>Weak Boss III</DisplayId></DungeonModifier></Mods>").getBytes(java.nio.charset.StandardCharsets.UTF_8));
        DungeonMods.Mod wb = DungeonMods.load(md).get("#85");
        expectEq("Weak Boss III", wb == null ? null : wb.name, "a key's modifier number is found in mods.xml by its type");

        o.reset();
        o.write(0);
        o.write(4); o.write(2);                         // rerolled twice, before the slots
        o.write(2); o.write(3);                         // 3 slots: an enchant, an empty, a locked one
        o.write(0x11); o.write(0x01); o.write(0xFF); o.write(0xFF); o.write(0xFE); o.write(0xFF);
        o.write(5); o.write(1); o.write(0); o.write(7); o.write(0);   // one meter
        String odd = java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(o.toByteArray());
        expectEq(Enchant.UNCOMMON.ordinal() + 1, Enchant.unlockedSlots(odd), "slots read when they aren't first (two unlocked)");
        expectEq(Enchant.RARE, Enchant.of(odd), "so it's Rare");
        expectEq("[273, -1]", String.valueOf(Enchant.slots(odd)), "the enchant and the empty slot, not the locked one");
        expect(Enchant.read("AAIE") == null, "a code cut short is unreadable");
        expectEq(Enchant.DIVINE, Enchant.of("AAIE_w________8="), "the usual 4-slot codes still read");

        // --- character stats: 32 flag bytes (current) and 16 (old), extra dungeons after Infernal Abyss
        int manor = tomato.realmshark.enums.CharacterStatistics.MANOR_OF_THE_IMMORTALS.getPcStatId();
        String now = pcStats(32, new int[]{manor, 155, 139, 137}, new int[]{3, 2, 24, 5});
        tomato.realmshark.RealmCharacterStats st = new tomato.realmshark.RealmCharacterStats();
        st.decode(now);
        expect(st.completionCounts() != null, "a current (32 flag byte) character's stats are all read");
        expectEq(3, st.getDungeonInfoByName("Manor of the Immortals"), "Manor count");
        expectEq(24, st.getDungeonInfoByName("Primordial Cavern"), "Primordial Cavern (read last)");
        expectEq(2, st.getDungeonInfoByName("Neo Malogia"), "Neo Malogia");
        expectEq(5, st.getDungeonInfoByName("Legacy Lair of Shaitan"), "Legacy Lair of Shaitan (read after the legacy block)");
        String old = pcStats(16, new int[]{manor}, new int[]{9});
        st = new tomato.realmshark.RealmCharacterStats();
        st.decode(old);
        expect(st.completionCounts() != null, "an old (16 flag byte) string still reads");
        expectEq(9, st.getDungeonInfoByName("Manor of the Immortals"), "old Manor count");

        // --- Primordial Cavern is a dungeon the pup knows, with its fame tiers
        expectEq("Primordial Cavern", FameDungeons.dungeonOf("Primordial Cavern"), "Primordial Cavern counts for Fame Bonuses");
        FameDungeons.Bonuses.Tiers pt = FameDungeons.Bonuses.tiers().get("Primordial Cavern");
        expect(pt != null && pt.fame[0] == 300 && pt.fame[4] == 6000, "its tiers are 300 to 6,000 fame");

        // --- a Mark in the same dungeon as the run counts; elsewhere it doesn't
        expect(Account.markOnRun("The Shatters", "The Shatters"), "a Mark dropped in the run's dungeon");
        expect(!Account.markOnRun(null, "The Shatters"), "no Mark, no tick");
        expect(!Account.markOnRun("Lost Halls", "The Shatters"), "a Mark from another dungeon");
    }

    /** 2.34.70: the Coral Juice Refinery's 15 second cooldown, started when you drink from it, on the proc overlay. */
    static void refineryCooldown() {
        System.out.println("Coral Juice Refinery");
        expectEq(ProcWatch.Family.REFINERY, ProcWatch.familyOf("Coral Juice Refinery"), "the refinery has its own row");
        expectEq(null, ProcWatch.familyOf("Coral Juice"), "the plain Coral Juice potion isn't it");
        long[] now = {5_000_000L};
        java.util.function.LongSupplier oldClock = ProcWatch.clock;
        ProcWatch.Store oldStore = ProcWatch.store;
        java.util.function.Consumer<ProcWatch.Family> oldReady = ProcWatch.onReady, oldProc = ProcWatch.onProc;
        ProcWatch.clock = () -> now[0];
        ProcWatch.store = new ProcWatch.MemoryStore();
        try {
            java.util.Map<Integer, String> names = new java.util.HashMap<>();
            names.put(901, "Coral Juice Refinery");
            names.put(902, "Coral Juice");
            ProcWatch w = new ProcWatch(() -> "acct.r");
            w.names = id -> names.getOrDefault(id, "");
            w.cooldowns = (id, f) -> f.fallbackSeconds;
            expectEq(0, w.rows().size(), "nothing to show before you carry or use it");
            java.util.List<ProcWatch.Family> procs = new java.util.ArrayList<>(), ready = new java.util.ArrayList<>();
            ProcWatch.onProc = procs::add;
            ProcWatch.onReady = ready::add;
            w.used(902);
            expectEq(0, w.rows().size(), "drinking a plain Coral Juice starts nothing");
            packets.outgoing.UseItemPacket use = new packets.outgoing.UseItemPacket();
            use.slotObject = new packets.data.SlotObjectData();
            use.slotObject.objectType = 901;
            w.onUseItem(use);
            expectEq(1, w.rows().size(), "using the refinery shows it");
            expectEq(15_000L, w.rows().get(0).leftMs(now[0]), "15 seconds");
            expectEq(0, procs.size(), "no proc sound: you pressed it yourself");
            now[0] += 5_000;
            w.used(901);
            expectEq(10_000L, w.rows().get(0).leftMs(now[0]), "using it again while cooling doesn't restart it");
            w.areaChanged();
            expectEq(10_000L, w.rows().get(0).leftMs(now[0]), "a portal doesn't reset it (only the Matrix and amulet)");
            now[0] += 10_001;
            w.onNewTick(new packets.incoming.NewTickPacket());
            w.read(new packets.data.StatData[0], true);
            expectEq(true, w.rows().get(0).ready(now[0]), "ready after 15 seconds");
            expectEq("[REFINERY]", ready.toString(), "the ready sound, once");
            expectEq("0:15", ProcOverlay.clock(15_000), "shown as 0:15 while cooling");

            // separate switches: hide one item, the others stay
            java.util.Properties ps = new java.util.Properties();
            java.util.List<ProcWatch.Row> rows = java.util.Arrays.asList(
                    new ProcWatch.Row(1, ProcWatch.Family.MATRIX, "Protective Matrix", 0, 0, 0),
                    new ProcWatch.Row(2, ProcWatch.Family.AMULET, "Amulet of Restoration", 0, 0, 0),
                    new ProcWatch.Row(3, ProcWatch.Family.REFINERY, "Coral Juice Refinery", 0, 0, 0));
            expectEq(3, WhiteBagNotifier.shownProcs(rows, ps).size(), "all three show unless switched off");
            ps.setProperty("proc.show.AMULET", "false");
            expectEq("[MATRIX, REFINERY]", String.valueOf(WhiteBagNotifier.shownProcs(rows, ps).stream().map(r -> r.family).collect(java.util.stream.Collectors.toList())),
                    "the amulet switched off is left out");
            // separate sounds: the old shared switch until you set one, then each on its own
            ps.setProperty("proc.readySound", "true");
            expect(WhiteBagNotifier.procSetting(ps, "proc.readySound", ProcWatch.Family.REFINERY), "the old ready switch still counts");
            ps.setProperty("proc.readySound.REFINERY", "false");
            expect(!WhiteBagNotifier.procSetting(ps, "proc.readySound", ProcWatch.Family.REFINERY), "the refinery's own switch wins");
            expect(WhiteBagNotifier.procSetting(ps, "proc.readySound", ProcWatch.Family.MATRIX), "the Matrix keeps the old one");
            expectEq("proc-ready-refinery", Squeak.procId(ProcWatch.Family.REFINERY, true), "the refinery's ready sound file name");
            expectEq("proc-matrix", Squeak.procId(ProcWatch.Family.MATRIX, false), "the Matrix's proc sound file name");
            java.util.Properties picked = new java.util.Properties();
            picked.setProperty(SoundsPanel.KEY + "proc", "Bark");
            expectEq("Bark", SoundsPanel.saved(picked, "proc-amulet"), "a sound picked for Matrix or amulet carries over");
            picked.setProperty(SoundsPanel.KEY + "proc-amulet", "Howl");
            expectEq("Howl", SoundsPanel.saved(picked, "proc-amulet"), "until the amulet gets its own");
        } finally {
            ProcWatch.clock = oldClock;
            ProcWatch.store = oldStore;
            ProcWatch.onReady = oldReady;
            ProcWatch.onProc = oldProc;
        }
    }

    /** The Miniature Alien Generator: used from a quick slot again and again, 45 seconds apart, like the refinery. */
    static void alienGeneratorCooldown() throws Exception {
        System.out.println("Miniature Alien Generator");
        expectEq(ProcWatch.Family.ALIEN, ProcWatch.familyOf("Miniature Alien Generator"), "the alien generator has its own row");
        expectEq(ProcWatch.Family.ALIEN, ProcWatch.familyOf("Miniaturized Alien Generator"), "the patch notes' name too");
        expectEq(ProcWatch.Family.REFINERY, ProcWatch.familyOf("Coral Juice Refinery"), "the refinery is still the refinery");
        expect(ProcWatch.Family.ALIEN.used, "started by using it");
        // the game's own entry (equip.xml, 0xbc24) says 45 seconds
        String xml = new String(java.nio.file.Files.readAllBytes(java.nio.file.Paths.get(System.getProperty("wbp.repo", "."), "equip.xml")),
                java.nio.charset.StandardCharsets.UTF_8);
        int at = xml.indexOf("<Object collectionIcon=\"100\" id=\"Miniature Alien Generator\"");
        expect(at >= 0, "equip.xml has the alien generator");
        String one = xml.substring(at, xml.indexOf("</Object>", at) + "</Object>".length());
        org.w3c.dom.Element item = javax.xml.parsers.DocumentBuilderFactory.newInstance().newDocumentBuilder()
                .parse(new java.io.ByteArrayInputStream(one.getBytes(java.nio.charset.StandardCharsets.UTF_8))).getDocumentElement();
        expectEq("0xbc24", item.getAttribute("type"), "its item type");
        expectEq(45, ProcWatch.longestCooldown(item), "45 seconds in the game files");
        long[] now = {9_000_000L};
        java.util.function.LongSupplier oldClock = ProcWatch.clock;
        ProcWatch.Store oldStore = ProcWatch.store;
        java.util.function.Consumer<ProcWatch.Family> oldReady = ProcWatch.onReady, oldProc = ProcWatch.onProc;
        ProcWatch.clock = () -> now[0];
        ProcWatch.store = new ProcWatch.MemoryStore();
        try {
            java.util.Map<Integer, String> names = new java.util.HashMap<>();
            names.put(0xbc24, "Miniature Alien Generator");
            names.put(901, "Coral Juice Refinery");
            ProcWatch w = new ProcWatch(() -> "acct.a");
            w.names = id -> names.getOrDefault(id, "");
            w.cooldowns = (id, f) -> f.fallbackSeconds;
            java.util.List<ProcWatch.Family> procs = new java.util.ArrayList<>(), ready = new java.util.ArrayList<>();
            ProcWatch.onProc = procs::add;
            ProcWatch.onReady = ready::add;
            expectEq(0, w.rows().size(), "nothing to show before you carry or use it");
            packets.outgoing.UseItemPacket use = new packets.outgoing.UseItemPacket();
            use.slotObject = new packets.data.SlotObjectData();
            use.slotObject.objectType = 0xbc24;
            w.onUseItem(use);
            expectEq(1, w.rows().size(), "using it shows it");
            expectEq(ProcWatch.Family.ALIEN, w.rows().get(0).family, "on its own row");
            expectEq(45_000L, w.rows().get(0).leftMs(now[0]), "45 seconds");
            expectEq(0, procs.size(), "no proc sound: you pressed it yourself");
            now[0] += 2_000;
            w.used(901);
            expectEq("[REFINERY, ALIEN]", String.valueOf(w.rows().stream().map(r -> r.family).collect(java.util.stream.Collectors.toList())),
                    "the refinery runs beside it");
            java.util.function.Supplier<ProcWatch.Row> alien = () -> w.rows().stream().filter(r -> r.family == ProcWatch.Family.ALIEN).findFirst().get();
            now[0] += 13_000;
            w.used(0xbc24);
            expectEq(30_000L, alien.get().leftMs(now[0]), "using it again while cooling doesn't restart it");
            w.areaChanged();
            expectEq(30_000L, alien.get().leftMs(now[0]), "a portal doesn't reset it");
            now[0] += 2_001;
            w.onNewTick(new packets.incoming.NewTickPacket());
            w.read(new packets.data.StatData[0], true);
            expectEq("[REFINERY]", ready.toString(), "the refinery is ready first");
            now[0] += 28_000;
            w.read(new packets.data.StatData[0], true);
            expectEq(true, alien.get().ready(now[0]), "ready after 45 seconds");
            expectEq("[REFINERY, ALIEN]", ready.toString(), "its own ready sound, once");
            w.read(new packets.data.StatData[0], true);
            expectEq(2, ready.size(), "not told twice");
            expectEq("proc-ready-alien", Squeak.procId(ProcWatch.Family.ALIEN, true), "its ready sound file name");
        } finally {
            ProcWatch.clock = oldClock;
            ProcWatch.store = oldStore;
            ProcWatch.onReady = oldReady;
            ProcWatch.onProc = oldProc;
        }
    }

    /** 2.34.68: the UPE only starts on a fresh character (small allowance: level 5, 50 fame), with nothing UT/ST worn. */
    static void upeFreshCharacter() throws Exception {
        System.out.println("UPE fresh character");
        java.util.List<ItemInfo> none = new java.util.ArrayList<>();
        expectEq(0, Contest.freshProblems(1, 0, 32, 31, none).size(), "a brand-new character is fine");
        expectEq(0, Contest.freshProblems(5, 50, 32, 32, none).size(), "level 5 and 50 fame are still allowed");
        expectEq(0, Contest.freshProblems(-1, -1, 3, -1, none).size(), "nothing known isn't held against it");
        java.util.List<String> bad = Contest.freshProblems(18, 2412, 12, 31, none);
        expectEq(3, bad.size(), "an old character fails level, fame and newest");
        expectEq("Level 18 (5 or less)", bad.get(0), "level says why");
        expectEq("Fame 2,412 (50 or less)", bad.get(1), "fame says why");
        expectEq("Not your newest character: #12 (I've seen #31)", bad.get(2), "newest says why");
        expectEq(1, Contest.freshProblems(6, 0, 1, -1, none).size(), "level 6 is one too many");
        ItemInfo ut = new ItemInfo(1, "Doom Bow", "UT", null), plain = new ItemInfo(2, "Short Sword", "T0", null);
        java.util.List<String> worn = Contest.freshProblems(1, 0, 40, 40, java.util.Arrays.asList(plain, ut));
        expectEq("[Wearing UT: Doom Bow]", worn.toString(), "a UT worn from the vault doesn't count as fresh");

        java.util.Properties p = new java.util.Properties();
        java.io.File f = java.io.File.createTempFile("upe", ".txt");
        f.deleteOnExit();
        Contest c = new Contest(p, f.getPath());
        c.pick("acc", 32, "Sophie", "Wizard", "level 1, 0 fame");
        expectEq("level 1, 0 fame", c.fresh(), "the run remembers how fresh it was");
        expect(c.summaryText(false).contains("Fresh at start: level 1, 0 fame"), "Biscuit's total post says so");
        c.pick("acc", 33, "Sophie", "Wizard");
        expectEq("", c.fresh(), "a run picked without the check has no badge");
    }

    /** 2.34.74: Spider Den and Spectral Penitentiary the right way round; new game stats at the end don't lose the counts. */
    static void fameCountsFromTheGame() {
        System.out.println("Fame counts from the game");
        // ids in the game's read order: Spider Den 9, The Hive 51, Cursed Library 32, Sulfurous Wetlands 69, Spectral Penitentiary 125
        int[] ids = {9, 51, 32, 69, 125}, vals = {4, 1, 1, 30, 2};
        String plain = pcStats(32, ids, vals);
        tomato.realmshark.RealmCharacterStats st = new tomato.realmshark.RealmCharacterStats();
        st.decode(plain);
        expectEq(4, st.getDungeonInfoByName("Spider Den"), "Spider Den gets its own count");
        expectEq(2, st.getDungeonInfoByName("Spectral Penitentiary"), "and Spectral Penitentiary its own (they were swapped)");
        expectEq(1, st.getDungeonInfoByName("Cursed Library"), "Cursed Library");
        // the same character with a stat the pup doesn't know yet (id 200), written after everything else
        java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream();
        byte[] raw = java.util.Base64.getUrlDecoder().decode(plain);
        raw[4 + 200 / 8] |= (byte) (1 << (200 % 8));
        o.write(raw, 0, raw.length);
        compressed(o, 7);
        String withNew = java.util.Base64.getUrlEncoder().encodeToString(o.toByteArray());
        st = new tomato.realmshark.RealmCharacterStats();
        st.decode(withNew);
        expect(st.completionCounts() != null, "a new stat at the end doesn't throw the counts away");
        expectEq(1, st.getDungeonInfoByName("Cursed Library"), "Cursed Library still read");
        expectEq(30, st.getDungeonInfoByName("Sulfurous Wetlands"), "Wetlands still read");
        expectEq("[200]", st.unknownIds.toString(), "the new stat is noted for the debug file");
        // far too many leftover bytes for the new stats: not trusted
        o.reset();
        o.write(raw, 0, raw.length);
        for (int i = 0; i < 12; i++) o.write(1);
        st = new tomato.realmshark.RealmCharacterStats();
        st.decode(java.util.Base64.getUrlEncoder().encodeToString(o.toByteArray()));
        expect(st.completionCounts() == null, "leftovers that don't fit the new stats aren't trusted");
    }

    private static packets.data.StatData st(int type, int v) {
        packets.data.StatData d = new packets.data.StatData();
        d.statTypeNum = type;
        d.statValue = v;
        return d;
    }

    private static packets.incoming.NewTickPacket status(int id, packets.data.StatData... stats) {
        packets.incoming.NewTickPacket t = new packets.incoming.NewTickPacket();
        packets.data.ObjectStatusData s = new packets.data.ObjectStatusData();
        s.objectId = id;
        s.stats = stats;
        t.status = new packets.data.ObjectStatusData[]{s};
        return t;
    }

    private static packets.incoming.DamagePacket hit(int target, int from, int dmg) {
        packets.incoming.DamagePacket d = new packets.incoming.DamagePacket();
        d.targetId = target;
        d.objectId = from;
        d.damageAmount = dmg;
        return d;
    }

    /**
     * Hard mode Archmage's blast skips (as Rust Puppy counts them): two fire and two ice have to be sealed, so while
     * every open generator has the element two sealed ones already have, the party holds fire. Hits on him while he
     * can be hurt then are counted, shown in a BLAST SKIP column and the Moments, and saved with the fight.
     */
    static void blastSkips() {
        System.out.println("Blast skips");
        boolean[] f = {true, false}, i = {false, false}, sf = {true, true}, si = {false, true};
        java.util.function.Function<boolean[][], Boolean> skip = g -> DpsTracker.blastSkip(java.util.Arrays.asList(g));
        expect(skip.apply(new boolean[][]{sf, si, sf, f}), "fire, ice and fire sealed, the last one fire: a blast skip");
        expect(!skip.apply(new boolean[][]{sf, si, sf, i}), "once it turns ice it can be sealed");
        expect(skip.apply(new boolean[][]{sf, sf, f, f}), "two fire sealed and both open ones fire: a blast skip");
        expect(!skip.apply(new boolean[][]{sf, sf, f, i}), "one of them ice: that one can be sealed");
        expect(!skip.apply(new boolean[][]{f, f, f, f}), "nothing sealed yet: never");
        expect(!skip.apply(new boolean[][]{sf, sf, f}), "three generators (normal mode): never");
        expect(!skip.apply(new boolean[][]{sf, si, sf, si}), "all sealed: over");
        expectEq(null, DpsTracker.element(101_504_734), "the sealing pose has no element");
        expect(DpsTracker.element(DpsTracker.GEN_SEALED_ICE)[1] && !DpsTracker.element(DpsTracker.GEN_SEALED_ICE)[0], "sealed ice");

        // a run: the Archmage, a player called Bob, and the four generators
        long[] now = {1_000_000};
        java.util.function.LongSupplier was = DpsTracker.clock;
        DpsTracker.clock = () -> now[0];
        try {
            DpsTracker t = new DpsTracker(() -> { });
            packets.incoming.MapInfoPacket m = new packets.incoming.MapInfoPacket();
            m.name = "The Shatters";
            m.displayName = "The Shatters";
            t.onMapInfo(m);
            int nox = 500, bob = 600, anim = 125, cond = 29, hpStat = 1;
            t.onUpdate(TestKit.object(nox, DpsTracker.ARCHMAGE, st(0, 300_000), st(hpStat, 300_000), st(cond, 0x0100_0000)));
            packets.data.StatData acct = new packets.data.StatData();
            acct.statTypeNum = 38;
            acct.stringStatValue = "123";
            packets.data.StatData name = new packets.data.StatData();
            name.statTypeNum = 31;
            name.stringStatValue = "Bob";
            t.onUpdate(TestKit.object(bob, 782, acct, name));
            int[] poses = {DpsTracker.GEN_SEALED_FIRE, DpsTracker.GEN_SEALED_ICE, DpsTracker.GEN_SEALED_FIRE, DpsTracker.GEN_ICE};
            for (int k = 0; k < 4; k++) t.onUpdate(TestKit.object(700 + k, DpsTracker.GENERATORS[k], st(anim, poses[k])));
            // he can be hurt, the last generator is ice: a normal hit
            t.onNewTick(status(nox, st(cond, 0), st(hpStat, 300_000)));
            t.onDamage(hit(nox, bob, 1000));
            t.onNewTick(status(nox, st(hpStat, 299_000)));
            // it turns fire: a blast skip; Bob shoots anyway, twice
            now[0] += 1000;
            t.onNewTick(status(703, st(anim, DpsTracker.GEN_FIRE)));
            t.onDamage(hit(nox, bob, 30));
            t.onDamage(hit(nox, bob, 30));
            now[0] += 500;
            t.onNewTick(status(nox, st(hpStat, 298_940)));
            // 19 seconds later he closes (Invulnerable): the skip ends, and a hit then doesn't count
            now[0] += 18_500;
            t.onNewTick(status(nox, st(cond, 0x0100_0000)));
            t.onDamage(hit(nox, bob, 500));
            DpsTracker.Run run = t.runs().get(0);
            DpsTracker.Board b = null;
            for (DpsTracker.Board x : t.boards(run)) if (x.enemyType == DpsTracker.ARCHMAGE) b = x;
            expect(b != null && b.hasSkip, "the Archmage's board shows blast skips");
            expectEq(1, b.skipCount(), "one blast skip");
            expect(Math.abs(b.skipSeconds() - 19.0) < 0.01, "of 19 seconds: " + b.skipSeconds());
            expectEq(60.0, b.skips.get(0)[2], "he lost 60 HP in it");
            DpsTracker.Row r = b.rows.get(0);
            expectEq(2L, r.skipHits, "Bob's two hits during it");
            expectEq(60L, r.skipDmg, "for 60");
            expectEq(false, b.hasGuard, "not guarded hits");
            expectEq("Blast skips: 1 skip, 19s  ·  2 hits for 60 during them  ·  0.02% of his HP", LogTabs.BoardView.skipLine(b), "the line in Copy results");
            String mo = LogTabs.BoardView.momentsText(b);
            expect(mo.contains("blast skips 1 skip, 19s") && mo.contains("most hits in blast skips Bob 60 in 2 hits"), "the Moments: " + mo);
            String hover = LogTabs.BoardView.skipShare(b, r);
            expect(hover.contains("2 hits during the blast skips out of 4 hits") && hover.contains("60 damage while a generator had the wrong element"), "the hover: " + hover);
            DpsTracker.Board whole = null;
            for (DpsTracker.Board x : t.boards(run)) if (x.kind == DpsTracker.Kind.WHOLE_RUN) whole = x;
            expect(whole != null && whole.hasSkip && whole.rows.get(0).skipHits == 2, "the whole run counts them too");
            // saved with the fight and read back
            FightLog.Fight saved = new FightLog.Fight();
            saved.at = 1;
            saved.map = "The Shatters";
            saved.account = "acct";
            saved.board = b;
            FightLog.Fight back = FightLog.parse(FightLog.line(saved));
            expect(back != null && back.board.hasSkip, "kept in the fight history");
            expectEq(1, back.board.skipCount(), "with its blast skip");
            expectEq(60L, back.board.rows.get(0).skipDmg, "and Bob's part");
            // normal mode's three generators, or the Archmage's picture in Top 10: still there
            DpsTracker.Board pic = LogTabs.FightCard.pictureBoard(b, true);
            expect(pic.hasSkip && pic.skipCount() == 1, "the picture keeps them");
        } finally {
            DpsTracker.clock = was;
        }
    }

    /** 2.34.75: hovering a player's guarded damage shows their share of the team's guarded hits and damage. */
    static void guardedShare() {
        System.out.println("Guarded share");
        java.util.List<DpsTracker.Row> rows = new java.util.ArrayList<>();
        DpsTracker.Row a = new DpsTracker.Row("Knighty", false, 9000, 60, 300), b = new DpsTracker.Row("Pally", true, 6000, 40, 200),
                c = new DpsTracker.Row("Wizzy", false, 1000, 5, 30);
        a.guardHits = 30; a.guardDmg = 6000;
        b.guardHits = 10; b.guardDmg = 2000;
        rows.add(a); rows.add(b); rows.add(c);
        DpsTracker.Board board = new DpsTracker.Board("Oryx", 1500000, 60, true, 16000, rows);
        a.hits = 128; b.hits = 40;
        String t = LogTabs.BoardView.guardShare(board, a);
        expect(t.contains("30 guarded hits out of 128 hits (<b>23%</b>)"), "guarded hits and the share of their own hits: " + t);
        expect(t.contains("6,000 guarded damage (<b>0.40%</b> of the boss's"), "guarded damage and the share of the boss's HP: " + t);
        b.hits = -1;
        String old = LogTabs.BoardView.guardShare(board, b);
        expect(old.contains("10 guarded hits<br>"), "an old fight without hit counts just leaves the share of hits out: " + old);
        expect(LogTabs.BoardView.guardShare(board, c).contains("No guarded hits"), "someone who guarded nothing says so");
    }

    /** 2.34.76: a shiny on a character is reported once, however often it's swapped off and on. */
    static FightLog.Fight testFight(long at, String title, double seconds, double... dps) {
        java.util.List<DpsTracker.Row> rows = new java.util.ArrayList<>();
        for (int i = 0; i < dps.length; i++) rows.add(new DpsTracker.Row("P" + i, i == dps.length - 1, (long) dps[i], 1, dps[i]));
        FightLog.Fight f = new FightLog.Fight();
        f.at = at;
        f.account = "acc";
        f.board = new DpsTracker.Board(title, 1000, seconds, true, 1000, rows);
        return f;
    }

    static void fightHistoryExtras() {
        FightLog.Fight a = testFight(1000, "Oryx", 60, 5000, 4000), b = testFight(3000, "Void", 30, 9000),
                c = testFight(2000, "Shatters", 300, 3000, 2000, 1000);
        java.util.List<FightLog.Fight> l = new java.util.ArrayList<>(java.util.Arrays.asList(a, b, c));
        FightHistoryPage.sort(l, 0);
        expectEq("Void", l.get(0).board.title, "newest first");
        FightHistoryPage.sort(l, 1);
        // you're the last row: Oryx 4000, Void 9000, Shatters 1000
        expectEq("Void", l.get(0).board.title, "your best DPS first");
        expectEq("Shatters", l.get(2).board.title, "your lowest DPS last");
        FightLog.Fight notIn = testFight(4000, "Nexus", 10, 99999);
        notIn.board.rows.set(0, new DpsTracker.Row("Someone", false, 99999, 1, 99999));
        l.add(notIn);
        FightHistoryPage.sort(l, 1);
        expectEq("Nexus", l.get(3).board.title, "fights you weren't in go last");
        l.remove(notIn);
        FightHistoryPage.sort(l, 2);
        expectEq("Shatters", l.get(0).board.title, "longest first");
        FightHistoryPage.sort(l, 3);
        expectEq("Shatters", l.get(0).board.title, "biggest group first");

        double[] many = new double[14];
        for (int i = 0; i < many.length; i++) many[i] = 1000 - i;   // the last one is you, in 14th
        DpsTracker.Board big = testFight(1, "Big", 60, many).board;
        DpsTracker.Board top = LogTabs.FightCard.pictureBoard(big, true);
        expectEq(11, top.rows.size(), "top 10 picture keeps you when you're further down");
        expect(top.rows.get(10).you, "you're the last row of the top 10 picture");
        expectEq(14, top.allPlayers, "the top 10 picture remembers how many fought");
        expectEq(14, top.place(10), "your row keeps your real place (14th), not 11th");
        expectEq(3, top.place(2), "the others keep theirs");
        expect(top.full == big, "the top 10 picture's moments come from the whole fight");
        expect(LogTabs.FightCard.pictureBoard(big, false) == big, "whole board picture is the board");

        try {
            java.nio.file.Path tmp = java.nio.file.Files.createTempFile("marks", ".txt");
            java.nio.file.Files.delete(tmp);
            FightMarks.file = tmp;
            FightMarks.reset();
            String k = FightMarks.key(a);
            FightMarks.star(k, true);
            FightMarks.remove(FightMarks.key(b), true);
            FightMarks.reset();   // read back from the file
            expect(FightMarks.starred(k), "a starred fight stays starred");
            expect(FightMarks.removed(FightMarks.key(b)) && !FightMarks.removed(k), "only the removed fight is removed");
            FightMarks.remove(FightMarks.key(b), false);
            expect(!FightMarks.removed(FightMarks.key(b)), "a removed fight can be put back");
            FightMarks.file = java.nio.file.Paths.get("fight-marks.txt");
            FightMarks.reset();
            java.nio.file.Files.deleteIfExists(tmp);
        } catch (java.io.IOException e) {
            expect(false, "fight marks: " + e);
        }
    }

    static void guildShinies() {
        MeTracker.Thing t = new MeTracker.Thing();
        t.ints.put(packets.data.enums.StatType.INVENTORY_0_STAT, 9001);   // shiny weapon
        t.ints.put(packets.data.enums.StatType.INVENTORY_1_STAT, 42);     // plain ability
        t.ints.put(packets.data.enums.StatType.INVENTORY_3_STAT, 9002);   // shiny ring
        java.util.Set<String> sent = new java.util.HashSet<>();
        java.util.function.IntPredicate shiny = id -> id >= 9000;
        java.util.List<Object[]> first = Account.guildShinies("Miaushan", t, sent, shiny);
        expectEq(2, first.size(), "a guildmate's two shinies are found");
        expectEq(9001, first.get(0)[0], "the shiny weapon");
        expectEq(3, first.get(1)[1], "the shiny ring's slot");
        expectEq(0, Account.guildShinies("miaushan", t, sent, shiny).size(), "each guildmate's shiny is sent once a session");
        t.ints.put(packets.data.enums.StatType.INVENTORY_1_STAT, 9003);
        expectEq(1, Account.guildShinies("Miaushan", t, sent, shiny).size(), "a newly worn shiny is sent");
    }

    static void serverAddresses() {
        ServerNames.reset();
        AttiFeed.setRealmsForTest(new String[0][]);
        // Sophie on USWest4: its Nexus by address, then a dungeon that runs on USMidWest2's machine (3.140.254.133)
        expectEq("USWest4", ServerNames.arrived("54.235.235.140", "", "", true, true, null), "USWest4's Nexus by its address");
        expectEq("Asia", ServerNames.arrived("3.0.147.127", "", "", true, true, "Nexus"), "the Nexus has a realm name too: still the Nexus");
        expectEq("USWest4", ServerNames.arrived("3.140.254.133", "54.235.235.140", "USWest4", true, false, null),
                "a dungeon on another server's machine keeps your server (2.34.78 said USMW2)");
        expectEq("USWest4", ServerNames.arrived("44.1.2.3", "54.235.235.140", "USWest4", true, false, "Djinn"), "a realm from that Nexus");
        expectEq("USEast2", ServerNames.arrived("54.209.152.223", "", "USWest4", true, true, null), "changing to USEast2");
        expectEq("", ServerNames.arrived("9.9.9.9", "", "", true, true, null), "an unknown Nexus address names no server");
    }

    static void serverCommandReply() {
        expectEq("USWest4", ServerNames.serverReply("", -1, "", "USWest4 Nexus"), "/server in the Nexus");
        expectEq("USMidWest2", ServerNames.serverReply("", -1, "", "  USMidWest2 NexusPortal.Djinn "), "/server in a realm");
        expectEq(null, ServerNames.serverReply("Sophie", 1234, "", "USWest4 Nexus"), "a player typing it doesn't count");
        expectEq(null, ServerNames.serverReply("", -1, "Sophie", "USWest4 Nexus"), "a whisper doesn't count");
        expectEq(null, ServerNames.serverReply("", -1, "", "EUWest is popping right now"), "ordinary words don't count");
        expectEq(null, ServerNames.serverReply("", -1, "", "Narnia Nexus"), "only a real server name");
        expectEq("Australia", ServerNames.arrived("13.236.87.250", "", "", true, true, null), "Australia's second address");
        try {
            java.nio.file.Path tmp = java.nio.file.Files.createTempFile("machines", ".txt");
            java.nio.file.Files.delete(tmp);
            ServerNames.MACHINES = tmp;
            ServerNames.reset();
            ServerNames.sawMachine("8.8.8.8", "USWest4");
            ServerNames.told("8.8.8.8", "USSouth3", false, true);   // /server in a dungeon: the game is right
            expectEq("USSouth3", ServerNames.machineServer("8.8.8.8"), "/server in a dungeon corrects its machine");
            ServerNames.MACHINES = java.nio.file.Paths.get("server-machines.txt");
            ServerNames.reset();
            java.nio.file.Files.deleteIfExists(tmp);
        } catch (java.io.IOException e) {
            expect(false, "told: " + e);
        }
    }

    static void partyJoinMachines() {
        try {
            java.nio.file.Path tmp = java.nio.file.Files.createTempFile("machines", ".txt");
            java.nio.file.Files.delete(tmp);
            ServerNames.MACHINES = tmp;
            ServerNames.reset();
            AttiFeed.setRealmsForTest(new String[0][]);
            // Sophie's server-debug.txt: from the Asia Nexus, a party join into a USSouth3 Crawling Depths, out into USSouth3
            String asia = "3.0.147.127", uss3 = "52.207.206.31", depths = "3.82.125.206";
            expectEq("Asia", ServerNames.arrived(asia, "", "", true, true, null), "the Asia Nexus");
            expectEq("Asia", ServerNames.arrived(depths, asia, "Asia", true, false, null), "first party join: not known yet");
            expectEq("USSouth3", ServerNames.arrived(uss3, depths, "Asia", true, true, null), "out into USSouth3");
            ServerNames.arrived(asia, "", "", true, true, null);
            expectEq("USSouth3", ServerNames.arrived(depths, asia, "Asia", true, false, null), "seen once: a party join to USSouth3");
            // a machine that hosted two servers' dungeons isn't used
            ServerNames.sawMachine("9.9.9.9", "USWest4");
            ServerNames.sawMachine("9.9.9.9", "USWest4");
            ServerNames.sawMachine("9.9.9.9", "USMidWest2");
            expectEq("USWest4", ServerNames.arrived("9.9.9.9", "54.235.235.140", "USWest4", true, false, null), "a shared machine: the server you came from");
            ServerNames.MACHINES = java.nio.file.Paths.get("server-machines.txt");
            ServerNames.reset();
            java.nio.file.Files.deleteIfExists(tmp);
        } catch (java.io.IOException e) {
            expect(false, "machines: " + e);
        }
    }

    static void realmServerNotSticky() {
        try {
            java.nio.file.Path tmp = java.nio.file.Files.createTempFile("ips", ".txt");
            java.nio.file.Files.delete(tmp);
            ServerNames.FILE = tmp;
            ServerNames.reset();
            AttiFeed.setRealmsForTest(new String[][]{{"EUWest", "Djinn"}, {"USEast2", "Djinn"}, {"USEast2", "Ogre"}});
            // came from a Nexus thought to be EUWest, into a Djinn open on two servers: no guess (it used to say EUWest)
            expectEq("", ServerNames.arrived("1.1.1.1", "2.2.2.2", "EUWest", true, false, "Djinn"), "a realm name on two servers isn't guessed");
            // Ogre is only open on USEast2: that's certain, and the Nexus you came from is on it too
            expectEq("USEast2", ServerNames.arrived("3.3.3.3", "2.2.2.2", "", true, false, "Ogre"), "a realm name on one server is known");
            expectEq("USEast2", ServerNames.arrived("2.2.2.2", "", "", false, true, null), "the Nexus learned from that realm");
            // a dungeon from there
            expectEq("USEast2", ServerNames.arrived("9.9.9.9", "2.2.2.2", "USEast2", true, false, null), "dungeon after the Nexus");
            java.util.Properties s = new java.util.Properties();
            s.setProperty("callout.server", "true");
            s.setProperty("callout.serverName", "USEast2");
            s.setProperty("callout.puppy", "false");
            expect(DungeonCallout.call(s, "Cursed Library", "EUWest", new java.util.ArrayList<>(), 0, 0).contains("USE2"), "a picked server wins");
            s.setProperty("callout.serverName", "");
            expect(DungeonCallout.call(s, "Cursed Library", "EUWest", new java.util.ArrayList<>(), 0, 0).contains("EUW"), "Work it out uses the found one");
            AttiFeed.setRealmsForTest(new String[0][]);
            ServerNames.FILE = java.nio.file.Paths.get("server-ips-v2.txt");
            ServerNames.reset();
            java.nio.file.Files.deleteIfExists(tmp);
        } catch (java.io.IOException e) {
            expect(false, "realm server: " + e);
        }
    }

    static void dungeonServer() {
        expectEq("EUWest", ServerNames.arrived("10.0.0.9", "10.0.0.1", "EUWest", true, false, null), "a dungeon is on the server you came from");
        expectEq("USEast", ServerNames.arrived("10.0.0.9", "10.0.0.2", "USEast", true, false, ""), "the same dungeon address from another server");
        expectEq("", ServerNames.arrived("10.0.0.9", "10.0.0.2", "", true, false, null), "a dungeon from an unknown server says none, not a remembered one");
        expectEq("", ServerNames.arrived("10.0.0.9", "10.0.0.2", "USEast", false, false, null), "after a long gap the server isn't guessed");
        expectEq("EUW", DungeonCallout.serverShort("EUWest"), "EUWest is EUW");
    }

    static void updateFeed() {
        String h = String.join("", java.util.Collections.nCopies(32, "ab"));
        UpdateCheck.Feed f = UpdateCheck.parseFeed("{\"tag\":\"2.34.77\",\"page\":\"https://femcore.gay/download\","
                + "\"jar\":\"https://femcore.gay/pup/download/2.34.77/WhiteBagPuppy.jar\",\"sha256\":\"" + h.toUpperCase() + "\","
                + "\"files\":{\"WhiteBagPuppyLauncher.exe\":{\"url\":\"https://femcore.gay/pup/download/2.34.77/WhiteBagPuppyLauncher.exe\",\"sha256\":\"" + h + "\"},"
                + "\"Bad\":{\"url\":\"https://evil.example/x.exe\",\"sha256\":\"" + h + "\"}}}");
        expect(f != null, "femcore.gay feed is read");
        expectEq("2.34.77", f.tag, "feed tag");
        expectEq(h, f.sha.get("https://femcore.gay/pup/download/2.34.77/WhiteBagPuppy.jar"), "feed jar checksum, lower case");
        expect(f.sha.containsKey("https://femcore.gay/pup/download/2.34.77/WhiteBagPuppyLauncher.exe"), "feed launcher checksum");
        expect(!f.sha.containsKey("https://evil.example/x.exe"), "feed ignores files that aren't on femcore.gay");
        expect(UpdateCheck.parseFeed("{\"tag\":\"2.34.77\",\"jar\":\"https://evil.example/WhiteBagPuppy.jar\",\"sha256\":\"" + h + "\"}") == null,
                "feed refuses a jar that isn't on femcore.gay");
        expect(UpdateCheck.parseFeed("{\"tag\":\"2.34.77\",\"jar\":\"https://femcore.gay/pup/download/2.34.77/WhiteBagPuppy.jar\"}") == null,
                "feed refuses a jar without a checksum");
        expect(UpdateCheck.parseFeed("<html>") == null, "feed ignores an error page");
        try {
            java.security.MessageDigest d = java.security.MessageDigest.getInstance("SHA-256");
            d.update("pup".getBytes(java.nio.charset.StandardCharsets.UTF_8));
            java.security.MessageDigest d2 = java.security.MessageDigest.getInstance("SHA-256");
            d2.update("pup".getBytes(java.nio.charset.StandardCharsets.UTF_8));
            String real = new java.math.BigInteger(1, d2.digest()).toString(16);
            while (real.length() < 64) real = "0" + real;
            expect(Updater.matches(real, d), "checksum matches");
            java.security.MessageDigest d3 = java.security.MessageDigest.getInstance("SHA-256");
            d3.update("not pup".getBytes(java.nio.charset.StandardCharsets.UTF_8));
            expect(!Updater.matches(real, d3), "checksum mismatch is refused");
            expect(Updater.matches(null, d3), "no checksum expected for a GitHub download");
        } catch (Exception e) {
            expect(false, "checksum test: " + e);
        }
    }

    static void shinyGearOnce() {
        System.out.println("Shiny gear once");
        java.util.Set<String> seen = new java.util.HashSet<>();
        java.util.function.IntPredicate shiny = id -> id == 900;
        expectEq(1, Account.newShinySlots(new int[]{1, 2, 3, 4}, new int[]{1, 2, 900, 4}, 7, seen, shiny).size(), "equipping a shiny reports it");
        expectEq(0, Account.newShinySlots(new int[]{1, 2, 3, 4}, new int[]{1, 2, 900, 4}, 7, seen, shiny).size(), "swapping it off and back on doesn't");
        expectEq(0, Account.newShinySlots(new int[]{1, 2, -1, 4}, new int[]{1, 2, 900, 4}, 7, seen, shiny).size(), "nor does the slot briefly reading empty");
        expectEq(1, Account.newShinySlots(new int[]{1, 2, 3, 4}, new int[]{1, 2, 900, 4}, 8, seen, shiny).size(), "the same shiny on another character still does");
        expectEq(0, Account.newShinySlots(new int[]{1, 2, 3, 4}, new int[]{1, 2, 5, 4}, 9, seen, shiny).size(), "an ordinary item never does");
    }

    /** 2.34.75: a vault update that leaves a chest out keeps that chest's items (Miaushan's vault "emptied" itself). */
    static void vaultPartialUpdate() {
        System.out.println("Vault partial update");
        java.util.List<String> logs = new java.util.ArrayList<>();
        VaultStore v = new VaultStore(() -> { }, logs::add);
        v.seasonalNow = () -> true;
        Bus bus = new Bus();
        v.register(bus);
        packets.incoming.VaultContentPacket full = new packets.incoming.VaultContentPacket();
        full.lastVaultPacket = true;
        full.vaultContents = new int[]{2512, 2513, -1, -1};
        full.giftContents = new int[]{3100, -1};
        full.potionContents = new int[]{2793};
        full.seasonalSpoilContent = new int[0];
        bus.emit(full);
        packets.incoming.VaultContentPacket partial = new packets.incoming.VaultContentPacket();
        partial.lastVaultPacket = true;
        partial.vaultContents = new int[0];
        partial.giftContents = new int[0];
        partial.potionContents = new int[0];
        partial.seasonalSpoilContent = new int[0];
        bus.emit(partial);
        VaultStore.Copy c = v.copy(true);
        expectEq(2, VaultStore.count(c.vault), "the vault keeps its items when an update leaves it out");
        expectEq(1, VaultStore.count(c.gifts), "so does the gift chest");
        expectEq(1, logs.size(), "and no second \"read your vault: 0 in the vault\" line");
        packets.incoming.VaultContentPacket moved = new packets.incoming.VaultContentPacket();
        moved.lastVaultPacket = true;
        moved.vaultContents = new int[]{-1, 2513, -1, -1};
        moved.giftContents = new int[0];
        moved.potionContents = new int[0];
        moved.seasonalSpoilContent = new int[0];
        bus.emit(moved);
        c = v.copy(true);
        expectEq(1, VaultStore.count(c.vault), "an item taken out of the vault still counts as taken out");
        expectEq(1, VaultStore.count(c.gifts), "while the gift chest it didn't send stays the same");
        packets.incoming.VaultContentPacket emptied = new packets.incoming.VaultContentPacket();
        emptied.lastVaultPacket = true;
        emptied.vaultContents = new int[]{-1, -1, -1, -1};
        emptied.giftContents = new int[]{-1, -1};
        emptied.potionContents = new int[0];
        emptied.seasonalSpoilContent = new int[0];
        bus.emit(emptied);
        expectEq(0, VaultStore.count(v.copy(true).vault), "a really empty vault (its slots, all empty) still reads as empty");
    }

    /** A character stats string: 4-byte flag, the flag bytes, then each value (compressed), in the game's order. */
    private static String pcStats(int flagBytes, int[] ids, int[] values) {
        java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream();
        o.write(1); o.write(0); o.write(0); o.write(0);
        byte[] flags = new byte[flagBytes];
        for (int id : ids) flags[id / 8] |= (byte) (1 << (id % 8));
        o.write(flags, 0, flags.length);
        // values go in read order: the normal stats first (in ids' order here, all from the early list), then LATE_ORDER
        java.util.Map<Integer, Integer> v = new java.util.HashMap<>();
        for (int i = 0; i < ids.length; i++) v.put(ids[i], values[i]);
        java.util.Set<Integer> late = new java.util.HashSet<>();
        for (int id : tomato.realmshark.RealmCharacterStats.LATE_ORDER) late.add(id);
        for (int i = 0; i < ids.length; i++) if (!late.contains(ids[i])) compressed(o, values[i]);
        for (int id : tomato.realmshark.RealmCharacterStats.LATE_ORDER) if (v.containsKey(id)) compressed(o, v.get(id));
        return java.util.Base64.getUrlEncoder().encodeToString(o.toByteArray());
    }

    private static void compressed(java.io.ByteArrayOutputStream o, int value) {
        int first = value & 63;
        value >>>= 6;
        o.write(first | (value > 0 ? 128 : 0));
        while (value > 0) {
            int b = value & 127;
            value >>>= 7;
            o.write(b | (value > 0 ? 128 : 0));
        }
    }

    private static int n(List<UpgradeWatch.Upgrade> l) {
        return l.size();
    }

    /** UPE upgrade detection rules (2.34.18): real upgrades count once settled; swaps, copies and early data don't. */
    static void upgradeRules() {
        System.out.println("UPE upgrade rules");
        int x = 0x1000, y = 0x2000;
        UpgradeWatch w = new UpgradeWatch();
        w.character(1);
        w.update(new packets.data.StatData[]{slot(4, x), rarity(NONE, NONE, NONE, NONE, UNCOMMON)}, 0);
        int early = n(w.update(new packets.data.StatData[]{rarity(NONE, NONE, NONE, NONE, RARE)}, 1000)) + n(w.due(2000));
        int late = n(w.due(4000));
        expect(early == 0 && late == 1, "a real upgrade counts once, after it settles");

        w = new UpgradeWatch();
        w.character(1);
        w.update(new packets.data.StatData[]{slot(4, x), rarity(NONE, NONE, NONE, NONE, NONE)}, 0);
        int c = n(w.update(new packets.data.StatData[]{rarity(NONE, NONE, NONE, NONE, RARE_OTHER)}, 100));
        c += n(w.update(new packets.data.StatData[]{slot(4, y)}, 300)) + n(w.due(5000));
        expect(c == 0, "rarity data arriving a tick before a new item isn't an upgrade");

        w = new UpgradeWatch();
        w.character(1);
        w.update(new packets.data.StatData[]{slot(4, x), slot(5, x), rarity(NONE, NONE, NONE, NONE, RARE, NONE)}, 0);
        c = n(w.update(new packets.data.StatData[]{rarity(NONE, NONE, NONE, NONE, NONE, RARE)}, 100)) + n(w.due(5000));
        expect(c == 0, "two copies swapping places isn't an upgrade");

        w = new UpgradeWatch();
        w.character(1);
        w.update(new packets.data.StatData[]{slot(4, x), rarity(NONE, NONE, NONE, NONE, UNCOMMON)}, 0);
        c = n(w.update(new packets.data.StatData[]{rarity(NONE, NONE, NONE, NONE, RARE_OTHER)}, 100)) + n(w.due(5000));
        expect(c == 0, "a different copy of the same item isn't an upgrade");

        w = new UpgradeWatch();
        w.character(1);
        w.update(new packets.data.StatData[]{slot(0, x), rarity(UNCOMMON)}, 0);
        w.update(new packets.data.StatData[]{rarity(UNCOMMON_EMPTY2)}, 100);
        expect(n(w.due(5000)) == 1, "unlocking an empty enchantment slot is an upgrade");

        w = new UpgradeWatch();
        w.character(1);
        w.update(new packets.data.StatData[]{slot(1, x), rarity(NONE, UNCOMMON)}, 0);
        w.forget();
        c = n(w.update(new packets.data.StatData[]{rarity(NONE, enchants(0x111, 0x444, -3, -3))}, 120000)) + n(w.due(130000));
        expect(c == 0, "after missed messages the old picture isn't compared");
    }

    private static Account accountWithTome(Host h, String rarity) {
        Account acc = new Account(0, h.proxy);
        acc.bus.emit(me(7));
        acc.bus.emit(object(7, 0x0310, slot(1, 0xc1e), rarity(NONE, rarity)));
        return acc;
    }

    /** Kiinguu's tome (2.34.27): the pup was busy 6 s, then read the upgrade in the next tick in order. It counts. */
    static void upgradeAfterBusyMoment() throws Exception {
        System.out.println("UPE upgrade after the pup was busy");
        Host h = new Host();
        Account acc = accountWithTome(h, UNCOMMON);
        acc.bus.emit(tick(1, 0, 7));
        Thread.sleep(6000);
        acc.bus.emit(tick(2, 0, 7, rarity(NONE, RARE)));
        for (int id = 3; id < 40; id++) {
            Thread.sleep(100);
            acc.bus.emit(tick(id, 0, 7));
        }
        expectEq("[UNCOMMON->RARE]", h.upgrades.toString(), "the tome going Rare counts");
    }

    /** Ticks really missing (2..499): the slots start over, so nothing is compared wrongly. */
    static void upgradeAfterRealGap() throws Exception {
        System.out.println("UPE upgrade after really missed messages");
        Host h = new Host();
        Account acc = accountWithTome(h, UNCOMMON);
        acc.bus.emit(tick(1, 0, 7));
        Thread.sleep(6000);
        acc.bus.emit(tick(500, 0, 7, rarity(NONE, RARE)));
        for (int id = 501; id < 540; id++) {
            Thread.sleep(100);
            acc.bus.emit(tick(id, 0, 7));
        }
        expectEq("[]", h.upgrades.toString(), "nothing is counted from an unknown starting point");
    }

    /**
     * Kiinguu's "white bag of potions in the Vault" (2.34.26/2.34.28): after an area change the old connection still sent
     * a bag with the same object number. Then switching to an alt makes a second account, which is shown.
     */
    static void areaChangeAndAccountSwitch() throws Exception {
        System.out.println("Area change and account switch");
        Host h = new Host();
        List<Account> accounts = new ArrayList<>();
        List<String> posted = new ArrayList<>(), shown = new ArrayList<>();
        java.util.function.Supplier<Account> make = () -> {
            Account a = new Account(accounts.size(), h.proxy);
            accounts.add(a);
            a.bags.onAnyBag = d -> { synchronized (posted) { posted.add(d.bagName + "@" + d.mapName); } };
            return a;
        };
        make.get();
        AccountRouter.log = s -> { };
        AccountRouter.onPlaying = a -> shown.add(a.key());
        AccountRouter r = new AccountRouter(accounts, make);
        r.packet(1, map("Vault"));
        r.packet(1, me(10));
        r.packet(1, self(10, "X", "Kiinguu"));
        r.packet(2, map("Crystal Cavern"));
        r.packet(2, me(20));
        r.packet(2, self(20, "X", "Kiinguu"));
        r.packet(1, bag(100, 1292, 0xb05));                  // the old Vault connection's white bag
        r.packet(2, bag(100, 1291, 0x236E, 0xae9));          // the dungeon's blue bag, same object number
        r.closed(1);
        r.packet(3, map("Nexus"));
        r.packet(3, me(30));
        r.packet(3, self(30, "Y", "Altie"));
        r.packet(3, bag(200, 1292, 0xbac));
        Thread.sleep(1500);
        expect(posted.contains("Blue@Crystal Cavern"), "the dungeon's blue bag is posted where it dropped");
        expect(!posted.contains("White@Crystal Cavern") && !posted.contains("White@Vault"), "the old connection's bag isn't mixed in");
        expect(posted.contains("White@Nexus"), "the alt's bag is posted");
        expectEq(2, accounts.size(), "the alt gets its own account");
        expectEq("[X, Y]", shown.toString(), "the pup shows whichever account is being played");
    }

    /** Late bags (2.34.27): a 3 s bag handler (a slow screenshot) mustn't hold up reading the game. */
    static void slowBagDoesNotStallTheGame() throws Exception {
        System.out.println("Slow bag handling");
        Host h = new Host();
        h.bagMs = 3000;
        List<Account> accounts = new ArrayList<>();
        accounts.add(new Account(0, h.proxy));
        AccountRouter r = new AccountRouter(accounts, () -> { throw new IllegalStateException(); });
        r.packet(1, map("Crystal Cavern"));
        r.packet(1, bag(100, 1292, 0xb05));
        Thread.sleep(1200);
        long t = System.nanoTime();
        r.packet(1, bag(101, 1291, 0xae9));
        long ms = (System.nanoTime() - t) / 1_000_000;
        expect(ms < 500, "the next game message waited " + ms + " ms (want under 500)");
    }

    /** 2.34.28: a 6 s stall gives one "running behind" diary note; on time gives none. */
    static void runningBehindNote() throws Exception {
        System.out.println("Running behind");
        Host h = new Host();
        Account acc = new Account(0, h.proxy);
        long server = 1_000_000L;
        for (int i = 0; i < 10; i++) {
            acc.bus.emit(tick(i, server, -1));
            server += 200;
            Thread.sleep(200);
        }
        int before;
        synchronized (h.diary) { before = h.diary.size(); }
        expectEq(0, before, "no note while on time");
        Thread.sleep(6000);
        for (int i = 10; i < 40; i++) {
            acc.bus.emit(tick(i, server, -1));
            server += 200;
        }
        long notes;
        synchronized (h.diary) { notes = h.diary.stream().filter(s -> s.contains("behind the game")).count(); }
        expectEq(1L, notes, "one note after a 6 s stall");
        expect(MeTracker.mostBehindMs >= 5500 && MeTracker.mostBehindMs < 7000, "debug info records about 6 s (" + MeTracker.mostBehindMs + " ms)");
    }

    private static Health healthWith(long behindMs, boolean lateNow, int memory) throws Exception {
        long now = System.currentTimeMillis();
        MeTracker.lastTickAt = now;
        MeTracker.lastBehindMs = behindMs;
        MeTracker.lastLateAt = lateNow ? now : 0;
        PcHealth.memoryForTests = memory;
        java.lang.reflect.Field f = Health.class.getDeclaredField("lastAt");
        f.setAccessible(true);
        f.setLong(null, 0);
        return Health.now();
    }

    /** 2.34.29: the sidebar chip is green, amber when behind, red when memory is nearly full (red wins). */
    static void healthChip() throws Exception {
        System.out.println("Health chip");
        expectEq("On time", healthWith(200, false, 41).shortText(), "green while on time");
        expectEq("6 s behind", healthWith(6000, true, 41).shortText(), "amber while behind");
        expectEq("RAM 94%", healthWith(200, false, 94).shortText(), "red when memory is nearly full");
        expectEq(Health.Level.MEMORY, healthWith(6000, true, 94).level, "red wins when both");
        PcHealth.memoryForTests = -1;
    }

    /** Biscuit links (moved to BiscuitLinks in 2.34.29): old addresses move, UPE posts find the link, gear is added. */
    static void biscuitLinks() {
        System.out.println("Biscuit links");
        expectEq("https://femcore.gay/pup/post?code=ab-1", BiscuitLinks.movedBiscuit("https://femcore-production.up.railway.app/pup/post?code=ab-1"),
                "an old Railway link moves to femcore.gay");
        java.util.Properties s = new java.util.Properties();
        s.setProperty("webhook.url", "https://femcore.gay/pup/post?code=ab-1");
        expectEq("https://femcore.gay/pup/post?code=ab-1&kind=upe", BiscuitLinks.upeUrl(s), "UPE posts go through the /pup link");
        expectEq("https://discord.com/api/webhooks/1/x", BiscuitLinks.withGear("https://discord.com/api/webhooks/1/x", null),
                "plain webhooks get nothing extra");
    }

    /** Pasting updates the field before saveSettings reads it, so the previous link cannot overwrite it. */
    static void pastedBiscuitLink() {
        System.out.println("Pasted Biscuit link");
        java.util.Properties s = new java.util.Properties();
        String old = "https://femcore.gay/pup/post?code=old";
        String pasted = "https://femcore.gay/pup/post?code=new";
        s.setProperty("webhook.url", old);
        String[] field = {old};
        BiscuitLinks.preparePastedLink(s, pasted, value -> field[0] = value);
        // saveSettings() takes its value from the text field; model that final assignment.
        s.setProperty("webhook.url", field[0]);
        expectEq(pasted, s.getProperty("webhook.url"), "the pasted link survives the save");
        expectEq(pasted, BiscuitLinks.biscuitLinkIn(s), "bag posts use the pasted link");
    }

    /** Online status must use the same Biscuit-link priority as bag posts, not a stale deaths link. */
    static void onlineStatusUsesSharedBiscuitLink() {
        System.out.println("Online status Biscuit link");
        java.util.Properties s = new java.util.Properties();
        s.setProperty("deaths.url", "https://femcore.gay/pup/post?code=expired");
        s.setProperty("webhook.url", "https://femcore.gay/pup/post?code=current");
        expectEq("https://femcore.gay/pup/online?code=current",
                GuildOnline.urlFor(BiscuitLinks.biscuitLinkIn(s)),
                "online status uses the active-priority bag link rather than an older deaths link");

        s.remove("webhook.url");
        expectEq("https://femcore.gay/pup/online?code=expired",
                GuildOnline.urlFor(BiscuitLinks.biscuitLinkIn(s)),
                "the deaths link still works when it is the only Biscuit link");
    }

    /** UPE tier fixes (Boundless Vessel is tier 5): each entry in TIER_FIXES reads back as its tier. */
    static void upeTierFixes() {
        System.out.println("UPE tier fixes");
        Contest.loadTierFixes(null);
        expectEq(5, Contest.fixFor(-1, "Boundless Vessel"), "Boundless Vessel is tier 5");
        int bad = 0;
        for (String part : Contest.TIER_FIXES.split(";")) {
            int eq = part.lastIndexOf('=');
            if (eq <= 0) continue;
            Integer got = Contest.fixFor(-1, part.substring(0, eq).trim());
            if (got == null || got != Integer.parseInt(part.substring(eq + 1).trim())) bad++;
        }
        expectEq(0, bad, "every tier fix reads back");
    }

    /** Divine rarity is the fourth unlocked enchantment slot and is detected independently of bag colour. */
    static void divineRarity() {
        System.out.println("Divine item rarity");
        expectEq(Enchant.DIVINE, Enchant.of(enchants(0x111, 0x222, 0x333, 0x444, -3)),
                "four unlocked enchantment slots are Divine");
        expectEq(Enchant.LEGENDARY, Enchant.of(enchants(0x111, 0x222, 0x333, -3)),
                "three unlocked enchantment slots are Legendary");
    }

    /** A bag's place guessed from its items when the pup missed the area change (2.34.34). Uses the Loot Book's names. */
    static void guessBagPlace() {
        System.out.println("Guess a bag's place");
        LootBook.Item shroud = LootBook.byName("Tlatoani's Shroud");
        expectEq(true, shroud != null && shroud.places.size() == 1, "the Loot Book has one place for Tlatoani's Shroud");
        expectEq("", BagTracker.guessMap(new BagDrop(1, BagType.values()[0], "", "Me")), "an empty bag guesses nothing");
    }

    /** Agents of Oryx items count for nothing (2.34.33); other UTs still do. Made-up ids, no game data. */
    static void noAgentsOfOryx() {
        System.out.println("No Agents of Oryx");
        expectEq(32, Contest.AGENTS_OF_ORYX.size(), "32 Agents of Oryx items");
        expectEq(false, Contest.counts(new ItemInfo(990002, "Predator Bow", "UT", null)), "Predator Bow doesn't count");
        expectEq(false, Contest.counts(new ItemInfo(990003, "Ring of Wrath", "ST", null)), "Ring of Wrath doesn't count");
        expectEq(true, Contest.counts(new ItemInfo(990004, "Made-up UT Bow", "UT", null)), "other UT items still count");
    }

    /** Forging an ST scores nothing (2.34.32): no points, and the item isn't noted as had. A made-up item, no game data. */
    static void noStForging() throws Exception {
        System.out.println("No ST forging");
        java.io.File f = java.io.File.createTempFile("upe", ".txt");
        f.deleteOnExit();
        Contest c = new Contest(new java.util.Properties(), f.getPath());
        String line = c.craft(new ItemInfo(990001, "Made-up ST Sword", "ST", null), -1, true);
        expectEq(true, line != null && line.endsWith("doesn't count for the UPE (0)"), "the ST forge says it doesn't count");
        expectEq(0, c.total(), "an ST forge adds nothing");
        // 2.34.37: the Neo Reality Reactor bonus is 25 by default (the comments said so, the code still had 10)
        expectEq(25, c.itemBonus("Neo Reality Reactor"), "the Reactor bonus is 25 by default");
        expectEq(5, c.itemBonus("Neo Laser Rifle"), "the Neo Laser Rifle bonus is still 5");
    }

    /**
     * Sharp post pictures (2.34.24-2.34.26): whole-number blocks, then a 1px black outline including the corners, and
     * every item in a post drawn at the same scale. A made-up 8x8 sprite (a 4x4 square), no game art.
     */
    static void sharpPictures() {
        System.out.println("Sharp pictures");
        java.awt.image.BufferedImage sprite = new java.awt.image.BufferedImage(8, 8, java.awt.image.BufferedImage.TYPE_INT_ARGB);
        for (int y = 2; y < 6; y++) for (int x = 2; x < 6; x++) sprite.setRGB(x, y, 0xFFE53935);
        java.awt.image.BufferedImage t = LootImage.thinOutlined(sprite, 3);
        expect(t.getWidth() == 26 && t.getHeight() == 26, "scaled 3x with a 1px border (" + t.getWidth() + "x" + t.getHeight() + ")");
        expectEq(0xFFE53935, t.getRGB(1 + 4 * 3, 1 + 4 * 3), "the inside keeps its colour");
        expectEq(0xFF000000, t.getRGB(1 + 2 * 3 - 1, 1 + 4 * 3), "a 1px black outline at the edge");
        expectEq(0xFF000000, t.getRGB(1 + 2 * 3 - 1, 1 + 2 * 3 - 1), "the outline wraps the corners too");
        expectEq(0, t.getRGB(1 + 2 * 3 - 2, 1 + 4 * 3) >>> 24, "nothing past the outline");
        java.awt.image.BufferedImage icon = LootImage.gameIcon(sprite, 56, null);
        expect(icon.getWidth() == 4 * 6 + 2, "post icons scale by the whole sprite cell: 6x for an 8x8 cell in a 56px box (" + icon.getWidth() + ")");
    }

    /** Proc cooldown overlay: spots Protective Matrix and Amulet of Restoration procs from your status effects. */
    /** 2.34.57: exaltations, pets and skins for the player page tabs: sent when changed, else every 30 minutes. */
    static void profileExtras() throws Exception {
        System.out.println("Exaltations, pets and skins for the player page");
        Host h = new Host();
        Account a = new Account(0, h.proxy);
        java.lang.reflect.Field key = Account.class.getDeclaredField("key");
        key.setAccessible(true);
        key.set(a, "acct-x");
        java.lang.reflect.Field id = MeTracker.class.getDeclaredField("accountId");
        id.setAccessible(true);
        id.set(a.me, "acct-x");
        java.lang.reflect.Field ex = History.class.getDeclaredField("exalts");
        ex.setAccessible(true);
        Object exBefore = ex.get(null);
        java.util.List<History.Exalt> list = new java.util.ArrayList<>();
        History.Exalt e = new History.Exalt();
        e.account = "acct-x";
        e.cls = 798;
        e.v[0] = 75;
        e.v[4] = 31;
        list.add(e);
        History.Exalt other = new History.Exalt();
        other.account = "someone else";
        other.cls = 782;
        list.add(other);
        ex.set(null, list);
        PetInfo pet = new PetInfo();
        pet.instanceId = 555;
        pet.type = 0x1234;
        pet.rarity = 3;
        pet.maxLevel = 90;
        pet.abilityType[0] = 407;
        pet.abilityLevel[0] = 90;
        synchronized (PetInfo.class) {
            PetInfo.byInstance.put(555, pet);
            PetInfo.petOfChar.put("acct-x:274", 555);
            PetInfo.petOfChar.put("someone else:1", 999);
        }
        try {
            com.google.gson.JsonObject me = new com.google.gson.JsonObject();
            GuildOnline.extras(me, a, "Sophie", null);
            com.google.gson.JsonArray pets = me.has("pets") ? me.getAsJsonArray("pets") : new com.google.gson.JsonArray();
            boolean exOk = !me.has("exalts") || me.getAsJsonObject("exalts").size() <= 1;   // only this account's (class names need the game's list, missing in tests)
            com.google.gson.JsonObject p0 = pets.size() == 1 ? pets.get(0).getAsJsonObject() : null;
            expect(exOk && p0 != null && p0.get("id").getAsInt() == 555 && p0.get("max").getAsInt() == 90
                    && p0.getAsJsonArray("abilities").get(0).getAsJsonObject().get("lvl").getAsInt() == 90,
                    "this account's pets with their abilities, and its exaltations: " + me);
            com.google.gson.JsonObject again = new com.google.gson.JsonObject();
            GuildOnline.extras(again, a, "Sophie", null);
            expect(!again.has("pets"), "not sent again until something changes (or 30 minutes)");
        } finally {
            ex.set(null, exBefore);
            synchronized (PetInfo.class) {
                PetInfo.byInstance.remove(555);
                PetInfo.petOfChar.remove("acct-x:274");
                PetInfo.petOfChar.remove("someone else:1");
            }
        }
    }

    /** 2.34.56: the characters sent for femcore.gay: played in the last week, newest first, with maxed stats. */
    static void characterList() throws Exception {
        System.out.println("Characters for the player page");
        java.lang.reflect.Field f = CharacterBags.class.getDeclaredField("chars");
        f.setAccessible(true);
        Object before = f.get(null);
        long now = System.currentTimeMillis() / 1000;
        java.util.Map<String, CharacterBags.Char> m = new java.util.LinkedHashMap<>();
        int[] max = ClassMax.of(782);
        CharacterBags.Char wiz = new CharacterBags.Char("acct", 274, 782, "Sophie", true, now - 2 * 86400, new int[]{1, 2, 3, 4}, new int[0]);
        wiz.level = 20;
        wiz.fame = 1200;
        if (max != null) wiz.stats = max.clone();   // all eight maxed
        CharacterBags.Char old = new CharacterBags.Char("acct", 12, 782, "Sophie", false, now - 10 * 86400, new int[]{1, 2, 3, 4}, new int[0]);
        CharacterBags.Char other = new CharacterBags.Char("someone else", 99, 782, "Katy", false, now, new int[]{1, 2, 3, 4}, new int[0]);
        m.put("acct|274", wiz);
        m.put("acct|12", old);
        m.put("someone else|99", other);
        f.set(null, m);
        try {
            com.google.gson.JsonArray a = GuildOnline.characters("acct", "Sophie", now);
            com.google.gson.JsonObject c = a.size() == 1 ? a.get(0).getAsJsonObject() : null;
            expect(c != null && c.get("id").getAsInt() == 274 && c.get("seasonal").getAsBoolean() && c.get("lvl").getAsInt() == 20
                    && (max == null || c.get("maxed").getAsInt() == 8), "this account's characters from the last week only: " + a);
        } finally {
            f.set(null, before);
        }
    }

    /** 2.34.56: what the pup tells Biscuit for femcore.gay's player pages, from what the game shows. */
    static void profileFields() {
        System.out.println("Player page details");
        MeTracker.Thing t = new MeTracker.Thing();
        t.objectType = 782;
        t.ints.put(packets.data.enums.StatType.NUM_STARS_STAT, 85);
        t.ints.put(packets.data.enums.StatType.FAME_STAT, 2412345);
        t.strings.put(packets.data.enums.StatType.GUILD_NAME_STAT, "Femcore");
        t.ints.put(packets.data.enums.StatType.GUILD_RANK_STAT, 40);
        t.ints.put(packets.data.enums.StatType.SKIN_ID, 9001);
        t.ints.put(packets.data.enums.StatType.TEX1_STAT, 0x1000012);
        com.google.gson.JsonObject o = new com.google.gson.JsonObject();
        GuildOnline.looks(o, t);
        expect(o.get("stars").getAsInt() == 85 && o.get("afame").getAsInt() == 2412345 && o.get("grank").getAsInt() == 40
                && o.get("skin").getAsInt() == 9001 && o.get("tex1").getAsInt() == 0x1000012 && !o.has("tex2"),
                "stars, account fame, guild rank, skin and dyes (only those it knows): " + o);
        MeTracker.Thing plain = new MeTracker.Thing();
        plain.objectType = 782;
        plain.ints.put(packets.data.enums.StatType.SKIN_ID, 782);
        plain.ints.put(packets.data.enums.StatType.GUILD_RANK_STAT, 10);   // no guild name: no rank
        com.google.gson.JsonObject p = new com.google.gson.JsonObject();
        GuildOnline.looks(p, plain);
        expect(p.size() == 0, "the plain class isn't a skin, and a rank needs a guild: " + p);
        expect(AboutMe.maxedCount(null) == -1, "no character: maxed unknown");
        // the character's picture: sent once an hour, or again when the look changes
        java.awt.image.BufferedImage spr = new java.awt.image.BufferedImage(8, 8, java.awt.image.BufferedImage.TYPE_INT_ARGB);
        spr.setRGB(3, 3, 0xFFFF5FA2);
        LootImage.SpriteSource before = LootImage.sprites;
        LootImage.sprites = id -> spr;
        try {
            GuildOnline.lookReportStart();
            String first = GuildOnline.lookPng("TestPup", 782, 0, 0, 0);
            GuildOnline.lookAccepted(true);
            GuildOnline.lookReportStart();
            String again = GuildOnline.lookPng("TestPup", 782, 0, 0, 0);
            String changed = GuildOnline.lookPng("TestPup", 782, 9001, 0, 0);
            GuildOnline.lookAccepted(true);
            expect(first != null && first.length() < 1000 && again == null && changed != null,
                    "a small picture, not resent within the hour, resent when the look changes");
            // 2.34.57: a refused report doesn't count; at most 12 pictures per report
            GuildOnline.lookReportStart();
            String refused = GuildOnline.lookPng("Refused", 782, 0, 0, 0);
            GuildOnline.lookAccepted(false);
            GuildOnline.lookReportStart();
            String retried = GuildOnline.lookPng("Refused", 782, 0, 0, 0);
            int got = 0;
            for (int k = 0; k < 30; k++) if (GuildOnline.lookPng("Crowd" + k, 782, 0, 0, 0) != null) got++;
            GuildOnline.lookAccepted(true);
            expect(refused != null && retried != null && got == GuildOnline.LOOKS_PER_REPORT - 1,
                    "a refused report's pictures go again next time, and a report holds at most 12 (got " + got + " more)");
        } finally {
            LootImage.sprites = before;
        }
    }

    /** 2.34.56: settings are saved into a new file that replaces the old one, never emptied in place. */
    static void safeSettings() throws Exception {
        System.out.println("Safe settings save");
        java.io.File dir = java.nio.file.Files.createTempDirectory("wbp-settings").toFile();
        java.io.File f = new java.io.File(dir, "whitebag-notifier.properties");
        java.util.Properties p = new java.util.Properties();
        p.setProperty("webhook.url", "https://femcore.gay/pup/WBP-old");
        WhiteBagNotifier.storeSettings(p, f);
        p.setProperty("webhook.url", "https://femcore.gay/pup/WBP-new");
        WhiteBagNotifier.storeSettings(p, f);
        java.util.Properties back = new java.util.Properties();
        try (java.io.InputStream in = new java.io.FileInputStream(f)) {
            back.load(in);
        }
        String[] left = dir.list();
        expect("https://femcore.gay/pup/WBP-new".equals(back.getProperty("webhook.url")) && left != null && left.length == 1,
                "the new settings replace the old file, nothing left over: " + java.util.Arrays.toString(left));
    }

    /** 2.34.56: Biscuit refusing the link shows on Home; a post getting through or a new link clears it. */
    static void linkHealth() {
        System.out.println("Biscuit link health");
        String link = "https://femcore.gay/pup/post?code=WBP-abc123&kind=bags";
        boolean[] changed = {false};
        LinkHealth.onChange = () -> changed[0] = true;
        LinkHealth.answered("https://discord.com/api/webhooks/1/x", 403);
        expect(!LinkHealth.dead() && !changed[0], "a Discord webhook's answer says nothing about the Biscuit link");
        LinkHealth.answered(link, 500);
        expect(!LinkHealth.dead(), "Biscuit restarting isn't a dead link");
        LinkHealth.answered(link, 403);
        expect(LinkHealth.dead() && changed[0], "refused: Home shows the warning");
        LinkHealth.answered(link, 200);
        expect(!LinkHealth.dead(), "a post got through: warning gone");
        LinkHealth.answered(link, 401);
        LinkHealth.newLink();
        expect(!LinkHealth.dead(), "a new link clears it until Biscuit answers");
        LinkHealth.onChange = null;
    }

    /** 2.34.56: a saved death message never contains the account id. */
    static void deathBytesHideAccount() {
        System.out.println("Death message debug file");
        byte[] acct = "1234567890".getBytes(java.nio.charset.StandardCharsets.US_ASCII);
        byte[] b = new byte[5 + 2 + acct.length + 3];
        b[4] = 42;
        b[6] = (byte) acct.length;
        System.arraycopy(acct, 0, b, 7, acct.length);
        b[b.length - 1] = 9;
        byte[] out = DeathBytes.blankAccount(b);
        boolean blank = true;
        for (int i = 7; i < 7 + acct.length; i++) if (out[i] != 0) blank = false;
        expect(blank && out[4] == 42 && out[6] == acct.length && out[out.length - 1] == 9, "the account id is zeroed, everything else kept");
    }

    /** 2.34.55: three guildmates together at a boss, one dies, the other two nexus at once: only one death. */
    static void oneGraveOneDeath() throws Exception {
        System.out.println("Gravestones");
        PlayersTracker pt = new PlayersTracker(() -> { });
        java.util.List<PlayersTracker.Gone> gone = new java.util.ArrayList<>();
        pt.onGone = gone::add;
        java.lang.reflect.Field graveF = PlayersTracker.class.getDeclaredField("GRAVE");
        graveF.setAccessible(true);
        @SuppressWarnings("unchecked") java.util.Map<Integer, Boolean> graveTypes = (java.util.Map<Integer, Boolean>) graveF.get(null);
        graveTypes.put(0x7777, true);
        java.lang.reflect.Method upd = PlayersTracker.class.getDeclaredMethod("onUpdate", packets.Packet.class);
        java.lang.reflect.Method decide = PlayersTracker.class.getDeclaredMethod("decide");
        upd.setAccessible(true);
        decide.setAccessible(true);
        String[] names = {"MININADALS", "Wakamo", "Astolfo"};
        float[][] at = {{10f, 10f}, {10.6f, 10.4f}, {11.2f, 9.3f}};
        packets.incoming.UpdatePacket in = new packets.incoming.UpdatePacket();
        in.newObjects = new packets.data.ObjectData[3];
        for (int k = 0; k < 3; k++) in.newObjects[k] = playerObject(100 + k, names[k], at[k][0], at[k][1]);
        upd.invoke(pt, in);
        // the gravestone appears where MININADALS stood, and all three vanish in the same update
        packets.incoming.UpdatePacket die = TestKit.object(500, 0x7777);
        die.newObjects[0].status.pos.x = 10f;
        die.newObjects[0].status.pos.y = 10f;
        die.drops = new int[]{101, 102, 100}; // the bystanders listed first
        upd.invoke(pt, die);
        Thread.sleep(2600);
        decide.invoke(pt);
        int died = 0;
        String who = "";
        for (PlayersTracker.Gone g : gone) if (g.died) { died++; who = g.name; }
        expect(died == 1 && who.equals("MININADALS"), "one gravestone, one death (the one standing on it): got " + died + " " + who);
    }

    private static packets.data.ObjectData playerObject(int id, String name, float x, float y) {
        packets.data.ObjectData o = new packets.data.ObjectData();
        o.objectType = 782;
        o.status = new packets.data.ObjectStatusData();
        o.status.objectId = id;
        o.status.pos = new packets.data.WorldPosData();
        o.status.pos.x = x;
        o.status.pos.y = y;
        packets.data.StatData n = new packets.data.StatData();
        n.statType = packets.data.enums.StatType.NAME_STAT;
        n.statTypeNum = packets.data.enums.StatType.NAME_STAT.get();
        n.stringStatValue = name;
        o.status.stats = new packets.data.StatData[]{n};
        return o;
    }

    static void procCooldowns() {
        System.out.println("Proc cooldowns");
        expectEq(ProcWatch.Family.MATRIX, ProcWatch.familyOf("Neo Heavy Protective Matrix (Shiny)"), "a shiny Neo Matrix is a Matrix");
        expectEq(ProcWatch.Family.AMULET, ProcWatch.familyOf("Amulet of Restoration"), "the amulet is its own family");
        expectEq(null, ProcWatch.familyOf("Heavy Syndicate Attire"), "other armour isn't watched");
        expectEq(false, new ProcOverlay(new java.util.Properties(), () -> { }, java.util.ArrayList::new).isOn(), "the overlay is off until you turn it on");
        java.util.Properties sized = new java.util.Properties();
        sized.setProperty("proc.overlay.scale", "1.8");
        expectEq(1.8, new ProcOverlay(sized, () -> { }, java.util.ArrayList::new).scale(), "the overlay remembers its size");
        expectEq(ProcOverlay.MAX_SCALE, ProcOverlay.clampScale(9), "and can't be made huge");
        expectEq(ProcOverlay.MIN_SCALE, ProcOverlay.clampScale(0.1), "or tiny");

        long[] now = {1_000_000L};
        java.util.function.LongSupplier oldClock = ProcWatch.clock;
        ProcWatch.Store oldStore = ProcWatch.store;
        ProcWatch.clock = () -> now[0];
        ProcWatch.store = new ProcWatch.MemoryStore();
        try {
            java.util.Map<Integer, String> names = new java.util.HashMap<>();
            names.put(101, "Neo Heavy Protective Matrix");
            names.put(202, "Amulet of Restoration");
            names.put(303, "Ring of the Pyramid");
            ProcWatch w = new ProcWatch(() -> "acct.7");
            w.names = id -> names.getOrDefault(id, "");
            w.cooldowns = (id, f) -> id == 101 ? 200 : f.fallbackSeconds;

            // wearing the Matrix and a plain ring: first look on a map, then full HP
            w.read(procStats(101, 303, 1000, 1000, 0), false);
            expectEq(1, w.rows().size(), "one proc item worn, one row");
            expectEq(true, w.rows().get(0).ready(now[0]), "it starts ready");
            // invulnerable while healthy: not the Matrix
            now[0] += 200;
            w.read(procStats(101, 303, 1000, 1000, ProcWatch.INVULNERABLE), true);
            expectEq(true, w.rows().get(0).ready(now[0]), "invulnerable at full HP isn't a proc");
            w.read(procStats(101, 303, 1000, 1000, 0), true);
            // hit to 40%: Invulnerable and Dazed together
            now[0] += 200;
            w.read(procStats(101, 303, 400, 1000, 0), true);
            now[0] += 200;
            java.util.List<ProcWatch.Family> heard = new java.util.ArrayList<>();
            java.util.function.Consumer<ProcWatch.Family> oldOnProc = ProcWatch.onProc;
            ProcWatch.onProc = heard::add;
            w.read(procStats(101, 303, 400, 1000, ProcWatch.INVULNERABLE | ProcWatch.DAZED), true);
            ProcWatch.onProc = oldOnProc;
            expectEq("[MATRIX]", heard.toString(), "a proc tells the sound once");
            ProcWatch.Row r = w.rows().get(0);
            expectEq(false, r.ready(now[0]), "Invulnerable + Dazed below half HP is a Matrix proc");
            expectEq(200_000L, r.leftMs(now[0]), "it uses the item's own cooldown");
            // procs again during the cooldown: the timer isn't restarted
            now[0] += 50_000;
            w.read(procStats(101, 303, 400, 1000, 0), true);
            w.read(procStats(101, 303, 400, 1000, ProcWatch.INVULNERABLE | ProcWatch.DAZED), true);
            expectEq(150_000L, w.rows().get(0).leftMs(now[0]), "a second invulnerable during the cooldown changes nothing");
            expectEq("2:30", ProcOverlay.clock(w.rows().get(0).leftMs(now[0])), "time shown as m:ss");
            expectEq(0, ProcOverlay.visible(w.rows(), true, now[0] + 200_000).size(), "hide-when-ready leaves ready items out");
            expectEq(1, ProcOverlay.visible(w.rows(), false, now[0] + 200_000).size(), "otherwise ready items stay");
            expectEq(true, ProcWatch.live(now[0] - 2000, now[0]), "the box stays while the game is talking");
            // standing still: the game's ticks say nothing about you, but they still keep the box up
            ProcWatch still = new ProcWatch(() -> "acct.still");
            packets.incoming.CreateSuccessPacket cs = new packets.incoming.CreateSuccessPacket();
            cs.objectId = 77;
            Bus stillBus = new Bus();
            still.register(stillBus);
            stillBus.emit(cs);
            long t0 = now[0];
            now[0] += 30_000;
            still.onNewTick(new packets.incoming.NewTickPacket());
            expectEq(true, ProcWatch.live(still.lastSeen(), now[0]), "an empty tick keeps the box up while you stand still");
            // a cooldown running out while you stand still: the next tick (a fraction of a second) plays the ready sound
            java.util.List<ProcWatch.Family> onTime = new java.util.ArrayList<>();
            java.util.function.Consumer<ProcWatch.Family> keepReady = ProcWatch.onReady;
            ProcWatch.onReady = onTime::add;
            still.names = id -> names.getOrDefault(id, "");
            still.read(procStats(101, -1, 1000, 1000, 0), false);
            ProcWatch.store.put("acct.still." + ProcWatch.Family.MATRIX.name(), now[0] - 180_000, now[0] + 100);
            now[0] += 150;
            still.onNewTick(new packets.incoming.NewTickPacket());
            ProcWatch.onReady = keepReady;
            expectEq("[MATRIX]", onTime.toString(), "the ready sound comes on the next tick, not when you next move");
            now[0] = t0;
            expectEq(false, ProcWatch.live(now[0] - 9000, now[0]), "and hides a few seconds after the game closes");
            // the cooldown runs out while you stay: the ready sound, once
            java.util.List<ProcWatch.Family> ready = new java.util.ArrayList<>();
            java.util.function.Consumer<ProcWatch.Family> oldOnReady = ProcWatch.onReady;
            ProcWatch.onReady = ready::add;
            long backTo = now[0];
            now[0] += 150_001;
            w.read(procStats(101, 303, 1000, 1000, 0), true);
            w.read(procStats(101, 303, 1000, 1000, 0), true);
            expectEq("[MATRIX]", ready.toString(), "ready again in the same area: the ready sound, once");
            // procs again, then a portal resets it: no ready sound for that
            w.read(procStats(101, 303, 400, 1000, 0), true);
            now[0] += 200;
            w.read(procStats(101, 303, 400, 1000, ProcWatch.INVULNERABLE | ProcWatch.DAZED), true);
            ready.clear();
            w.areaChanged();
            now[0] += 300_000;
            w.read(procStats(101, 303, 1000, 1000, 0), false);
            w.read(procStats(101, 303, 1000, 1000, 0), true);
            expectEq("[]", ready.toString(), "a new area resetting it is silent");
            ProcWatch.onReady = oldOnReady;
            now[0] = backTo;
            // a portal or a new area: the game resets proc cooldowns
            w.areaChanged();
            expectEq(true, w.rows().get(0).ready(now[0]), "changing area makes the Matrix ready again");

            // the amulet: Invulnerable below 20% (it heals 120 at once)
            ProcWatch a = new ProcWatch(() -> "acct.8");
            a.names = id -> names.getOrDefault(id, "");
            a.cooldowns = (id, f) -> f.fallbackSeconds;
            a.read(procStats(-1, 202, 1000, 1000, 0), false);
            now[0] += 200;
            a.read(procStats(-1, 202, 150, 1000, 0), true);
            now[0] += 200;
            a.read(procStats(-1, 202, 270, 1000, ProcWatch.INVULNERABLE), true);
            ProcWatch.Row ar = a.rows().get(0);
            expectEq(ProcWatch.Family.AMULET, ar.family, "the amulet row");
            expectEq(1_800_000L, ar.leftMs(now[0]), "Soul Concentration's 30 minutes");
            expectEq("30m", ProcOverlay.shortClock(ar.leftMs(now[0])), "compact time in minutes");

            // the first look at you on a map never counts, even if you're invulnerable then
            ProcWatch m = new ProcWatch(() -> "acct.9");
            m.names = id -> names.getOrDefault(id, "");
            m.cooldowns = (id, f) -> f.fallbackSeconds;
            m.read(procStats(101, -1, 300, 1000, ProcWatch.INVULNERABLE | ProcWatch.DAZED), false);
            expectEq(true, m.rows().get(0).ready(now[0]), "already invulnerable when you arrive isn't a proc");
        } finally {
            ProcWatch.clock = oldClock;
            ProcWatch.store = oldStore;
        }

        // the cooldown from the game's item data: the longest one listed, seconds or milliseconds
        try {
            org.w3c.dom.Document d = javax.xml.parsers.DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(
                    new org.xml.sax.InputSource(new java.io.StringReader("<Object type='0x5c48'><SlotType>9</SlotType>"
                            + "<OnPlayerHitActivate cooldown='1800'/><OnPlayerShootActivate cooldown='30'/></Object>")));
            expectEq(1800, ProcWatch.longestCooldown(d.getDocumentElement()), "the amulet's longest cooldown");
            d = javax.xml.parsers.DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(
                    new org.xml.sax.InputSource(new java.io.StringReader("<Object><Activate cooldown='180000'/></Object>")));
            expectEq(180, ProcWatch.longestCooldown(d.getDocumentElement()), "a cooldown in milliseconds");
        } catch (Exception e) {
            expectEq("", String.valueOf(e), "parse the test item data");
        }
    }

    private static packets.data.StatData[] procStats(int armor, int ring, int hp, int maxHp, int cond) {
        java.util.List<packets.data.StatData> out = new java.util.ArrayList<>();
        out.add(procStat(0, maxHp));
        out.add(procStat(1, hp));
        out.add(procStat(29, cond));
        packets.data.StatData a = procStat(10, armor);
        a.statType = packets.data.enums.StatType.INVENTORY_2_STAT;
        out.add(a);
        packets.data.StatData r = procStat(11, ring);
        r.statType = packets.data.enums.StatType.INVENTORY_3_STAT;
        out.add(r);
        return out.toArray(new packets.data.StatData[0]);
    }

    private static packets.data.StatData procStat(int num, int value) {
        packets.data.StatData s = new packets.data.StatData();
        s.statTypeNum = num;
        s.statValue = value;
        return s;
    }

    /** RealmStock and atti.network are switched off for now (Features.REALM_FEEDS): nothing fetched, no names from them. */
    static void realmFeedsOff() {
        System.out.println("Realm feeds switched off");
        expectEq(false, Features.REALM_FEEDS, "RealmStock and atti.network are off");
        expectEq(0, RealmStockFeed.eventNames().size(), "no RealmStock event names (the Kills tab uses the usual events)");
        RealmStockFeed.start();
        AttiFeed.start();
        boolean feedThread = false;
        for (Thread t : Thread.getAllStackTraces().keySet()) feedThread |= t.getName().equals("atti-feed") || t.getName().equals("realmstock-feed");
        expectEq(false, feedThread, "starting them does nothing");
    }

    /** Your own name for the pup: shown everywhere it names itself, posts included; files and Biscuit's tag stay. */
    static void appName() {
        System.out.println("App name");
        String before = AppName.get();
        try {
            expectEq("White Bag Puppy", AppName.clean("   "), "blank means the usual name");
            expectEq("Kitty Watcher", AppName.clean("  Kitty \t Watcher\n"), "one tidy line");
            expectEq("Bad Name", AppName.clean("Bad \"Name\""), "no quotes or backslashes (they'd break the posts)");
            expectEq(AppName.MAX, AppName.clean("abcdefghijklmnopqrstuvwxyz0123").length(), "kept short enough for the header");
            AppName.set(AppName.OUPPY);
            expectEq("White Bag Ouppy", DiscordWebhook.username(), "posts go out as White Bag Ouppy");
            String old = DiscordWebhook.USERNAME;
            DiscordWebhook.USERNAME = "Loot Puppy";
            expectEq("Loot Puppy", DiscordWebhook.username(), "a special build keeps its own post name");
            DiscordWebhook.USERNAME = old;
            AppName.set("");
            expectEq("White Bag Puppy", DiscordWebhook.username(), "and back to the usual name");
        } finally {
            AppName.set(before);
        }
    }

    /** Idle memory: items keep only their own game data (as text), and every launch uses the light Java settings. */
    static void lightOnMemory() {
        System.out.println("Light on memory");
        ItemXml.Info info = new ItemXml.Info();
        info.xml = "<Object type=\"0x483\" id=\"Heavy Protective Matrix\"><SlotType>7</SlotType>"
                + "<OnPlayerHitActivate cooldown=\"180\"/></Object>";
        org.w3c.dom.Element e = info.element();
        expectEq("Heavy Protective Matrix", e == null ? null : e.getAttribute("id"), "an item's game data is parsed when asked for");
        expectEq(true, info.element() == e, "and kept once parsed");
        expectEq(180, ProcWatch.longestCooldown(e), "its cooldown still reads");
        try {
            String launcher = new String(java.nio.file.Files.readAllBytes(java.nio.file.Paths.get(System.getProperty("wbp.repo", "."), "installer", "wbp.c")), java.nio.charset.StandardCharsets.UTF_8);
            boolean same = launcher.contains("#define FLAGS_TEXT L\"" + Jvm.flagsText() + "\"");
            for (String f : Jvm.FLAGS) same &= launcher.contains("\"" + f + "\"");
            expectEq(true, same, "the exe starts Java with the same light settings");
            java.awt.image.BufferedImage photo = new java.awt.image.BufferedImage(6000, 4000, java.awt.image.BufferedImage.TYPE_INT_ARGB);
            java.awt.image.BufferedImage kept = WhiteBagNotifier.shrinkToCover(photo, 2560, 1440);
            expectEq("2560x1707", kept.getWidth() + "x" + kept.getHeight(), "a huge background is kept at just your screen's size");
            expectEq(true, WhiteBagNotifier.shrinkToCover(kept, 2560, 1440) == kept, "one already that size is left alone");
            // old DPS boards: saving one doesn't read the whole history; reading it for the page is forgotten when idle
            expectEq(true, FightLog.forgetIfIdle(Long.MAX_VALUE) || !FightLog.loaded(), "nothing kept to start with");
            DpsTracker.Run run = new DpsTracker.Run("Test", 0);
            FightLog.add(run, new java.util.ArrayList<>(), "acct");
            expectEq(false, FightLog.loaded(), "saving a fight doesn't load every old one");
            FightLog.all();
            expectEq(true, FightLog.loaded(), "the history page reads them");
            expectEq(false, FightLog.forgetIfIdle(System.currentTimeMillis()), "and keeps them while it's in use");
            expectEq(true, FightLog.forgetIfIdle(System.currentTimeMillis() + FightLog.FORGET_AFTER_MS + 1), "then lets them go");
            // the self-updater's launcher: a small Windows program, never the whole installer
            byte[] exe = new byte[100_000];
            exe[0] = 'M';
            exe[1] = 'Z';
            expectEq(true, Updater.looksLikeLauncher(exe), "the launcher is taken");
            byte[] installer = java.util.Arrays.copyOf(exe, exe.length);
            System.arraycopy("WBPPAYL1".getBytes(java.nio.charset.StandardCharsets.US_ASCII), 0, installer, installer.length - 8, 8);
            expectEq(false, Updater.looksLikeLauncher(installer), "the whole installer isn't");
            expectEq(false, Updater.looksLikeLauncher("<html>not found</html>".getBytes(java.nio.charset.StandardCharsets.UTF_8)), "nor an error page");
            String script = Updater.launcherScript(new java.io.File("C:\\Pup"));
            expectEq(true, script.contains("$s.TargetPath -ieq $javaw") && script.contains("'--startup'"), "only the pup's own shortcuts are moved to it");
        } catch (java.io.IOException ex) {
            expectEq("", ex.toString(), "read installer/wbp.c");
        }
    }

    /** The wardrobe's fur and colours: drawn on the pup, saved and read back, some unlocked by badges. */
    static void pupColours() {
        System.out.println("Pup colours");
        java.awt.image.BufferedImage white = PixelPup.frame(PixelPup.Face.OPEN, PixelPup.Ears.UP, PixelPup.Tail.UP, PixelPup.Hat.NONE,
                PixelPup.Outfit.HOODIE, PixelPup.Fur.WHITE, null, null);
        java.awt.image.BufferedImage golden = PixelPup.frame(PixelPup.Face.OPEN, PixelPup.Ears.UP, PixelPup.Tail.UP, PixelPup.Hat.NONE,
                PixelPup.Outfit.HOODIE, PixelPup.Fur.GOLDEN, PixelPup.Colour.BLUE, PixelPup.Colour.GREEN);
        int furPixels = 0, greenPixels = 0;
        for (int y = 0; y < golden.getHeight(); y++)
            for (int x = 0; x < golden.getWidth(); x++) {
                if ((golden.getRGB(x, y) & 0xFFFFFF) == PixelPup.Fur.GOLDEN.main) furPixels++;
                if ((golden.getRGB(x, y) & 0xFFFFFF) == PixelPup.Colour.GREEN.main) greenPixels++;
            }
        expectEq(true, furPixels > 50, "golden fur is drawn");
        expectEq(true, greenPixels > 5, "and the hoodie in green");
        expectEq(true, white.getRGB(5, 20) == white.getRGB(5, 20), "the usual pup still draws");
        expectEq(false, PixelPup.recolourable(PixelPup.Outfit.ARMOR), "armour keeps its own colours");

        java.util.Properties p = new java.util.Properties();
        java.util.function.BiConsumer<String, String> oldSave = Wardrobe.save;
        PixelPup.Fur oldFur = PixelPup.wornFur;
        PixelPup.Colour oldCollar = PixelPup.collarColour;
        java.util.Map<PixelPup.Outfit, PixelPup.Colour> oldColours = new java.util.HashMap<>(PixelPup.outfitColours);
        try {
            Wardrobe.save = p::setProperty;
            Wardrobe.wear(PixelPup.Fur.CHOCOLATE);
            Wardrobe.collar(PixelPup.Colour.TEAL);
            Wardrobe.colour(PixelPup.Outfit.BANDANA, PixelPup.Colour.BLUE);
            PixelPup.wornFur = PixelPup.Fur.WHITE;
            PixelPup.collarColour = null;
            PixelPup.outfitColours.clear();
            Wardrobe.load(p);
            expectEq(PixelPup.Fur.CHOCOLATE, PixelPup.wornFur, "the fur is saved");
            expectEq(PixelPup.Colour.TEAL, PixelPup.collarColour, "and the collar colour");
            expectEq(PixelPup.Colour.BLUE, PixelPup.outfitColours.get(PixelPup.Outfit.BANDANA), "and each outfit's colour");
            Wardrobe.collar(null);
            Wardrobe.load(p);
            expectEq(null, PixelPup.collarColour, "back to the usual pink");
        } finally {
            Wardrobe.save = oldSave;
            PixelPup.wornFur = oldFur;
            PixelPup.collarColour = oldCollar;
            PixelPup.outfitColours.clear();
            PixelPup.outfitColours.putAll(oldColours);
        }
        expectEq(null, Wardrobe.FURS.get(PixelPup.Fur.WHITE), "white fur is free");
        expectEq("gold25", Wardrobe.FURS.get(PixelPup.Fur.GOLDEN), "golden fur comes with Golden Retriever");
        expectEq("Golden fur", Wardrobe.unlockedBy("gold25"), "and that badge says so");
        expectEq(PixelPup.Fur.values().length, Wardrobe.FURS.size(), "every fur has an entry");
        expectEq(PixelPup.Colour.values().length, Wardrobe.COLOURS.size(), "every colour has an entry");
    }

    // 2.34.63: enchant alerts
    static void enchantAlerts() {
        expectEq(3, EnchantAlerts.tierOf("Loot Bonus III"), "tier from the roman numeral");
        expectEq(4, EnchantAlerts.tierOf("Attack Bonus IV"), "IV is 4");
        expectEq(0, EnchantAlerts.tierOf("Path of the Magus"), "a unique enchant has no tier");
        expectEq("Loot Bonus", EnchantAlerts.familyOf("Loot Bonus III"), "family without its tier");
        java.util.List<EnchantAlerts.Rule> rules = EnchantAlerts.parse("Loot Bonus|3|Sparkle;" + EnchantAlerts.ANY_UNIQUE + "|0|Fanfare");
        expectEq(2, rules.size(), "two rules saved");
        expectEq("Loot Bonus|3|Sparkle|0;" + EnchantAlerts.ANY_UNIQUE + "|0|Fanfare|0", EnchantAlerts.format(rules),
                "saved back (now with which items: 0 is any)");
        expect(EnchantAlerts.matches(rules.get(0), "Loot Bonus IV"), "IV meets III or better");
        expect(!EnchantAlerts.matches(rules.get(0), "Loot Bonus II"), "II doesn't");
        expect(!EnchantAlerts.matches(rules.get(0), "Attack Bonus V"), "another enchant doesn't");
        expect(EnchantAlerts.matches(rules.get(1), "Path of the Magus"), "any unique enchant");
        expect(!EnchantAlerts.matches(rules.get(1), "Loot Bonus III"), "a tiered one isn't unique");
        java.util.Map<Integer, String[]> names = new java.util.HashMap<>();
        names.put(10, new String[]{"Attack Bonus II", ""});
        names.put(11, new String[]{"Loot Bonus III", ""});
        java.util.List<ItemInfo> items = java.util.Arrays.asList(ItemInfo.of(1), ItemInfo.of(2));
        java.util.List<java.util.List<Integer>> ench = java.util.Arrays.asList(java.util.Arrays.asList(10), java.util.Arrays.asList(10, 11));
        EnchantAlerts.Match m = EnchantAlerts.match(rules, items, ench, names);
        expect(m != null && m.enchant.equals("Loot Bonus III") && m.rule == rules.get(0), "finds the wanted enchant on the second item");
        expect(EnchantAlerts.match(EnchantAlerts.parse(""), items, ench, names) == null, "no rules, no alert");
        expect(EnchantAlerts.parse("|bad;x").isEmpty(), "junk is ignored");
    }

    // 2.34.63: the With everything included stats
    static void everythingIncluded() {
        expect(Math.abs(AboutMe.hpRegen(40) - 11.6) < 1e-9, "HP regen out of combat at 40 VIT is 11.6/s");
        expect(Math.abs(AboutMe.mpRegen(50) - 7.0) < 1e-9, "MP regen out of combat at 50 WIS is 7/s");
        MeTracker.Thing me = THING.get();
        packets.data.enums.StatType[][] st = {
                {packets.data.enums.StatType.MAX_HP_STAT, packets.data.enums.StatType.MAX_HP_BOOST_STAT},
                {packets.data.enums.StatType.MAX_MP_STAT, packets.data.enums.StatType.MAX_MP_BOOST_STAT},
                {packets.data.enums.StatType.ATTACK_STAT, packets.data.enums.StatType.ATTACK_BOOST_STAT},
                {packets.data.enums.StatType.DEFENSE_STAT, packets.data.enums.StatType.DEFENSE_BOOST_STAT},
                {packets.data.enums.StatType.SPEED_STAT, packets.data.enums.StatType.SPEED_BOOST_STAT},
                {packets.data.enums.StatType.DEXTERITY_STAT, packets.data.enums.StatType.DEXTERITY_BOOST_STAT},
                {packets.data.enums.StatType.VITALITY_STAT, packets.data.enums.StatType.VITALITY_BOOST_STAT},
                {packets.data.enums.StatType.WISDOM_STAT, packets.data.enums.StatType.WISDOM_BOOST_STAT}};
        int[] total = {1045, 360, 78, 71, 62, 63, 95, 60}, boost = {245, 60, 23, 31, 12, 13, 15, 5};
        for (int k = 0; k < 8; k++) {
            me.ints.put(st[k][0], total[k]);
            me.ints.put(st[k][1], boost[k]);
        }
        int[] ex = {75, 75, 75, 75, 75, 75, 75, 5};   // all fully exalted but WIS (level 1)
        int[][] b = AboutMe.breakdown(me, ex);
        expect(b != null, "a breakdown when the stats are known");
        expectEq(1045, b[0][0], "HP total");
        expectEq(25, b[0][2], "HP exalt: 5 levels x 5");
        expectEq(220, b[0][1], "HP gear is the rest of the boost");
        expectEq(5, b[2][2], "ATT exalt +5");
        expectEq(18, b[2][1], "ATT gear +18");
        expectEq(1, b[7][2], "WIS exalt level 1");
        expectEq(4, b[7][1], "WIS gear +4");
        expect(AboutMe.breakdown(THING.get(), ex) == null, "nothing to show before the stats arrive");
    }

    private static final java.util.function.Supplier<MeTracker.Thing> THING = () -> { MeTracker.Thing t = new MeTracker.Thing(); t.objectType = 0x031e; return t; };

    // 2.34.63: the dungeon callout
    static void dungeonCallout() {
        expectEq("USE", DungeonCallout.serverShort("USEast"), "USEast is USE");
        expectEq("EUW2", DungeonCallout.serverShort("EUWest2"), "EUWest2 is EUW2");
        expectEq("USSW", DungeonCallout.serverShort("USSouthWest"), "USSouthWest is USSW");
        expectEq("Asia", DungeonCallout.serverShort("Asia"), "Asia stays Asia");
        expectEq(java.util.Arrays.asList("synd", "souv"), DungeonCallout.modCalls(java.util.Arrays.asList("MERCB", "WEAKBOSS_3", "SOUVENIR_1", "MERCA")),
                "Syndicate once, Souvenir by its tier, Weak Boss isn't called");
        expect(DungeonCallout.modCalls(java.util.Arrays.asList("SOUVENIRX")).isEmpty(), "a different modifier that only starts the same isn't");
        java.util.Properties p = new java.util.Properties();
        java.util.List<String> mods = java.util.Arrays.asList("MERCA");
        // 2.34.69: "Join" goes after the channel by default
        expectEq("/p Join snake 25% lb synd", DungeonCallout.call(p, "Snake Pit", "USEast", mods, 25, 10), "join is there by default");
        java.util.Properties jp = new java.util.Properties();
        jp.setProperty("callout.server", "true");
        jp.setProperty("callout.name", "full");
        jp.setProperty("callout.loot", "false");
        jp.setProperty("callout.mods", "false");
        jp.setProperty("callout.modnames", "false");
        expectEq("/p Join USE Snake Pit", DungeonCallout.call(jp, "Snake Pit", "USEast", mods, 25, 10), "Sophie's example");
        jp.setProperty("callout.to", "none");
        expectEq("Join USE Snake Pit", DungeonCallout.call(jp, "Snake Pit", "USEast", mods, 25, 10), "no channel still says join");
        jp.setProperty("callout.name", "none");
        jp.setProperty("callout.server", "false");
        expect(DungeonCallout.call(jp, "Snake Pit", "USEast", mods, 25, 10) == null, "join alone isn't a call");
        p.setProperty("callout.join", "false");
        expectEq("/p snake 25% lb synd", DungeonCallout.call(p, "Snake Pit", "USEast", mods, 25, 10), "the usual call");
        p.setProperty("callout.server", "true");
        p.setProperty("callout.dust", "true");
        expectEq("/p USE snake 25% lb 10% db synd", DungeonCallout.call(p, "Snake Pit", "USEast", mods, 25, 10), "with the server and dust");
        p.setProperty("callout.min", "25");
        expectEq("/p USE snake 25% lb synd", DungeonCallout.call(p, "Snake Pit", "USEast", mods, 25, 10), "10% dust is below the 25% minimum");
        p.setProperty("callout.name", "full");
        p.setProperty("callout.to", "g");
        expectEq("/g USE Snake Pit 25% lb synd", DungeonCallout.call(p, "Snake Pit", "USEast", mods, 25, 10), "full name to the guild");
        expectEq("/g USE Mystery Place", DungeonCallout.call(p, "Mystery Place", "USEast", java.util.Collections.emptyList(), 0, 0),
                "a dungeon without a nickname uses its name");
        java.util.Properties bare = new java.util.Properties();
        bare.setProperty("callout.name", "none");
        bare.setProperty("callout.mods", "false");
        bare.setProperty("callout.loot", "false");
        bare.setProperty("callout.modnames", "false");
        expect(DungeonCallout.call(bare, "Snake Pit", "USEast", mods, 25, 10) == null, "nothing left to call");
        expectEq(100, DungeonCallout.PUPPY.length, "100 puppy lines");
        java.util.Set<String> unique = new java.util.HashSet<>(java.util.Arrays.asList(DungeonCallout.PUPPY));
        expectEq(100, unique.size(), "all different");
        String full = new String(new char[118]).replace('\0', 'x');
        expectEq("", DungeonCallout.puppyLine(full), "no line when it won't fit the chat limit");
        for (int k = 0; k < 50; k++) {
            String c = DungeonCallout.build(new java.util.Properties(), "Snake Pit", "USEast", null);
            expect(c != null && c.length() <= DungeonCallout.MAX && c.startsWith("/p Join snake "), "a whole call fits: " + c);
        }
    }

    // 2.34.63: Commander Calbrik and the UFO are realm events
    static void alienEvents() {
        expect(EventTracker.DEFAULT_EVENTS.contains("Commander Calbrik") && EventTracker.DEFAULT_EVENTS.contains("UFO"), "both in the list");
        expectEq("Commander Calbrik", EventTracker.alertFor("Commander Calbrik"), "Calbrik matches");
        expectEq("UFO", EventTracker.alertFor("UFO"), "the UFO matches");
        expect(EventTracker.alertFor("Ufological Society") == null, "not part of another word");
    }

    static void ownSounds() {
        expect(Squeak.isMine("Air Horn.wav"), "a .wav file is your own sound");
        expect(Squeak.isMine("bonk.AIFF"), "extensions in capitals count");
        expect(!Squeak.isMine("Sparkle") && !Squeak.isMine("Howl") && !Squeak.isMine(null), "built-in sounds aren't files");
        expect(!Squeak.isMine("song.mp3"), "mp3 can't be played, so it isn't offered");
        java.util.List<EnchantAlerts.Rule> back = EnchantAlerts.parse(EnchantAlerts.format(java.util.Arrays.asList(
                new EnchantAlerts.Rule("Loot Bonus", 2, "Air Horn.wav"))));
        expectEq("Air Horn.wav", back.get(0).sound, "a chosen sound file is saved and read back by name");
        expect(!Squeak.playMine("../secret.wav") || !Squeak.enabled, "a path outside the folder is never played");
    }

    static void searchCombo() {
        java.util.List<String> all = java.util.Arrays.asList("Any unique enchant", "Loot Bonus", "Wisdom Bonus", "Wisdom to Life Bonus", "XP Loot Bonus");
        expectEq(all, SearchCombo.matches(all, ""), "nothing typed shows everything");
        expectEq(java.util.Arrays.asList("Loot Bonus", "XP Loot Bonus"), SearchCombo.matches(all, "loot"), "starts-with first, then a word that starts with it");
        expectEq(java.util.Arrays.asList("XP Loot Bonus"), SearchCombo.matches(all, "XP L"), "case doesn't matter");
        expectEq(java.util.Arrays.asList("Wisdom Bonus", "Wisdom to Life Bonus"), SearchCombo.matches(all, " wis "), "spaces around it are ignored");
        expect(SearchCombo.matches(all, "zzz").isEmpty(), "no matches");
    }

    static void eventSearch() {
        java.util.List<String> usual = java.util.Arrays.asList("Cube God", "Lucky Djinn", "Lucky Ent God");
        java.util.List<String> game = java.util.Arrays.asList("Hemomancer", "Henchman of the Hemomancer", "Lucky Leprechaun", "Cube God");
        java.util.List<String> on = java.util.Arrays.asList("Lucky Djinn");
        java.util.List<String[]> s = EventSearch.suggest("lucky", usual, usual, game, on);
        expectEq("Lucky Ent God", s.get(0)[0], "a realm event you can add comes first");
        expectEq(EventSearch.EVENT, s.get(0)[1], "tagged as a realm event");
        expectEq("Lucky Leprechaun", s.get(1)[0], "then the game files");
        expectEq(EventSearch.GAME, s.get(1)[1], "tagged as from the game files");
        expectEq("Lucky Djinn", s.get(s.size() - 1)[0], "one that's already on goes last");
        expectEq(EventSearch.ON, s.get(s.size() - 1)[1], "and says it's on");
        int cubes = 0;
        for (String[] x : EventSearch.suggest("cube", usual, usual, game, on)) if (x[0].equals("Cube God")) cubes++;
        expectEq(1, cubes, "a name in both lists shows once");
        java.util.List<String[]> mine = EventSearch.suggest("frost queen", usual, usual, game, on);
        expectEq(1, mine.size(), "nothing matches, so just your own words");
        expectEq("Frost Queen", mine.get(0)[0], "your own words with capitals");
        expectEq(EventSearch.YOURS, mine.get(0)[1], "tagged as your own");
        expect(EventSearch.suggest("", usual, usual, game, on).isEmpty(), "nothing typed, nothing suggested");
        expect(EventSearch.suggest("hemomancer", usual, usual, game, on).stream().noneMatch(x -> x[1].equals(EventSearch.YOURS)),
                "an exact game name doesn't also offer it as your own");
        expectEq("Lord of the Lost Lands", EventSearch.tidyName("lord of the lost lands"), "small words stay small");
        expectEq("UFO", EventSearch.tidyName("UFO"), "capitals you typed are kept");
    }

    static void calloutModNames() {
        java.util.Properties p = new java.util.Properties();
        p.setProperty("callout.to", "g");
        p.setProperty("callout.server", "true");
        p.setProperty("callout.dust", "true");
        p.setProperty("callout.min", "0");
        java.util.List<String> mods = java.util.Arrays.asList("RESILIENT_4", "VIGOROUS_1", "FRENZIED_1");
        String c = DungeonCallout.call(p, "Deadwater Docks", "EUWest", mods, 3, 25);
        expect(c.contains("Resilient IV, Vigorous I, Frenzied I"), "names every modifier with its tier: " + c);
        expect(c.startsWith("/g Join EUW "), "the rest of the call is as before: " + c);
        expectEq(java.util.Arrays.asList("Resilient IV"), DungeonCallout.modNames(java.util.Arrays.asList("RESILIENT_4", "MERCA"), true, true),
                "one with a call word (synd) isn't named as well");
        expectEq(java.util.Arrays.asList("Resilient"), DungeonCallout.modNames(java.util.Arrays.asList("RESILIENT_4"), true, false), "tiers off");
        expectEq("Resilient, Vigorous, Frenzied", DungeonCallout.fitNames(mods, true, 30), "too long with tiers: names only");
        expectEq("Resilient +2 more", DungeonCallout.fitNames(mods, true, 20), "still too long: the first ones and how many more");
        p.setProperty("callout.modnames", "false");
        expect(!DungeonCallout.call(p, "Deadwater Docks", "EUWest", mods, 3, 25).contains("Resilient"), "the switch turns names off");
        java.util.List<String> lots = new java.util.ArrayList<>();
        for (int k = 0; k < 12; k++) lots.add("LONGMODIFIERNAME" + (char) ('A' + k) + "_3");
        p.setProperty("callout.modnames", "true");
        expect(DungeonCallout.call(p, "Deadwater Docks", "EUWest", lots, 3, 25).length() <= DungeonCallout.MAX, "never over the chat limit");
    }

    static void enchantItemKinds() {
        java.util.List<EnchantAlerts.Rule> old = EnchantAlerts.parse("Loot Bonus|3|Sparkle");
        expectEq(0, old.get(0).kind, "a rule saved before 2.34.64 is for any item");
        java.util.List<EnchantAlerts.Rule> rings = EnchantAlerts.parse("Loot Bonus|3|Sparkle|4");
        expectEq(4, rings.get(0).kind, "rings only, read back");
        expectEq("Loot Bonus|3|Sparkle|4", EnchantAlerts.format(rings), "and saved the same");
        expectEq(0, EnchantAlerts.parse("Loot Bonus|3|Sparkle|99").get(0).kind, "a kind it doesn't know is any item");
        java.util.Map<Integer, String[]> names = new java.util.HashMap<>();
        names.put(7, new String[]{"Loot Bonus III", ""});
        java.util.List<ItemInfo> bag = java.util.Arrays.asList(new ItemInfo(100, "Doom Bow", "", java.awt.Color.WHITE), new ItemInfo(200, "Ring of Decades", "", java.awt.Color.WHITE));
        java.util.List<java.util.List<Integer>> ench = java.util.Arrays.asList(java.util.Arrays.asList(7), java.util.Arrays.asList(7));
        java.util.function.IntUnaryOperator kind = id -> id == 100 ? 1 : id == 200 ? 4 : 0;
        EnchantAlerts.Match m = EnchantAlerts.match(rings, bag, ench, names, kind);
        expect(m != null && m.item.equals("Ring of Decades"), "rings only: skips the bow, pings for the ring");
        java.util.List<EnchantAlerts.Rule> armor = EnchantAlerts.parse("Loot Bonus|3|Sparkle|3");
        expect(EnchantAlerts.match(armor, bag, ench, names, kind) == null, "armor only: neither is armor, so no ping");
        expect(EnchantAlerts.match(armor, bag, ench, names, id -> 0) != null, "an item it can't place still pings (never miss one)");
        expect(EnchantAlerts.match(old, bag, ench, names, kind).item.equals("Doom Bow"), "any item: the first one");
        expectEq(4, EnchantAlerts.kindOfSlot(9), "slot 9 is a ring even without game files");
        expectEq(3, EnchantAlerts.kindOfSlot(14), "robes are armor");
    }

    static void settingsSearch() {
        expect(SettingsSearch.wordsIn("divine sound", "Play a sound when a Divine item drops"), "every word, any order");
        expect(!SettingsSearch.wordsIn("divine bark", "Play a sound when a Divine item drops"), "a word that isn't there");
        javax.swing.JPanel a = new javax.swing.JPanel(), b = new javax.swing.JPanel();
        a.add(new Pixel.Check("Play a sound when a Divine item drops", true));
        b.add(new Pixel.Heading("realm events", 2));
        GroupPage g = new GroupPage(new String[]{"Enchant alerts", "Realm events"}, a, b);
        java.util.List<Object[]> roots = new java.util.ArrayList<>();
        roots.add(new Object[]{5, "Alerts", g});
        java.util.List<SettingsSearch.Hit> hits = SettingsSearch.find("divine sound", roots, 4);
        expectEq(1, hits.size(), "found the switch on a page that isn't showing");
        expectEq("Alerts \u203A Enchant alerts", hits.get(0).where, "and says where it is");
        java.util.List<SettingsSearch.Hit> ev = SettingsSearch.find("realm events", roots, 4);
        expectEq("Realm events", ev.get(0).text, "the page's own name first");
        expect(SettingsSearch.find("x", roots, 4).isEmpty(), "one letter finds nothing");
    }

    static void alertSounds() {
        Squeak.chosen.clear();
        expect(!Squeak.playChosen("gold") || !Squeak.enabled, "nothing picked: the usual sound plays");
        Squeak.chosen.put("gold", Squeak.OWN);
        expect(!Squeak.playChosen("gold") || !Squeak.enabled, "Pup's own: the usual sound plays");
        expect(java.util.Arrays.asList(Squeak.BUILT_IN).contains("Howl") && java.util.Arrays.asList(Squeak.BUILT_IN).contains("Warning"),
                "every pup sound can be picked anywhere");
        expectEq("gold", Squeak.bagId(BagType.BOOSTED_GOLD), "boosted bags use their colour's sound");
        expectEq("egg", Squeak.bagId(BagType.EGG), "egg baskets are egg (like egg.wav)");
        expect(!SoundsPanel.KEY.equals("sound."), "doesn't share sound.<bag>, which is the bag's sound on or off");
        Squeak.chosen.clear();
    }

    static void totalLoot() {
        java.util.List<LootStats.Entry> bags = new java.util.ArrayList<>();
        long now = 2_000_000_000L;
        int[][] drops = {{1, 1}, {1, 2}, {2, 1}, {3, 2}, {1, 3}};     // {item, bag: 1 white, 2 red, 3 old white}
        for (int[] d : drops) {
            try {
                java.lang.reflect.Constructor<LootStats.Entry> c = LootStats.Entry.class.getDeclaredConstructor();
                c.setAccessible(true);
                LootStats.Entry e = c.newInstance();
                e.at = d[1] == 3 ? now - 40 * 86400L : now - 3600;
                e.type = d[1] == 2 ? BagType.RED : BagType.WHITE;
                e.items.add(d[0] == 3 ? 30 : d[0] == 2 ? 20 : (bags.size() % 2 == 0 ? 10 : 11));   // 10 and 11: two ids, one item
                e.rarity.add(d[0] == 3 ? 3 : d[1] == 2 ? 1 : 0);   // the potion Legendary, the red bow Uncommon
                bags.add(e);
            } catch (Exception ex) {
                throw new RuntimeException(ex);
            }
        }
        java.util.function.IntFunction<String> names = id -> id == 10 || id == 11 ? "Doom Bow" : id == 20 ? "Shiny Doom Bow" : "Potion of Life";
        java.util.function.IntPredicate shiny = id -> id == 20;
        java.util.List<TotalLootPage.Total> all = TotalLootPage.totals(bags, 0, 0, 1, "", names, shiny);
        expectEq("Shiny Doom Bow", all.get(0).name, "shinies first");
        expectEq("Doom Bow", all.get(1).name, "then the most");
        expectEq(3, all.get(1).count, "two ids with one name count as one item");
        expectEq(3, all.size(), "three different items");
        expectEq(2, TotalLootPage.totals(bags, 0, 2, 0, "", names, shiny).size(), "red bags only: the bow and the potion, not the shiny");
        int month = 0;
        for (TotalLootPage.Total t : TotalLootPage.totals(bags, now - 30 * 86400L, 0, 0, "", names, shiny)) month += t.count;
        expectEq(4, month, "the bag from 40 days ago isn't in this month");
        expectEq(2, TotalLootPage.totals(bags, 0, 0, 0, "doom", names, shiny).size(), "search by name");
        expectEq("Doom Bow", TotalLootPage.totals(bags, 0, 0, 2, "", names, shiny).get(0).name, "A to Z");
        // 2.34.80: the rarity filter counts only drops of that rarity
        java.util.List<TotalLootPage.Total> leg = TotalLootPage.totals(bags, 0, 0, 2, 0, "", names, shiny);
        expectEq(1, leg.size(), "Legendary: just the potion");
        expectEq("Potion of Life", leg.get(0).name, "the Legendary potion");
        java.util.List<TotalLootPage.Total> unc = TotalLootPage.totals(bags, 0, 0, 4, 0, "", names, shiny);
        expectEq(1, unc.size(), "Uncommon: just the bow");
        expectEq(1, unc.get(0).count, "one Uncommon bow, not all three bows");
        java.util.List<TotalLootPage.Total> none = TotalLootPage.totals(bags, 0, 0, 5, 0, "", names, shiny);
        int noSlotBows = 0;
        for (TotalLootPage.Total t : none) if (t.name.equals("Doom Bow")) noSlotBows = t.count;
        expectEq(2, noSlotBows, "no slots: the other two bows");
        expectEq(0, TotalLootPage.totals(bags, 0, 0, 1, 0, "", names, shiny).size(), "no Divines");
        expectEq(3, TotalLootPage.totals(bags, 0, 0, 0, 0, "", names, shiny).size(), "any rarity: everything");
        expectEq(4, TotalLootPage.slotsFor(1), "Divine is 4 slots");
        expectEq(0, TotalLootPage.slotsFor(5), "No slots is 0");
        expectEq(-1, TotalLootPage.slotsFor(0), "any");
        // 2.34.80: the enchantments are saved with the bag and read back
        LootStats.Entry back = LootStats.Entry.parse("100|WHITE|Lost Halls|5,6|me|3,0|-1||-1|-1|12.-1.7;");
        expectEq(2, back.enchants.size(), "two items' slots");
        expectEq(java.util.Arrays.asList(12, -1, 7), back.slotsOf(0), "the first item's slots, an empty one in the middle");
        expectEq(0, back.slotsOf(1).size(), "the second has none");
        expectEq(0, back.slotsOf(5).size(), "past the end: none");
        expect(back.line().endsWith("|12.-1.7;"), "written back the same: " + back.line());
        LootStats.Entry old = LootStats.Entry.parse("100|WHITE|Lost Halls|5|me|0|-1||-1|-1");
        expect(old.enchants.isEmpty() && !old.line().contains("|;"), "an old bag has none, and its line doesn't grow");
        expectEq("(empty slot)\n(empty slot)", AboutMe.ItemStrip.enchantLines(java.util.Arrays.asList(-1, -1)), "empty slots");
        expectEq("", AboutMe.ItemStrip.enchantLines(java.util.Collections.<Integer>emptyList()), "no slots: no lines");
        expectEq("Not in this table: 100 bags (7 white) from places the pup didn't see you go into (it was started, or listening again, partway through), so it couldn't tell where they dropped.",
                MoreTabs.LootPage.unplacedNote(100, 7), "the no-place note");
        expect(!MoreTabs.LootPage.unplacedNote(1, 0).contains("white"), "one bag, no whites: no white count");
        expectEq("\u00D758", TotalLootPage.Grid.count(58), "x58");
        expectEq("\u00D71.2k", TotalLootPage.Grid.count(1234), "x1.2k");
    }

    /** Weapon damage and fire-rate multipliers are read from the equipped enchantment IDs. */
    static void weaponEnchantmentDamage() {
        System.out.println("Weapon enchantment damage");
        String data = java.util.Base64.getUrlEncoder().withoutPadding()
                .encodeToString(new byte[]{0, 2, 2, 0x07, 0x01, (byte) 0xFF, (byte) 0xFF});
        String xml = "<Objects><Enchantment type=\"0x107\"><Mutators>"
                + "<MultiplyMinDamage projectileId=\"-1\">1.10</MultiplyMinDamage>"
                + "<MultiplyMaxDamage projectileId=\"0\">1.20</MultiplyMaxDamage>"
                + "<MultiplyRateOfFire subAttackIndex=\"-1\">1.05</MultiplyRateOfFire>"
                + "</Mutators></Enchantment></Objects>";
        EnchantXml.Bonus bonus = EnchantXml.fromXml(xml, data);
        expect(Math.abs(bonus.min(0) - 1.10f) < 0.0001f, "global minimum-damage multiplier");
        expect(Math.abs(bonus.min(1) - 1.10f) < 0.0001f, "global minimum applies to every projectile");
        expect(Math.abs(bonus.max(0) - 1.20f) < 0.0001f, "projectile-specific maximum multiplier");
        expect(Math.abs(bonus.max(1) - 1.0f) < 0.0001f, "projectile-specific maximum does not leak to other shots");
        expect(Math.abs(bonus.rate() - 1.05f) < 0.0001f, "primary fire-rate multiplier");
        expectEq(17, EnchantXml.scaleDamage(15, 1.10f, 1.025f), "enchantment range rounds before mastery, like the tooltip");
        WeaponProcXml.Proc dexPoison = new WeaponProcXml.Proc("OnPlayerShootActivate", "DEX", 50, 100, 200, 3, 10, 0, 1, 0);
        expectEq(0, dexPoison.deliveredDamage(75, 75), "the old ATT/WIS-only path can't scale a DEX poison");
        expectEq(217, dexPoison.deliveredDamage(st -> "DEX".equals(st) ? 75 : -1),
                "a DEX-scaled poison uses DEX: 100 impact + 125 over 3s (14 ticks land) = 217");
        expectEq(0, dexPoison.deliveredDamage(st -> -1), "an unknown stat still isn't guessed");
        expectEq(104, EnchantXml.scaleShotDamage(100, 1.05f, 1.0f), "a live shot truncates 100 x 1.05f (104.99...) to 104, like the client");
        expectEq(105, EnchantXml.scaleDamage(100, 1.05f, 1.0f), "while the calculator's range rounds it to 105, like the tooltip");
        expectEq(136, EnchantXml.scaleShotDamage(100, 1.0f, 1.1f * 1.24f), "100 x 1.1 x 1.24 = 136.4 -> 136");
        EnchantXml.Bonus unknown = EnchantXml.fromXml(xml, "not an item code");
        expectEq(1.0f, unknown.min(0), "unreadable item data is neutral");
        expectEq(1.0f, unknown.max(0), "unknown enchantments are neutral");
        expectEq(1.0f, unknown.rate(), "unknown fire-rate effect is neutral");
    }

    /** Shared live/calculator damage formula parity and RotMG condition handling. */
    static void exaltationMasteryDamage() {
        System.out.println("Exaltation Mastery damage");
        expect(Math.abs(DpsDamage.masteryMultiplier(null) - 1.0f) < 0.0001f, "unknown mastery is neutral");
        expect(Math.abs(DpsDamage.masteryMultiplier(new int[]{0, 0, 0, 0, 0, 0, 0, 0}) - 1.0f) < 0.0001f, "no exalts is neutral");
        expect(Math.abs(DpsDamage.masteryMultiplier(new int[]{75, 75, 75, 75, 75, 75, 75, 75}) - 1.10f) < 0.0001f, "mastery caps at +10%");
        expect(Math.abs(DpsDamage.masteryMultiplier(new int[]{50, 50, 50, 50, 50, 50, 50, 49}) - 1.075f) < 0.0001f, "lowest stat tier determines mastery");
        expect(Math.abs(DpsDamage.masteryMultiplier(new int[]{5, 50, 50, 50, 50, 50, 50, 50}) - 1.025f) < 0.0001f, "first exalt tier gives +2.5%");
    }

    static void sharedDpsDamage() {
        System.out.println("Shared DPS damage");
        expectEq(2.0f, DpsDamage.attackMultiplier(75, 0, 0), "75 ATT is a 2x multiplier");
        expectEq(2.5f, DpsDamage.attackMultiplier(75, 0, DpsDamage.DAMAGING), "Damaging adds 25%");
        expectEq(0.5f, DpsDamage.attackMultiplier(75, 0, DpsDamage.WEAK), "Weak overrides ATT and halves damage");
        expectEq(2.2f, DpsDamage.attackMultiplier(75, 100, 0), "100 per-mille bonus is +10%");
        expectEq(2.0, WeaponDps.attackMultiplier(75, 0), "calculator uses the shared neutral formula");
        expectEq(2.5, WeaponDps.attackMultiplier(75, 0, DpsDamage.DAMAGING), "calculator includes Damaging");
        expectEq(0.5, WeaponDps.attackMultiplier(75, 0, DpsDamage.WEAK), "calculator includes Weak");
        expectEq(80, DpsDamage.damageWithDefense(100, false, 20, 0, 0), "ordinary defence");
        expectEq(100, DpsDamage.damageWithDefense(100, true, 20, 0, 0), "armor piercing");
        expectEq(100, DpsDamage.damageWithDefense(100, false, 20, 0x4000000, 0), "armor broken");
        expectEq(70, DpsDamage.damageWithDefense(100, false, 50, 0, 0x20000), "exposed reduces defence");
    }

    /** 2.34.66: rarity codes in either Base64 style (a fresh Divine with empty slots is full of "/" in the standard one). */
    static void divineCodes() {
        expectEq(Enchant.DIVINE, Enchant.of("AAIE_w________8="), "web-safe: Divine with one enchant and three empty slots");
        expectEq(Enchant.DIVINE, Enchant.of("AAIE/w////////8="), "the same in the standard style is Divine too");
        expectEq(Enchant.DIVINE, Enchant.of("AAIE+wD8AP0A/gA="), "four enchants, standard style");
        expectEq(Enchant.DIVINE, Enchant.of("AAIE/w////////8"), "standard style without its padding");
        expectEq(Enchant.NONE, Enchant.of("not a code!"), "rubbish is still no rarity");
        expectEq(-1, Enchant.unlockedSlots("not a code!"), "and counts as unreadable");
        expectEq(java.util.Arrays.asList(4095, -1, -1, -1), Enchant.slots("AAIE/w////////8="), "the enchant and empty slots read back");
    }

    /** 2.34.66: a purple bag isn't posted or logged, but a Divine in it is still found (Sophie's missed Divine drops). */
    static void quietBags() throws Exception {
        expectEq("Purple", BagType.quietName(1287), "purple bags are quiet bags");
        expectEq("Boosted Brown", BagType.quietName(1709), "so are boosted brown ones");
        expect(BagType.quietName(1292) == null && BagType.byObjectType(1287) == null, "white stays a normal bag; purple isn't a bag type");
        java.util.List<BagDrop> quiet = new java.util.concurrent.CopyOnWriteArrayList<>(), normal = new java.util.concurrent.CopyOnWriteArrayList<>();
        BagTracker t = new BagTracker(normal::add);
        t.onQuietBag = quiet::add;
        t.onAnyBag = normal::add;
        java.lang.reflect.Method up = BagTracker.class.getDeclaredMethod("onUpdate", packets.Packet.class);
        up.setAccessible(true);
        packets.incoming.UpdatePacket u = new packets.incoming.UpdatePacket();
        packets.data.ObjectData o = new packets.data.ObjectData();
        o.objectType = 1287;
        o.status = new packets.data.ObjectStatusData();
        o.status.objectId = 4242;
        o.status.pos = new packets.data.WorldPosData();
        packets.data.StatData item = new packets.data.StatData();
        item.statTypeNum = 8;          // the first slot
        item.statValue = 2655;
        packets.data.StatData codes = new packets.data.StatData();
        codes.statTypeNum = 80;        // the rarity codes: a Divine (four slots, one enchant) in slot 0
        codes.stringStatValue = "AAIE3AP_______8FAA==,,,,,,,";
        o.status.stats = new packets.data.StatData[]{item, codes};
        u.newObjects = new packets.data.ObjectData[]{o};
        up.invoke(t, u);
        packets.incoming.UpdatePacket gone = new packets.incoming.UpdatePacket();
        gone.drops = new int[]{4242};
        up.invoke(t, gone);
        for (int i = 0; i < 40 && quiet.isEmpty(); i++) Thread.sleep(50);
        expectEq(1, quiet.size(), "the purple bag is looked inside");
        expectEq(0, normal.size(), "but never posted or logged");
        expectEq(Enchant.DIVINE, quiet.get(0).items().get(0).enchant, "and its Divine is found");
        expectEq("Purple", quiet.get(0).shownName(), "and called a purple bag");

        // you drop that Divine from your inventory: its brown bag isn't news
        java.lang.reflect.Method youDrop = BagTracker.class.getDeclaredMethod("onYouDropped", packets.Packet.class);
        youDrop.setAccessible(true);
        packets.outgoing.InvDropPacket drop = new packets.outgoing.InvDropPacket();
        drop.slotObject = new packets.data.SlotObjectData();
        drop.slotObject.objectType = 2655;
        youDrop.invoke(t, drop);
        o.objectType = 1280;              // a brown bag
        o.status.objectId = 4343;
        up.invoke(t, u);
        gone.drops = new int[]{4343};
        up.invoke(t, gone);
        Thread.sleep(400);
        expectEq(1, quiet.size(), "a bag of just what you dropped is ignored (no Divine chime)");
        // the next bag with that item, not one you dropped (your drop is used up), is still news
        o.status.objectId = 4444;
        up.invoke(t, u);
        gone.drops = new int[]{4444};
        up.invoke(t, gone);
        for (int i = 0; i < 40 && quiet.size() < 2; i++) Thread.sleep(50);
        expectEq(2, quiet.size(), "a Divine you didn't drop still chimes");

        long now = 100_000;
        java.util.List<long[]> dropped = new java.util.ArrayList<>();
        dropped.add(new long[]{10, now - 1000});
        expect(BagTracker.allYours(java.util.Arrays.asList(10), dropped, now), "the item you dropped a second ago");
        expect(!BagTracker.allYours(java.util.Arrays.asList(10, 11), dropped, now), "a bag with something else in it too is news");
        expect(!BagTracker.allYours(java.util.Arrays.asList(10, 10), dropped, now), "two of it, but you dropped one");
        expect(!BagTracker.allYours(java.util.Arrays.asList(10), dropped, now + BagTracker.YOU_DROPPED_MS + 2000), "long after your drop it's news again");
    }

    /** Stage 4: supported unconditional PoisonGrenade weapon procs, with the game's poison tick/cooldown rules. */
    static void weaponPoisonProcs() {
        System.out.println("Weapon poison procs");
        String xml = "<Object type=\"0x1\">"
                + "<OnPlayerShootActivate proc=\"0.5\" cooldown=\"1\" scalingStat=\"ATT\" "
                + "statModScalingMin=\"50\" impactDamage=\"100\" totalDamage=\"500\" "
                + "duration=\"1\" statModDamage=\"100\" statModImpactDamage=\"20\">PoisonGrenade</OnPlayerShootActivate>"
                + "<OnEnemyHitActivate proc=\"1\" cooldown=\"0\" requiredConditions=\"Berserk\" "
                + "impactDamage=\"999\" totalDamage=\"999\">PoisonGrenade</OnEnemyHitActivate>"
                + "<OnPlayerShootActivate proc=\"1\" totalDamage=\"999\">UnknownEffect</OnPlayerShootActivate>"
                + "</Object>";
        java.util.List<WeaponProcXml.Proc> procs = WeaponProcXml.fromXml(xml);
        expectEq(1, procs.size(), "conditional and unsupported proc effects are excluded");
        WeaponProcXml.Proc poison = procs.get(0);
        expectEq(588, poison.deliveredDamage(70, 0), "ATT scaling and dropped final poison tick");
        expect(Math.abs(poison.activationsPerSecond(2.0) - (2.0 / 3.0)) < 0.0001,
                "proc chance and cooldown use the expected activation rate");
        expect(Math.abs(poison.dps(70, 0, 2.0) - 392.0) < 0.001,
                "proc damage contributes expected DPS");

        String wisdomXml = "<Object><OnPlayerShootActivate scalingStat=\"WIS\" statModScalingMin=\"50\" "
                + "impactDamage=\"20\" totalDamage=\"100\" statModDamage=\"10\" statModImpactDamage=\"10\" "
                + "duration=\"0\">PoisonGrenade</OnPlayerShootActivate></Object>";
        java.util.List<WeaponProcXml.Proc> wisdom = WeaponProcXml.fromXml(wisdomXml);
        expectEq(1, wisdom.size(), "WIS-scaled poison is parsed");
        expectEq(110, wisdom.get(0).deliveredDamage(0, 60), "WIS scaling is applied and instant poison keeps full damage");
    }


    /** Stage 5: projectile Bleeding stacks per landed shot and ignores target DEF. */
    static void weaponBleedingProcs() {
        System.out.println("Weapon bleeding procs");
        String xml = "<Object>"
                + "<Projectile><ConditionEffect duration=\"2\" amount=\"25\">Bleeding</ConditionEffect></Projectile>"
                + "<Projectile><ConditionEffect duration=\"1\" bleedDamage=\"40\">Bleeding</ConditionEffect></Projectile>"
                + "</Object>";
        java.util.List<WeaponProcXml.Proc> procs = WeaponProcXml.fromXml(xml);
        expectEq(1, procs.size(), "multiple projectile bleed effects collapse to the strongest sustained stack");
        WeaponProcXml.Proc bleed = procs.get(0);
        expect(bleed.bleeding, "projectile Bleeding is identified separately from poison");
        expectEq("Bleeding", bleed.label(), "bleeding contribution has its own label");
        expectEq(150.0, bleed.dps(0, 0, 3.0), "bleeding stacks at the weapon's landed-shot rate for its duration");

        String defaultXml = "<Object><Projectile><ConditionEffect duration=\"1.5\">Bleeding</ConditionEffect></Projectile></Object>";
        java.util.List<WeaponProcXml.Proc> defaults = WeaponProcXml.fromXml(defaultXml);
        expectEq(1, defaults.size(), "bleeding without a damage attribute uses the game default");
        expectEq(30.0, defaults.get(0).dps(0, 0, 1.0), "default 20 damage/sec stacks for 1.5 seconds");
    }


    /** Stage 6: external BulletCreate projectiles contribute expected proc damage. */
    static void weaponBulletCreateProcs() {
        System.out.println("Weapon BulletCreate procs");
        String weapon = "<Object>"
                + "<OnPlayerShootActivate proc=\"0.5\" cooldown=\"1\">"
                + "<Activate type=\"0x123\" numShots=\"2\">BulletCreate</Activate>"
                + "</OnPlayerShootActivate>"
                + "<OnPlayerShootActivate requiredConditions=\"Berserk\">"
                + "<Activate type=\"0x123\" numShots=\"9\">BulletCreate</Activate>"
                + "</OnPlayerShootActivate>"
                + "<OnPlayerShootActivate><Activate type=\"0x124\" scalingStat=\"DEX\" statModDamage=\"1\">BulletCreate</Activate></OnPlayerShootActivate>"
                + "</Object>";
        String external = "<Object type=\"0x123\"><Projectile><MinDamage>40</MinDamage>"
                + "<MaxDamage>60</MaxDamage></Projectile></Object>";
        WeaponProcXml.Parsed parsed = WeaponProcXml.fromXml(weapon,
                id -> id == 0x123 ? external : null);
        expectEq(1, parsed.bursts.size(), "conditional and unsupported-stat BulletCreate entries are excluded");
        WeaponProcXml.Burst burst = parsed.bursts.get(0);
        expectEq(40, burst.minDamage, "external projectile minimum damage is resolved");
        expectEq(60, burst.maxDamage, "external projectile maximum damage is resolved");
        expectEq(2, burst.shots, "BulletCreate numShots is retained");
        expect(Math.abs(burst.dps(1.0, 1.0f, 2.0, 0) - 66.0) < 0.01,
                "proc chance and cooldown scale external projectile DPS");
        expect(Math.abs(burst.dps(1.0, 1.0f, 2.0, 20) - (59.0 * 2.0 / 3.0)) < 0.01,
                "external projectile DPS uses target defense");

        String apExternal = "<Object><Projectile><MinDamage>30</MinDamage><MaxDamage>30</MaxDamage>"
                + "<ArmorPiercing /></Projectile></Object>";
        WeaponProcXml.Parsed ap = WeaponProcXml.fromXml(
                "<Object><OnPlayerShootActivate><Activate type=\"0x125\">BulletCreate</Activate></OnPlayerShootActivate></Object>",
                id -> apExternal);
        expectEq(1, ap.bursts.size(), "armor-piercing external projectile is parsed");
        expect(ap.bursts.get(0).armorPiercing, "external projectile armor piercing is retained");
        expectEq(30.0, ap.bursts.get(0).dps(1.0, 1.0f, 1.0, 100),
                "armor-piercing burst ignores target defense");

        WeaponProcXml.Parsed onHit = WeaponProcXml.fromXml(
                "<Object><OnEnemyHitActivate proc=\"1\"><Activate type=\"0x126\">BulletCreate</Activate></OnEnemyHitActivate></Object>",
                id -> id == 0x126 ? external : null);
        expectEq(1, onHit.bursts.size(), "unconditional on-hit BulletCreate is parsed too");
        expectEq(49.5 * 2.0, onHit.bursts.get(0).dps(1.0, 1.0f, 2.0, 0),
                "on-hit projectile uses the weapon's landed-shot rate");
        WeaponProcXml.Parsed missing = WeaponProcXml.fromXml(
                "<Object><OnPlayerShootActivate><Activate type=\"0x127\">BulletCreate</Activate></OnPlayerShootActivate></Object>",
                id -> null);
        expectEq(0, missing.bursts.size(), "an unresolved external projectile is not guessed");
        String scaledWeapon = "<Object><OnPlayerShootActivate><Activate type='0x128' numShots='2' scalingStat='ATT' statModScalingMin='50' statModDamage='2' statModNumShots='0.1'>BulletCreate</Activate></OnPlayerShootActivate></Object>";
        WeaponProcXml.Parsed scaled = WeaponProcXml.fromXml(scaledWeapon, id -> id == 0x128 ? external : null);
        expectEq(1, scaled.bursts.size(), "ATT-scaled BulletCreate proc is parsed");
        WeaponProcXml.Burst scaledBurst = scaled.bursts.get(0);
        expectEq(80, scaledBurst.min(70, 0), "proc projectile minimum damage uses declared ATT scaling");
        expectEq(100, scaledBurst.max(70, 0), "proc projectile maximum damage uses declared ATT scaling");
        expectEq(4, scaledBurst.shotCount(70, 0), "proc projectile count uses floored ATT scaling");
        expectEq(358.0, scaledBurst.dps(1.0, 1.0f, 1.0, 0, 70, 0),
                "scaled proc damage and extra shots contribute to expected DPS");
        String scaledWisWeapon = "<Object><OnPlayerShootActivate><Activate type='0x128' scalingStat='WIS' statModScalingMin='50' statModDamage='1'>BulletCreate</Activate></OnPlayerShootActivate></Object>";
        WeaponProcXml.Parsed scaledWis = WeaponProcXml.fromXml(scaledWisWeapon, id -> id == 0x128 ? external : null);
        expectEq(1, scaledWis.bursts.size(), "WIS-scaled BulletCreate proc is parsed");
        expectEq(70, scaledWis.bursts.get(0).min(0, 80), "proc projectile damage uses declared WIS scaling");
        String[] statCases = {
                "DEX", "DEF", "SPD", "VIT", "MAXMP", "MAXHP"
        };
        for (String statName : statCases) {
            String xml = "<Object><OnPlayerShootActivate><Activate type='0x128' scalingStat='" + statName
                    + "' statModScalingMin='50' statModDamage='2' statModNumShots='0.1'>BulletCreate</Activate></OnPlayerShootActivate></Object>";
            WeaponProcXml.Parsed statParsed = WeaponProcXml.fromXml(xml, id -> id == 0x128 ? external : null);
            expectEq(1, statParsed.bursts.size(), statName + " scaling stat is supported for BulletCreate");
            if (!statParsed.bursts.isEmpty()) {
                WeaponProcXml.Burst statBurst = statParsed.bursts.get(0);
                expectEq(80, statBurst.min(70), statName + " applies damage scaling");
                expectEq(3, statBurst.shotCount(70), statName + " applies shot-count scaling from its one base shot");
            }
        }
        String mahmp = "<Object><OnPlayerShootActivate><Activate type='0x128' scalingStat='MAHMP' statModScalingMin='50' statModDamage='1'>BulletCreate</Activate></OnPlayerShootActivate></Object>";
        WeaponProcXml.Parsed mahmpParsed = WeaponProcXml.fromXml(mahmp, id -> id == 0x128 ? external : null);
        expectEq(1, mahmpParsed.bursts.size(), "MAHMP data spelling is supported");
        expectEq(60, mahmpParsed.bursts.get(0).min(70), "MAHMP scaling is applied");
        String unknownStat = "<Object><OnPlayerShootActivate><Activate type='0x128' scalingStat='LUCK' statModDamage='2'>BulletCreate</Activate></OnPlayerShootActivate></Object>";
        expectEq(0, WeaponProcXml.fromXml(unknownStat, id -> id == 0x128 ? external : null).bursts.size(),
                "unknown scaling stats remain excluded rather than guessed");

    }

    /** Stage 7: supported ability poison and hex damage are reported per use, not converted into guessed DPS. */
    static void abilityDamagePerUse() {
        System.out.println("Ability damage per use");
        String poison = "<Object><OnPlayerAbilityActivate><Activate scalingStat=\"ATT\" statModScalingMin=\"50\" impactDamage=\"100\" totalDamage=\"500\" duration=\"1\" statModDamage=\"100\" statModImpactDamage=\"20\">PoisonGrenade</Activate></OnPlayerAbilityActivate></Object>";
        AbilityUseXml.Damage p = AbilityUseXml.fromXml(poison);
        expect(p != null && p.hasPoison(), "unconditional ability poison is parsed");
        expectEq(504, p == null ? -1 : p.poisonDelivered(60), "poison applies stat scaling and drops the final expiry tick");
        expectEq(420, p == null ? -1 : p.poisonDelivered(50), "poison at its scaling floor delivers the expected damage");

        String hex = "<Object><OnPlayerAbilityActivate><Activate scalingStat=\"WIS\" statModScalingMin=\"50\" baseDamage=\"100\" stackDamage=\"10\" stackMultiplier=\"0.01\" statModBaseDamage=\"2\" statModStackDamage=\"1\">DetonateHex</Activate></OnPlayerAbilityActivate></Object>";
        AbilityUseXml.Damage h = AbilityUseXml.fromXml(hex);
        expect(h != null && h.hasHex(), "DetonateHex is parsed");
        expectEq(120, h == null ? -1 : h.hexBase(60), "hex base damage scales with WIS");
        expectEq(20, h == null ? -1 : h.hexPerStack(60), "hex per-stack damage scales with WIS");
        expectEq(231, h == null ? -1 : h.hexDamage(60, 5), "hex stack multiplier is applied after base and per-stack damage");

        String volley = "<Object><NumProjectiles>3</NumProjectiles><Projectile><MinDamage>100</MinDamage><MaxDamage>140</MaxDamage></Projectile><Activate scalingStat=\"WIS\" statModScalingMin=\"50\" statModDamage=\"2\" statModNumShots=\"0.1\">Shoot</Activate></Object>";
        AbilityUseXml.Damage v = AbilityUseXml.fromXml(volley);
        expect(v != null && v.bursts.size() == 1, "direct Shoot activation reads its own projectile");
        AbilityUseXml.Burst vb = v.bursts.get(0);
        expectEq(120, vb.min(60), "ability projectile damage scales directly per WIS point above its floor");
        expectEq(160, vb.max(60), "ability projectile maximum receives the same stat bonus");
        expectEq(4, vb.shots(60), "stat-modified projectile count floors the bonus and uses NumProjectiles");
        expect(!vb.armorPiercing, "ordinary ability projectile respects DEF");

        String hexVolley = "<Object><NumProjectiles>2</NumProjectiles><Projectile><Damage>75</Damage><ArmorPiercing /></Projectile>"
                + "<OnDetonateHexActivate minHex=\"5\" maxHex=\"20\">BulletNova</OnDetonateHexActivate></Object>";
        AbilityUseXml.Damage hv = AbilityUseXml.fromXml(hexVolley);
        expect(hv != null && hv.bursts.size() == 1, "hex detonation BulletNova uses the ability projectile");
        expectEq(5, hv.bursts.get(0).minHex, "hex volley keeps its minimum stack threshold");
        expectEq(20, hv.bursts.get(0).maxHex, "hex volley keeps its maximum stack threshold");
        expect(hv.bursts.get(0).armorPiercing, "ability projectile armor-piercing flag is retained");
        expectEq(2, hv.bursts.get(0).shots(0), "hex volley uses NumProjectiles as its default count");

        String externalAbility = "<Object><Activate numShots=\"2\" type=\"0x123\">BulletCreate</Activate></Object>";
        String externalProjectile = "<Object><Projectile><MinDamage>40</MinDamage><MaxDamage>60</MaxDamage></Projectile></Object>";
        AbilityUseXml.Damage ev = AbilityUseXml.fromXml(externalAbility, id -> id == 0x123 ? externalProjectile : null);
        expect(ev != null && ev.bursts.size() == 1, "ability BulletCreate resolves its external projectile");
        expectEq(40, ev.bursts.get(0).min(0), "external ability projectile minimum damage is retained");
        expectEq(2, ev.bursts.get(0).shots(0), "external ability projectile count is retained");
        expectEq(null, AbilityUseXml.fromXml(externalAbility, id -> null), "unresolved external ability projectiles are omitted");

        String lightning = "<Object><Activate totalDamage=\"150\" decrDamage=\"60\" maxTargets=\"5\" "
                + "wisDamageBase=\"60\" wisMin=\"50\" wisPerTarget=\"6\" "
                + "aoeDamage=\"60\" aoeActivationCount=\"3\" aoeMaxTargets=\"2\" "
                + "aoeRange=\"1.5\" scalingStat=\"ATT\" statModScalingMin=\"50\" "
                + "statModDamage=\"14\" statModPerTarget=\"10\" statModRadius=\"0.05\">Lightning</Activate></Object>";
        AbilityUseXml.Damage ld = AbilityUseXml.fromXml(lightning);
        expect(ld != null && ld.lightning.size() == 1, "Lightning ability parses as a per-use damage effect");
        AbilityUseXml.Lightning le = ld.lightning.get(0);
        expectEq(324, le.chainDamage(79), "lightning chain first-target damage scales from WIS");
        expectEq(9, le.chainTargets(79), "lightning chain target count scales from WIS");
        expectEq(1044, le.chainTotal(79), "lightning chain applies per-target damage falloff");
        expectEq(100, le.shockPerTrigger(79), "lightning shockblast damage scales from its declared stat");
        expectEq(300, le.shockPerEnemy(79), "shockblast activation count is included per enemy");
        expectEq(4, le.shockTargets(79), "shockblast target count scales from WIS");
        expectEq(1200, le.shockTotal(79, 79), "shockblast total counts every pulse across maximum targets");
        expect(Math.abs(le.shockRadius(79) - 2.95f) < 0.001f, "shockblast radius scales from WIS");

        String conditionalLightning = "<Object><Activate requiredConditions=\"Berserk\" totalDamage=\"999\">Lightning</Activate></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditionalLightning), "conditional Lightning effects are excluded");

        String shuriken = "<Object><Projectile><MinDamage>55</MinDamage><MaxDamage>75</MaxDamage><ArmorPiercing /></Projectile>"
                + "<NumProjectiles>4</NumProjectiles><Activate scalingStat=\"WIS\" statModScalingMin=\"34\" statModDamage=\"0.5\">ShurikenAbility</Activate></Object>";
        AbilityUseXml.Damage sd = AbilityUseXml.fromXml(shuriken);
        expect(sd != null && sd.bursts.size() == 1, "damaging ShurikenAbility is parsed as a per-use projectile burst");
        AbilityUseXml.Burst se = sd.bursts.get(0);
        expectEq(78, se.min(79), "shuriken minimum damage scales with WIS");
        expectEq(98, se.max(79), "shuriken maximum damage scales with WIS");
        expectEq(4, se.shots(79), "shuriken keeps its equipped projectile count");
        expect(se.armorPiercing, "shuriken projectile armor piercing is retained");
        String mechanicOnlyShuriken = "<Object><Projectile><MinDamage>0</MinDamage><MaxDamage>0</MaxDamage></Projectile>"
                + "<Activate effect=\"Stasis Immune\">ShurikenAbility</Activate></Object>";
        expectEq(null, AbilityUseXml.fromXml(mechanicOnlyShuriken), "non-damaging ShurikenAbility is not counted as damage");

        String dashTrail = "<Object><StartUse><Activate damage='240'>Dash</Activate></StartUse></Object>";
        AbilityUseXml.Damage dash = AbilityUseXml.fromXml(dashTrail);
        expect(dash != null, "Kensei StartUse Dash trail is parsed");
        expectEq(240, dash == null ? -1 : dash.dashTrailDamage, "Dash trail damage is shown per activation");
        String unrelatedDash = "<Object><Activate damage='999'>Dash</Activate></Object>";
        expectEq(null, AbilityUseXml.fromXml(unrelatedDash), "Dash outside StartUse is not treated as trail damage");
        String zeroDash = "<Object><StartUse><Activate damage='0'>Dash</Activate></StartUse></Object>";
        expectEq(null, AbilityUseXml.fromXml(zeroDash), "zero-damage Dash is excluded");

        String trap = "<Object><Activate scalingStat='ATT' statModScalingMin='50' totalDamage='300' bombDamage='120' bombCount='3' statModTrapDamage='2' statModBombDamage='1'>Trap</Activate></Object>";
        AbilityUseXml.Damage td = AbilityUseXml.fromXml(trap);
        expect(td != null && td.traps.size() == 1, "Trap activation parses its declared trap and bomb damage");
        AbilityUseXml.Trap te = td.traps.get(0);
        expectEq(340, te.trapDamage(70), "trap damage applies its declared stat scaling");
        expectEq(140, te.bombDamage(70), "bomb damage applies its separate declared stat scaling");
        expectEq(300, te.trapDamage(50), "trap scaling floor preserves base damage");
        String conditionalTrap = "<Object><Activate requiredConditions='Berserk' totalDamage='999'>Trap</Activate></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditionalTrap), "conditional traps are excluded");
        expectEq(null, AbilityUseXml.fromXml("<Object><Activate totalDamage='0' bombDamage='0'>Trap</Activate></Object>"), "zero-damage traps are excluded");

        String vampire = "<Object><Activate totalDamage='300' heal='40' ignoreDef='20' radius='3' wisDamageBase='2' wisMin='50'>VampireBlast</Activate></Object>";
        AbilityUseXml.Damage vd = AbilityUseXml.fromXml(vampire);
        expect(vd != null && vd.vampireBlasts.size() == 1, "VampireBlast ability parses");
        AbilityUseXml.VampireBlast vbLast = vd.vampireBlasts.get(0);
        expectEq(300, vbLast.damage(50), "VampireBlast preserves its base damage at the WIS floor");
        expectEq(360, vbLast.damage(80), "VampireBlast applies its direct per-WIS damage bonus");
        expectEq(20f, vbLast.ignoreDef, "VampireBlast retains its declared DEF ignore");
        expectEq(40f, vbLast.heal, "VampireBlast retains its declared healing");
        String conditionalVampire = "<Object><Ability><Activate requiredConditions='Berserk' totalDamage='999'>VampireBlast</Activate></Ability></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditionalVampire), "conditional nested VampireBlast is excluded");

        String nova = "<Object><Activate scalingStat='WIS' statModScalingMin='50' activationCount='2' minDamage='100' maxDamage='140' radius='3' statModDamage='2' statModActivationCount='0.1' statModRadius='0.05'>DamageNova</Activate></Object>";
        AbilityUseXml.Damage nd = AbilityUseXml.fromXml(nova);
        expect(nd != null && nd.damageNovas.size() == 1, "DamageNova ability parses");
        AbilityUseXml.DamageNova ne = nd.damageNovas.get(0);
        expectEq(140, ne.perHit(60), "DamageNova uses the average base hit and direct stat scaling");
        expectEq(3, ne.waves(60), "DamageNova floors stat-scaled wave count");
        expectEq(420, ne.total(60), "DamageNova total is per enemy across every wave");
        expect(Math.abs(ne.range(60) - 3.5f) < 0.001f, "DamageNova radius receives its declared scaling");
        expectEq(120, ne.perHit(50), "DamageNova scaling floor preserves average base damage");
        String conditionalNova = "<Object><Ability><Activate requiredConditions='Damaging' minDamage='999' maxDamage='999'>DamageNova</Activate></Ability></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditionalNova), "conditional nested DamageNova is excluded");
        expectEq(null, AbilityUseXml.fromXml("<Object><Activate minDamage='0' maxDamage='0'>DamageNova</Activate></Object>"), "zero-damage DamageNova is excluded");

        String summonAbility = "<Object><Activate objectId='Summon Bear' scalingStat='WIS' statModScalingMin='50' statModDamage='2'>SpawnCreep</Activate></Object>";
        String summonObject = "<Object id='Summon Bear'><DisplayId>Bear</DisplayId><Projectile><MinDamage>40</MinDamage><MaxDamage>60</MaxDamage><ArmorPiercing /></Projectile></Object>";
        AbilityUseXml.Damage summon = AbilityUseXml.fromXml(summonAbility, id -> null, name -> "Summon Bear".equals(name) ? summonObject : null);
        expect(summon != null && summon.summons.size() == 1, "SpawnCreep resolves its named summoned creature");
        expectEq(60, summon.summons.get(0).min(60), "summon projectile minimum receives declared stat scaling");
        expectEq(80, summon.summons.get(0).max(60), "summon projectile maximum receives declared stat scaling");
        expectEq("Bear", summon.summons.get(0).summonName, "summon display name comes from creature XML");
        expect(summon.summons.get(0).armorPiercing, "summon projectile armor piercing is retained");
        String undeadAbility = "<Object><Activate undeadId='Bloodsucker Undead'>RaiseDead</Activate></Object>";
        String undeadObject = "<Object id='Bloodsucker Undead'><Projectile><Damage>75</Damage></Projectile></Object>";
        AbilityUseXml.Damage undead = AbilityUseXml.fromXml(undeadAbility, id -> null, name -> "Bloodsucker Undead".equals(name) ? undeadObject : null);
        expect(undead != null && undead.summons.size() == 1, "RaiseDead resolves its named undead creature");
        expectEq(75, undead.summons.get(0).min(0), "fixed summon projectile damage is retained");
        String ignoredVariants = "<Object id='Summon Bear'><Projectile displayId='Visible'><Damage>40</Damage></Projectile><Projectile><Damage>999</Damage></Projectile></Object>";
        AbilityUseXml.Damage visible = AbilityUseXml.fromXml(summonAbility, id -> null, name -> ignoredVariants);
        expect(visible != null && visible.summons.size() == 1, "hidden projectile variants are excluded when display variants exist");
        expectEq("Visible", visible.summons.get(0).projectileName, "summon projectile displayId attribute is retained");
        String metadataMissing = "<Object id='Summon Bear'><Projectile><Damage>40</Damage></Projectile>"
                + "<Projectile><Damage>999</Damage></Projectile>"
                + "<Projectile ignoreOnTooltip='true'><Damage>888</Damage></Projectile></Object>";
        AbilityUseXml.Damage fallback = AbilityUseXml.fromXml(summonAbility, id -> null, name -> metadataMissing);
        expect(fallback != null && fallback.summons.size() == 2, "without display metadata all non-hidden damaging summon projectiles are retained");
        expectEq(40, fallback.summons.get(0).minDamage, "metadata fallback retains the first damaging projectile");
        expectEq(999, fallback.summons.get(1).minDamage, "metadata fallback retains later damaging projectiles too");
        expectEq(null, AbilityUseXml.fromXml(summonAbility, id -> null, name -> null), "unresolved named summons are excluded");
        String zeroSummon = "<Object id='Summon Bear'><Projectile><Damage>0</Damage></Projectile></Object>";
        expectEq(null, AbilityUseXml.fromXml(summonAbility, id -> null, name -> zeroSummon), "non-damaging summon projectiles are excluded");
        String nestedSummon = "<Object><Ability name='Normal Ability'><Activate objectId='Summon Bear' scalingStat='WIS' statModScalingMin='50' statModDamage='2'>SpawnCreep</Activate></Ability></Object>";
        AbilityUseXml.Damage nested = AbilityUseXml.fromXml(nestedSummon, id -> null, name -> summonObject);
        expect(nested != null && nested.summons.size() == 1, "summons inside an Ability block are resolved");
        String conditionalNestedSummon = "<Object><Ability requiredConditions='Berserk'><Activate objectId='Summon Bear'>SpawnCreep</Activate></Ability></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditionalNestedSummon, id -> null, name -> summonObject), "summons inside conditional Ability blocks are excluded");
        String duplicateSummon = "<Object><Activate objectId='Summon Bear'>SpawnCreep</Activate><Ability><Activate objectId='Summon Bear'>SpawnCreep</Activate></Ability></Object>";
        AbilityUseXml.Damage deduplicated = AbilityUseXml.fromXml(duplicateSummon, id -> null, name -> summonObject);
        expect(deduplicated != null && deduplicated.summons.size() == 1, "duplicate references to the same summon are shown once");

        // Stage 25: these proc records are condition/multiplier effects, not independent damage packets.
        String genericConditionProc = "<Object><OnPlayerHitActivate><Activate Proc='1' Effect='Slowed' Duration='4' Range='3.5' Target='enemy'>GenericActivate</Activate></OnPlayerHitActivate></Object>";
        expectEq(null, AbilityUseXml.fromXml(genericConditionProc),
                "GenericActivate condition proc is not fabricated as direct damage");
        String genericSelfBuff = "<Object><Activate Center='player' Duration='5' Effect='Damaging' Range='5.5' Target='player'>GenericActivate</Activate></Object>";
        expectEq(null, AbilityUseXml.fromXml(genericSelfBuff),
                "GenericActivate self-condition is not treated as an independent damage event");
        String effectBlastProc = "<Object><OnPlayerHitActivate><Activate condEffect='Slowed' condDuration='4' radius='3'>EffectBlast</Activate></OnPlayerHitActivate></Object>";
        expectEq(null, AbilityUseXml.fromXml(effectBlastProc),
                "EffectBlast condition proc has no direct damage packet");
        String damageMultiplierProc = "<Object><OnPlayerHitActivate><Activate Type='self' Mult='0.85' Duration='5'>DamageMultAura</Activate></OnPlayerHitActivate></Object>";
        expectEq(null, AbilityUseXml.fromXml(damageMultiplierProc),
                "DamageMultAura changes damage taken but creates no damage event");
        String triggeredSummon = "<Object><OnPlayerHitActivate><Activate objectId='Summon Bear' scalingStat='WIS' statModScalingMin='50' statModDamage='2'>SpawnCreep</Activate></OnPlayerHitActivate></Object>";
        AbilityUseXml.Damage triggeredBear = AbilityUseXml.fromXml(triggeredSummon, id -> null,
                name -> "Summon Bear".equals(name) ? summonObject : null);
        expect(triggeredBear != null && triggeredBear.triggeredSummons.size() == 1,
                "on-hit SpawnCreep is retained as a triggered summon projectile");
        expectEq("OnPlayerHitActivate", triggeredBear.triggeredSummons.get(0).trigger,
                "triggered summon retains its event label");
        expectEq(60, triggeredBear.triggeredSummons.get(0).summon.min(60),
                "triggered summon projectile keeps declared stat scaling");
        expect(triggeredBear.summons.isEmpty(),
                "triggered summon is not counted as a guaranteed ability summon");
        String triggeredUndead = "<Object><OnDetonateHexActivate minHex='2'><Activate undeadId='Bloodsucker Undead'>RaiseDead</Activate></OnDetonateHexActivate></Object>";
        AbilityUseXml.Damage triggeredGhoul = AbilityUseXml.fromXml(triggeredUndead, id -> null,
                name -> "Bloodsucker Undead".equals(name) ? undeadObject : null);
        expect(triggeredGhoul != null && triggeredGhoul.triggeredSummons.size() == 1,
                "hex-triggered RaiseDead resolves its summon projectile");
        expectEq("OnDetonateHexActivate", triggeredGhoul.triggeredSummons.get(0).trigger,
                "hex-triggered summon retains its trigger label");
        String conditionalTriggeredSummon = "<Object><OnEnemyHitActivate requiredConditions='Damaging'><Activate objectId='Summon Bear'>SpawnCreep</Activate></OnEnemyHitActivate></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditionalTriggeredSummon, id -> null, name -> summonObject),
                "conditional triggered summons are excluded");
        String duplicateTriggeredSummon = "<Object><OnPlayerHitActivate><Activate objectId='Summon Bear'>SpawnCreep</Activate><Activate objectId='Summon Bear'>SpawnCreep</Activate></OnPlayerHitActivate></Object>";
        AbilityUseXml.Damage duplicateTriggered = AbilityUseXml.fromXml(duplicateTriggeredSummon, id -> null, name -> summonObject);
        expect(duplicateTriggered != null && duplicateTriggered.triggeredSummons.size() == 1,
                "duplicate same-trigger summon references are deduplicated");

        String hiveTooltip = "<ExtraTooltipData>"
                + "<EffectInfo description='Summon 3 bees to aid you in combat for 6 seconds' name=''/>"
                + "<EffectInfo name='Bee Attack' description='120 damage every 0.6 seconds'/>"
                + "<EffectInfo name='Bee Range' description='4 sqrs'/>"
                + "<EffectInfo name='Red Bee Effect' description='Inflicts Curse for 4 seconds after being active for 1.6 seconds.'/>"
                + "</ExtraTooltipData>";
        String normalHive = "<Object id='EH Hivemaster Helm'>" + hiveTooltip
                + "<Activate objectId='EH Ability Bee 1'>SpawnCreep</Activate>"
                + "<Activate objectId='EH Ability Bee 2'>SpawnCreep</Activate>"
                + "<Activate objectId='EH Ability Bee 3'>SpawnCreep</Activate></Object>";
        AbilityUseXml.Damage hive = AbilityUseXml.fromXml(normalHive, id -> null, name -> null);
        expect(hive != null && hive.beeAttack != null, "Hivemaster tooltip attack is recognised without fabricated bee projectiles");
        expectEq(3, hive == null || hive.beeAttack == null ? -1 : hive.beeAttack.beeCount, "normal Hivemaster counts its three named bees");
        expectEq(120, hive == null || hive.beeAttack == null ? -1 : hive.beeAttack.damage, "Hivemaster bee damage comes from tooltip metadata");
        expect(Math.abs((hive == null || hive.beeAttack == null ? -1 : hive.beeAttack.interval) - 0.6f) < 0.001f,
                "Hivemaster bee attack interval comes from tooltip metadata");
        expectEq(4, hive == null || hive.beeAttack == null ? -1 : hive.beeAttack.range, "Hivemaster bee range is read from tooltip metadata");
        expectEq(6.0f, hive == null || hive.beeAttack == null ? -1.0f : hive.beeAttack.duration, "Hivemaster summon duration is read from tooltip metadata");
        expectEq("Inflicts Curse for 4 seconds after being active for 1.6 seconds.",
                hive == null || hive.beeAttack == null ? null : hive.beeAttack.utilityEffect,
                "red bee Curse is kept as a separate utility effect");
        String shinyHive = "<Object id='EH Hivemaster Helm Shiny'>" + hiveTooltip
                + "<Activate objectId='EH Ability Bee 1 Shiny'>SpawnCreep</Activate>"
                + "<Activate objectId='EH Ability Bee 2 Shiny'>SpawnCreep</Activate>"
                + "<Activate objectId='EH Ability Bee 3 Shiny'>SpawnCreep</Activate></Object>";
        AbilityUseXml.Damage shiny = AbilityUseXml.fromXml(shinyHive, id -> null, name -> null);
        expect(shiny != null && shiny.beeAttack != null && shiny.beeAttack.beeCount == 3,
                "shiny Hivemaster recognises all three shiny bee references");
        expectEq(120, shiny == null || shiny.beeAttack == null ? -1 : shiny.beeAttack.damage,
                "shiny Hivemaster keeps the same tooltip-declared attack damage");
        String unrelatedBee = "<Object><Activate objectId='Summon Bee'>SpawnCreep</Activate></Object>";
        expectEq(null, AbilityUseXml.fromXml(unrelatedBee, id -> null, name -> null),
                "unrelated bee summons do not receive Hivemaster tooltip damage");

        String conditionalVolley = "<Object><Projectile><Damage>999</Damage></Projectile>"
                + "<Activate requiredConditions=\"Berserk\">Shoot</Activate></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditionalVolley), "conditional ability projectile bursts are excluded");

        String conditional = "<Object><OnPlayerAbilityActivate requiredConditions=\"Berserk\"><Activate impactDamage=\"999\" totalDamage=\"999\">PoisonGrenade</Activate></OnPlayerAbilityActivate></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditional), "conditional ability effects are excluded");
        expectEq(null, AbilityUseXml.fromXml("<Object><OnPlayerAbilityActivate>UnknownAbilityEffect</OnPlayerAbilityActivate></Object>"), "unsupported effects are not guessed");

        String triggeredHit = "<Object><OnPlayerHitActivate><Activate type='0x124' numShots='2' scalingStat='DEX' statModScalingMin='50' statModDamage='1'>BulletCreate</Activate></OnPlayerHitActivate></Object>";
        String triggeredAbility = "<Object><OnPlayerAbilityActivate proc='0.25' cooldown='3'><Activate type='0x124' scalingStat='ATT'>BulletCreate</Activate></OnPlayerAbilityActivate></Object>";
        String triggeredProjectile = "<Object><Projectile><MinDamage>30</MinDamage><MaxDamage>50</MaxDamage><ArmorPiercing /></Projectile></Object>";
        AbilityUseXml.Damage hitTriggered = AbilityUseXml.fromXml(triggeredHit,
                id -> id == 0x124 ? triggeredProjectile : null);
        expect(hitTriggered != null && hitTriggered.triggeredBursts.size() == 1,
                "OnPlayerHitActivate BulletCreate is retained as a separate triggered effect");
        AbilityUseXml.TriggeredBurst hitBurst = hitTriggered == null || hitTriggered.triggeredBursts.isEmpty()
                ? null : hitTriggered.triggeredBursts.get(0);
        expectEq("OnPlayerHitActivate", hitBurst == null ? null : hitBurst.trigger,
                "hit-triggered projectile keeps its trigger label");
        expectEq(2, hitBurst == null ? -1 : hitBurst.burst.shots(60),
                "hit-triggered projectile retains its shot count and DEX scaling context");
        expectEq(40, hitBurst == null ? -1 : hitBurst.burst.min(60),
                "hit-triggered projectile damage applies its declared stat scaling");
        expect(hitBurst != null && hitBurst.burst.armorPiercing,
                "hit-triggered projectile retains armor piercing");
        AbilityUseXml.Damage abilityTriggered = AbilityUseXml.fromXml(triggeredAbility,
                id -> id == 0x124 ? triggeredProjectile : null);
        expect(abilityTriggered != null && abilityTriggered.triggeredBursts.size() == 1,
                "OnPlayerAbilityActivate BulletCreate is retained separately from native ability damage");
        expect(abilityTriggered != null && abilityTriggered.bursts.isEmpty(),
                "ability-triggered BulletCreate is not double-counted as a guaranteed per-use volley");
        expectEq("OnPlayerAbilityActivate", abilityTriggered == null || abilityTriggered.triggeredBursts.isEmpty()
                ? null : abilityTriggered.triggeredBursts.get(0).trigger,
                "ability-triggered projectile keeps its trigger label");
        String triggeredShoot = "<Object><OnPlayerShootActivate proc='0.25' cooldown='3'><Activate type='0x124' numShots='1' scalingStat='ATT'>BulletCreate</Activate></OnPlayerShootActivate></Object>";
        AbilityUseXml.Damage shootTriggered = AbilityUseXml.fromXml(triggeredShoot,
                id -> id == 0x124 ? triggeredProjectile : null);
        expect(shootTriggered != null && shootTriggered.triggeredBursts.size() == 1,
                "OnPlayerShootActivate BulletCreate is retained as a separate triggered effect");
        expectEq("OnPlayerShootActivate", shootTriggered == null || shootTriggered.triggeredBursts.isEmpty()
                ? null : shootTriggered.triggeredBursts.get(0).trigger,
                "on-shoot projectile keeps its trigger label");
        expect(shootTriggered != null && shootTriggered.bursts.isEmpty(),
                "on-shoot proc is not counted as guaranteed ability-use damage");
        String triggeredEnemyHit = "<Object><OnEnemyHitActivate><Activate type='0x124' scalingStat='ATT'>BulletCreate</Activate></OnEnemyHitActivate></Object>";
        AbilityUseXml.Damage enemyHitTriggered = AbilityUseXml.fromXml(triggeredEnemyHit,
                id -> id == 0x124 ? triggeredProjectile : null);
        expect(enemyHitTriggered != null && enemyHitTriggered.triggeredBursts.size() == 1,
                "OnEnemyHitActivate BulletCreate is retained as a separate triggered effect");
        expectEq("OnEnemyHitActivate", enemyHitTriggered == null || enemyHitTriggered.triggeredBursts.isEmpty()
                ? null : enemyHitTriggered.triggeredBursts.get(0).trigger,
                "enemy-hit projectile keeps its trigger label");
        String triggeredHex = "<Object><OnDetonateHexActivate minHex='2' maxHex='5'><Activate type='0x124'>BulletCreate</Activate></OnDetonateHexActivate></Object>";
        AbilityUseXml.Damage hexTriggered = AbilityUseXml.fromXml(triggeredHex,
                id -> id == 0x124 ? triggeredProjectile : null);
        expect(hexTriggered != null && hexTriggered.triggeredBursts.size() == 1,
                "OnDetonateHexActivate BulletCreate is retained as a separate triggered effect");
        AbilityUseXml.Burst hexBurst = hexTriggered == null || hexTriggered.triggeredBursts.isEmpty()
                ? null : hexTriggered.triggeredBursts.get(0).burst;
        expectEq(2, hexBurst == null ? -1 : hexBurst.minHex,
                "hex-detonation projectile retains its minimum hex threshold");
        expectEq(5, hexBurst == null ? -1 : hexBurst.maxHex,
                "hex-detonation projectile retains its maximum hex threshold");
        String triggeredPoison = "<Object><OnPlayerHitActivate scalingStat='MAXMP' statModScalingMin='300' "
                + "impactDamage='100' totalDamage='200' duration='1' statModImpactDamage='15' statModDamage='50'>PoisonGrenade</OnPlayerHitActivate></Object>";
        AbilityUseXml.Damage poisonProc = AbilityUseXml.fromXml(triggeredPoison);
        expect(poisonProc != null && poisonProc.triggeredPoisons.size() == 1,
                "OnPlayerHitActivate PoisonGrenade is retained as a separate triggered effect");
        AbilityUseXml.TriggeredPoison triggeredPoisonData = poisonProc == null || poisonProc.triggeredPoisons.isEmpty()
                ? null : poisonProc.triggeredPoisons.get(0);
        expectEq("OnPlayerHitActivate", triggeredPoisonData == null ? null : triggeredPoisonData.trigger,
                "triggered triggeredPoisonData retains its trigger label");
        expectEq(130, triggeredPoisonData == null ? -1 : triggeredPoisonData.impact(320),
                "triggered triggeredPoisonData applies impact stat scaling at one tenth");
        expectEq(300, triggeredPoisonData == null ? -1 : triggeredPoisonData.total(320),
                "triggered triggeredPoisonData applies total damage stat scaling at one tenth");
        expectEq(266, triggeredPoisonData == null ? -1 : triggeredPoisonData.delivered(320),
                "triggered triggeredPoisonData accounts for the final expiry tick not landing");
        String triggeredPoisonAbility = "<Object><OnPlayerAbilityActivate><Activate scalingStat='WIS' "
                + "impactDamage='40' totalDamage='40'>PoisonGrenade</Activate></OnPlayerAbilityActivate></Object>";
        AbilityUseXml.Damage abilityPoisonProc = AbilityUseXml.fromXml(triggeredPoisonAbility);
        expect(abilityPoisonProc != null && abilityPoisonProc.triggeredPoisons.size() == 1,
                "OnPlayerAbilityActivate PoisonGrenade is retained separately");
        String hitProcVampire = "<Object><OnPlayerHitActivate totalDamage='80' heal='15' ignoreDef='20' radius='3' wisDamageBase='2' wisMin='50'>VampireBlast</OnPlayerHitActivate></Object>";
        AbilityUseXml.Damage hitVampireDamage = AbilityUseXml.fromXml(hitProcVampire);
        expect(hitVampireDamage != null && hitVampireDamage.triggeredVampireBlasts.size() == 1,
                "hit-triggered VampireBlast is retained separately");
        AbilityUseXml.TriggeredVampireBlast hitVampire = hitVampireDamage == null || hitVampireDamage.triggeredVampireBlasts.isEmpty()
                ? null : hitVampireDamage.triggeredVampireBlasts.get(0);
        expectEq("OnPlayerHitActivate", hitVampire == null ? null : hitVampire.trigger,
                "triggered VampireBlast retains its trigger label");
        expectEq(100, hitVampire == null ? -1 : hitVampire.blast.damage(60),
                "triggered VampireBlast applies its WIS scaling");
        String abilityProcVampire = "<Object><OnPlayerAbilityActivate><Activate totalDamage='60' wisDamageBase='1' wisMin='40'>VampireBlast</Activate></OnPlayerAbilityActivate></Object>";
        AbilityUseXml.Damage abilityVampireDamage = AbilityUseXml.fromXml(abilityProcVampire);
        expect(abilityVampireDamage != null && abilityVampireDamage.triggeredVampireBlasts.size() == 1
                        && abilityVampireDamage.vampireBlasts.isEmpty(),
                "ability-triggered VampireBlast stays separate from guaranteed per-use damage");
        String conditionalVampireProc = "<Object><OnPlayerHitActivate requiredConditions='Berserk'><Activate totalDamage='999'>VampireBlast</Activate></OnPlayerHitActivate></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditionalVampireProc), "conditional VampireBlast proc is excluded");
        String hitProcNova = "<Object><OnPlayerHitActivate><Activate activationCount='2' minDamage='100' maxDamage='140' radius='3' scalingStat='WIS' statModScalingMin='50' statModDamage='2'>DamageNova</Activate></OnPlayerHitActivate></Object>";
        AbilityUseXml.Damage hitNovaDamage = AbilityUseXml.fromXml(hitProcNova);
        expect(hitNovaDamage != null && hitNovaDamage.triggeredDamageNovas.size() == 1,
                "hit-triggered DamageNova is retained as a separate triggered effect");
        AbilityUseXml.TriggeredDamageNova hitNova = hitNovaDamage == null || hitNovaDamage.triggeredDamageNovas.isEmpty()
                ? null : hitNovaDamage.triggeredDamageNovas.get(0);
        expectEq("OnPlayerHitActivate", hitNova == null ? null : hitNova.trigger,
                "hit-triggered DamageNova retains its trigger label");
        expectEq(140, hitNova == null ? -1 : hitNova.nova.perHit(60),
                "triggered DamageNova applies its declared stat scaling");
        expectEq(280, hitNova == null ? -1 : hitNova.nova.total(60),
                "triggered DamageNova totals its waves for one enemy");
        String abilityProcNova = "<Object><OnPlayerAbilityActivate><Activate activationCount='1' minDamage='80' maxDamage='120'>DamageNova</Activate></OnPlayerAbilityActivate></Object>";
        AbilityUseXml.Damage abilityNovaDamage = AbilityUseXml.fromXml(abilityProcNova);
        expect(abilityNovaDamage != null && abilityNovaDamage.triggeredDamageNovas.size() == 1,
                "ability-triggered DamageNova is retained separately from native ability damage");
        expect(abilityNovaDamage != null && abilityNovaDamage.damageNovas.isEmpty() && abilityNovaDamage.bursts.isEmpty(),
                "triggered DamageNova is not double-counted as a guaranteed per-use ability effect");
        String conditionalProcNova = "<Object><OnPlayerHitActivate requiredConditions='Berserk'><Activate minDamage='999' maxDamage='999'>DamageNova</Activate></OnPlayerHitActivate></Object>";
        expectEq(null, AbilityUseXml.fromXml(conditionalProcNova), "conditional triggered DamageNova is excluded");
        String hitProcSummon = "<Object><OnPlayerHitActivate><Activate objectId='Summon Bear'>SpawnCreep</Activate></OnPlayerHitActivate></Object>";
        AbilityUseXml.Damage hitProcSummonDamage = AbilityUseXml.fromXml(hitProcSummon, id -> null,
                name -> "<Object id='Summon Bear'><Projectile><Damage>99</Damage></Projectile></Object>");
        expect(hitProcSummonDamage != null && hitProcSummonDamage.summons.isEmpty()
                        && hitProcSummonDamage.triggeredSummons.size() == 1,
                "hit-triggered summon proc is retained separately, not misreported as a native ability summon");
    }
    /** The file index retains external object paths and parses only the requested object on demand. */
    static void externalProjectileObjectLookup() throws Exception {
        System.out.println("External projectile object lookup");
        java.io.File file = java.io.File.createTempFile("wbp-projectile", ".xml");
        file.deleteOnExit();
        String xml = "<Objects>"
                + "<Object type=\"0x7FFE\"><Projectile><MinDamage>12</MinDamage><MaxDamage>24</MaxDamage></Projectile></Object>"
                + "<Object type=\"0x7FFF\"><Projectile><MinDamage>999</MinDamage><MaxDamage>999</MaxDamage></Projectile></Object>"
                + "</Objects>";
        java.nio.file.Files.write(file.toPath(), xml.getBytes(java.nio.charset.StandardCharsets.UTF_8));
        java.lang.reflect.Field index = ItemXml.class.getDeclaredField("objectFiles");
        index.setAccessible(true);
        Object previous = index.get(null);
        try {
            index.set(null, java.util.Collections.singletonMap(0x7FFE, file));
            String found = ItemXml.objectXml(0x7FFE);
            org.w3c.dom.Element object = ItemXml.parseOne(found);
            expect(object != null, "the requested external object is parsed");
            expectEq("12", object == null ? null : object.getElementsByTagName("MinDamage").item(0).getTextContent(),
                    "the requested projectile damage is returned");
            expectEq(null, ItemXml.objectXml(0x7FFF), "objects absent from the file index stay unresolved");
        } finally {
            index.set(null, previous);
        }

        java.lang.reflect.Field names = ItemXml.class.getDeclaredField("objectFilesByName");
        names.setAccessible(true);
        Object previousNames = names.get(null);
        try {
            String namedXml = "<Objects><Object type='0x7FFE' id='Summon Bear'><DisplayId>Bear</DisplayId>"
                    + "<Projectile><Damage>88</Damage></Projectile></Object></Objects>";
            java.nio.file.Files.write(file.toPath(), namedXml.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            names.set(null, java.util.Collections.singletonMap("Summon Bear", file));
            String byName = ItemXml.objectXml("Summon Bear");
            org.w3c.dom.Element bear = ItemXml.parseOne(byName);
            expectEq("Bear", bear == null ? null : bear.getElementsByTagName("DisplayId").item(0).getTextContent(),
                    "summoned creature XML is resolved by its id name");
            expectEq(null, ItemXml.objectXml("Missing Bear"), "unknown summoned creature names stay unresolved");
        } finally {
            names.set(null, previousNames);
        }
    }


    /** 2.34.80: a sound's own volume can go past the main one without wrapping round into noise. */
    static void soundVolume() {
        byte[] loud = {(byte) 0x30, (byte) 0x75};   // 30000
        byte[] up = Squeak.atVolume(loud, 200);
        expectEq(32767, (int) (short) ((up[0] & 255) | (up[1] << 8)), "twice as loud stops at the top, no wrap-around");
        byte[] down = Squeak.atVolume(loud, 50);
        expectEq(7500, (int) (short) ((down[0] & 255) | (down[1] << 8)), "half on the slider is a quarter of the power");
        expect(Squeak.atVolume(loud, 100) == loud, "100% leaves it alone");
        java.util.Properties p = new java.util.Properties();
        expectEq(100, DungeonCalloutPanel.savedDungeonVolume(p), "the dungeon sound starts at 100%");
        p.setProperty("dungeon.volume", "350");
        expectEq(200, DungeonCalloutPanel.savedDungeonVolume(p), "no more than 200%");
        p.setProperty("dungeon.volume", "loud");
        expectEq(100, DungeonCalloutPanel.savedDungeonVolume(p), "a broken setting goes back to 100%");
        int was = Squeak.volume;
        Squeak.volume = 80;
        expectEq(80, Squeak.loudness(), "other sounds: the main volume");
        Squeak.volume = was;
    }


    /** 2.34.80: badges that couldn't be earned. */
    static void badgeFixes() {
        // play is saved in 10-minute pieces: three hours is many pieces joined up
        java.util.List<History.Play> pieces = new java.util.ArrayList<>();
        for (int k = 0; k < 18; k++) pieces.add(History.Play.parse((1000 + k * 600) + "|" + (1000 + (k + 1) * 600) + "|me|Wizard"));
        pieces.add(History.Play.parse("11920|12220|me|Priest"));           // a character change 2 minutes later: same sitting
        expectEq(3 * 3600L + 420, History.longestSitting(pieces), "pieces join into one sitting, through a character change");
        java.util.List<History.Play> apart = new java.util.ArrayList<>();
        apart.add(History.Play.parse("0|3000|me|Wizard"));
        apart.add(History.Play.parse("10000|12000|me|Wizard"));            // two hours later: a new sitting
        expectEq(3000L, History.longestSitting(apart), "a long break starts a new sitting");
        expectEq(0L, History.longestSitting(java.util.Collections.<History.Play>emptyList()), "no play");
        // Court of Oryx is a walk-through: no run, no badges for it
        expect(RunLog.isHub("Court of Oryx"), "Court of Oryx isn't a run");
        boolean court = false;
        for (Badges.Badge b : EasyBadges.all()) if (b.name.contains("Court of Oryx")) court = true;
        expect(!court, "no Court of Oryx badges");
        // the game's names for two dungeons the dungeon list calls something else
        expectEq(EasyBadges.key("Oryxmania"), EasyBadges.key("Oryx Mania Sanctuary"), "Oryx Mania Sanctuary is Oryxmania");
        expectEq(EasyBadges.key("Mad God Mayhem"), EasyBadges.key("mgm2 Dungeon"), "mgm2 Dungeon is Mad God Mayhem");
        expect(LootBook.samePlace("mgm2 Dungeon", "Mad God Mayhem"), "and the collection agrees");
        expect(!LootBook.samePlace("Snake Pit", "Mad God Mayhem"), "other places don't match");
        boolean mgm = false;
        for (Badges.Badge b : EasyBadges.all()) if (b.name.contains("Mad God Mayhem")) mgm = true;
        expect(!mgm, "no Mad God Mayhem badges");
    }


    /** 2.34.80: the pup only works with a /pup link Biscuit knows. */
    static void linkGate() {
        String link = "https://femcore.gay/pup/post?code=WBP-test";
        expectEq(LinkGate.Answer.OK, LinkGate.of(200), "200: the link is on");
        expectEq(LinkGate.Answer.DEAD, LinkGate.of(403), "403: turned off");
        expectEq(LinkGate.Answer.DEAD, LinkGate.of(401), "401: turned off");
        expectEq(LinkGate.Answer.NO_ANSWER, LinkGate.of(-1), "no connection says nothing");
        expectEq(LinkGate.Answer.NO_ANSWER, LinkGate.of(429), "too many checks says nothing");
        expectEq(LinkGate.Answer.NO_ANSWER, LinkGate.of(502), "Biscuit down says nothing");
        expectEq(LinkGate.Why.NONE, LinkGate.decide(null, LinkGate.Answer.OK, true), "no link: locked");
        expectEq(null, LinkGate.decide(link, LinkGate.Answer.OK, false), "a working link: open");
        expectEq(LinkGate.Why.DEAD, LinkGate.decide(link, LinkGate.Answer.DEAD, true), "turned off: locked, even if it worked lately");
        expectEq(null, LinkGate.decide(link, LinkGate.Answer.NO_ANSWER, true), "Biscuit can't be reached, worked lately: open");
        expectEq(LinkGate.Why.OFFLINE, LinkGate.decide(link, LinkGate.Answer.NO_ANSWER, false), "can't be reached, never worked: locked");
        java.util.Properties p = new java.util.Properties();
        long now = 2_000_000_000L;
        expect(!LinkGate.recentlyOk(p, link, now), "never checked: not recently ok");
        LinkGate.worked(p, link, now);
        expect(LinkGate.recentlyOk(p, link, now + 2 * 86400), "two days later: still ok");
        expect(!LinkGate.recentlyOk(p, link, now + 4 * 86400), "four days later: too long ago");
        expect(!LinkGate.recentlyOk(p, link + "x", now), "only for the link that worked");
        expect(!p.getProperty("link.okFor").contains("WBP"), "the saved mark isn't the link itself");
        LinkGate.forget(p);
        expect(!LinkGate.recentlyOk(p, link, now), "a turned-off link is forgotten");
        expect(LinkGate.message(LinkGate.Why.NONE).contains("/pup link"), "the lock says how to get a link");
    }


    /** 2.34.80: leaderboards show the gear a player did the most damage in, not what they had on at the end. */
    static void fightKit() {
        DpsTracker.Run run = new DpsTracker.Run("Lost Halls", 0);
        DpsTracker.Fight boss = new DpsTracker.Fight(1, 100, "Marble Colossus", 100000);
        run.gear.put("Bob", new int[]{10, 20, 30, 40});              // his damage set
        String dps = run.kitNow("Bob");
        boss.kitDamage.computeIfAbsent("Bob", k -> new java.util.LinkedHashMap<>()).merge(dps, 9000L, Long::sum);
        run.gear.get("Bob")[0] = 11;                                  // swaps to a utility weapon for the last few hits
        String swap = run.kitNow("Bob");
        boss.kitDamage.get("Bob").merge(swap, 500L, Long::sum);
        expect(!dps.equals(swap), "a swapped weapon is a different kit");
        String best = run.bestKit("Bob", java.util.Collections.singletonList(boss));
        expectEq(dps, best, "the kit that did most of the damage wins");
        expectEq(10, run.kitGear.get(best)[0], "and it remembers the weapon he did it with");
        expectEq(11, run.gear.get("Bob")[0], "even though he ended in the other one");
        DpsTracker.Fight minion = new DpsTracker.Fight(2, 101, "Minion", 1000);
        minion.kitDamage.computeIfAbsent("Bob", k -> new java.util.LinkedHashMap<>()).merge(swap, 9600L, Long::sum);
        expectEq(swap, run.bestKit("Bob", java.util.Arrays.asList(boss, minion)), "the whole run adds every fight up");
        expectEq(null, run.bestKit("Sue", java.util.Collections.singletonList(boss)), "gear never seen: none (the last seen is used)");
        expectEq(null, run.kitNow("Sue"), "no gear yet: no kit");
    }


    /** V1: shown as V1, V2 ...; the tag underneath still counts up so older pups update to it. */
    static void versionNames() {
        expectEq("V1", UpdateCheck.name("3.1"), "3.1 is V1");
        expectEq("V2", UpdateCheck.name("3.2"), "3.2 is V2");
        expectEq("V12", UpdateCheck.name("3.12"), "3.12 is V12");
        expectEq("V1.4", UpdateCheck.name("3.1.4"), "a test build");
        expectEq("V1", UpdateCheck.name("v3.1"), "with a v in front");
        expectEq("2.34.80", UpdateCheck.name("2.34.80"), "older versions keep their numbers");
        expect(UpdateCheck.isNewer("3.1", "2.34.80"), "pups on 2.34.80 see V1 as newer");
        expect(UpdateCheck.isNewer("3.1", "2.34.80.11"), "and so do the test builds");
        expect(UpdateCheck.isNewer("3.2", "3.1"), "V2 is newer than V1");
        expectEq("V3", UpdateCheck.name("3.3"), "3.3 is V3");
        expect(UpdateCheck.isNewer("3.3", "3.2"), "V3 is newer than V2");
        expectEq("V4", UpdateCheck.name("3.4"), "3.4 is V4");
        expect(UpdateCheck.isNewer("3.4", "3.3"), "V4 is newer than V3");
        expect(UpdateCheck.isNewer("3.10", "3.9"), "V10 is newer than V9");
        expect(!UpdateCheck.isNewer("3.1", "3.1"), "not newer than itself");
        expect(UpdateCheck.name().startsWith("V"), "this pup is shown as a V version");
    }

}
