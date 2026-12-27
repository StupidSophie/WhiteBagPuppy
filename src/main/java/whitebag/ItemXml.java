package whitebag;

import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.Node;
import org.w3c.dom.NodeList;

import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.OutputKeys;
import javax.xml.transform.Transformer;
import javax.xml.transform.TransformerFactory;
import javax.xml.transform.dom.DOMSource;
import javax.xml.transform.stream.StreamResult;
import java.io.File;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.nio.file.StandardOpenOption;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;

/**
 * Extra item details read straight from the game files the app extracts (assets/xml): the item's tier,
 * labels and what kind of item it is. The quick item list only keeps the labels, so items whose tier is
 * only in the XML (or that have no tier at all) would otherwise get no badge.
 */
final class ItemXml {
    private ItemXml() {
    }

    static final class Info {
        String tier = "";
        String labels = "";
        String rarity = "";
        /** The name the game shows ("Demon Lord's Skull" for "AoOSkull"). */
        String display = "";
        int slotType = -1;
        boolean potion, consumable, soulbound;
        /**
         * The item's own game data, as text. Only this is kept: holding on to the parsed element kept each whole game
         * file in memory (every enemy, tile and object in it), hundreds of MB. Parsed again when asked for.
         */
        String xml;
        private Element parsed;

        /** The item's game data as an element (parsed from {@link #xml} the first time; null if there's none). */
        synchronized Element element() {
            if (parsed == null && xml != null) parsed = parseOne(xml);
            return parsed;
        }
    }

    private static volatile Map<Integer, Info> table;
    /** File index for non-item projectile objects referenced by BulletCreate. Stores paths, not XML. */
    private static volatile Map<Integer, File> objectFiles;
    private static volatile Map<String, File> objectFilesByName;
    private static final Map<Integer, String> externalObjectXml = new HashMap<>();
    private static final Map<String, String> externalSummonXml = new HashMap<>();
    // Keep each source document parsed once: many equipment abilities can summon
    // different objects from the same large XML file.
    private static final Map<File, Document> externalSummonDocuments = new HashMap<>();
    private static final Set<String> missingSummonObjects = new HashSet<>();
    private static final Set<Integer> missingExternalObjects = new HashSet<>();
    private static final Set<Integer> logged = new HashSet<>();

    /** Forgets what was read, so the next look reads the game files again (after they've been extracted). */
    static synchronized void reset() {
        table = null;
        objectFiles = null;
        objectFilesByName = null;
        synchronized (externalObjectXml) {
            externalObjectXml.clear();
            externalSummonXml.clear();
            externalSummonDocuments.clear();
            missingExternalObjects.clear();
            missingSummonObjects.clear();
        }
        loading.set(false);
        EnchantXml.reset();
    }

    /** Every item id in the game files (empty if they aren't there yet, or are still being read for the window). */
    static java.util.Set<Integer> ids() {
        Map<Integer, Info> t = table;
        if (t == null) t = loadOrStart();
        return java.util.Collections.unmodifiableSet(t.keySet());
    }

    /** Details for an item type, or null if the game files aren't there, are still being read, or don't list it. */
    static Info of(int id) {
        Map<Integer, Info> t = table;
        if (t == null) t = loadOrStart();
        return t.get(id);
    }

    /**
     * 2.34.19: the window never waits for the game files. Reading them can take a long time when Windows is slow to
     * open files (antivirus checking each one), and the window went white meanwhile. On the window's thread this starts
     * the read in the background and answers "nothing yet"; {@link #whenLoaded} then redraws the pages.
     */
    private static Map<Integer, Info> loadOrStart() {
        if (!javax.swing.SwingUtilities.isEventDispatchThread()) return load();
        startLoading();
        return java.util.Collections.emptyMap();
    }

    /** True once the game files have been read (so a look won't wait on the disk). */
    static boolean ready() {
        return table != null;
    }

    /** Starts reading the game files in the background, if that isn't done or under way; never waits. */
    static void startLoading() {
        if (table != null) return;
        if (loading.compareAndSet(false, true)) {
            Thread th = new Thread(() -> {
                load();
                MemoryTrim.trimIfWasteful();
                Runnable r = whenLoaded;
                if (r != null) javax.swing.SwingUtilities.invokeLater(r);
            }, "read item xml");
            th.setDaemon(true);
            th.start();
        }
    }

    private static final java.util.concurrent.atomic.AtomicBoolean loading = new java.util.concurrent.atomic.AtomicBoolean();
    /** Runs on the window's thread once the game files have been read in the background (redraws the pages). */
    static volatile Runnable whenLoaded;

    private static synchronized Map<Integer, Info> load() {
        if (table != null) return table;
        Map<Integer, Info> t = new HashMap<>();
        Map<Integer, File> objects = new HashMap<>();
        Map<String, File> objectsByName = new HashMap<>();
        File[] files = new File("assets/xml").listFiles((d, n) -> n.toLowerCase().endsWith(".xml"));
        if (files != null) {
            for (File f : files) {
                try {
                    if (f.length() > 80_000_000) continue;
                    String s = new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8);
                    if (s.contains("<Object")) read(f, t, objects, objectsByName);
                } catch (Throwable ignored) {
                }
            }
        }
        objectFiles = objects;
        objectFilesByName = objectsByName;
        table = t;
        return t;
    }

    /** XML for an external projectile object, loaded on demand and cached by type id. */
    static String objectXml(int id) {
        // Finish the potentially slow initial index before taking the cache lock:
        // reset() takes the class lock before the cache lock, so doing the reverse
        // here could deadlock while game assets are being refreshed.
        Map<Integer, File> files = objectFiles;
        if (files == null) {
            if (javax.swing.SwingUtilities.isEventDispatchThread()) return null;
            load();
            files = objectFiles;
        }
        synchronized (externalObjectXml) {
            if (externalObjectXml.containsKey(id)) return externalObjectXml.get(id);
            if (missingExternalObjects.contains(id)) return null;
            File file = files == null ? null : files.get(id);
            if (file == null) {
                missingExternalObjects.add(id);
                return null;
            }
            String found = findObjectXml(file, id);
            if (found == null) missingExternalObjects.add(id);
            else externalObjectXml.put(id, found);
            return found;
        }
    }

    /** XML for a summoned creature referenced by its object id/name in SpawnCreep or RaiseDead. */
    static String objectXml(String name) {
        if (name == null || name.trim().isEmpty()) return null;
        Map<String, File> files = objectFilesByName;
        if (files == null) {
            if (javax.swing.SwingUtilities.isEventDispatchThread()) return null;
            load();
            files = objectFilesByName;
        }
        String key = name.trim();
        synchronized (externalObjectXml) {
            if (externalSummonXml.containsKey(key)) return externalSummonXml.get(key);
            if (missingSummonObjects.contains(key)) return null;
            File file = files == null ? null : files.get(key);
            if (file == null) { missingSummonObjects.add(key); return null; }
            Document doc = externalSummonDocuments.get(file);
            if (doc == null) {
                doc = loadObjectDocument(file);
                if (doc != null) externalSummonDocuments.put(file, doc);
            }
            String found = findObjectXml(doc, key);
            if (found == null) missingSummonObjects.add(key);
            else externalSummonXml.put(key, found);
            return found;
        }
    }

    private static Document loadObjectDocument(File file) {
        try {
            DocumentBuilderFactory dbf = DocumentBuilderFactory.newInstance();
            try {
                dbf.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
                dbf.setFeature("http://xml.org/sax/features/external-general-entities", false);
                dbf.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
            } catch (Exception ignored) { }
            return dbf.newDocumentBuilder().parse(file);
        } catch (Throwable ignored) {
            return null;
        }
    }

    private static String findObjectXml(Document doc, String name) {
        if (doc == null) return null;
        try {
            Transformer tf = TransformerFactory.newInstance().newTransformer();
            tf.setOutputProperty(OutputKeys.OMIT_XML_DECLARATION, "yes");
            NodeList objects = doc.getElementsByTagName("Object");
            for (int i = 0; i < objects.getLength(); i++) {
                Element o = (Element) objects.item(i);
                if (name.equals(o.getAttribute("id").trim())) return xml(tf, o);
            }
        } catch (Throwable ignored) { }
        return null;
    }

    private static String findObjectXml(File file, int id) {
        try {
            DocumentBuilderFactory dbf = DocumentBuilderFactory.newInstance();
            try {
                dbf.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
                dbf.setFeature("http://xml.org/sax/features/external-general-entities", false);
                dbf.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
            } catch (Exception ignored) { }
            Document doc = dbf.newDocumentBuilder().parse(file);
            Transformer tf = TransformerFactory.newInstance().newTransformer();
            tf.setOutputProperty(OutputKeys.OMIT_XML_DECLARATION, "yes");
            NodeList objects = doc.getElementsByTagName("Object");
            for (int i = 0; i < objects.getLength(); i++) {
                Element o = (Element) objects.item(i);
                try {
                    if (Integer.decode(o.getAttribute("type").trim()) == id) return xml(tf, o);
                } catch (Exception ignored) { }
            }
        } catch (Throwable ignored) { }
        return null;
    }

    private static void read(File f, Map<Integer, Info> out, Map<Integer, File> objectFilesById, Map<String, File> objectFilesByName) {
        try {
            DocumentBuilderFactory dbf = DocumentBuilderFactory.newInstance();
            try {
                dbf.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
            } catch (Exception ignored) {
            }
            Document doc = dbf.newDocumentBuilder().parse(f);
            Transformer tf = TransformerFactory.newInstance().newTransformer();
            tf.setOutputProperty(OutputKeys.OMIT_XML_DECLARATION, "yes");
            NodeList objects = doc.getElementsByTagName("Object");
            for (int i = 0; i < objects.getLength(); i++) {
                Element o = (Element) objects.item(i);
                String objectName = o.getAttribute("id").trim();
                if (!objectName.isEmpty()) objectFilesByName.putIfAbsent(objectName, f);
                int type;
                try {
                    type = Integer.decode(o.getAttribute("type").trim());
                } catch (Exception e) {
                    continue;
                }
                objectFilesById.putIfAbsent(type, f);
                if (child(o, "SlotType") == null) continue; // not an equippable item
                Info info = new Info();
                info.tier = text(o, "Tier");
                info.labels = text(o, "Labels");
                info.rarity = text(o, "Rarity");
                info.display = text(o, "DisplayId");
                try {
                    info.slotType = Integer.parseInt(text(o, "SlotType"));
                } catch (Exception ignored) {
                }
                info.potion = child(o, "Potion") != null;
                info.consumable = child(o, "Consumable") != null;
                info.soulbound = child(o, "Soulbound") != null;
                info.xml = xml(tf, o);   // just this item, as text: the parsed file can go
                out.put(type, info);
            }
        } catch (Throwable ignored) {
        }
    }

    /**
     * Notes an item that still has no badge in item-debug.txt (once per item), with its game data,
     * so it's easy to see what the game says about it.
     */
    static void noteUnbadged(int id, String name, String libraryLabels) {
        synchronized (logged) {
            if (!logged.add(id)) return;
        }
        // 2.34.22: written by one background thread, in batches. Called for every item while pages match names, it
        // opened item-debug.txt once per item on the window's thread, which froze it on a PC slow to open files.
        unbadged.add(new Object[]{id, name, libraryLabels});
        if (unbadgedWriting.compareAndSet(false, true)) {
            Thread t = new Thread(ItemXml::writeUnbadged, "item debug");
            t.setDaemon(true);
            t.setPriority(Thread.MIN_PRIORITY);
            t.start();
        }
    }

    private static final java.util.concurrent.ConcurrentLinkedQueue<Object[]> unbadged = new java.util.concurrent.ConcurrentLinkedQueue<>();
    private static final java.util.concurrent.atomic.AtomicBoolean unbadgedWriting = new java.util.concurrent.atomic.AtomicBoolean();

    private static void writeUnbadged() {
        while (true) {
            try {
                Thread.sleep(2000); // let a page's worth gather, then write them in one go
            } catch (InterruptedException ignored) {
            }
            java.util.List<String> lines = new java.util.ArrayList<>();
            for (Object[] u; (u = unbadged.poll()) != null; ) lines.add(unbadgedLine((Integer) u[0], (String) u[1], (String) u[2]));
            if (!lines.isEmpty() && DebugFiles.on) {
                try {
                    Files.write(Paths.get("item-debug.txt"), lines, StandardCharsets.UTF_8, StandardOpenOption.CREATE, StandardOpenOption.APPEND);
                } catch (Exception ignored) {
                }
            }
            unbadgedWriting.set(false);
            if (unbadged.isEmpty() || !unbadgedWriting.compareAndSet(false, true)) return; // more came in: go round again
        }
    }

    private static String unbadgedLine(int id, String name, String libraryLabels) {
        Info x = of(id);
        StringBuilder sb = new StringBuilder();
        sb.append(id).append(" | ").append(name).append(" | labels: ").append(libraryLabels == null ? "-" : libraryLabels);
        if (x == null) {
            sb.append(" | not in assets/xml");
        } else {
            String xml = (x.xml == null ? "?" : x.xml).replaceAll("\\s+", " ");
            if (xml.length() > 1500) xml = xml.substring(0, 1500) + "...";
            sb.append(" | ").append(xml);
        }
        return sb.toString();
    }

    private static String xml(Transformer tf, Element e) {
        try {
            StringWriter w = new StringWriter();
            tf.transform(new DOMSource(e), new StreamResult(w));
            return w.toString();
        } catch (Exception ex) {
            return null;
        }
    }

    /** One item's game data, parsed from its text (null if it can't be). */
    static Element parseOne(String xml) {
        try {
            DocumentBuilderFactory dbf = DocumentBuilderFactory.newInstance();
            try {
                dbf.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
            } catch (Exception ignored) {
            }
            return dbf.newDocumentBuilder().parse(new org.xml.sax.InputSource(new java.io.StringReader(xml))).getDocumentElement();
        } catch (Exception e) {
            return null;
        }
    }

    private static Element child(Element parent, String tag) {
        for (Node n = parent.getFirstChild(); n != null; n = n.getNextSibling()) {
            if (n instanceof Element && ((Element) n).getTagName().equals(tag)) return (Element) n;
        }
        return null;
    }

    private static String text(Element parent, String tag) {
        Element e = child(parent, tag);
        return e == null ? "" : e.getTextContent().trim();
    }
}
