package whitebag;

import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.Node;
import org.w3c.dom.NodeList;

import javax.xml.parsers.DocumentBuilderFactory;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;

/** Reads weapon damage and fire-rate mutators from the game's extracted enchantments.xml. */
final class EnchantXml {
    private EnchantXml() {}

    static final class Bonus {
        private final Map<Integer, Float> min = new HashMap<>(), max = new HashMap<>();
        private float rate = 1.0f;
        float min(int projectile) { return min.getOrDefault(-1, 1.0f) * (projectile < 0 ? 1.0f : min.getOrDefault(projectile, 1.0f)); }
        float max(int projectile) { return max.getOrDefault(-1, 1.0f) * (projectile < 0 ? 1.0f : max.getOrDefault(projectile, 1.0f)); }
        float rate() { return rate; }
        private void add(String kind, int projectile, float amount) {
            if (!Float.isFinite(amount) || amount <= 0) return;
            if ("MultiplyMinDamage".equals(kind)) min.merge(projectile, amount, (a, b) -> a * b);
            else if ("MultiplyMaxDamage".equals(kind)) max.merge(projectile, amount, (a, b) -> a * b);
            else if ("MultiplyRateOfFire".equals(kind) && projectile <= 0) rate *= amount;
        }
    }

    private static volatile Map<Integer, Bonus> definitions;

    /** The game's order: round the enchantment-adjusted base range, then apply mastery. */
    static int scaleDamage(int base, float enchantMultiplier, float masteryMultiplier) {
        return (int) (Math.round(base * enchantMultiplier) * masteryMultiplier);
    }

    /**
     * The same scaling as the game does it for a shot it fires: one float multiply and one truncation, no rounding
     * (100 x 1.05f is 104.99..., so 104). The tooltip and the calculator round the enchanted range first
     * ({@link #scaleDamage}); the live shot doesn't, and the live tracker has to match the shot (as RealmHound does).
     */
    static int scaleShotDamage(int base, float enchantMultiplier, float masteryMultiplier) {
        return (int) ((base * enchantMultiplier) * masteryMultiplier);
    }

    static void reset() { definitions = null; }

    static Bonus of(String itemData) {
        return combine(load(), itemData);
    }

    /** Testable parser entry point; the production path reads the same XML from assets/xml. */
    static Bonus fromXml(String xml, String itemData) {
        return combine(parseDefinitions(xml), itemData);
    }

    private static Bonus combine(Map<Integer, Bonus> all, String itemData) {
        Bonus combined = new Bonus();
        if (itemData == null || itemData.trim().isEmpty()) return combined;
        java.util.List<Integer> slots = Enchant.slots(itemData);
        if (slots == null) return combined;
        for (int id : slots) {
            if (id < 0) continue;
            Bonus b = all.get(id);
            if (b == null) continue;
            b.min.forEach((k, v) -> combined.min.merge(k, v, (a, c) -> a * c));
            b.max.forEach((k, v) -> combined.max.merge(k, v, (a, c) -> a * c));
            combined.rate *= b.rate;
        }
        return combined;
    }

    private static Map<Integer, Bonus> load() {
        Map<Integer, Bonus> cached = definitions;
        if (cached != null) return cached;
        synchronized (EnchantXml.class) {
            if (definitions != null) return definitions;
            File file = new File("assets/xml/enchantments.xml");
            // Assets may still be extracting. Don't cache a miss; retry on the next lookup.
            if (!file.isFile() || file.length() > 40_000_000) return Collections.emptyMap();
            try {
                String xml = new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
                definitions = parseDefinitions(xml);
            } catch (Throwable ignored) {
                definitions = Collections.emptyMap();
            }
            return definitions;
        }
    }

    private static Map<Integer, Bonus> parseDefinitions(String xml) {
        Map<Integer, Bonus> out = new HashMap<>();
        if (xml == null || xml.isEmpty() || xml.length() > 40_000_000) return out;
        try {
            DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
            factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
            factory.setFeature("http://xml.org/sax/features/external-general-entities", false);
            factory.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
            Document doc = factory.newDocumentBuilder().parse(
                    new org.xml.sax.InputSource(new java.io.StringReader(xml)));
            NodeList enchants = doc.getElementsByTagName("Enchantment");
            for (int i = 0; i < enchants.getLength(); i++) {
                Element enchant = (Element) enchants.item(i);
                int id;
                try { id = Integer.decode(enchant.getAttribute("type").trim()); }
                catch (Exception ignored) { continue; }
                Element mutators = child(enchant, "Mutators");
                if (mutators == null) continue;
                Bonus bonus = new Bonus();
                collect(mutators, bonus);
                if (!bonus.min.isEmpty() || !bonus.max.isEmpty() || bonus.rate != 1.0f) out.put(id, bonus);
            }
        } catch (Throwable ignored) {
            return Collections.emptyMap();
        }
        return out;
    }

    private static void collect(Element parent, Bonus bonus) {
        for (Node n = parent.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (!(n instanceof Element)) continue;
            Element e = (Element) n;
            String kind = e.getTagName();
            if ("MultiplyMinDamage".equals(kind) || "MultiplyMaxDamage".equals(kind)
                    || "MultiplyRateOfFire".equals(kind)) {
                int projectile = -1;
                String attr = "MultiplyRateOfFire".equals(kind) ? "subAttackIndex" : "projectileId";
                if (e.hasAttribute(attr)) {
                    try { projectile = Integer.parseInt(e.getAttribute(attr).trim()); }
                    catch (Exception ignored) { projectile = -1; }
                }
                try { bonus.add(kind, projectile, Float.parseFloat(e.getTextContent().trim())); }
                catch (Exception ignored) { }
            } else {
                collect(e, bonus);
            }
        }
    }

    private static Element child(Element parent, String tag) {
        for (Node n = parent.getFirstChild(); n != null; n = n.getNextSibling())
            if (n instanceof Element && tag.equals(((Element) n).getTagName())) return (Element) n;
        return null;
    }
}
