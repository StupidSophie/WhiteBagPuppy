package whitebag;

import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.Node;

import javax.xml.parsers.DocumentBuilderFactory;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Reads the weapon-damage mutators in the game's enchantments.xml. */
final class EnchantmentXml {
    private EnchantmentXml() { }

    static final class Multipliers {
        final float min, max, rate;
        Multipliers(float min, float max, float rate) {
            this.min = min;
            this.max = max;
            this.rate = rate;
        }
        static Multipliers none() { return new Multipliers(1f, 1f, 1f); }
    }

    private static final class Effect {
        final String kind;
        final float amount;
        final int projectileId, subAttackIndex;
        Effect(String kind, float amount, int projectileId, int subAttackIndex) {
            this.kind = kind;
            this.amount = amount;
            this.projectileId = projectileId;
            this.subAttackIndex = subAttackIndex;
        }
    }

    private static volatile Map<Integer, List<Effect>> catalog;

    /** Returns neutral multipliers when the game file or an enchant definition is unavailable. */
    static Multipliers forProjectile(String itemData, int projectileId) {
        Map<Integer, List<Effect>> defs = load();
        return forProjectile(itemData, projectileId, defs);
    }

    static Multipliers forProjectile(String itemData, int projectileId, Map<Integer, List<Effect>> defs) {
        List<Integer> ids = Enchant.slots(itemData);
        if (ids == null || ids.isEmpty() || defs == null || defs.isEmpty()) return Multipliers.none();
        float min = 1f, max = 1f, rate = 1f;
        for (int id : ids) {
            if (id < 0) continue;
            List<Effect> effects = defs.get(id);
            if (effects == null) continue;
            for (Effect e : effects) {
                if (e.kind.equals("MultiplyMinDamage") && (e.projectileId < 0 || e.projectileId == projectileId)) min *= e.amount;
                else if (e.kind.equals("MultiplyMaxDamage") && (e.projectileId < 0 || e.projectileId == projectileId)) max *= e.amount;
                else if (e.kind.equals("MultiplyRateOfFire") && e.subAttackIndex == -1) rate *= e.amount;
            }
        }
        return new Multipliers(min, max, rate);
    }

    static Map<Integer, List<Effect>> parse(String xml) {
        Map<Integer, List<Effect>> out = new HashMap<>();
        if (xml == null || xml.isEmpty()) return out;
        try {
            DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
            f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
            Document doc = f.newDocumentBuilder().parse(new org.xml.sax.InputSource(new java.io.StringReader(xml)));
            org.w3c.dom.NodeList enchants = doc.getElementsByTagName("Enchantment");
            for (int i = 0; i < enchants.getLength(); i++) {
                Element enchant = (Element) enchants.item(i);
                int id;
                try { id = Integer.decode(enchant.getAttribute("type").trim()); }
                catch (Exception ex) { continue; }
                if (id <= 0) continue;
                Element mutators = child(enchant, "Mutators");
                if (mutators == null) continue;
                List<Effect> effects = new ArrayList<>();
                for (Node n = mutators.getFirstChild(); n != null; n = n.getNextSibling()) {
                    if (!(n instanceof Element)) continue;
                    Element e = (Element) n;
                    String kind = e.getTagName();
                    if (!kind.equals("MultiplyMinDamage") && !kind.equals("MultiplyMaxDamage") && !kind.equals("MultiplyRateOfFire")) continue;
                    float amount;
                    try { amount = Float.parseFloat(e.getTextContent().trim()); }
                    catch (Exception ex) { continue; }
                    int projectile = attrInt(e, "projectileId", -1);
                    int subAttack = attrInt(e, "subAttackIndex", -1);
                    effects.add(new Effect(kind, amount, projectile, subAttack));
                }
                if (!effects.isEmpty()) out.put(id, effects);
            }
        } catch (Exception ignored) {
            // A missing or newer-format asset must never stop packet capture or the DPS page.
        }
        return out;
    }

    private static Map<Integer, List<Effect>> load() {
        Map<Integer, List<Effect>> ready = catalog;
        if (ready != null) return ready;
        synchronized (EnchantmentXml.class) {
            if (catalog != null) return catalog;
            File file = new File("assets/xml/enchantments.xml");
            if (!file.isFile()) return java.util.Collections.emptyMap(); // don't cache absence; assets may finish extracting
            try {
                String xml = new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
                catalog = parse(xml);
            } catch (Exception ignored) {
                return java.util.Collections.emptyMap();
            }
            return catalog;
        }
    }

    private static Element child(Element parent, String name) {
        for (Node n = parent.getFirstChild(); n != null; n = n.getNextSibling())
            if (n instanceof Element && name.equals(((Element) n).getTagName())) return (Element) n;
        return null;
    }

    private static int attrInt(Element e, String name, int fallback) {
        try { return Integer.parseInt(e.getAttribute(name).trim()); }
        catch (Exception ex) { return fallback; }
    }
}
