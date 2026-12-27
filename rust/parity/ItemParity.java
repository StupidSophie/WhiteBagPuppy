package whitebag;

import java.lang.reflect.Method;
import java.util.TreeSet;

/**
 * Prints the pup's name and badge for every item in ./assets/xml, and for the ids given as arguments, one per line:
 * id, name, badge, badge colour and longest cooldown (ProcWatch), separated by tabs. Run in a folder whose assets/xml holds the game's XML; it
 * writes assets/ObjectID.list there first, the way the pup does after reading the game files.
 */
public class ItemParity {
    public static void main(String[] args) throws Exception {
        Method m = assets.AssetExtractor.class.getDeclaredMethod("extractAssetsFromXML");
        m.setAccessible(true);
        m.invoke(null);
        assets.IdToAsset.reloadAssets();
        TreeSet<Integer> ids = new TreeSet<>(ItemXml.ids());
        for (String a : args) ids.add(Integer.decode(a));
        StringBuilder out = new StringBuilder();
        for (int id : ids) {
            ItemInfo i = ItemInfo.of(id);
            out.append(id).append('\t').append(i.name).append('\t').append(i.rarity).append('\t')
                .append(String.format("%06X", i.rarityColor.getRGB() & 0xffffff)).append('\t');
            ItemXml.Info x = ItemXml.of(id);
            out.append(x != null && x.element() != null ? ProcWatch.longestCooldown(x.element()) : 0).append('\n');
        }
        System.out.print(out);
        System.out.flush();
        System.exit(0);
    }
}
