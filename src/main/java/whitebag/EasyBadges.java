package whitebag;

import whitebag.Badges.Badge;
import whitebag.Badges.Counter;
import whitebag.Badges.Tier;

import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * The easy badges (2.12): small steps on the way to the bigger badges, plus three for every dungeon on the Dungeons
 * tab (finish a run there, finish 5, loot a bag there). Made by easy/gen.py; the dungeon ones come from dungeon-atlas.txt.
 */
final class EasyBadges {
    private EasyBadges() {
    }

    static List<Badge> all() {
        List<Badge> out = new ArrayList<>();
        add(out, "e-bags1", "First Fetch", "Loot your first bag", "bone", Tier.BRONZE, 1, s -> s.bags);
        add(out, "e-bags2", "Double Fetch", "Loot 2 bags of any colour", "bone", Tier.BRONZE, 2, s -> s.bags);
        add(out, "e-bags3", "Hat Trick of Bags", "Loot 3 bags of any colour", "bone", Tier.BRONZE, 3, s -> s.bags);
        add(out, "e-bags5", "Handful of Bags", "Loot 5 bags of any colour", "bone", Tier.BRONZE, 5, s -> s.bags);
        add(out, "e-bags10", "Bag Buddy", "Loot 10 bags of any colour", "bone", Tier.BRONZE, 10, s -> s.bags);
        add(out, "e-bags15", "Bag Pal", "Loot 15 bags of any colour", "bone", Tier.BRONZE, 15, s -> s.bags);
        add(out, "e-bags20", "Bag Bestie", "Loot 20 bags of any colour", "bone", Tier.BRONZE, 20, s -> s.bags);
        add(out, "e-bags30", "Sack Sniffer", "Loot 30 bags of any colour", "bone", Tier.BRONZE, 30, s -> s.bags);
        add(out, "e-bags40", "Pouch Pup", "Loot 40 bags of any colour", "bone", Tier.BRONZE, 40, s -> s.bags);
        add(out, "e-bags50", "Bag Fifty", "Loot 50 bags of any colour", "bone", Tier.SILVER, 50, s -> s.bags);
        add(out, "e-bags60", "Satchel Seeker", "Loot 60 bags of any colour", "bone", Tier.SILVER, 60, s -> s.bags);
        add(out, "e-bags75", "Loot Hound", "Loot 75 bags of any colour", "bone", Tier.SILVER, 75, s -> s.bags);
        add(out, "e-bags150", "Bag Bundle", "Loot 150 bags of any colour", "bone", Tier.SILVER, 150, s -> s.bags);
        add(out, "e-bags200", "Bag Barrel", "Loot 200 bags of any colour", "bone", Tier.SILVER, 200, s -> s.bags);
        add(out, "e-bags250", "Bag Mountain", "Loot 250 bags of any colour", "bone", Tier.SILVER, 250, s -> s.bags);
        add(out, "e-bags300", "Bag Tower", "Loot 300 bags of any colour", "bone", Tier.SILVER, 300, s -> s.bags);
        add(out, "e-bags400", "Bag Castle", "Loot 400 bags of any colour", "bone", Tier.GOLD, 400, s -> s.bags);
        add(out, "e-bags500", "Bag Kingdom", "Loot 500 bags of any colour", "bone", Tier.GOLD, 500, s -> s.bags);
        add(out, "e-runs1", "First Steps", "Finish your first dungeon run", "R", Tier.BRONZE, 1, s -> s.runs);
        add(out, "e-runs2", "Second Helping", "Finish 2 dungeon runs", "R", Tier.BRONZE, 2, s -> s.runs);
        add(out, "e-runs3", "Third Time Lucky", "Finish 3 dungeon runs", "R", Tier.BRONZE, 3, s -> s.runs);
        add(out, "e-runs5", "High Five", "Finish 5 dungeon runs", "R", Tier.BRONZE, 5, s -> s.runs);
        add(out, "e-runs15", "Warming Up", "Finish 15 dungeon runs", "R", Tier.BRONZE, 15, s -> s.runs);
        add(out, "e-runs20", "Into the Groove", "Finish 20 dungeon runs", "R", Tier.BRONZE, 20, s -> s.runs);
        add(out, "e-runs25", "Quarter Century", "Finish 25 dungeon runs", "R", Tier.BRONZE, 25, s -> s.runs);
        add(out, "e-runs30", "Thirty Trips", "Finish 30 dungeon runs", "R", Tier.BRONZE, 30, s -> s.runs);
        add(out, "e-runs40", "Forty Forays", "Finish 40 dungeon runs", "R", Tier.SILVER, 40, s -> s.runs);
        add(out, "e-runs60", "Sixty Strolls", "Finish 60 dungeon runs", "R", Tier.SILVER, 60, s -> s.runs);
        add(out, "e-runs75", "Seasoned Sniffer", "Finish 75 dungeon runs", "R", Tier.SILVER, 75, s -> s.runs);
        add(out, "e-runs150", "Trail Blazer", "Finish 150 dungeon runs", "R", Tier.SILVER, 150, s -> s.runs);
        add(out, "e-runs200", "Path Finder", "Finish 200 dungeon runs", "R", Tier.SILVER, 200, s -> s.runs);
        add(out, "e-runs300", "Dungeon Diver", "Finish 300 dungeon runs", "R", Tier.GOLD, 300, s -> s.runs);
        add(out, "e-whites2", "Snow Twins", "Loot 2 white bags", "W", Tier.BRONZE, 2, s -> s.whites);
        add(out, "e-whites3", "Snow Trio", "Loot 3 white bags", "W", Tier.BRONZE, 3, s -> s.whites);
        add(out, "e-whites4", "Four Flakes", "Loot 4 white bags", "W", Tier.BRONZE, 4, s -> s.whites);
        add(out, "e-whites5", "Flurry", "Loot 5 white bags", "W", Tier.BRONZE, 5, s -> s.whites);
        add(out, "e-whites15", "Snow Angel", "Loot 15 white bags", "W", Tier.SILVER, 15, s -> s.whites);
        add(out, "e-whites20", "Snowdrift", "Loot 20 white bags", "W", Tier.SILVER, 20, s -> s.whites);
        add(out, "e-reds2", "Cherry Pair", "Loot 2 red bags", "bone", Tier.BRONZE, 2, s -> s.reds);
        add(out, "e-reds3", "Rosy Trio", "Loot 3 red bags", "bone", Tier.BRONZE, 3, s -> s.reds);
        add(out, "e-reds5", "Ruby Handful", "Loot 5 red bags", "bone", Tier.BRONZE, 5, s -> s.reds);
        add(out, "e-reds10", "Red Ten", "Loot 10 red bags", "bone", Tier.BRONZE, 10, s -> s.reds);
        add(out, "e-reds15", "Scarlet Stash", "Loot 15 red bags", "bone", Tier.SILVER, 15, s -> s.reds);
        add(out, "e-reds20", "Crimson Crate", "Loot 20 red bags", "bone", Tier.SILVER, 20, s -> s.reds);
        add(out, "e-reds50", "Red Fifty", "Loot 50 red bags", "bone", Tier.SILVER, 50, s -> s.reds);
        add(out, "e-reds75", "Red Hoard", "Loot 75 red bags", "bone", Tier.GOLD, 75, s -> s.reds);
        add(out, "e-oranges1", "Tangerine Treat", "Loot an orange bag", "bone", Tier.BRONZE, 1, s -> s.oranges);
        add(out, "e-oranges2", "Citrus Pair", "Loot 2 orange bags", "bone", Tier.BRONZE, 2, s -> s.oranges);
        add(out, "e-oranges3", "Orange Trio", "Loot 3 orange bags", "bone", Tier.BRONZE, 3, s -> s.oranges);
        add(out, "e-oranges5", "Juicy Five", "Loot 5 orange bags", "bone", Tier.BRONZE, 5, s -> s.oranges);
        add(out, "e-oranges15", "Marmalade", "Loot 15 orange bags", "bone", Tier.SILVER, 15, s -> s.oranges);
        add(out, "e-oranges20", "Orchard", "Loot 20 orange bags", "bone", Tier.SILVER, 20, s -> s.oranges);
        add(out, "e-oranges50", "Orange Fifty", "Loot 50 orange bags", "bone", Tier.SILVER, 50, s -> s.oranges);
        add(out, "e-oranges75", "Orange Grove", "Loot 75 orange bags", "bone", Tier.GOLD, 75, s -> s.oranges);
        add(out, "e-golds1", "Gold Star", "Loot a gold bag", "bone", Tier.BRONZE, 1, s -> s.golds);
        add(out, "e-golds2", "Golden Pair", "Loot 2 gold bags", "bone", Tier.BRONZE, 2, s -> s.golds);
        add(out, "e-golds3", "Golden Trio", "Loot 3 gold bags", "bone", Tier.BRONZE, 3, s -> s.golds);
        add(out, "e-golds5", "Gold Rush", "Loot 5 gold bags", "bone", Tier.BRONZE, 5, s -> s.golds);
        add(out, "e-golds10", "Gold Ten", "Loot 10 gold bags", "bone", Tier.SILVER, 10, s -> s.golds);
        add(out, "e-golds15", "Gilded Pup", "Loot 15 gold bags", "bone", Tier.SILVER, 15, s -> s.golds);
        add(out, "e-golds50", "Gold Fifty", "Loot 50 gold bags", "bone", Tier.SILVER, 50, s -> s.golds);
        add(out, "e-golds75", "Gold Vault", "Loot 75 gold bags", "bone", Tier.GOLD, 75, s -> s.golds);
        add(out, "e-eggs1", "First Egg", "Loot an egg basket", "bone", Tier.BRONZE, 1, s -> s.eggs);
        add(out, "e-eggs2", "Egg Pair", "Loot 2 egg baskets", "bone", Tier.BRONZE, 2, s -> s.eggs);
        add(out, "e-eggs3", "Egg Trio", "Loot 3 egg baskets", "bone", Tier.BRONZE, 3, s -> s.eggs);
        add(out, "e-eggs5", "Egg Hunt Begins", "Loot 5 egg baskets", "bone", Tier.BRONZE, 5, s -> s.eggs);
        add(out, "e-eggs15", "Basket Case", "Loot 15 egg baskets", "bone", Tier.SILVER, 15, s -> s.eggs);
        add(out, "e-eggs20", "Egg Stash", "Loot 20 egg baskets", "bone", Tier.SILVER, 20, s -> s.eggs);
        add(out, "e-eggs25", "Egg Hoard", "Loot 25 egg baskets", "bone", Tier.GOLD, 25, s -> s.eggs);
        add(out, "e-blues1", "Into the Blue", "Loot a blue bag", "bone", Tier.BRONZE, 1, s -> s.blues);
        add(out, "e-blues2", "Blue Pair", "Loot 2 blue bags", "bone", Tier.BRONZE, 2, s -> s.blues);
        add(out, "e-blues3", "Blue Trio", "Loot 3 blue bags", "bone", Tier.BRONZE, 3, s -> s.blues);
        add(out, "e-blues5", "Blue Five", "Loot 5 blue bags", "bone", Tier.BRONZE, 5, s -> s.blues);
        add(out, "e-blues10", "Blue Ten", "Loot 10 blue bags", "bone", Tier.SILVER, 10, s -> s.blues);
        add(out, "e-blues15", "Sky High", "Loot 15 blue bags", "bone", Tier.SILVER, 15, s -> s.blues);
        add(out, "e-blues50", "Ocean Pup", "Loot 50 blue bags", "bone", Tier.SILVER, 50, s -> s.blues);
        add(out, "e-blues75", "Blue Lagoon", "Loot 75 blue bags", "bone", Tier.GOLD, 75, s -> s.blues);
        add(out, "e-cyans2", "Cyan Pair", "Loot 2 cyan bags", "bone", Tier.BRONZE, 2, s -> s.cyans);
        add(out, "e-cyans3", "Cyan Trio", "Loot 3 cyan bags", "bone", Tier.BRONZE, 3, s -> s.cyans);
        add(out, "e-cyans5", "Cyan Five", "Loot 5 cyan bags", "bone", Tier.SILVER, 5, s -> s.cyans);
        add(out, "e-rares1", "Rare Find", "Loot a Rare item", "L", Tier.BRONZE, 1, s -> s.rares);
        add(out, "e-rares5", "Rare Five", "Loot 5 Rare items", "L", Tier.BRONZE, 5, s -> s.rares);
        add(out, "e-rares10", "Rare Ten", "Loot 10 Rare items", "L", Tier.BRONZE, 10, s -> s.rares);
        add(out, "e-rares25", "Rarely Seen", "Loot 25 Rare items", "L", Tier.SILVER, 25, s -> s.rares);
        add(out, "e-rares50", "Rare Fifty", "Loot 50 Rare items", "L", Tier.SILVER, 50, s -> s.rares);
        add(out, "e-legendaries2", "Legend Pair", "Loot 2 Legendary items", "L", Tier.BRONZE, 2, s -> s.legendaries);
        add(out, "e-legendaries3", "Legend Trio", "Loot 3 Legendary items", "L", Tier.BRONZE, 3, s -> s.legendaries);
        add(out, "e-legendaries5", "Legend Five", "Loot 5 Legendary items", "L", Tier.BRONZE, 5, s -> s.legendaries);
        add(out, "e-legendaries15", "Legendary Pup", "Loot 15 Legendary items", "L", Tier.SILVER, 15, s -> s.legendaries);
        add(out, "e-legendaries20", "Legend Twenty", "Loot 20 Legendary items", "L", Tier.SILVER, 20, s -> s.legendaries);
        add(out, "e-items10", "Pocketful", "Loot 10 items from bags", "bone", Tier.BRONZE, 10, s -> s.items);
        add(out, "e-items25", "Armful", "Loot 25 items from bags", "bone", Tier.BRONZE, 25, s -> s.items);
        add(out, "e-items50", "Backpack Full", "Loot 50 items from bags", "bone", Tier.BRONZE, 50, s -> s.items);
        add(out, "e-items100", "Item Hundred", "Loot 100 items from bags", "bone", Tier.SILVER, 100, s -> s.items);
        add(out, "e-items250", "Item Pile", "Loot 250 items from bags", "bone", Tier.SILVER, 250, s -> s.items);
        add(out, "e-items500", "Item Heap", "Loot 500 items from bags", "bone", Tier.SILVER, 500, s -> s.items);
        add(out, "e-boosted1", "Boosted!", "Loot a boosted bag", "W", Tier.BRONZE, 1, s -> s.boosted);
        add(out, "e-boosted5", "Boost Five", "Loot 5 boosted bags", "W", Tier.BRONZE, 5, s -> s.boosted);
        add(out, "e-boosted10", "Boost Ten", "Loot 10 boosted bags", "W", Tier.BRONZE, 10, s -> s.boosted);
        add(out, "e-boosted25", "Turbo Pup", "Loot 25 boosted bags", "W", Tier.SILVER, 25, s -> s.boosted);
        add(out, "e-boosted50", "Boost Fifty", "Loot 50 boosted bags", "W", Tier.SILVER, 50, s -> s.boosted);
        add(out, "e-colours2", "Two Tone", "Loot bags of 2 different colours", "★", Tier.BRONZE, 2, s -> s.colours);
        add(out, "e-colours3", "Tricolour", "Loot bags of 3 different colours", "★", Tier.BRONZE, 3, s -> s.colours);
        add(out, "e-colours4", "Four Colours", "Loot bags of 4 different colours", "★", Tier.BRONZE, 4, s -> s.colours);
        add(out, "e-colours5", "Five Colours", "Loot bags of 5 different colours", "★", Tier.SILVER, 5, s -> s.colours);
        add(out, "e-colours6", "Nearly Rainbow", "Loot bags of 6 different colours", "★", Tier.SILVER, 6, s -> s.colours);
        add(out, "e-bossills3", "Boss Trio", "Help kill 3 bosses", "B", Tier.BRONZE, 3, s -> s.bossKills);
        add(out, "e-bossills5", "Boss Five", "Help kill 5 bosses", "B", Tier.BRONZE, 5, s -> s.bossKills);
        add(out, "e-bossills10", "Boss Ten", "Help kill 10 bosses", "B", Tier.BRONZE, 10, s -> s.bossKills);
        add(out, "e-bossills15", "Boss Fifteen", "Help kill 15 bosses", "B", Tier.BRONZE, 15, s -> s.bossKills);
        add(out, "e-bossills20", "Boss Twenty", "Help kill 20 bosses", "B", Tier.BRONZE, 20, s -> s.bossKills);
        add(out, "e-bossills25", "Boss Basher", "Help kill 25 bosses", "B", Tier.SILVER, 25, s -> s.bossKills);
        add(out, "e-bossills75", "Boss Bother", "Help kill 75 bosses", "B", Tier.SILVER, 75, s -> s.bossKills);
        add(out, "e-bossills150", "Boss Brawler", "Help kill 150 bosses", "B", Tier.SILVER, 150, s -> s.bossKills);
        add(out, "e-bossills200", "Boss Buster", "Help kill 200 bosses", "B", Tier.SILVER, 200, s -> s.bossKills);
        add(out, "e-bossills250", "Boss Breaker", "Help kill 250 bosses", "B", Tier.SILVER, 250, s -> s.bossKills);
        add(out, "e-bossills300", "Boss Boxer", "Help kill 300 bosses", "B", Tier.GOLD, 300, s -> s.bossKills);
        add(out, "e-topamage1", "Top Pup", "Do the most damage in a group", "1", Tier.BRONZE, 1, s -> s.topDamage);
        add(out, "e-topamage3", "Top Three", "Do the most damage in a group 3 times", "1", Tier.BRONZE, 3, s -> s.topDamage);
        add(out, "e-topamage10", "Top Ten", "Do the most damage in a group 10 times", "1", Tier.SILVER, 10, s -> s.topDamage);
        add(out, "e-topamage15", "Top Fifteen", "Do the most damage in a group 15 times", "1", Tier.SILVER, 15, s -> s.topDamage);
        add(out, "e-topamage50", "Top Fifty", "Do the most damage in a group 50 times", "1", Tier.SILVER, 50, s -> s.topDamage);
        add(out, "e-eventills1", "Event Newbie", "Help kill a realm event", "E", Tier.BRONZE, 1, s -> s.eventKills);
        add(out, "e-eventills3", "Event Trio", "Help kill 3 realm events", "E", Tier.BRONZE, 3, s -> s.eventKills);
        add(out, "e-eventills5", "Event Five", "Help kill 5 realm events", "E", Tier.BRONZE, 5, s -> s.eventKills);
        add(out, "e-eventills15", "Event Fifteen", "Help kill 15 realm events", "E", Tier.SILVER, 15, s -> s.eventKills);
        add(out, "e-eventills50", "Event Fifty", "Help kill 50 realm events", "E", Tier.SILVER, 50, s -> s.eventKills);
        add(out, "e-eventills75", "Event Expert", "Help kill 75 realm events", "E", Tier.SILVER, 75, s -> s.eventKills);
        add(out, "e-minibosses1", "Mini Me", "Help kill a miniboss", "B", Tier.BRONZE, 1, s -> s.minibosses);
        add(out, "e-minibosses5", "Mini Five", "Help kill 5 minibosses", "B", Tier.BRONZE, 5, s -> s.minibosses);
        add(out, "e-minibosses10", "Mini Ten", "Help kill 10 minibosses", "B", Tier.BRONZE, 10, s -> s.minibosses);
        add(out, "e-minibosses25", "Mini Mob", "Help kill 25 minibosses", "B", Tier.SILVER, 25, s -> s.minibosses);
        add(out, "e-minibosses50", "Mini Fifty", "Help kill 50 minibosses", "B", Tier.SILVER, 50, s -> s.minibosses);
        add(out, "e-minibosses250", "Mini Mayhem", "Help kill 250 minibosses", "B", Tier.SILVER, 250, s -> s.minibosses);
        add(out, "e-differentosses1", "Boss Sampler", "Kill a boss", "B", Tier.BRONZE, 1, s -> s.differentBosses);
        add(out, "e-differentosses3", "Boss Variety", "Kill 3 different bosses", "B", Tier.BRONZE, 3, s -> s.differentBosses);
        add(out, "e-differentosses5", "Boss Buffet", "Kill 5 different bosses", "B", Tier.BRONZE, 5, s -> s.differentBosses);
        add(out, "e-differentosses10", "Boss Bingo", "Kill 10 different bosses", "B", Tier.BRONZE, 10, s -> s.differentBosses);
        add(out, "e-differentosses15", "Boss Album", "Kill 15 different bosses", "B", Tier.SILVER, 15, s -> s.differentBosses);
        add(out, "e-differentosses20", "Boss Catalogue", "Kill 20 different bosses", "B", Tier.SILVER, 20, s -> s.differentBosses);
        add(out, "e-fame100", "Noticed", "Gain 100 fame", "F", Tier.BRONZE, 100, s -> s.fame);
        add(out, "e-fame250", "Talked About", "Gain 250 fame", "F", Tier.BRONZE, 250, s -> s.fame);
        add(out, "e-fame500", "Up and Coming", "Gain 500 fame", "F", Tier.BRONZE, 500, s -> s.fame);
        add(out, "e-fame2500", "Well Known", "Gain 2,500 fame", "F", Tier.BRONZE, 2500, s -> s.fame);
        add(out, "e-fame5000", "Celebrity Pup", "Gain 5,000 fame", "F", Tier.SILVER, 5000, s -> s.fame);
        add(out, "e-fame7500", "Fan Club", "Gain 7,500 fame", "F", Tier.SILVER, 7500, s -> s.fame);
        add(out, "e-fame15000", "Headline", "Gain 15,000 fame", "F", Tier.SILVER, 15000, s -> s.fame);
        add(out, "e-fame20000", "Front Page", "Gain 20,000 fame", "F", Tier.SILVER, 20000, s -> s.fame);
        add(out, "e-fame25000", "Star Pup", "Gain 25,000 fame", "F", Tier.SILVER, 25000, s -> s.fame);
        add(out, "e-playeconds1", "First Hour", "Play for an hour", "T", Tier.BRONZE, 1, s -> s.playSeconds / 3600);
        add(out, "e-playeconds2", "Two Hours", "Play for 2 hours", "T", Tier.BRONZE, 2, s -> s.playSeconds / 3600);
        add(out, "e-playeconds3", "Three Hours", "Play for 3 hours", "T", Tier.BRONZE, 3, s -> s.playSeconds / 3600);
        add(out, "e-playeconds4", "Four Hours", "Play for 4 hours", "T", Tier.BRONZE, 4, s -> s.playSeconds / 3600);
        add(out, "e-playeconds5", "Five Hours", "Play for 5 hours", "T", Tier.BRONZE, 5, s -> s.playSeconds / 3600);
        add(out, "e-playeconds6", "Six Hours", "Play for 6 hours", "T", Tier.BRONZE, 6, s -> s.playSeconds / 3600);
        add(out, "e-playeconds8", "Full Day's Work", "Play for 8 hours", "T", Tier.BRONZE, 8, s -> s.playSeconds / 3600);
        add(out, "e-playeconds12", "Half a Day", "Play for 12 hours", "T", Tier.BRONZE, 12, s -> s.playSeconds / 3600);
        add(out, "e-playeconds15", "Fifteen Hours", "Play for 15 hours", "T", Tier.SILVER, 15, s -> s.playSeconds / 3600);
        add(out, "e-playeconds20", "Twenty Hours", "Play for 20 hours", "T", Tier.SILVER, 20, s -> s.playSeconds / 3600);
        add(out, "e-playeconds25", "Day and a Bit", "Play for 25 hours", "T", Tier.SILVER, 25, s -> s.playSeconds / 3600);
        add(out, "e-playeconds30", "Thirty Hours", "Play for 30 hours", "T", Tier.SILVER, 30, s -> s.playSeconds / 3600);
        add(out, "e-playeconds40", "Forty Hours", "Play for 40 hours", "T", Tier.SILVER, 40, s -> s.playSeconds / 3600);
        add(out, "e-playeconds60", "Sixty Hours", "Play for 60 hours", "T", Tier.GOLD, 60, s -> s.playSeconds / 3600);
        add(out, "e-playeconds75", "Seventy-Five Hours", "Play for 75 hours", "T", Tier.GOLD, 75, s -> s.playSeconds / 3600);
        add(out, "e-playays1", "Hello Pup", "Play on a day the pup is watching", "♥", Tier.BRONZE, 1, s -> s.playDays);
        add(out, "e-playays2", "Back Again", "Play on 2 different days", "♥", Tier.BRONZE, 2, s -> s.playDays);
        add(out, "e-playays3", "Third Visit", "Play on 3 different days", "♥", Tier.BRONZE, 3, s -> s.playDays);
        add(out, "e-playays5", "Five Days", "Play on 5 different days", "♥", Tier.BRONZE, 5, s -> s.playDays);
        add(out, "e-playays10", "Ten Days", "Play on 10 different days", "♥", Tier.SILVER, 10, s -> s.playDays);
        add(out, "e-playays14", "Two Weeks of Days", "Play on 14 different days", "♥", Tier.SILVER, 14, s -> s.playDays);
        add(out, "e-playays21", "Three Weeks of Days", "Play on 21 different days", "♥", Tier.SILVER, 21, s -> s.playDays);
        add(out, "e-daytreak2", "Two in a Row", "Play 2 days in a row", "♥", Tier.BRONZE, 2, s -> s.dayStreak);
        add(out, "e-daytreak3", "Three in a Row", "Play 3 days in a row", "♥", Tier.BRONZE, 3, s -> s.dayStreak);
        add(out, "e-daytreak5", "Five in a Row", "Play 5 days in a row", "♥", Tier.SILVER, 5, s -> s.dayStreak);
        add(out, "e-collection1", "First Exhibit", "Find an item for your collection", "C", Tier.BRONZE, 1, s -> s.collection);
        add(out, "e-collection5", "Little Shelf", "Find 5 items for your collection", "C", Tier.BRONZE, 5, s -> s.collection);
        add(out, "e-collection15", "Showcase", "Find 15 items for your collection", "C", Tier.BRONZE, 15, s -> s.collection);
        add(out, "e-collection20", "Gallery Wall", "Find 20 items for your collection", "C", Tier.BRONZE, 20, s -> s.collection);
        add(out, "e-collection30", "Exhibition", "Find 30 items for your collection", "C", Tier.SILVER, 30, s -> s.collection);
        add(out, "e-collection40", "Wing of Wonders", "Find 40 items for your collection", "C", Tier.SILVER, 40, s -> s.collection);
        add(out, "e-collection60", "Museum Pup", "Find 60 items for your collection", "C", Tier.SILVER, 60, s -> s.collection);
        add(out, "e-collection75", "Grand Display", "Find 75 items for your collection", "C", Tier.GOLD, 75, s -> s.collection);
        add(out, "e-dungeonsisited1", "Off We Go", "Run a dungeon", "paw", Tier.BRONZE, 1, s -> s.dungeonsVisited);
        add(out, "e-dungeonsisited2", "Wanderer", "Run 2 different dungeons", "paw", Tier.BRONZE, 2, s -> s.dungeonsVisited);
        add(out, "e-dungeonsisited3", "Tourist", "Run 3 different dungeons", "paw", Tier.BRONZE, 3, s -> s.dungeonsVisited);
        add(out, "e-dungeonsisited5", "Sightseer", "Run 5 different dungeons", "paw", Tier.BRONZE, 5, s -> s.dungeonsVisited);
        add(out, "e-dungeonsisited7", "Globetrotter", "Run 7 different dungeons", "paw", Tier.SILVER, 7, s -> s.dungeonsVisited);
        add(out, "e-dungeonsisited15", "Voyager", "Run 15 different dungeons", "paw", Tier.SILVER, 15, s -> s.dungeonsVisited);
        add(out, "e-dungeonsisited25", "Cartographer", "Run 25 different dungeons", "paw", Tier.GOLD, 25, s -> s.dungeonsVisited);
        add(out, "e-busiestay2", "Busy Day", "Finish 2 dungeon runs in one day", "Z", Tier.BRONZE, 2, s -> s.busiestDay);
        add(out, "e-busiestay3", "Busier Day", "Finish 3 dungeon runs in one day", "Z", Tier.BRONZE, 3, s -> s.busiestDay);
        add(out, "e-busiestay5", "Five a Day", "Finish 5 dungeon runs in one day", "Z", Tier.BRONZE, 5, s -> s.busiestDay);
        add(out, "e-busiestay7", "Seven a Day", "Finish 7 dungeon runs in one day", "Z", Tier.SILVER, 7, s -> s.busiestDay);
        add(out, "e-busiestay15", "Marathon Day", "Finish 15 dungeon runs in one day", "Z", Tier.SILVER, 15, s -> s.busiestDay);
        add(out, "e-trades1", "First Trade", "Finish a trade", "$", Tier.BRONZE, 1, s -> s.trades);
        add(out, "e-trades2", "Swap Shop", "Finish 2 trades", "$", Tier.BRONZE, 2, s -> s.trades);
        add(out, "e-trades3", "Trade Trio", "Finish 3 trades", "$", Tier.BRONZE, 3, s -> s.trades);
        add(out, "e-trades5", "Deal Maker", "Finish 5 trades", "$", Tier.BRONZE, 5, s -> s.trades);
        add(out, "e-trades15", "Bargain Hunter", "Finish 15 trades", "$", Tier.SILVER, 15, s -> s.trades);
        add(out, "e-trades20", "Market Pup", "Finish 20 trades", "$", Tier.SILVER, 20, s -> s.trades);
        add(out, "e-tradeartners1", "New Friend", "Trade with someone", "$", Tier.BRONZE, 1, s -> s.tradePartners);
        add(out, "e-tradeartners3", "Friendly Pup", "Trade with 3 different players", "$", Tier.BRONZE, 3, s -> s.tradePartners);
        add(out, "e-tradeartners10", "Trade Circle", "Trade with 10 different players", "$", Tier.SILVER, 10, s -> s.tradePartners);
        add(out, "e-pets5", "Chin Scratches", "Pet the pup 5 times", "♥", Tier.BRONZE, 5, s -> s.pets);
        add(out, "e-pets10", "Ear Rubs", "Pet the pup 10 times", "♥", Tier.BRONZE, 10, s -> s.pets);
        add(out, "e-pets50", "Good Boy Pats", "Pet the pup 50 times", "♥", Tier.BRONZE, 50, s -> s.pets);
        add(out, "e-pets75", "Snuggles", "Pet the pup 75 times", "♥", Tier.BRONZE, 75, s -> s.pets);
        add(out, "e-pets150", "Pup Pampering", "Pet the pup 150 times", "♥", Tier.SILVER, 150, s -> s.pets);
        add(out, "e-pets200", "Lap Dog", "Pet the pup 200 times", "♥", Tier.SILVER, 200, s -> s.pets);
        add(out, "e-pets250", "Teacher's Pet", "Pet the pup 250 times", "♥", Tier.SILVER, 250, s -> s.pets);
        add(out, "e-pets300", "Very Spoiled", "Pet the pup 300 times", "♥", Tier.GOLD, 300, s -> s.pets);
        add(out, "e-practiceolved1", "Puzzle Paw", "Solve a practice puzzle", "paw", Tier.BRONZE, 1, s -> s.practiceSolved);
        add(out, "e-practiceolved3", "Puzzle Trio", "Solve 3 practice puzzles", "paw", Tier.BRONZE, 3, s -> s.practiceSolved);
        add(out, "e-practiceolved5", "Puzzle Five", "Solve 5 practice puzzles", "paw", Tier.BRONZE, 5, s -> s.practiceSolved);
        add(out, "e-practiceolved25", "Puzzle Fan", "Solve 25 practice puzzles", "paw", Tier.SILVER, 25, s -> s.practiceSolved);
        add(out, "e-practiceerfect3", "Neat Paws", "Solve 3 practice puzzles perfectly", "paw", Tier.BRONZE, 3, s -> s.practicePerfect);
        add(out, "e-practiceerfect5", "Tidy Paws", "Solve 5 practice puzzles perfectly", "paw", Tier.BRONZE, 5, s -> s.practicePerfect);
        add(out, "e-practiceerfect10", "Perfect Paws", "Solve 10 practice puzzles perfectly", "paw", Tier.SILVER, 10, s -> s.practicePerfect);
        add(out, "e-shinies2", "Twinkle", "Find 2 shiny items", "★", Tier.BRONZE, 2, s -> s.shinies);
        add(out, "e-shinies5", "Shimmer", "Find 5 shiny items", "★", Tier.SILVER, 5, s -> s.shinies);
        add(out, "e-vaulttems10", "Vault Starter", "Have 10 different items in your vaults", "V", Tier.BRONZE, 10, s -> s.vaultItems);
        add(out, "e-vaulttems25", "Vault Shelf", "Have 25 different items in your vaults", "V", Tier.BRONZE, 25, s -> s.vaultItems);
        add(out, "e-vaulttems50", "Vault Stash", "Have 50 different items in your vaults", "V", Tier.SILVER, 50, s -> s.vaultItems);
        add(out, "e-vaulttems200", "Vault Hoard", "Have 200 different items in your vaults", "V", Tier.SILVER, 200, s -> s.vaultItems);
        add(out, "e-classes1", "Class Begins", "Gain fame on a class", "C", Tier.BRONZE, 1, s -> s.classes);
        add(out, "e-classes2", "Second Class", "Gain fame on 2 different classes", "C", Tier.BRONZE, 2, s -> s.classes);
        add(out, "e-classes3", "Third Class", "Gain fame on 3 different classes", "C", Tier.BRONZE, 3, s -> s.classes);
        add(out, "e-classes4", "Fourth Class", "Gain fame on 4 different classes", "C", Tier.SILVER, 4, s -> s.classes);
        add(out, "e-classes6", "Six Classes", "Gain fame on 6 different classes", "C", Tier.SILVER, 6, s -> s.classes);
        add(out, "e-classes8", "Eight Classes", "Gain fame on 8 different classes", "C", Tier.SILVER, 8, s -> s.classes);
        add(out, "e-titles1", "Named Pup", "Wear a title", "★", Tier.BRONZE, 1, s -> s.titles);
        add(out, "e-titles2", "Two Titles", "Wear 2 different titles", "★", Tier.BRONZE, 2, s -> s.titles);
        add(out, "e-titles3", "Three Titles", "Wear 3 different titles", "★", Tier.BRONZE, 3, s -> s.titles);
        add(out, "e-titles10", "Ten Titles", "Wear 10 different titles", "★", Tier.SILVER, 10, s -> s.titles);
        add(out, "e-wardrobe1", "First Outfit", "Unlock a hat or outfit for the pup", "♥", Tier.BRONZE, 1, s -> s.wardrobe);
        add(out, "e-wardrobe2", "Accessorised", "Unlock 2 hats and outfits for the pup", "♥", Tier.BRONZE, 2, s -> s.wardrobe);
        add(out, "e-wardrobe3", "Fashionable", "Unlock 3 hats and outfits for the pup", "♥", Tier.BRONZE, 3, s -> s.wardrobe);
        add(out, "e-wardrobe5", "Trendsetter", "Unlock 5 hats and outfits for the pup", "♥", Tier.SILVER, 5, s -> s.wardrobe);
        add(out, "e-wardrobe8", "Model Pup", "Unlock 8 hats and outfits for the pup", "♥", Tier.SILVER, 8, s -> s.wardrobe);
        add(out, "e-badges5", "Medal Start", "Unlock 5 badges", "★", Tier.BRONZE, 5, s -> s.badges);
        add(out, "e-badges10", "Medal Ten", "Unlock 10 badges", "★", Tier.BRONZE, 10, s -> s.badges);
        add(out, "e-badges15", "Medal Fifteen", "Unlock 15 badges", "★", Tier.BRONZE, 15, s -> s.badges);
        add(out, "e-badges100", "Medal Wall", "Unlock 100 badges", "★", Tier.BRONZE, 100, s -> s.badges);
        add(out, "e-badges150", "Medal Shelf", "Unlock 150 badges", "★", Tier.SILVER, 150, s -> s.badges);
        add(out, "e-badges200", "Medal Hall", "Unlock 200 badges", "★", Tier.SILVER, 200, s -> s.badges);
        add(out, "e-badges300", "Medal Museum", "Unlock 300 badges", "★", Tier.SILVER, 300, s -> s.badges);
        add(out, "e-badges400", "Medal Palace", "Unlock 400 badges", "★", Tier.GOLD, 400, s -> s.badges);
        add(out, "e-nightuns3", "After Dark", "Start 3 runs between midnight and 4 am", "M", Tier.BRONZE, 3, s -> s.nightRuns);
        add(out, "e-nightuns5", "Moonlit Pup", "Start 5 runs between midnight and 4 am", "M", Tier.BRONZE, 5, s -> s.nightRuns);
        add(out, "e-nightuns10", "Moon Walker", "Start 10 runs between midnight and 4 am", "M", Tier.SILVER, 10, s -> s.nightRuns);
        add(out, "e-earlyuns5", "Sunrise Pup", "Start 5 runs between 5 and 7 am", "M", Tier.BRONZE, 5, s -> s.earlyRuns);
        add(out, "e-earlyuns10", "Dawn Patrol", "Start 10 runs between 5 and 7 am", "M", Tier.SILVER, 10, s -> s.earlyRuns);
        dungeons(out);
        return out;
    }

    private static void add(List<Badge> out, String id, String name, String desc, String glyph, Tier tier, long need, Counter c) {
        out.add(new Badge(id, name, desc, glyph, tier, need, c));
    }

    /** "The Shatters" -> "shatters": how dungeon names are matched between the runs log and the dungeon list. */
    static String key(String name) {
        String k = name == null ? "" : name.toLowerCase(Locale.ROOT).replace("’", "'");
        if (k.startsWith("the ")) k = k.substring(4);
        k = k.replaceAll("[^a-z0-9]+", "");
        // 2.34.80: the game's name for a place where it differs from the dungeon list's
        String same = SAME_PLACE.get(k);
        return same != null ? same : k;
    }

    /** 2.34.80: dungeons with no Hello / Treats from / Regular badges (Sophie took Mad God Mayhem's out). */
    private static final java.util.Set<String> NO_BADGES = new java.util.HashSet<>(java.util.Arrays.asList("madgodmayhem"));

    /** The game's map name (as a key) for dungeons the dungeon list calls something else. */
    private static final java.util.Map<String, String> SAME_PLACE = new java.util.HashMap<>();

    static {
        SAME_PLACE.put("oryxmaniasanctuary", "oryxmania");
        SAME_PLACE.put("mgm2dungeon", "madgodmayhem");
    }

    private static void dungeons(List<Badge> out) {
        Set<String> done = new LinkedHashSet<>();
        for (DungeonPage.Dungeon d : DungeonPage.dungeons()) {
            String k = key(d.name);
            if (RunLog.isHub(d.name)) continue;   // 2.34.80: a place you only walk through has no run or bag badges
            if (NO_BADGES.contains(key(d.name))) continue;
            if (k.isEmpty() || !done.add(k)) continue;
            add(out, "e-visit-" + k, "Hello, " + d.name, "Finish a run in " + d.name, "paw", Tier.BRONZE, 1, s -> s.runsIn(k));
            add(out, "e-bag-" + k, "Treats from " + d.name, "Loot a bag in " + d.name, "bone", Tier.BRONZE, 1, s -> s.bagsIn(k));
            add(out, "e-run5-" + k, d.name + " Regular", "Finish 5 runs in " + d.name, "paw", Tier.SILVER, 5, s -> s.runsIn(k));
        }
    }
}
