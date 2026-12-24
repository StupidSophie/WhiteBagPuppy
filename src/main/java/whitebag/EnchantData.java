package whitebag;

import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.w3c.dom.Node;
import org.w3c.dom.NodeList;

import javax.xml.parsers.DocumentBuilderFactory;
import java.io.File;
import java.util.*;

/**
 * Read-only enchantment rules extracted from the game's own assets/xml files.
 * No prices, odds or pool rules are hard-coded here.
 */
final class EnchantData {
    static final class Enchantment {
        final int type;
        final String id, name, description;
        final double weight;
        final Set<String> labels, compatibleItemLabels, incompatibleItemLabels, incompatibleEnchantLabels;
        final Set<Integer> incompatibleItemIds;
        Enchantment(int type, String id, String name, String description, double weight,
                    Set<String> labels, Set<String> compatible, Set<String> incompatible, Set<String> incompatibleEnchantLabels, Set<Integer> incompatibleItemIds) {
            this.type=type; this.id=id; this.name=name; this.description=description; this.weight=weight;
            this.labels=labels; this.compatibleItemLabels=compatible; this.incompatibleItemLabels=incompatible;
            this.incompatibleEnchantLabels=incompatibleEnchantLabels; this.incompatibleItemIds=incompatibleItemIds;
        }
    }

    static final class WeightRule {
        final Set<String> include, exclude;
        final String id;
        final double multiplier;
        final Double increment;
        WeightRule(Set<String> include, Set<String> exclude, String id, double multiplier, Double increment) {
            this.include=include; this.exclude=exclude; this.id=id; this.multiplier=multiplier; this.increment=increment;
        }
        boolean matches(Set<String> labels, String enchantId) {
            if (id != null) return id.equals(enchantId);
            if (include.isEmpty() || Collections.disjoint(labels, include)) return false;
            return exclude.isEmpty() || Collections.disjoint(labels, exclude);
        }
    }

    static final class Pool {
        final int type;
        final String id;
        final Set<String> includeLabels = new HashSet<>(), excludeLabels = new HashSet<>();
        final Set<String> explicitEnchantments = new HashSet<>();
        final List<WeightRule> rules = new ArrayList<>();
        Pool(int type, String id) { this.type=type; this.id=id; }
    }

    static final class Equipment {
        final int type;
        final String name, rarity, labels, dustType, enchantmentList;
        final int[] dustAmounts;
        final int minSlots, maxSlots;
        final double[] slotChances;
        final double seasonalSlotMod, forgeSlotMod;
        Equipment(int type, String name, String rarity, String labels, String dustType,
                  String enchantmentList, int[] dustAmounts, int minSlots, int maxSlots, double[] slotChances,
                  double seasonalSlotMod, double forgeSlotMod) {
            this.type=type; this.name=name; this.rarity=rarity; this.labels=labels;
            this.dustType=dustType; this.enchantmentList=enchantmentList;
            this.dustAmounts=dustAmounts; this.minSlots=minSlots; this.maxSlots=maxSlots; this.slotChances=slotChances;
            this.seasonalSlotMod=seasonalSlotMod; this.forgeSlotMod=forgeSlotMod;
        }
    }

    static final class Artifact {
        final int type;
        final String name, pool, dustType;
        final int dustAmount;
        final double consumeProbability;
        Artifact(int type, String name, String pool, String dustType, int dustAmount, double consumeProbability) {
            this.type=type; this.name=name; this.pool=pool; this.dustType=dustType;
            this.dustAmount=dustAmount; this.consumeProbability=consumeProbability;
        }
    }

    private static volatile EnchantData INSTANCE;
    private static final java.util.concurrent.atomic.AtomicBoolean LOADING = new java.util.concurrent.atomic.AtomicBoolean();
    static volatile Runnable whenLoaded;

    static void startLoading() {
        if (INSTANCE != null || !LOADING.compareAndSet(false,true)) return;
        Thread t=new Thread(() -> {
            try { load(); } finally {
                LOADING.set(false);
                Runnable r=whenLoaded;
                if(r!=null) javax.swing.SwingUtilities.invokeLater(r);
            }
        }, "read enchantment rules");
        t.setDaemon(true); t.setPriority(Thread.MIN_PRIORITY); t.start();
    }
    private final Map<Integer,Enchantment> enchantments;
    private final Map<String,Pool> pools;
    private final Map<Integer,Equipment> equipment;
    private final Map<Integer,Artifact> artifacts;

    private EnchantData(Map<Integer,Enchantment> e, Map<String,Pool> p,
                        Map<Integer,Equipment> q, Map<Integer,Artifact> a) {
        enchantments=e; pools=p; equipment=q; artifacts=a;
    }

    static EnchantData load() {
        EnchantData cached=INSTANCE;
        if (cached != null) return cached;
        synchronized (EnchantData.class) {
            if (INSTANCE != null) return INSTANCE;
            String repoRoot=System.getProperty("wbp.repo",".");
            File dir=new File(repoRoot,"assets/xml");
            Map<Integer,Enchantment> e=readEnchantments(new File(dir,"enchantments.xml"));
            Map<String,Pool> p=readPools(new File(dir,"enchantmentLists.xml"));
            Map<Integer,Equipment> q=readEquipment(new File(dir,"equip.xml"));
            Map<Integer,Artifact> a=readArtifacts(dir);
            if (e.isEmpty() && p.isEmpty() && q.isEmpty() && a.isEmpty()) return null;
            INSTANCE=new EnchantData(e,p,q,a);
            return INSTANCE;
        }
    }

    static EnchantData peek() { return INSTANCE; }
    static synchronized void reset() { INSTANCE=null; LOADING.set(false); }

    /** Base item dust for an already-known number of enchant slots; rarity/artifact/locks are separate. */
    Integer baseItemDust(int itemType, int slotCount) {
        Equipment e=equipment.get(itemType);
        if(e==null || slotCount<1 || slotCount>e.dustAmounts.length)return null;
        // equip.xml stores the complete price for each rarity, not an incremental price per slot.
        return e.dustAmounts[slotCount-1];
    }

    /** The raw per-slot probability values exactly as supplied by EnchantmentSlots.slotChance. */
    double[] slotChances(int itemType) {
        Equipment e=equipment.get(itemType);
        return e==null?new double[0]:e.slotChances.clone();
    }

    /** Artifact dust cost from the item's own Artifact definition. */
    Integer artifactDust(int artifactType) {
        Artifact a=artifacts.get(artifactType);
        return a==null?null:a.dustAmount;
    }

    /** The equipment's XML-defined dust type, without guessing rarity or artifact surcharges. */
    String dustType(int itemType) {
        Equipment e=equipment.get(itemType);
        return e==null?null:e.dustType;
    }

    Enchantment enchantment(int type) { return enchantments.get(type); }
    Equipment equipment(int type) { return equipment.get(type); }
    Artifact artifact(int type) { return artifacts.get(type); }
    Collection<Enchantment> enchantments() { return Collections.unmodifiableCollection(enchantments.values()); }
    Collection<Pool> pools() { return Collections.unmodifiableCollection(pools.values()); }
    Collection<Artifact> artifacts() { return Collections.unmodifiableCollection(artifacts.values()); }
    Collection<Equipment> equipment() { return Collections.unmodifiableCollection(equipment.values()); }

    /** Labels that identify an enchantment goal independent of its displayed tier. */
    Set<String> goalLabels(String enchantmentId) {
        for (Enchantment e : enchantments.values()) if (e.id.equals(enchantmentId)) {
            Set<String> out = new HashSet<>(e.labels);
            out.removeIf(label -> label.matches("TIER\\d+") || label.equals("ROLLABLE"));
            return out;
        }
        return Collections.emptySet();
    }

    /** Weighted probability after the pool's label filter and all declared weight modifiers. */
    /** True when an enchantment already on an item meets a goal's label family and minimum tier. */
    boolean satisfiesGoal(String existingEnchantmentId, String goalEnchantmentId, int minimumTier) {
        Enchantment existing=null, goal=null;
        for(Enchantment e:enchantments.values()) {
            if(e.id.equals(existingEnchantmentId)) existing=e;
            if(e.id.equals(goalEnchantmentId)) goal=e;
            if(existing!=null && goal!=null) break;
        }
        if(existing==null || goal==null) return false;
        Set<String> wanted=goalLabels(goal.id);
        if(!existing.labels.containsAll(wanted)) return false;
        int goalTier=tierNumber(goal.labels);
        // Tierless unique enchantments (such as Unholy Spirits) match by their exact ID.
        if(goalTier==0) return existing.id.equals(goal.id);
        // The selected enchantment's own tier is a minimum too: tier II must never satisfy a tier IV goal.
        return tierAtLeast(existing.labels,Math.max(minimumTier,goalTier));
    }

    /** A goal's effective minimum is at least the tier named by the selected enchantment. */
    int minimumTierForGoal(String goalEnchantmentId,int requestedMinimum) {
        for(Enchantment e:enchantments.values()) if(e.id.equals(goalEnchantmentId)) {
            int tier=tierNumber(e.labels);
            return tier==0?0:Math.max(requestedMinimum,tier);
        }
        return requestedMinimum;
    }

    private static int tierNumber(Set<String> labels) {
        for(int tier=1;tier<=10;tier++) if(labels.contains("TIER"+tier)) return tier;
        return 0;
    }

    Double probability(int poolType, String enchantmentId, String itemLabels) {
        Pool pool=null;
        for (Pool candidate:pools.values()) if(candidate.type==poolType) { pool=candidate; break; }
        return pool==null?null:probability(pool,enchantmentId,itemLabels);
    }

    Double probability(String poolId, String enchantmentId, String itemLabels) {
        Pool pool=pools.get(poolId);
        return pool==null?null:probability(pool,enchantmentId,itemLabels);
    }

    private Double probability(Pool pool, String enchantmentId, String itemLabels) {
        return probability(pool,enchantmentId,itemLabels,Collections.emptySet());
    }

    private Double probability(Pool pool, String enchantmentId, String itemLabels, Set<String> keptLabels) {
        return probability(pool,enchantmentId,itemLabels,keptLabels,Collections.emptySet());
    }

    private Double probability(Pool pool, String enchantmentId, String itemLabels,
                               Set<String> keptLabels, Set<String> keptForbiddenLabels) {
        return probability(pool,enchantmentId,itemLabels,keptLabels,keptForbiddenLabels,-1);
    }

    private Double probability(Pool pool, String enchantmentId, String itemLabels,
                               Set<String> keptLabels, Set<String> keptForbiddenLabels, int itemType) {
        Set<String> item=labels(itemLabels);
        double total=0, wanted=0;
        for(Enchantment e:enchantments.values()) {
            if(!eligible(e,pool,item,itemType) || !Collections.disjoint(e.incompatibleEnchantLabels,keptLabels)
                    || !Collections.disjoint(e.labels,keptForbiddenLabels)) continue;
            double weight=e.weight;
            for(WeightRule rule:pool.rules) if(rule.matches(e.labels,e.id)) {
                if(rule.increment!=null) weight+=rule.increment;
                else weight*=rule.multiplier;
            }
            if(weight<=0) continue;
            total+=weight;
            if(e.id.equals(enchantmentId)) wanted+=weight;
        }
        return total<=0?null:wanted/total;
    }

    Double probabilityForEquipment(int itemType, String enchantmentId) {
        return probabilityForEquipment(itemType,enchantmentId,Collections.emptySet());
    }

    /** Probability after excluding rolls that conflict with enchantments already kept on the item. */
    Double probabilityForEquipment(int itemType, String enchantmentId, Collection<String> keptEnchantments) {
        Equipment item=equipment.get(itemType);
        if(item==null)return null;
        Pool pool=pools.get(item.enchantmentList);
        if(pool==null)return null;
        Set<String> keptLabels=new HashSet<>(), keptForbiddenLabels=new HashSet<>();
        if(keptEnchantments!=null) for(String id:keptEnchantments) {
            for(Enchantment existing:enchantments.values()) if(existing.id.equals(id)) {
                keptLabels.addAll(existing.labels);
                keptForbiddenLabels.addAll(existing.incompatibleEnchantLabels);
            }
        }
        Enchantment wanted=null;
        for(Enchantment e:enchantments.values()) if(e.id.equals(enchantmentId)){wanted=e;break;}
        if(wanted==null || !Collections.disjoint(wanted.incompatibleEnchantLabels,keptLabels)
                || !Collections.disjoint(wanted.labels,keptForbiddenLabels)) return 0.0;
        // Equipment-specific calculations must apply IncompatibleWithItemIds as well as labels.
        return probability(pool,enchantmentId,item.labels,keptLabels,keptForbiddenLabels,itemType);
    }

    /**
     * Probability of any enchantment satisfying a label goal, with a minimum tier.
     * Example: requiredLabels={DEFENSE}, minimumTier=3 includes Defense Bonus III and IV.
     * Returns null when the item/pool has no usable rule data.
     */
    Double probabilityForEquipmentGoal(int itemType, Set<String> requiredLabels, int minimumTier,
                                       Collection<String> keptEnchantments) {
        return probabilityForEquipmentGoal(itemType,requiredLabels,minimumTier,keptEnchantments,null);
    }

    /**
     * Same calculation using an artifact's explicitly declared enchantment list when one is selected.
     * A missing or unknown list is not silently replaced with the item's default pool.
     */
    Double probabilityForEquipmentGoal(int itemType, Set<String> requiredLabels, int minimumTier,
                                       Collection<String> keptEnchantments, String artifactPoolId) {
        Equipment item=equipment.get(itemType);
        if(item==null)return null;
        Pool pool=artifactPoolId==null || artifactPoolId.isEmpty()
                ?pools.get(item.enchantmentList):pools.get(artifactPoolId);
        if(pool==null)return null;
        Set<String> keptLabels=new HashSet<>(), keptForbiddenLabels=new HashSet<>();
        if(keptEnchantments!=null) for(String id:keptEnchantments) {
            for(Enchantment existing:enchantments.values()) if(existing.id.equals(id)) {
                keptLabels.addAll(existing.labels);
                keptForbiddenLabels.addAll(existing.incompatibleEnchantLabels);
            }
        }
        double total=0, goal=0;
        Set<String> wanted=requiredLabels==null?Collections.emptySet():requiredLabels;
        for(Enchantment e:enchantments.values()) {
            if(!eligible(e,pool,labels(item.labels),itemType)
                    || !Collections.disjoint(e.incompatibleEnchantLabels,keptLabels)
                    || !Collections.disjoint(e.labels,keptForbiddenLabels)) continue;
            double weight=e.weight;
            for(WeightRule rule:pool.rules) if(rule.matches(e.labels,e.id)) {
                if(rule.increment!=null) weight+=rule.increment;
                else weight*=rule.multiplier;
            }
            if(weight<=0)continue;
            total+=weight;
            if((wanted.isEmpty() || e.labels.containsAll(wanted)) && tierAtLeast(e.labels,minimumTier)) goal+=weight;
        }
        return total<=0?null:goal/total;
    }

    private static boolean tierAtLeast(Set<String> labels, int minimumTier) {
        if(minimumTier<=0)return true;
        for(int tier=minimumTier;tier<=10;tier++) if(labels.contains("TIER"+tier)) return true;
        return false;
    }

    private static boolean eligible(Enchantment e, Pool p, Set<String> item, int itemType) {
        boolean explicit=p.explicitEnchantments.contains(e.id);
        if(itemType>=0 && e.incompatibleItemIds.contains(itemType)) return false;
        if(!explicit && !e.labels.contains("ROLLABLE")) return false;
        if(!explicit && !p.includeLabels.isEmpty() && Collections.disjoint(e.labels,p.includeLabels)) return false;
        if(!Collections.disjoint(e.labels,p.excludeLabels)) return false;
        if(!e.compatibleItemLabels.isEmpty() && Collections.disjoint(e.compatibleItemLabels,item)) return false;
        return e.incompatibleItemLabels.isEmpty() || Collections.disjoint(e.incompatibleItemLabels,item);
    }

    private static Map<Integer,Enchantment> readEnchantments(File f) {
        Map<Integer,Enchantment> out=new HashMap<>();
        Document d=parse(f); if(d==null)return out;
        NodeList list=d.getElementsByTagName("Enchantment");
        for(int i=0;i<list.getLength();i++) {
            Element x=(Element)list.item(i);
            int type=number(x.getAttribute("type"),-1); if(type<0)continue;
            out.put(type,new Enchantment(type,x.getAttribute("id"),childText(x,"DisplayId"),
                    childText(x,"Description"),decimal(childText(x,"Weight"),0),
                    labels(childText(x,"EnchantmentLabels")),labels(childText(x,"CompatibleWithItemLabels")),
                    labels(childText(x,"IncompatibleWithItemLabels")),
                    labels(childText(x,"IncompatibleWithEnchantmentLabels")),
                    integerSet(childText(x,"IncompatibleWithItemIds"))));
        }
        return out;
    }

    private static Map<String,Pool> readPools(File f) {
        Map<String,Pool> out=new HashMap<>();
        Document d=parse(f); if(d==null)return out;
        NodeList list=d.getElementsByTagName("EnchantmentList");
        for(int i=0;i<list.getLength();i++) {
            Element x=(Element)list.item(i); Pool p=new Pool(number(x.getAttribute("type"),-1),x.getAttribute("id"));
            for(Element c:children(x)) {
                if(c.getTagName().equals("EnchantmentEntry")) {
                    p.explicitEnchantments.add(c.getAttribute("id"));
                } else if(c.getTagName().equals("EnchantmentEntryLabel")) {
                    p.includeLabels.addAll(labels(c.getAttribute("includeLabelsOR")));
                    p.excludeLabels.addAll(labels(c.getAttribute("excludeLabelsOR")));
                } else if(c.getTagName().equals("ModifyEnchantmentWeightLabel")) {
                    p.rules.add(new WeightRule(labels(c.getAttribute("includeLabelsOR")),
                            labels(c.getAttribute("excludeLabelsOR")),null,decimal(c.getAttribute("mult"),1),null));
                } else if(c.getTagName().equals("ModifyEnchantmentWeight")) {
                    Double inc=c.hasAttribute("increment")?decimal(c.getAttribute("increment"),0):null;
                    p.rules.add(new WeightRule(Collections.emptySet(),Collections.emptySet(),c.getAttribute("id"),
                            decimal(c.getAttribute("mult"),1),inc));
                }
            }
            out.put(p.id,p);
        }
        return out;
    }

    private static Map<Integer,Equipment> readEquipment(File f) {
        Map<Integer,Equipment> out=new HashMap<>();
        Document d=parse(f); if(d==null)return out;
        NodeList list=d.getElementsByTagName("Object");
        for(int i=0;i<list.getLength();i++) {
            Element x=(Element)list.item(i), slots=child(x,"EnchantmentSlots");
            if(slots==null)continue;
            int type=number(x.getAttribute("type"),-1); if(type<0)continue;
            out.put(type,new Equipment(type,x.getAttribute("id"),childText(x,"Rarity"),childText(x,"Labels"),
                    slots.getAttribute("dustType"),slots.getAttribute("enchantmentList"),
                    integers(slots.getAttribute("dustAmounts")), number(slots.getAttribute("minSlots"),0),
                    number(slots.getAttribute("maxSlots"),4), decimals(slots.getAttribute("slotChance")),
                    decimal(slots.getAttribute("seasonalSlotMod"),1),decimal(slots.getAttribute("forgeSlotMod"),1)));
        }
        return out;
    }

    private static Map<Integer,Artifact> readArtifacts(File dir) {
        Map<Integer,Artifact> out=new HashMap<>();
        File[] files=dir.listFiles((d,n)->n.toLowerCase(Locale.ROOT).endsWith(".xml"));
        if(files==null)return out;
        for(File f:files) {
            // Avoid parsing every dungeon/map XML: only object files that actually define artifacts.
            try {
                String source=new String(java.nio.file.Files.readAllBytes(f.toPath()), java.nio.charset.StandardCharsets.UTF_8);
                if(!source.contains("<Artifact")) continue;
            } catch(Exception ignored) { continue; }
            Document d=parse(f); if(d==null)continue;
            NodeList list=d.getElementsByTagName("Object");
            for(int i=0;i<list.getLength();i++) {
                Element x=(Element)list.item(i), a=child(x,"Artifact"); if(a==null)continue;
                int type=number(x.getAttribute("type"),-1); if(type<0)continue;
                out.put(type,new Artifact(type,x.getAttribute("id"),a.getAttribute("list"),a.getAttribute("dustType"),
                        number(a.getAttribute("dustAmount"),0),decimal(a.getAttribute("consumeProb"),0)));
            }
        }
        return out;
    }

    private static Document parse(File f) {
        if(!f.isFile())return null;
        try {
            DocumentBuilderFactory b=DocumentBuilderFactory.newInstance();
            b.setFeature("http://apache.org/xml/features/disallow-doctype-decl",true);
            b.setExpandEntityReferences(false);
            return b.newDocumentBuilder().parse(f);
        } catch(Exception ignored) { return null; }
    }
    private static Element child(Element p,String tag) {
        for(Node n=p.getFirstChild();n!=null;n=n.getNextSibling())
            if(n instanceof Element && ((Element)n).getTagName().equals(tag))return (Element)n;
        return null;
    }
    private static List<Element> children(Element p) {
        List<Element> out=new ArrayList<>();
        for(Node n=p.getFirstChild();n!=null;n=n.getNextSibling())if(n instanceof Element)out.add((Element)n);
        return out;
    }
    private static String childText(Element p,String tag) { Element e=child(p,tag); return e==null?"":e.getTextContent().trim(); }
    private static int number(String s,int fallback) { try{return Integer.decode(s.trim());}catch(Exception e){return fallback;} }
    private static double decimal(String s,double fallback) { try{return Double.parseDouble(s.trim());}catch(Exception e){return fallback;} }
    private static int[] integers(String s) {
        if(s==null||s.trim().isEmpty())return new int[0];
        String[] bits=s.split(","); int[] out=new int[bits.length];
        for(int i=0;i<bits.length;i++)out[i]=number(bits[i],0); return out;
    }
    private static double[] decimals(String s) {
        if(s==null||s.trim().isEmpty())return new double[0];
        String[] bits=s.split(","); double[] out=new double[bits.length];
        for(int i=0;i<bits.length;i++)out[i]=decimal(bits[i],0); return out;
    }
    private static Set<Integer> integerSet(String s) {
        Set<Integer> out=new HashSet<>();
        if(s!=null) for(String bit:s.split(",")) {
            if(bit.trim().isEmpty()) continue;
            int value=number(bit,-1);
            if(value>=0) out.add(value);
        }
        return out;
    }

    private static Set<String> labels(String s) {
        Set<String> out=new HashSet<>();
        if(s!=null)for(String bit:s.split(","))if(!bit.trim().isEmpty())out.add(bit.trim().toUpperCase(Locale.ROOT));
        return out;
    }
}
